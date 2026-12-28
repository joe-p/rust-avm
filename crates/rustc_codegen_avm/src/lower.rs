//! MIR -> `avm-teal-ir` lowering (Phase 3: `#[avm::intrinsic]` lowering, constant byte
//! slices, SROA for local structs/tuples/enums, packed-bytes lowering for storage/ABI
//! structs, copy-in/copy-out `&mut` lowering, plus Phase 2 control flow, panic collapsing,
//! overflow fusing, stackification, and CFG liveness frame allocation).

use std::collections::{HashMap, HashSet, VecDeque};

use avm_teal_ir::{SourceSpan, TealBlock, TealFn, TealOp, TealProgram};
use rustc_abi::VariantIdx;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::interpret::{GlobalAlloc, Scalar};
use rustc_middle::mir::{
    self, AggregateKind, BasicBlock, BinOp, Body, CastKind, Const, ConstValue, Local,
    NonDivergingIntrinsic, Operand, Place, PlaceElem, Rvalue, StatementKind, TerminatorKind, UnOp,
};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypingEnv, UintTy};
use rustc_span::Span;

use crate::attrs;
use crate::intrinsics;
use crate::layout::{AvmLayout, PackedFieldKind, compute_layout};
use crate::validate::validate_body;

/// Compiled outputs produced for a crate (approval TEAL + source map, optional clear TEAL
/// + source map, optional standalone LogicSig TEAL + source map, optional ARC-56 JSON).
#[derive(Clone, Debug, Default)]
pub struct CompiledAvmCrate {
    pub approval_teal: Option<String>,
    pub approval_sourcemap: Option<String>,
    pub clear_teal: Option<String>,
    pub clear_sourcemap: Option<String>,
    pub logicsig_teal: Option<String>,
    pub logicsig_sourcemap: Option<String>,
    pub arc56_json: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    Approval,
    Clear,
    LogicSig,
}

fn collect_template_vars(
    program: &TealProgram,
    out: &mut std::collections::BTreeMap<String, &'static str>,
) {
    for func in &program.functions {
        for block in &func.blocks {
            for inst in &block.insts {
                match &inst.op {
                    TealOp::TemplateInt(name) => {
                        let key = name.strip_prefix("TMPL_").unwrap_or(name).to_string();
                        out.insert(key, "AVMUint64");
                    }
                    TealOp::TemplateBytes(name) => {
                        let key = name.strip_prefix("TMPL_").unwrap_or(name).to_string();
                        out.insert(key, "AVMBytes");
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Discovers AVM entry points in the local crate and lowers each reachable call graph
/// into a standalone TEAL v11+ program, plus optional ARC-56 JSON if a `#[contract]` is present.
pub fn codegen_avm_crate<'tcx>(tcx: TyCtxt<'tcx>) -> CompiledAvmCrate {
    let mut approval_entry: Option<(Instance<'tcx>, String)> = None;
    let mut clear_entry: Option<(Instance<'tcx>, String)> = None;
    let mut logicsig_entry: Option<(Instance<'tcx>, String)> = None;

    for local_def_id in tcx.hir_body_owners() {
        let def_id = local_def_id.to_def_id();
        if !matches!(
            tcx.def_kind(def_id),
            rustc_hir::def::DefKind::Fn | rustc_hir::def::DefKind::AssocFn
        ) {
            continue;
        }

        let generics = tcx.generics_of(def_id);
        if generics.own_requires_monomorphization() {
            continue;
        }

        let Some(kind) = classify_entry_point(tcx, def_id) else {
            continue;
        };

        let instance = Instance::mono(tcx, def_id);
        match kind {
            EntryKind::Approval => {
                approval_entry = Some((instance, "approval".to_string()));
            }
            EntryKind::Clear => {
                clear_entry = Some((instance, "clear".to_string()));
            }
            EntryKind::LogicSig => {
                logicsig_entry = Some((instance, "main".to_string()));
            }
        }
    }

    let crate_name = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE).to_string();
    let mut out = CompiledAvmCrate::default();
    let mut template_vars = std::collections::BTreeMap::new();

    if let Some((entry_instance, entry_label)) = logicsig_entry
        && let Some(program) =
            lower_entry_program(tcx, entry_instance, entry_label, EntryKind::LogicSig)
    {
        let (teal, map) =
            avm_teal_ir::emit_teal_with_sourcemap(&program, Some(&format!("{crate_name}.teal")));
        out.logicsig_teal = Some(teal);
        out.logicsig_sourcemap = Some(map);
        return out;
    }

    if let Some((entry_instance, entry_label)) = approval_entry
        && let Some(program) =
            lower_entry_program(tcx, entry_instance, entry_label, EntryKind::Approval)
    {
        collect_template_vars(&program, &mut template_vars);
        let (teal, map) = avm_teal_ir::emit_teal_with_sourcemap(
            &program,
            Some(&format!("{crate_name}.approval.teal")),
        );
        out.approval_teal = Some(teal);
        out.approval_sourcemap = Some(map);
    }

    if let Some((entry_instance, entry_label)) = clear_entry
        && let Some(program) =
            lower_entry_program(tcx, entry_instance, entry_label, EntryKind::Clear)
    {
        collect_template_vars(&program, &mut template_vars);
        let (teal, map) = avm_teal_ir::emit_teal_with_sourcemap(
            &program,
            Some(&format!("{crate_name}.clear.teal")),
        );
        out.clear_teal = Some(teal);
        out.clear_sourcemap = Some(map);
    }

    if tcx.dcx().has_errors().is_none() {
        out.arc56_json = crate::arc56::emit_arc56_json(tcx, &template_vars);
    }

    out
}

fn classify_entry_point<'tcx>(tcx: TyCtxt<'tcx>, def_id: DefId) -> Option<EntryKind> {
    let codegen_attrs = tcx.codegen_fn_attrs(def_id);
    if let Some(symbol_name) = codegen_attrs.symbol_name {
        match symbol_name.as_str() {
            "__avm_approval" | "approval" => return Some(EntryKind::Approval),
            "__avm_clear" | "clear" => return Some(EntryKind::Clear),
            "__avm_logicsig" | "logicsig" => return Some(EntryKind::LogicSig),
            _ => {}
        }
    }

    let item_name = tcx.item_name(def_id);
    if tcx.parent(def_id).is_crate_root() {
        match item_name.as_str() {
            "approval" => return Some(EntryKind::Approval),
            "clear" => return Some(EntryKind::Clear),
            "logicsig" => return Some(EntryKind::LogicSig),
            _ => {}
        }
    }

    None
}

/// Walks the call graph starting ONLY from `entry` (reachability-only collection),
/// validates and lowers every reachable function, then runs stackification and
/// CFG liveness-based frame allocation.
fn lower_entry_program<'tcx>(
    tcx: TyCtxt<'tcx>,
    entry: Instance<'tcx>,
    entry_label: String,
    kind: EntryKind,
) -> Option<TealProgram> {
    let mut visited: HashSet<Instance<'tcx>> = HashSet::new();
    let mut queue: VecDeque<Instance<'tcx>> = VecDeque::new();
    let mut label_map: HashMap<Instance<'tcx>, String> = HashMap::new();
    let mut fn_spans: HashMap<String, Span> = HashMap::new();

    visited.insert(entry);
    queue.push_back(entry);
    label_map.insert(entry, entry_label.clone());

    let mut functions = Vec::new();
    let mut no_inline_fns = std::collections::BTreeSet::new();
    let mut next_fn_id: usize = 0;

    while let Some(instance) = queue.pop_front() {
        let fn_label = label_map[&instance].clone();
        let body = tcx.instance_mir(instance.def);
        fn_spans.insert(fn_label.clone(), body.span);

        if matches!(
            tcx.codegen_fn_attrs(instance.def_id()).inline,
            rustc_attr_ir::InlineAttr::Never
        ) {
            no_inline_fns.insert(fn_label.clone());
        }

        let (teal_fn, callees) = lower_instance(
            tcx,
            instance,
            body,
            &fn_label,
            &mut label_map,
            &mut next_fn_id,
        );
        functions.push(teal_fn);

        for callee in callees {
            if visited.insert(callee) {
                queue.push_back(callee);
            }
        }
    }

    if tcx.dcx().has_errors().is_some() {
        return None;
    }

    let mut program = TealProgram::new(entry_label, functions);
    program.version = attrs::contract_avm_version(tcx).unwrap_or(TealProgram::DEFAULT_VERSION);
    let default_autosalt = matches!(kind, EntryKind::LogicSig);
    let autosalt = attrs::contract_autosalt(tcx).unwrap_or(default_autosalt);
    program.autosalt = if autosalt {
        Some(true)
    } else if program.version >= 13 {
        Some(false)
    } else {
        None
    };
    program.no_inline_fns = no_inline_fns;

    avm_teal_ir::optimize_pre_alloc(&mut program);
    avm_teal_ir::inline_program(&mut program);
    avm_teal_ir::optimize_pre_alloc(&mut program);
    avm_teal_ir::stackify_program(&mut program);
    if let Err(err) = avm_teal_ir::allocate_frames(&mut program) {
        let span = fn_spans
            .get(&err.fn_name)
            .copied()
            .unwrap_or(rustc_span::DUMMY_SP);
        tcx.dcx().span_err(span, err.to_string());
        return None;
    }
    avm_teal_ir::optimize_program(&mut program);

    let mode = match kind {
        EntryKind::LogicSig => avm_teal_ir::ProgramMode::LogicSig,
        EntryKind::Approval | EntryKind::Clear => avm_teal_ir::ProgramMode::Contract,
    };
    if let Err(errs) = avm_teal_ir::validate_program(&program, mode) {
        for err in errs {
            let span = fn_spans
                .get(&err.fn_name)
                .copied()
                .unwrap_or(rustc_span::DUMMY_SP);
            tcx.dcx().span_err(span, err.message);
        }
        return None;
    }

    Some(program)
}

fn span_to_source_span(tcx: TyCtxt<'_>, span: Span) -> Option<SourceSpan> {
    if span.is_dummy() {
        return None;
    }
    let sm = tcx.sess.source_map();
    let loc = sm.lookup_char_pos(span.lo());
    let file = loc.file.name.prefer_remapped_unconditionally().to_string();
    Some(SourceSpan {
        file,
        line: loc.line as u32,
        col: loc.col.0 as u32,
    })
}

fn attach_span(block: &mut TealBlock, start_idx: usize, span: Option<SourceSpan>) {
    if let Some(sp) = span {
        for inst in &mut block.insts[start_idx..] {
            if inst.span.is_none() {
                inst.span = Some(sp.clone());
            }
        }
    }
}

fn sanitize_label(name: &str, id: usize) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "fn_");
    }
    out.push('_');
    out.push_str(&id.to_string());
    out
}

/// Returns a stable `crate::module::item` path without a crate disambiguator hash
/// and without querying `trimmed_def_paths`.
pub(crate) fn canonical_def_path(tcx: TyCtxt<'_>, def_id: DefId) -> String {
    let crate_name = tcx.crate_name(def_id.krate);
    let rest = tcx.def_path(def_id).to_string_no_crate_verbose();
    format!("{crate_name}{rest}")
}

fn is_panicking_call(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    let def_path = canonical_def_path(tcx, def_id);
    def_path.starts_with("core::panicking::")
        || def_path.starts_with("core::panic::")
        || def_path.starts_with("std::panicking::")
        || def_path.starts_with("std::rt::begin_panic")
}

fn is_fmt_helper_call(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    let def_path = canonical_def_path(tcx, def_id);
    def_path.starts_with("core::fmt::")
}

/// Computes the set of basic blocks that unconditionally lead to a panic (`err`),
/// including multi-block `core::fmt::*` argument-building sequences leading into
/// `core::panicking::panic_fmt`.
fn find_panic_blocks<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
) -> HashSet<BasicBlock> {
    let typing_env = TypingEnv::fully_monomorphized();
    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };

    let mut panic_blocks: HashSet<BasicBlock> = HashSet::new();

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        if let TerminatorKind::Call { func, .. } = &bb_data.terminator.kind {
            let func_ty = subst_ty(func.ty(body, tcx));
            if let ty::FnDef(callee_def_id, _) = func_ty.kind()
                && is_panicking_call(tcx, callee_def_id)
            {
                panic_blocks.insert(bb);
            }
        }
    }

    loop {
        let mut changed = false;
        for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
            if panic_blocks.contains(&bb) {
                continue;
            }
            let doomed = match &bb_data.terminator.kind {
                TerminatorKind::Goto { target, .. }
                | TerminatorKind::Drop { target, .. }
                | TerminatorKind::Assert { target, .. } => panic_blocks.contains(target),
                TerminatorKind::Call {
                    func,
                    target: Some(target),
                    ..
                } => {
                    let func_ty = subst_ty(func.ty(body, tcx));
                    if let ty::FnDef(callee_def_id, _) = func_ty.kind() {
                        is_fmt_helper_call(tcx, callee_def_id) && panic_blocks.contains(target)
                    } else {
                        false
                    }
                }
                TerminatorKind::SwitchInt { targets, .. } => {
                    panic_blocks.contains(&targets.otherwise())
                        && targets.iter().all(|(_, t)| panic_blocks.contains(&t))
                }
                _ => false,
            };
            if doomed {
                panic_blocks.insert(bb);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    panic_blocks
}

#[derive(Default)]
struct CheckedArithInfo {
    fused_tuples: HashMap<Local, UintTy>,
    elided_flags: HashSet<Local>,
    elided_asserts: HashSet<BasicBlock>,
}

fn analyze_checked_arith<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    panic_blocks: &HashSet<BasicBlock>,
) -> CheckedArithInfo {
    let typing_env = TypingEnv::fully_monomorphized();
    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };

    let mut candidate_tuples: HashMap<Local, UintTy> = HashMap::new();
    for (local, decl) in body.local_decls.iter_enumerated() {
        let ty = subst_ty(decl.ty);
        if let ty::Tuple(fields) = ty.kind()
            && fields.len() == 2
            && fields[1].is_bool()
            && let ty::Uint(uint_ty) = fields[0].kind()
            && !matches!(uint_ty, UintTy::U128)
        {
            candidate_tuples.insert(local, uint_ty);
        }
    }

    if candidate_tuples.is_empty() {
        return CheckedArithInfo::default();
    }

    let mut flag_def_count: HashMap<Local, usize> = HashMap::new();
    let mut flag_source_tuple: HashMap<Local, Local> = HashMap::new();
    let mut flag_non_assert_uses: HashSet<Local> = HashSet::new();
    let mut flag_assert_blocks: HashMap<Local, Vec<BasicBlock>> = HashMap::new();

    let mut tuple_has_checked_def: HashSet<Local> = HashSet::new();
    let mut tuple_disqualified: HashSet<Local> = HashSet::new();
    let mut tuple_assert_blocks: HashMap<Local, Vec<BasicBlock>> = HashMap::new();

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        if panic_blocks.contains(&bb) {
            continue;
        }

        for stmt in &bb_data.statements {
            if let StatementKind::Assign(assign) = &stmt.kind {
                let (place, rvalue) = &**assign;

                if candidate_tuples.contains_key(&place.local) {
                    if place.projection.is_empty()
                        && matches!(
                            rvalue,
                            Rvalue::BinaryOp(
                                BinOp::AddWithOverflow
                                    | BinOp::SubWithOverflow
                                    | BinOp::MulWithOverflow,
                                _
                            )
                        )
                    {
                        tuple_has_checked_def.insert(place.local);
                    } else {
                        tuple_disqualified.insert(place.local);
                    }
                }

                if place.projection.is_empty()
                    && subst_ty(body.local_decls[place.local].ty).is_bool()
                {
                    *flag_def_count.entry(place.local).or_insert(0) += 1;
                    if let Rvalue::Use(Operand::Copy(src) | Operand::Move(src), _) = rvalue
                        && candidate_tuples.contains_key(&src.local)
                        && matches!(
                            src.projection.as_slice(),
                            [PlaceElem::Field(f, _)] if f.as_usize() == 1
                        )
                    {
                        flag_source_tuple.insert(place.local, src.local);
                        continue;
                    }
                }

                visit_rvalue_operands(rvalue, |op| {
                    if let Operand::Copy(p) | Operand::Move(p) = op {
                        if candidate_tuples.contains_key(&p.local) {
                            let is_val_field = matches!(
                                p.projection.as_slice(),
                                [PlaceElem::Field(f, _)] if f.as_usize() == 0
                            );
                            if !is_val_field {
                                tuple_disqualified.insert(p.local);
                            }
                        }
                        flag_non_assert_uses.insert(p.local);
                    }
                });
            }
        }

        match &bb_data.terminator.kind {
            TerminatorKind::Assert {
                cond: Operand::Copy(p) | Operand::Move(p),
                expected,
                ..
            } => {
                if candidate_tuples.contains_key(&p.local) {
                    let is_overflow_field = matches!(
                        p.projection.as_slice(),
                        [PlaceElem::Field(f, _)] if f.as_usize() == 1
                    );
                    if is_overflow_field && !*expected {
                        tuple_assert_blocks.entry(p.local).or_default().push(bb);
                    } else {
                        tuple_disqualified.insert(p.local);
                    }
                } else if p.projection.is_empty() && !*expected {
                    flag_assert_blocks.entry(p.local).or_default().push(bb);
                } else {
                    flag_non_assert_uses.insert(p.local);
                }
            }
            TerminatorKind::SwitchInt { discr, .. } => {
                check_non_assert_operand(
                    discr,
                    &candidate_tuples,
                    &mut tuple_disqualified,
                    &mut flag_non_assert_uses,
                );
            }
            TerminatorKind::Call {
                func,
                args,
                destination,
                ..
            } => {
                if candidate_tuples.contains_key(&destination.local) {
                    tuple_disqualified.insert(destination.local);
                }
                check_non_assert_operand(
                    func,
                    &candidate_tuples,
                    &mut tuple_disqualified,
                    &mut flag_non_assert_uses,
                );
                for arg in args {
                    check_non_assert_operand(
                        &arg.node,
                        &candidate_tuples,
                        &mut tuple_disqualified,
                        &mut flag_non_assert_uses,
                    );
                }
            }
            _ => {}
        }
    }

    let mut valid_flags: HashMap<Local, Local> = HashMap::new();
    for (&flag, &tuple) in &flag_source_tuple {
        if flag_def_count.get(&flag).copied() == Some(1)
            && !flag_non_assert_uses.contains(&flag)
            && flag_assert_blocks.contains_key(&flag)
        {
            valid_flags.insert(flag, tuple);
        } else {
            tuple_disqualified.insert(tuple);
        }
    }

    let mut info = CheckedArithInfo::default();
    for (&local, &uint_ty) in &candidate_tuples {
        if tuple_has_checked_def.contains(&local) && !tuple_disqualified.contains(&local) {
            info.fused_tuples.insert(local, uint_ty);
            if let Some(bbs) = tuple_assert_blocks.get(&local) {
                info.elided_asserts.extend(bbs.iter().copied());
            }
        }
    }

    for (flag, tuple) in valid_flags {
        if info.fused_tuples.contains_key(&tuple) {
            info.elided_flags.insert(flag);
            if let Some(bbs) = flag_assert_blocks.get(&flag) {
                info.elided_asserts.extend(bbs.iter().copied());
            }
        }
    }

    info
}

fn check_non_assert_operand<'tcx>(
    op: &Operand<'tcx>,
    candidate_tuples: &HashMap<Local, UintTy>,
    tuple_disqualified: &mut HashSet<Local>,
    flag_non_assert_uses: &mut HashSet<Local>,
) {
    if let Operand::Copy(p) | Operand::Move(p) = op {
        if candidate_tuples.contains_key(&p.local) {
            let is_val_field = matches!(
                p.projection.as_slice(),
                [PlaceElem::Field(f, _)] if f.as_usize() == 0
            );
            if !is_val_field {
                tuple_disqualified.insert(p.local);
            }
        }
        flag_non_assert_uses.insert(p.local);
    }
}

fn visit_rvalue_operands<'tcx>(rvalue: &Rvalue<'tcx>, mut f: impl FnMut(&Operand<'tcx>)) {
    match rvalue {
        Rvalue::Use(op, _)
        | Rvalue::Repeat(op, _)
        | Rvalue::Cast(_, op, _)
        | Rvalue::UnaryOp(_, op)
        | Rvalue::WrapUnsafeBinder(op, _) => f(op),
        Rvalue::BinaryOp(_, ops) => {
            f(&ops.0);
            f(&ops.1);
        }
        Rvalue::Aggregate(_, ops) => {
            for op in ops {
                f(op);
            }
        }
        Rvalue::Ref(_, _, _)
        | Rvalue::Reborrow(_, _, _)
        | Rvalue::RawPtr(_, _)
        | Rvalue::ThreadLocalRef(_)
        | Rvalue::Discriminant(_)
        | Rvalue::CopyForDeref(_) => {}
    }
}

/// A single AVM stack frame slot reference (either a fixed negative argument slot or a virtual local).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotRef {
    Arg(i8),
    Virtual(u32),
}

impl SlotRef {
    fn emit_get(self, block: &mut TealBlock) {
        match self {
            SlotRef::Arg(offset) => block.push(TealOp::FrameDig(offset)),
            SlotRef::Virtual(vreg) => block.push(TealOp::LocalGet(vreg)),
        }
    }

    fn emit_set(self, block: &mut TealBlock) {
        match self {
            SlotRef::Arg(offset) => block.push(TealOp::FrameBury(offset)),
            SlotRef::Virtual(vreg) => block.push(TealOp::LocalSet(vreg)),
        }
    }
}

/// Storage assigned to a MIR local inside a lowered function.
#[derive(Clone, Debug)]
enum LocalStorage<'tcx> {
    /// Zero-sized type (0 slots).
    Zst,
    /// Elided overflow boolean flag (subsumed by native AVM trapping).
    Elided,
    /// Fused checked-arithmetic tuple `(Uint, bool)`.
    CheckedFused { vreg: u32, uint_ty: UintTy },
    /// Static local borrow alias (`&T` or `&mut T` pointing to a single base `Place`).
    /// Uses 0 frame slots; dereferences and `&mut` calls resolve straight through to `target`.
    BorrowAlias(Place<'tcx>),
    /// 1 or more concrete slots (scalar, bytes, packed struct, SROA aggregate, enum,
    /// or value-copied `&T` / copy-in-copy-out `&mut T` parameter).
    Slots(Vec<SlotRef>),
}

/// Analyzes non-parameter reference locals (`&T` and `&mut T`) to build static `BorrowAlias`
/// mappings. Emits a span error if a `&mut T` local has multiple distinct dynamic targets.
fn analyze_borrows<'tcx>(
    tcx: TyCtxt<'tcx>,
    body: &Body<'tcx>,
    layouts: &HashMap<Local, AvmLayout<'tcx>>,
    panic_blocks: &HashSet<BasicBlock>,
) -> HashMap<Local, Place<'tcx>> {
    let mut candidates: HashMap<Local, Option<Place<'tcx>>> = HashMap::new();
    let mut disqualified: HashSet<Local> = HashSet::new();
    let mut ref_spans: HashMap<Local, Span> = HashMap::new();

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        if panic_blocks.contains(&bb) {
            continue;
        }
        for stmt in &bb_data.statements {
            if let StatementKind::Assign(assign) = &stmt.kind {
                let (place, rvalue) = &**assign;
                if !place.projection.is_empty() {
                    continue;
                }
                let local = place.local;
                // Parameters (`1..=arg_count`) have fixed Arg slots; `_0` is the return place.
                if local == mir::RETURN_PLACE || local.as_usize() <= body.arg_count {
                    continue;
                }
                if !matches!(
                    layouts.get(&local),
                    Some(AvmLayout::MutRef { .. } | AvmLayout::SharedRef { .. })
                ) {
                    continue;
                }
                ref_spans.entry(local).or_insert(stmt.source_info.span);

                let target_place = match rvalue {
                    Rvalue::Ref(_, _, target) | Rvalue::Reborrow(_, _, target) => Some(*target),
                    Rvalue::Use(Operand::Copy(src) | Operand::Move(src), _)
                    | Rvalue::CopyForDeref(src) => {
                        if src.projection.is_empty() {
                            Some(Place {
                                local: src.local,
                                projection: tcx.mk_place_elems(&[PlaceElem::Deref]),
                            })
                        } else {
                            None
                        }
                    }
                    _ => None,
                };

                match target_place {
                    Some(tp) => match candidates.get(&local) {
                        None => {
                            candidates.insert(local, Some(tp));
                        }
                        Some(Some(prev)) if *prev == tp => {}
                        _ => {
                            disqualified.insert(local);
                        }
                    },
                    None => {
                        disqualified.insert(local);
                    }
                }
            }
        }

        if let TerminatorKind::Call { destination, .. } = &bb_data.terminator.kind
            && destination.projection.is_empty()
            && matches!(
                layouts.get(&destination.local),
                Some(AvmLayout::MutRef { .. } | AvmLayout::SharedRef { .. })
            )
        {
            disqualified.insert(destination.local);
            ref_spans
                .entry(destination.local)
                .or_insert(bb_data.terminator.source_info.span);
        }
    }

    let mut aliases = HashMap::new();
    for (local, maybe_target) in candidates {
        if disqualified.contains(&local) {
            if matches!(layouts.get(&local), Some(AvmLayout::MutRef { .. })) {
                let span = ref_spans.get(&local).copied().unwrap_or(body.span);
                tcx.dcx().span_err(
                    span,
                    "mutable reference with multiple dynamic targets or call-returned `&mut` is not supported on AVM",
                );
            }
            continue;
        }
        if let Some(target) = maybe_target {
            aliases.insert(local, target);
        }
    }

    aliases
}

/// Resolution result for a MIR `Place` after chasing borrow aliases, SROA projections,
/// enum downcasts, and packed-struct field offsets.
#[derive(Clone, Debug)]
enum ResolvedPlace<'tcx> {
    Zst,
    Elided,
    CheckedFusedValue(u32),
    CheckedFusedOverflow,
    /// Contiguous slice of concrete AVM stack slots (1 slot for scalars/bytes/packed structs,
    /// N slots for SROA aggregates / enums).
    Slots {
        slots: Vec<SlotRef>,
        layout: AvmLayout<'tcx>,
    },
    /// Fixed-offset field inside a `#[packed]` struct stored in `container_slot`.
    PackedField {
        container_slot: SlotRef,
        byte_offset: u64,
        byte_len: u64,
        kind: PackedFieldKind,
        field_ty: Ty<'tcx>,
    },
    /// Dynamic or constant byte index inside a `ScalarBytes` (`[u8; N]` or `&[u8]`).
    ByteIndex {
        container_slot: SlotRef,
        index: ByteIndexKind,
    },
}

#[derive(Clone, Debug)]
enum ByteIndexKind {
    Const(u64),
    Local(Local),
}

struct FnLowerCtx<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    typing_env: TypingEnv<'tcx>,
    body: &'a Body<'tcx>,
    layouts: HashMap<Local, AvmLayout<'tcx>>,
    storage: HashMap<Local, LocalStorage<'tcx>>,
    next_vreg: u32,
}

impl<'a, 'tcx> FnLowerCtx<'a, 'tcx> {
    fn subst_ty(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.instance.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            self.typing_env,
            ty::EarlyBinder::bind(self.tcx, ty),
        )
    }

    fn alloc_vreg(&mut self) -> u32 {
        let v = self.next_vreg;
        self.next_vreg += 1;
        v
    }

    /// Resolves a MIR `Place` (including borrow alias chains, SROA fields, enum downcasts,
    /// and packed-struct field offsets) into a concrete [`ResolvedPlace`].
    fn resolve_place(&self, place: &Place<'tcx>, span: Span) -> Result<ResolvedPlace<'tcx>, ()> {
        // Expand any leading borrow aliases (`local` -> `alias_place`) iteratively.
        let mut cur_local = place.local;
        let mut projs: Vec<PlaceElem<'tcx>> = place.projection.iter().collect();

        for _ in 0..32 {
            if let Some(LocalStorage::BorrowAlias(target)) = self.storage.get(&cur_local) {
                if matches!(projs.first(), Some(PlaceElem::Deref)) {
                    projs.remove(0);
                    let mut expanded: Vec<PlaceElem<'tcx>> = target.projection.iter().collect();
                    expanded.extend(projs);
                    cur_local = target.local;
                    projs = expanded;
                    continue;
                } else if projs.is_empty() {
                    // Bare use of a borrow alias (e.g. passing `&T` or `&mut T` to a call).
                    cur_local = target.local;
                    projs = target.projection.iter().collect();
                    continue;
                }
            }
            break;
        }

        let storage = &self.storage[&cur_local];
        match storage {
            LocalStorage::Zst => return Ok(ResolvedPlace::Zst),
            LocalStorage::Elided => return Ok(ResolvedPlace::Elided),
            LocalStorage::CheckedFused { vreg, .. } => {
                return match projs.as_slice() {
                    [] => Ok(ResolvedPlace::CheckedFusedValue(*vreg)),
                    [PlaceElem::Field(f, _)] if f.as_usize() == 0 => {
                        Ok(ResolvedPlace::CheckedFusedValue(*vreg))
                    }
                    [PlaceElem::Field(f, _)] if f.as_usize() == 1 => {
                        Ok(ResolvedPlace::CheckedFusedOverflow)
                    }
                    _ => {
                        self.tcx.dcx().span_err(
                            span,
                            format!("unexpected projection on checked arithmetic tuple: {place:?}"),
                        );
                        Err(())
                    }
                };
            }
            LocalStorage::BorrowAlias(_) => {
                self.tcx.dcx().span_err(
                    span,
                    format!("cyclic or unresolved borrow alias on place: {place:?}"),
                );
                return Err(());
            }
            LocalStorage::Slots(_) => {}
        }

        let LocalStorage::Slots(base_slots) = storage else {
            unreachable!()
        };

        let mut cur_layout = self.layouts[&cur_local].clone();
        let mut cur_slots = base_slots.clone();
        let mut active_variant: Option<VariantIdx> = None;

        // If we enter a `PackedStruct` field projection, accumulate byte offsets.
        let mut packed_state: Option<(SlotRef, u64, u64, PackedFieldKind, Ty<'tcx>, AvmLayout<'tcx>)> =
            None;

        for elem in projs {
            if let Some((container_slot, acc_offset, _, _, _, ref cur_packed_layout)) = packed_state {
                match elem {
                    PlaceElem::Field(field_idx, _) => {
                        if let AvmLayout::PackedStruct { fields, .. } = cur_packed_layout {
                            let pf = &fields[field_idx.as_usize()];
                            let next_layout =
                                compute_layout(self.tcx, pf.ty).unwrap_or(AvmLayout::Zst);
                            packed_state = Some((
                                container_slot,
                                acc_offset + pf.offset,
                                pf.len,
                                pf.kind.clone(),
                                pf.ty,
                                next_layout,
                            ));
                            continue;
                        }
                        self.tcx.dcx().span_err(
                            span,
                            format!("unsupported nested projection inside packed struct: {place:?}"),
                        );
                        return Err(());
                    }
                    _ => {
                        self.tcx.dcx().span_err(
                            span,
                            format!("unsupported projection on packed field: {place:?}"),
                        );
                        return Err(());
                    }
                }
            }

            match elem {
                PlaceElem::Deref => {
                    cur_layout = cur_layout.deref_layout().clone();
                }
                PlaceElem::Downcast(_, variant_idx) => {
                    active_variant = Some(variant_idx);
                }
                PlaceElem::Field(field_idx, _) => {
                    let f_idx = field_idx.as_usize();
                    match &cur_layout {
                        AvmLayout::SroaAggregate { fields, .. } => {
                            let f = &fields[f_idx];
                            if f.slot_count == 0 {
                                return Ok(ResolvedPlace::Zst);
                            }
                            cur_slots =
                                cur_slots[f.slot_offset..f.slot_offset + f.slot_count].to_vec();
                            cur_layout = f.layout.clone();
                        }
                        AvmLayout::Enum { variants, .. } => {
                            let vidx = active_variant.unwrap_or(VariantIdx::ZERO).as_usize();
                            let f = &variants[vidx][f_idx];
                            if f.slot_count == 0 {
                                return Ok(ResolvedPlace::Zst);
                            }
                            // Slot 0 is discriminant; payload starts at slot 1.
                            let start = 1 + f.slot_offset;
                            cur_slots = cur_slots[start..start + f.slot_count].to_vec();
                            cur_layout = f.layout.clone();
                            active_variant = None;
                        }
                        AvmLayout::PackedStruct { fields, .. } => {
                            let pf = &fields[f_idx];
                            if pf.len == 0 {
                                return Ok(ResolvedPlace::Zst);
                            }
                            let next_layout =
                                compute_layout(self.tcx, pf.ty).unwrap_or(AvmLayout::Zst);
                            packed_state = Some((
                                cur_slots[0],
                                pf.offset,
                                pf.len,
                                pf.kind.clone(),
                                pf.ty,
                                next_layout,
                            ));
                        }
                        AvmLayout::ScalarUint | AvmLayout::ScalarBytes => {
                            // Transparent 1-field newtype (e.g. `AppId.0`, `AssetId.0`).
                        }
                        AvmLayout::Zst => return Ok(ResolvedPlace::Zst),
                        other => {
                            self.tcx.dcx().span_err(
                                span,
                                format!(
                                    "unsupported field projection on layout `{other:?}`: {place:?}"
                                ),
                            );
                            return Err(());
                        }
                    }
                }
                PlaceElem::Index(idx_local) => {
                    if matches!(cur_layout, AvmLayout::ScalarBytes) && cur_slots.len() == 1 {
                        return Ok(ResolvedPlace::ByteIndex {
                            container_slot: cur_slots[0],
                            index: ByteIndexKind::Local(idx_local),
                        });
                    }
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported dynamic index projection in AVM backend: {place:?}"),
                    );
                    return Err(());
                }
                PlaceElem::ConstantIndex {
                    offset,
                    from_end,
                    ..
                } => {
                    if matches!(cur_layout, AvmLayout::ScalarBytes)
                        && cur_slots.len() == 1
                        && !from_end
                    {
                        return Ok(ResolvedPlace::ByteIndex {
                            container_slot: cur_slots[0],
                            index: ByteIndexKind::Const(offset),
                        });
                    }
                    if let AvmLayout::SroaAggregate { fields, .. } = &cur_layout {
                        let idx = if from_end {
                            fields.len().checked_sub(offset as usize).ok_or(())?
                        } else {
                            offset as usize
                        };
                        let f = &fields[idx];
                        if f.slot_count == 0 {
                            return Ok(ResolvedPlace::Zst);
                        }
                        cur_slots =
                            cur_slots[f.slot_offset..f.slot_offset + f.slot_count].to_vec();
                        cur_layout = f.layout.clone();
                        continue;
                    }
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported constant index projection in AVM backend: {place:?}"),
                    );
                    return Err(());
                }
                PlaceElem::Subslice { from, to, from_end } => {
                    if let AvmLayout::SroaAggregate { fields, .. } = &cur_layout {
                        let start = from as usize;
                        let end = if from_end {
                            fields.len().checked_sub(to as usize).ok_or(())?
                        } else {
                            to as usize
                        };
                        if start >= end {
                            return Ok(ResolvedPlace::Zst);
                        }
                        let sub_fields = &fields[start..end];
                        let first_slot = sub_fields[0].slot_offset;
                        let last = sub_fields.last().unwrap();
                        let total_slots = (last.slot_offset + last.slot_count) - first_slot;
                        if total_slots == 0 {
                            return Ok(ResolvedPlace::Zst);
                        }
                        let rebased: Vec<crate::layout::SroaField<'tcx>> = sub_fields
                            .iter()
                            .cloned()
                            .map(|mut sf| {
                                sf.slot_offset -= first_slot;
                                sf
                            })
                            .collect();
                        cur_slots = cur_slots[first_slot..first_slot + total_slots].to_vec();
                        cur_layout = AvmLayout::SroaAggregate {
                            fields: rebased,
                            total_slots,
                        };
                        continue;
                    }
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported subslice projection in AVM backend: {place:?}"),
                    );
                    return Err(());
                }
                other => {
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported place projection `{other:?}` in AVM backend"),
                    );
                    return Err(());
                }
            }
        }

        if let Some((container_slot, byte_offset, byte_len, kind, field_ty, _)) = packed_state {
            return Ok(ResolvedPlace::PackedField {
                container_slot,
                byte_offset,
                byte_len,
                kind,
                field_ty,
            });
        }

        if cur_slots.is_empty() {
            Ok(ResolvedPlace::Zst)
        } else {
            Ok(ResolvedPlace::Slots {
                slots: cur_slots,
                layout: cur_layout,
            })
        }
    }

    /// Emits instructions pushing all slots of `resolved` onto the stack (slot 0 first,
    /// last slot on top).
    fn emit_read_resolved(&self, resolved: &ResolvedPlace<'tcx>, block: &mut TealBlock) {
        match resolved {
            ResolvedPlace::Zst | ResolvedPlace::Elided => {}
            ResolvedPlace::CheckedFusedValue(vreg) => block.push(TealOp::LocalGet(*vreg)),
            ResolvedPlace::CheckedFusedOverflow => block.push(TealOp::PushInt(0)),
            ResolvedPlace::Slots { slots, .. } => {
                for &s in slots {
                    s.emit_get(block);
                }
            }
            ResolvedPlace::PackedField {
                container_slot,
                byte_offset,
                byte_len,
                kind,
                ..
            } => {
                container_slot.emit_get(block);
                match kind {
                    PackedFieldKind::U64 => {
                        block.push(TealOp::PushInt(*byte_offset));
                        block.push(TealOp::ExtractUint64);
                    }
                    PackedFieldKind::U32 => {
                        block.push(TealOp::PushInt(*byte_offset));
                        block.push(TealOp::ExtractUint32);
                    }
                    PackedFieldKind::U16 => {
                        block.push(TealOp::PushInt(*byte_offset));
                        block.push(TealOp::ExtractUint16);
                    }
                    PackedFieldKind::U8 => {
                        block.push(TealOp::PushInt(*byte_offset));
                        block.push(TealOp::GetByte);
                    }
                    PackedFieldKind::Bool => {
                        block.push(TealOp::PushInt(*byte_offset));
                        block.push(TealOp::GetByte);
                        block.push(TealOp::PushInt(0));
                        block.push(TealOp::Ne);
                    }
                    PackedFieldKind::FixedBytes => {
                        if *byte_offset <= u64::from(u8::MAX) && *byte_len <= u64::from(u8::MAX) {
                            block.push(TealOp::Extract(*byte_offset as u8, *byte_len as u8));
                        } else {
                            block.push(TealOp::PushInt(*byte_offset));
                            block.push(TealOp::PushInt(*byte_len));
                            block.push(TealOp::Extract3);
                        }
                    }
                }
            }
            ResolvedPlace::ByteIndex {
                container_slot,
                index,
            } => {
                container_slot.emit_get(block);
                match index {
                    ByteIndexKind::Const(idx) => block.push(TealOp::PushInt(*idx)),
                    ByteIndexKind::Local(l) => {
                        if let LocalStorage::Slots(s) = &self.storage[l] {
                            s[0].emit_get(block);
                        }
                    }
                }
                block.push(TealOp::GetByte);
            }
        }
    }

    /// Consumes the top `N` stack values (pushed in order `0..N`, so `N-1` is on top) and
    /// writes them into `resolved`.
    fn emit_write_resolved_from_stack(
        &mut self,
        resolved: &ResolvedPlace<'tcx>,
        block: &mut TealBlock,
    ) {
        match resolved {
            ResolvedPlace::Zst | ResolvedPlace::Elided | ResolvedPlace::CheckedFusedOverflow => {}
            ResolvedPlace::CheckedFusedValue(vreg) => {
                block.push(TealOp::LocalSet(*vreg));
            }
            ResolvedPlace::Slots { slots, .. } => {
                // LIFO pop: top of stack is the last slot.
                for &s in slots.iter().rev() {
                    s.emit_set(block);
                }
            }
            ResolvedPlace::PackedField {
                container_slot,
                byte_offset,
                kind,
                ..
            } => {
                // Top of stack holds the new field value; stash it in a fresh vreg so we can
                // push `container`, `offset`, `encoded_val` in the exact order AVM expects.
                let tmp = self.alloc_vreg();
                block.push(TealOp::LocalSet(tmp));
                container_slot.emit_get(block);
                block.push(TealOp::PushInt(*byte_offset));
                block.push(TealOp::LocalGet(tmp));
                match kind {
                    PackedFieldKind::U8 | PackedFieldKind::Bool => {
                        block.push(TealOp::SetByte);
                    }
                    PackedFieldKind::U16 => {
                        block.push(TealOp::Itob);
                        block.push(TealOp::Extract(6, 2));
                        block.push(TealOp::Replace3);
                    }
                    PackedFieldKind::U32 => {
                        block.push(TealOp::Itob);
                        block.push(TealOp::Extract(4, 4));
                        block.push(TealOp::Replace3);
                    }
                    PackedFieldKind::U64 => {
                        block.push(TealOp::Itob);
                        block.push(TealOp::Replace3);
                    }
                    PackedFieldKind::FixedBytes => {
                        block.push(TealOp::Replace3);
                    }
                }
                container_slot.emit_set(block);
            }
            ResolvedPlace::ByteIndex {
                container_slot,
                index,
            } => {
                let tmp = self.alloc_vreg();
                block.push(TealOp::LocalSet(tmp));
                container_slot.emit_get(block);
                match index {
                    ByteIndexKind::Const(idx) => block.push(TealOp::PushInt(*idx)),
                    ByteIndexKind::Local(l) => {
                        if let LocalStorage::Slots(s) = &self.storage[l] {
                            s[0].emit_get(block);
                        }
                    }
                }
                block.push(TealOp::LocalGet(tmp));
                block.push(TealOp::SetByte);
                container_slot.emit_set(block);
            }
        }
    }

    /// Emits a value of `kind` already on top of the stack converted to its fixed-width
    /// packed-bytes representation.
    fn emit_encode_packed_field(&self, kind: &PackedFieldKind, block: &mut TealBlock) {
        match kind {
            PackedFieldKind::U64 => block.push(TealOp::Itob),
            PackedFieldKind::U32 => {
                block.push(TealOp::Itob);
                block.push(TealOp::Extract(4, 4));
            }
            PackedFieldKind::U16 => {
                block.push(TealOp::Itob);
                block.push(TealOp::Extract(6, 2));
            }
            PackedFieldKind::U8 | PackedFieldKind::Bool => {
                block.push(TealOp::Itob);
                block.push(TealOp::Extract(7, 1));
            }
            PackedFieldKind::FixedBytes => {
                // Already exact-length AVM bytes (`Address`, `[u8; N]`, nested packed struct).
            }
        }
    }

    fn emit_operand(&self, operand: &Operand<'tcx>, span: Span, block: &mut TealBlock) {
        match operand {
            Operand::Copy(place) | Operand::Move(place) => {
                if let Ok(resolved) = self.resolve_place(place, span) {
                    self.emit_read_resolved(&resolved, block);
                }
            }
            Operand::Constant(constant) => {
                let c = self.instance.instantiate_mir_and_normalize_erasing_regions(
                    self.tcx,
                    self.typing_env,
                    ty::EarlyBinder::bind(self.tcx, constant.const_),
                );
                let const_ty = self.subst_ty(constant.const_.ty());
                let val = match c {
                    Const::Val(cv, _) => cv,
                    Const::Unevaluated(uv, _) => {
                        match self.tcx.const_eval_resolve(self.typing_env, uv, span) {
                            Ok(cv) => cv,
                            Err(_) => {
                                self.tcx
                                    .dcx()
                                    .span_err(span, "failed to evaluate constant in AVM backend");
                                return;
                            }
                        }
                    }
                    Const::Ty(_, ct) => {
                        if let Some(vt) = ct.try_to_value() {
                            if let Some(leaf) = vt.try_to_leaf() {
                                ConstValue::Scalar(Scalar::Int(leaf))
                            } else if let Some(raw) = vt.try_to_raw_bytes(self.tcx) {
                                block.push(TealOp::PushBytes(raw.to_vec()));
                                return;
                            } else {
                                self.tcx.valtree_to_const_val(vt)
                            }
                        } else {
                            self.tcx
                                .dcx()
                                .span_err(span, "uninstantiated type constant in AVM backend");
                            return;
                        }
                    }
                };

                self.emit_const_value(val, const_ty, span, block);
            }
            Operand::RuntimeChecks(checks) => {
                block.push(TealOp::PushInt(u64::from(checks.value(self.tcx.sess))));
            }
        }
    }

    fn emit_const_value(
        &self,
        val: ConstValue,
        ty: Ty<'tcx>,
        span: Span,
        block: &mut TealBlock,
    ) {
        match val {
            ConstValue::ZeroSized => {}
            ConstValue::Slice { alloc_id, meta } => {
                if let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id) {
                    let bytes = mem
                        .inner()
                        .inspect_with_uninit_and_ptr_outside_interpreter(0..meta as usize)
                        .to_vec();
                    block.push(TealOp::PushBytes(bytes));
                } else {
                    self.tcx.dcx().span_err(
                        span,
                        "non-memory slice constant is not supported on AVM",
                    );
                }
            }
            ConstValue::Scalar(Scalar::Int(int)) => {
                let size = int.size().bytes() as usize;
                let bits = int.to_bits(int.size());
                let v = u64::try_from(bits).unwrap_or_else(|_| {
                    self.tcx
                        .dcx()
                        .span_fatal(span, "integer constant exceeds u64 in AVM backend")
                });
                if let Ok(avm_layout) = compute_layout(self.tcx, ty)
                    && matches!(
                        avm_layout,
                        AvmLayout::Enum { .. }
                            | AvmLayout::SroaAggregate { .. }
                            | AvmLayout::PackedStruct { .. }
                    )
                    && let Ok(rustc_layout) =
                        self.tcx.layout_of(self.typing_env.as_query_input(ty))
                {
                    let le = v.to_le_bytes();
                    if self.emit_scalar_bytes_layout(
                        &le[..size.min(8)],
                        0,
                        &avm_layout,
                        rustc_layout,
                        block,
                    ) {
                        return;
                    }
                }
                block.push(TealOp::PushInt(v));
            }
            ConstValue::Scalar(Scalar::Ptr(ptr, _)) => {
                // Handles `&'static [u8; N]` (and `&'static T` promoted constants!).
                let (prov, offset) = ptr.prov_and_relative_offset();
                let alloc_id = prov.alloc_id();
                if let ty::Ref(_, inner, _) = ty.kind() {
                    if let ty::Array(elem, len_const) = inner.kind()
                        && matches!(elem.kind(), ty::Uint(UintTy::U8))
                        && let Some(n) = len_const.try_to_target_usize(self.tcx)
                        && let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id)
                    {
                        let start = offset.bytes() as usize;
                        let bytes = mem
                            .inner()
                            .inspect_with_uninit_and_ptr_outside_interpreter(start..start + n as usize)
                            .to_vec();
                        block.push(TealOp::PushBytes(bytes));
                        return;
                    }
                    // Promoted constant `&'static T` (scalars, tuples, structs, enums, arrays).
                    if let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id)
                        && let Ok(avm_layout) = compute_layout(self.tcx, inner)
                        && let Ok(inner_layout) =
                            self.tcx.layout_of(self.typing_env.as_query_input(inner))
                        && self.emit_indirect_layout(
                            mem.inner(),
                            offset.bytes() as usize,
                            &avm_layout,
                            inner_layout,
                            block,
                        )
                    {
                        return;
                    }
                }
                self.tcx
                    .dcx()
                    .span_err(span, format!("pointer constant `{ty}` is not supported on AVM"));
            }
            ConstValue::Indirect { alloc_id, offset } => {
                // Constant `[u8; N]` or constant aggregate / tuple / struct!
                let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id) else {
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported indirect constant `{ty}` in AVM backend"),
                    );
                    return;
                };
                if let ty::Array(elem, len_const) = ty.kind()
                    && matches!(elem.kind(), ty::Uint(UintTy::U8))
                    && let Some(n) = len_const.try_to_target_usize(self.tcx)
                {
                    let start = offset.bytes() as usize;
                    let bytes = mem
                        .inner()
                        .inspect_with_uninit_and_ptr_outside_interpreter(start..start + n as usize)
                        .to_vec();
                    block.push(TealOp::PushBytes(bytes));
                    return;
                }
                // Constant scalar-pair / SROA tuple or struct (e.g. promoted `(10u64, 20u64)`):
                if let Ok(avm_layout) = compute_layout(self.tcx, ty)
                    && let Ok(rustc_layout) = self.tcx.layout_of(self.typing_env.as_query_input(ty))
                    && self.emit_indirect_layout(
                        mem.inner(),
                        offset.bytes() as usize,
                        &avm_layout,
                        rustc_layout,
                        block,
                    )
                {
                    return;
                }
                self.tcx.dcx().span_err(
                    span,
                    format!("unsupported indirect constant value `{ty}` in AVM backend"),
                );
            }
        }
    }

    /// Decodes a `ConstValue::Scalar(Scalar::Int)` byte slice into the exact AVM stack slots
    /// required by `avm_layout` (handles niche-encoded enums like `Option<Ordering>` / `Option<bool>`
    /// and small multi-field SROA structs/tuples packed into a single scalar by rustc).
    fn emit_scalar_bytes_layout(
        &self,
        raw_all: &[u8],
        base_offset: usize,
        avm_layout: &AvmLayout<'tcx>,
        rustc_layout: rustc_abi::TyAndLayout<'tcx, Ty<'tcx>>,
        block: &mut TealBlock,
    ) -> bool {
        match avm_layout {
            AvmLayout::Zst => true,
            AvmLayout::ScalarUint => {
                let size = rustc_layout.size.bytes() as usize;
                if size > 8 || base_offset + size > raw_all.len() {
                    return false;
                }
                let mut buf = [0u8; 8];
                buf[..size].copy_from_slice(&raw_all[base_offset..base_offset + size]);
                block.push(TealOp::PushInt(u64::from_le_bytes(buf)));
                true
            }
            AvmLayout::ScalarBytes => {
                let size = rustc_layout.size.bytes() as usize;
                if base_offset + size > raw_all.len() {
                    return false;
                }
                block.push(TealOp::PushBytes(
                    raw_all[base_offset..base_offset + size].to_vec(),
                ));
                true
            }
            AvmLayout::SroaAggregate { fields, .. } => {
                for (i, f) in fields.iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = rustc_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return false;
                    };
                    if !self.emit_scalar_bytes_layout(
                        raw_all,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        block,
                    ) {
                        return false;
                    }
                }
                true
            }
            AvmLayout::Enum {
                discriminants,
                variants,
                total_slots,
            } => {
                let active_vidx = match &rustc_layout.variants {
                    rustc_abi::Variants::Single { index } => *index,
                    rustc_abi::Variants::Multiple {
                        tag,
                        tag_encoding,
                        tag_field,
                        ..
                    } => {
                        let tag_off =
                            rustc_layout.fields.offset(tag_field.as_usize()).bytes() as usize;
                        let tag_size = tag.size(&self.tcx).bytes() as usize;
                        if tag_size > 8 || base_offset + tag_off + tag_size > raw_all.len() {
                            return false;
                        }
                        let mut buf = [0u8; 8];
                        buf[..tag_size].copy_from_slice(
                            &raw_all[base_offset + tag_off..base_offset + tag_off + tag_size],
                        );
                        let raw_tag = u64::from_le_bytes(buf);
                        match tag_encoding {
                            rustc_abi::TagEncoding::Direct => {
                                let Some(pos) = discriminants.iter().position(|&d| d == raw_tag)
                                else {
                                    return false;
                                };
                                VariantIdx::from_usize(pos)
                            }
                            rustc_abi::TagEncoding::Niche {
                                untagged_variant,
                                niche_variants,
                                niche_start,
                            } => {
                                let rel = u128::from(raw_tag).wrapping_sub(*niche_start);
                                let start = niche_variants.start.as_usize() as u128;
                                let end = niche_variants.last.as_usize() as u128;
                                if rel <= end - start {
                                    VariantIdx::from_usize((start + rel) as usize)
                                } else {
                                    *untagged_variant
                                }
                            }
                        }
                    }
                    rustc_abi::Variants::Empty => return false,
                };

                let v_idx = active_vidx.as_usize();
                block.push(TealOp::PushInt(discriminants[v_idx]));

                let layout_cx = rustc_middle::ty::layout::LayoutCx::new(self.tcx, self.typing_env);
                let var_layout = rustc_layout.for_variant(&layout_cx, active_vidx);
                let mut emitted_payload = 0usize;
                for (i, f) in variants[v_idx].iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = var_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return false;
                    };
                    if !self.emit_scalar_bytes_layout(
                        raw_all,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        block,
                    ) {
                        return false;
                    }
                    emitted_payload += f.slot_count;
                }
                while 1 + emitted_payload < *total_slots {
                    block.push(TealOp::PushInt(0));
                    emitted_payload += 1;
                }
                true
            }
            _ => false,
        }
    }

    fn emit_indirect_layout(
        &self,
        alloc: &rustc_middle::mir::interpret::Allocation,
        base_offset: usize,
        avm_layout: &AvmLayout<'tcx>,
        rustc_layout: rustc_abi::TyAndLayout<'tcx, Ty<'tcx>>,
        block: &mut TealBlock,
    ) -> bool {
        match avm_layout {
            AvmLayout::Zst => true,
            AvmLayout::ScalarUint => {
                let size = rustc_layout.size.bytes() as usize;
                if size > 8 {
                    return false;
                }
                let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                    base_offset..base_offset + size,
                );
                let mut buf = [0u8; 8];
                buf[..size].copy_from_slice(raw);
                block.push(TealOp::PushInt(u64::from_le_bytes(buf)));
                true
            }
            AvmLayout::ScalarBytes => {
                let size = rustc_layout.size.bytes() as usize;
                // Handle indirect `&[u8]`, `&str`, and `&[u8; N]` references (e.g. `const X: &[u8] = b"...";`
                // or structs/tuples containing `&[u8]`/`&str` fields) by chasing pointer provenance!
                if let ty::Ref(_, inner, _) = rustc_layout.ty.kind() {
                    let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                        base_offset..base_offset + size,
                    );
                    match inner.kind() {
                        ty::Str => {
                            if size != 16 {
                                return false;
                            }
                            let ptr_off = u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let len = u64::from_le_bytes(raw[8..16].try_into().unwrap()) as usize;
                            if len == 0 {
                                block.push(TealOp::PushBytes(Vec::new()));
                                return true;
                            }
                            let Some(prov) = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))
                            else {
                                return false;
                            };
                            if let GlobalAlloc::Memory(target) = self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + len,
                                    )
                                    .to_vec();
                                block.push(TealOp::PushBytes(bytes));
                                return true;
                            }
                            return false;
                        }
                        ty::Slice(elem) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
                            if size != 16 {
                                return false;
                            }
                            let ptr_off = u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let len = u64::from_le_bytes(raw[8..16].try_into().unwrap()) as usize;
                            if len == 0 {
                                block.push(TealOp::PushBytes(Vec::new()));
                                return true;
                            }
                            let Some(prov) = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))
                            else {
                                return false;
                            };
                            if let GlobalAlloc::Memory(target) = self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + len,
                                    )
                                    .to_vec();
                                block.push(TealOp::PushBytes(bytes));
                                return true;
                            }
                            return false;
                        }
                        ty::Array(elem, len_const) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
                            let Some(n) = len_const.try_to_target_usize(self.tcx) else {
                                return false;
                            };
                            let n = n as usize;
                            if n == 0 {
                                block.push(TealOp::PushBytes(Vec::new()));
                                return true;
                            }
                            if size != 8 {
                                return false;
                            }
                            let ptr_off = u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let Some(prov) = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))
                            else {
                                return false;
                            };
                            if let GlobalAlloc::Memory(target) = self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + n,
                                    )
                                    .to_vec();
                                block.push(TealOp::PushBytes(bytes));
                                return true;
                            }
                            return false;
                        }
                        _ => return false,
                    }
                }
                let raw = alloc
                    .inspect_with_uninit_and_ptr_outside_interpreter(
                        base_offset..base_offset + size,
                    )
                    .to_vec();
                block.push(TealOp::PushBytes(raw));
                true
            }
            AvmLayout::PackedStruct { fields, .. } => {
                let mut packed = Vec::new();
                if !self.read_indirect_packed(alloc, base_offset, fields, rustc_layout, &mut packed)
                {
                    return false;
                }
                block.push(TealOp::PushBytes(packed));
                true
            }
            AvmLayout::SroaAggregate { fields, .. } => {
                for (i, f) in fields.iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = rustc_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return false;
                    };
                    if !self.emit_indirect_layout(
                        alloc,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        block,
                    ) {
                        return false;
                    }
                }
                true
            }
            AvmLayout::Enum {
                discriminants,
                variants,
                total_slots,
            } => {
                let active_vidx = match &rustc_layout.variants {
                    rustc_abi::Variants::Single { index } => *index,
                    rustc_abi::Variants::Multiple {
                        tag,
                        tag_encoding,
                        tag_field,
                        ..
                    } => {
                        let tag_off =
                            rustc_layout.fields.offset(tag_field.as_usize()).bytes() as usize;
                        let tag_size = tag.size(&self.tcx).bytes() as usize;
                        if tag_size > 8 {
                            return false;
                        }
                        let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                            base_offset + tag_off..base_offset + tag_off + tag_size,
                        );
                        let mut buf = [0u8; 8];
                        buf[..tag_size].copy_from_slice(raw);
                        let raw_tag = u64::from_le_bytes(buf);
                        match tag_encoding {
                            rustc_abi::TagEncoding::Direct => {
                                let Some(pos) = discriminants.iter().position(|&d| d == raw_tag)
                                else {
                                    return false;
                                };
                                VariantIdx::from_usize(pos)
                            }
                            rustc_abi::TagEncoding::Niche {
                                untagged_variant,
                                niche_variants,
                                niche_start,
                            } => {
                                let rel = u128::from(raw_tag).wrapping_sub(*niche_start);
                                let start = niche_variants.start.as_usize() as u128;
                                let end = niche_variants.last.as_usize() as u128;
                                if rel <= end - start {
                                    VariantIdx::from_usize((start + rel) as usize)
                                } else {
                                    *untagged_variant
                                }
                            }
                        }
                    }
                    rustc_abi::Variants::Empty => return false,
                };

                let v_idx = active_vidx.as_usize();
                block.push(TealOp::PushInt(discriminants[v_idx]));

                let layout_cx = rustc_middle::ty::layout::LayoutCx::new(self.tcx, self.typing_env);
                let variant_layout = rustc_layout.for_variant(&layout_cx, active_vidx);
                let mut emitted_payload = 0usize;
                for (i, f) in variants[v_idx].iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = variant_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return false;
                    };
                    if !self.emit_indirect_layout(
                        alloc,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        block,
                    ) {
                        return false;
                    }
                    emitted_payload += f.slot_count;
                }
                // Pad unused payload slots up to `total_slots`.
                let max_payload = total_slots.saturating_sub(1);
                for _ in emitted_payload..max_payload {
                    block.push(TealOp::PushInt(0));
                }
                true
            }
            _ => false,
        }
    }

    fn read_indirect_packed(
        &self,
        alloc: &rustc_middle::mir::interpret::Allocation,
        base_offset: usize,
        fields: &[crate::layout::PackedField<'tcx>],
        rustc_layout: rustc_abi::TyAndLayout<'tcx, Ty<'tcx>>,
        out: &mut Vec<u8>,
    ) -> bool {
        for (i, pf) in fields.iter().enumerate() {
            if pf.len == 0 {
                continue;
            }
            let f_off = base_offset + rustc_layout.fields.offset(i).bytes() as usize;
            let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(pf.ty)) else {
                return false;
            };
            let f_size = f_rustc.size.bytes() as usize;
            let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(f_off..f_off + f_size);
            match pf.kind {
                PackedFieldKind::U64 => {
                    if f_size != 8 {
                        return false;
                    }
                    let v = u64::from_le_bytes(raw.try_into().unwrap());
                    out.extend_from_slice(&v.to_be_bytes());
                }
                PackedFieldKind::U32 => {
                    if f_size != 4 {
                        return false;
                    }
                    let v = u32::from_le_bytes(raw.try_into().unwrap());
                    out.extend_from_slice(&v.to_be_bytes());
                }
                PackedFieldKind::U16 => {
                    if f_size != 2 {
                        return false;
                    }
                    let v = u16::from_le_bytes(raw.try_into().unwrap());
                    out.extend_from_slice(&v.to_be_bytes());
                }
                PackedFieldKind::U8 | PackedFieldKind::Bool => {
                    if f_size != 1 {
                        return false;
                    }
                    out.push(raw[0]);
                }
                PackedFieldKind::FixedBytes => {
                    if let Ok(AvmLayout::PackedStruct {
                        fields: nested_fields,
                        ..
                    }) = compute_layout(self.tcx, pf.ty)
                    {
                        if !self.read_indirect_packed(alloc, f_off, &nested_fields, f_rustc, out) {
                            return false;
                        }
                    } else if f_size as u64 == pf.len {
                        out.extend_from_slice(raw);
                    } else {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn lower_assign(&mut self, place: &Place<'tcx>, rvalue: &Rvalue<'tcx>, span: Span, block: &mut TealBlock) {
        // Static borrow aliases (`_r = &mut x` / `_r = &x` / `_r = Reborrow(...)`) emit 0 opcodes.
        if place.projection.is_empty()
            && matches!(self.storage.get(&place.local), Some(LocalStorage::BorrowAlias(_)))
        {
            return;
        }

        let Ok(dest) = self.resolve_place(place, span) else {
            return;
        };

        if matches!(dest, ResolvedPlace::Zst | ResolvedPlace::Elided) {
            return;
        }

        match rvalue {
            Rvalue::Use(op, _) => {
                self.emit_operand(op, span, block);
                self.emit_write_resolved_from_stack(&dest, block);
            }
            Rvalue::Ref(_, _, target) | Rvalue::Reborrow(_, _, target) => {
                // Non-aliased shared ref or byte-slice ref (`&[u8; N]`): copy target's slots!
                if let Ok(src) = self.resolve_place(target, span) {
                    self.emit_read_resolved(&src, block);
                    self.emit_write_resolved_from_stack(&dest, block);
                }
            }
            Rvalue::CopyForDeref(target) => {
                if let Ok(src) = self.resolve_place(target, span) {
                    self.emit_read_resolved(&src, block);
                    self.emit_write_resolved_from_stack(&dest, block);
                }
            }
            Rvalue::Discriminant(target) => {
                if let Ok(src) = self.resolve_place(target, span) {
                    match src {
                        ResolvedPlace::Slots { slots, .. } if !slots.is_empty() => {
                            // Slot 0 of an enum is always its discriminant `uint64`.
                            slots[0].emit_get(block);
                            self.emit_write_resolved_from_stack(&dest, block);
                        }
                        ResolvedPlace::Zst => {
                            block.push(TealOp::PushInt(0));
                            self.emit_write_resolved_from_stack(&dest, block);
                        }
                        _ => {
                            self.tcx.dcx().span_err(
                                span,
                                format!("unsupported discriminant read on place: {target:?}"),
                            );
                        }
                    }
                }
            }
            Rvalue::Aggregate(agg_kind, ops) => {
                self.lower_aggregate(&dest, agg_kind, ops, span, block);
            }
            Rvalue::Repeat(op, count_const) => {
                let count = self
                    .instance
                    .instantiate_mir_and_normalize_erasing_regions(
                        self.tcx,
                        self.typing_env,
                        ty::EarlyBinder::bind(self.tcx, *count_const),
                    )
                    .try_to_target_usize(self.tcx);
                let op_ty = self.subst_ty(op.ty(self.body, self.tcx));
                if matches!(op_ty.kind(), ty::Uint(UintTy::U8))
                    && let Some(n) = count
                {
                    if let Some(0) = intrinsics::try_const_u64(self.tcx, self.instance, op, span) {
                        block.push(TealOp::PushInt(n));
                        block.push(TealOp::BZero);
                        self.emit_write_resolved_from_stack(&dest, block);
                        return;
                    }
                    if let Some(byte_val) =
                        intrinsics::try_const_u64(self.tcx, self.instance, op, span)
                        && n <= 4096
                    {
                        block.push(TealOp::PushBytes(vec![byte_val as u8; n as usize]));
                        self.emit_write_resolved_from_stack(&dest, block);
                        return;
                    }
                }
                if let ResolvedPlace::Slots {
                    slots,
                    layout: AvmLayout::SroaAggregate { fields, .. },
                } = &dest
                    && !fields.is_empty()
                {
                    let first = &fields[0];
                    if first.slot_count > 0 {
                        self.emit_operand(op, span, block);
                        let first_slots = &slots[first.slot_offset..first.slot_offset + first.slot_count];
                        for &s in first_slots.iter().rev() {
                            s.emit_set(block);
                        }
                        for f in &fields[1..] {
                            let target_slots = &slots[f.slot_offset..f.slot_offset + f.slot_count];
                            for (&src_s, &dst_s) in first_slots.iter().zip(target_slots.iter()) {
                                src_s.emit_get(block);
                                dst_s.emit_set(block);
                            }
                        }
                    }
                    return;
                }
                self.tcx.dcx().span_err(
                    span,
                    format!("unsupported array repeat rvalue `{rvalue:?}` in AVM backend"),
                );
            }
            Rvalue::BinaryOp(binop, ops) => {
                let (lhs, rhs) = &**ops;
                self.emit_operand(lhs, span, block);
                self.emit_operand(rhs, span, block);

                let teal_op = match binop {
                    BinOp::Add | BinOp::AddUnchecked | BinOp::AddWithOverflow => TealOp::Add,
                    BinOp::Sub | BinOp::SubUnchecked | BinOp::SubWithOverflow => TealOp::Sub,
                    BinOp::Mul | BinOp::MulUnchecked | BinOp::MulWithOverflow => TealOp::Mul,
                    BinOp::Div => TealOp::Div,
                    BinOp::Rem => TealOp::Mod,
                    BinOp::BitAnd => TealOp::BitwiseAnd,
                    BinOp::BitOr => TealOp::BitwiseOr,
                    BinOp::BitXor => TealOp::BitwiseXor,
                    BinOp::Shl | BinOp::ShlUnchecked => TealOp::Shl,
                    BinOp::Shr | BinOp::ShrUnchecked => TealOp::Shr,
                    BinOp::Eq => TealOp::Eq,
                    BinOp::Ne => TealOp::Ne,
                    BinOp::Lt => TealOp::Lt,
                    BinOp::Le => TealOp::Le,
                    BinOp::Gt => TealOp::Gt,
                    BinOp::Ge => TealOp::Ge,
                    other => {
                        self.tcx.dcx().span_err(
                            span,
                            format!("unsupported binary operator `{other:?}` in AVM backend"),
                        );
                        return;
                    }
                };

                block.push(teal_op);

                if let LocalStorage::CheckedFused { uint_ty, .. } = &self.storage[&place.local] {
                    if matches!(binop, BinOp::AddWithOverflow | BinOp::MulWithOverflow)
                        && let Some(max_val) = uint_max_value(*uint_ty)
                    {
                        block.push(TealOp::Dup);
                        block.push(TealOp::PushInt(max_val));
                        block.push(TealOp::Le);
                        block.push(TealOp::Assert);
                    }
                } else if matches!(
                    binop,
                    BinOp::AddWithOverflow | BinOp::SubWithOverflow | BinOp::MulWithOverflow
                ) {
                    self.tcx.dcx().span_err(
                        span,
                        "explicit overflowing arithmetic tuple result is not yet supported outside overflow assertions",
                    );
                    return;
                }

                self.emit_write_resolved_from_stack(&dest, block);
            }
            Rvalue::UnaryOp(unop, op) => {
                self.emit_operand(op, span, block);
                let op_ty = self.subst_ty(op.ty(self.body, self.tcx));
                match unop {
                    UnOp::Not => {
                        if op_ty.is_bool() {
                            block.push(TealOp::LogicalNot);
                        } else {
                            block.push(TealOp::BitwiseNot);
                            if let ty::Uint(uint_ty) = op_ty.kind()
                                && let Some(mask) = uint_max_value(uint_ty)
                            {
                                block.push(TealOp::PushInt(mask));
                                block.push(TealOp::BitwiseAnd);
                            }
                        }
                    }
                    other => {
                        self.tcx.dcx().span_err(
                            span,
                            format!("unsupported unary operator `{other:?}` in AVM backend"),
                        );
                        return;
                    }
                }
                self.emit_write_resolved_from_stack(&dest, block);
            }
            Rvalue::Cast(CastKind::IntToInt, op, target_ty) => {
                self.emit_operand(op, span, block);
                let target_ty = self.subst_ty(*target_ty);
                if let ty::Uint(uint_ty) = target_ty.kind() {
                    match uint_ty {
                        UintTy::U8 => {
                            block.push(TealOp::PushInt(0xff));
                            block.push(TealOp::BitwiseAnd);
                        }
                        UintTy::U16 => {
                            block.push(TealOp::PushInt(0xffff));
                            block.push(TealOp::BitwiseAnd);
                        }
                        UintTy::U32 => {
                            block.push(TealOp::PushInt(0xffff_ffff));
                            block.push(TealOp::BitwiseAnd);
                        }
                        UintTy::U64 | UintTy::Usize => {}
                        UintTy::U128 => {
                            self.tcx
                                .dcx()
                                .span_err(span, "u128 is not supported in AVM backend");
                        }
                    }
                }
                self.emit_write_resolved_from_stack(&dest, block);
            }
            Rvalue::Cast(
                CastKind::Subtype
                | CastKind::Transmute
                | CastKind::PointerCoercion(PointerCoercion::Unsize, _),
                op,
                _,
            ) => {
                self.emit_operand(op, span, block);
                self.emit_write_resolved_from_stack(&dest, block);
            }
            other => {
                self.tcx.dcx().span_err(
                    span,
                    format!("unsupported MIR rvalue in AVM backend: {other:?}"),
                );
            }
        }
    }

    fn lower_aggregate(
        &mut self,
        dest: &ResolvedPlace<'tcx>,
        agg_kind: &AggregateKind<'tcx>,
        ops: &rustc_index::IndexVec<rustc_abi::FieldIdx, Operand<'tcx>>,
        span: Span,
        block: &mut TealBlock,
    ) {
        match dest {
            ResolvedPlace::Slots { slots, layout } => match layout {
                AvmLayout::PackedStruct { fields, .. } => {
                    let mut emitted_any = false;
                    for (idx, op) in ops.iter().enumerate() {
                        let pf = &fields[idx];
                        if pf.len == 0 {
                            continue;
                        }
                        self.emit_operand(op, span, block);
                        self.emit_encode_packed_field(&pf.kind, block);
                        if emitted_any {
                            block.push(TealOp::Concat);
                        }
                        emitted_any = true;
                    }
                    if !emitted_any {
                        block.push(TealOp::PushBytes(Vec::new()));
                    }
                    slots[0].emit_set(block);
                }
                AvmLayout::SroaAggregate { fields, .. } => {
                    for (idx, op) in ops.iter().enumerate() {
                        let f = &fields[idx];
                        if f.slot_count == 0 {
                            continue;
                        }
                        self.emit_operand(op, span, block);
                        let sub_slots = &slots[f.slot_offset..f.slot_offset + f.slot_count];
                        for &s in sub_slots.iter().rev() {
                            s.emit_set(block);
                        }
                    }
                }
                AvmLayout::Enum {
                    discriminants,
                    variants,
                    ..
                } => {
                    let variant_idx = match agg_kind {
                        AggregateKind::Adt(_, vidx, _, _, _) => vidx.as_usize(),
                        _ => 0,
                    };
                    let discr = discriminants[variant_idx];
                    block.push(TealOp::PushInt(discr));
                    slots[0].emit_set(block);

                    let vfields = &variants[variant_idx];
                    for (idx, op) in ops.iter().enumerate() {
                        let f = &vfields[idx];
                        if f.slot_count == 0 {
                            continue;
                        }
                        self.emit_operand(op, span, block);
                        let sub_slots =
                            &slots[1 + f.slot_offset..1 + f.slot_offset + f.slot_count];
                        for &s in sub_slots.iter().rev() {
                            s.emit_set(block);
                        }
                    }
                }
                AvmLayout::ScalarBytes => {
                    // `[u8; N]` array literal -> pack bytes into a single AVM `bytes` value!
                    if let AggregateKind::Array(elem_ty) = agg_kind {
                        let elem_ty = self.subst_ty(*elem_ty);
                        if matches!(elem_ty.kind(), ty::Uint(UintTy::U8)) {
                            // Fast path: if all elements are compile-time constant u8s, emit a single `pushbytes`!
                            let mut all_const = Vec::with_capacity(ops.len());
                            let mut is_all_const = true;
                            for op in ops {
                                if let Some(b) =
                                    intrinsics::try_const_u64(self.tcx, self.instance, op, span)
                                {
                                    all_const.push(b as u8);
                                } else {
                                    is_all_const = false;
                                    break;
                                }
                            }
                            if is_all_const {
                                block.push(TealOp::PushBytes(all_const));
                            } else {
                                let mut emitted = false;
                                for op in ops {
                                    self.emit_operand(op, span, block);
                                    block.push(TealOp::Itob);
                                    block.push(TealOp::Extract(7, 1));
                                    if emitted {
                                        block.push(TealOp::Concat);
                                    }
                                    emitted = true;
                                }
                                if !emitted {
                                    block.push(TealOp::PushBytes(Vec::new()));
                                }
                            }
                            slots[0].emit_set(block);
                            return;
                        }
                    }
                    // Single-field opaque bytes wrapper (if constructed inside avm-sdk).
                    if ops.len() == 1 {
                        self.emit_operand(&ops[rustc_abi::FieldIdx::ZERO], span, block);
                        slots[0].emit_set(block);
                        return;
                    }
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported aggregate `{agg_kind:?}` for bytes layout"),
                    );
                }
                AvmLayout::ScalarUint => {
                    // Single-field transparent newtype (e.g. `AppId(x)`, `AssetId(x)`).
                    for op in ops {
                        let op_ty = self.subst_ty(op.ty(self.body, self.tcx));
                        if !crate::layout::is_rustc_zst(self.tcx, op_ty) {
                            self.emit_operand(op, span, block);
                            slots[0].emit_set(block);
                            break;
                        }
                    }
                }
                AvmLayout::Zst => {}
                other => {
                    self.tcx.dcx().span_err(
                        span,
                        format!("unsupported aggregate `{agg_kind:?}` for layout `{other:?}`"),
                    );
                }
            },
            ResolvedPlace::PackedField { .. } => {
                // Constructing a nested packed struct directly into a packed struct's field.
                if let ResolvedPlace::PackedField { field_ty, .. } = dest
                    && let Ok(AvmLayout::PackedStruct { fields, .. }) =
                        compute_layout(self.tcx, *field_ty)
                {
                    let mut emitted = false;
                    for (idx, op) in ops.iter().enumerate() {
                        let pf = &fields[idx];
                        if pf.len == 0 {
                            continue;
                        }
                        self.emit_operand(op, span, block);
                        self.emit_encode_packed_field(&pf.kind, block);
                        if emitted {
                            block.push(TealOp::Concat);
                        }
                        emitted = true;
                    }
                    if !emitted {
                        block.push(TealOp::PushBytes(Vec::new()));
                    }
                    self.emit_write_resolved_from_stack(dest, block);
                }
            }
            _ => {}
        }
    }
}

fn lower_instance<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    fn_label: &str,
    label_map: &mut HashMap<Instance<'tcx>, String>,
    next_fn_id: &mut usize,
) -> (TealFn, Vec<Instance<'tcx>>) {
    let typing_env = TypingEnv::fully_monomorphized();
    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };

    // 1. Identify panic-doomed blocks.
    let panic_blocks = find_panic_blocks(tcx, instance, body);

    // 2. Run MIR validation pass.
    if !validate_body(tcx, instance, body, &panic_blocks) {
        return (
            TealFn {
                name: fn_label.to_string(),
                args: 0,
                returns: 0,
                locals: 0,
                blocks: Vec::new(),
            },
            Vec::new(),
        );
    }

    // 3. Analyze checked arithmetic tuples for overflow fusing.
    let checked_info = analyze_checked_arith(tcx, instance, body, &panic_blocks);

    // 4. Compute AVM layouts for all active locals.
    let mut layouts: HashMap<Local, AvmLayout<'tcx>> = HashMap::new();
    for (local, decl) in body.local_decls.iter_enumerated() {
        let ty = subst_ty(decl.ty);
        if checked_info.elided_flags.contains(&local) || checked_info.fused_tuples.contains_key(&local)
        {
            layouts.insert(local, AvmLayout::ScalarUint);
            continue;
        }
        match compute_layout(tcx, ty) {
            Ok(l) => {
                layouts.insert(local, l);
            }
            Err(_) => {
                // Only report layout errors if the local is actually reachable (or arg/return).
                // For dead/panic-only locals (like `core::fmt::Arguments`), mark as Zst.
                layouts.insert(local, AvmLayout::Zst);
            }
        }
    }

    // Reject returning `&mut T` from a function.
    if matches!(layouts.get(&mir::RETURN_PLACE), Some(AvmLayout::MutRef { .. })) {
        tcx.dcx().span_err(
            body.span,
            "returning `&mut T` from a function is not supported on AVM",
        );
    }

    // 5. Analyze local borrow aliases (`&T` / `&mut T`).
    let borrow_aliases = analyze_borrows(tcx, body, &layouts, &panic_blocks);

    // 6. Assign frame argument slots (`-total_arg_slots .. -1`) and virtual local slots.
    let mut total_arg_slots: usize = 0;
    let mut mut_ref_params: Vec<Local> = Vec::new();
    for i in 1..=body.arg_count {
        let local = Local::from_usize(i);
        let layout = &layouts[&local];
        total_arg_slots += layout.slot_count();
        if matches!(layout, AvmLayout::MutRef { .. }) && !layout.is_zst() {
            mut_ref_params.push(local);
        }
    }

    let num_args: u8 = total_arg_slots.try_into().unwrap_or_else(|_| {
        tcx.dcx()
            .span_fatal(body.span, "AVM function exceeds maximum argument slot count (127)")
    });
    if num_args > 127 {
        tcx.dcx()
            .span_err(body.span, "AVM function exceeds maximum argument slot count (127)");
    }

    let mut storage: HashMap<Local, LocalStorage<'tcx>> = HashMap::new();
    let mut cur_arg_idx: i16 = 0;
    for i in 1..=body.arg_count {
        let local = Local::from_usize(i);
        let count = layouts[&local].slot_count();
        if count == 0 {
            storage.insert(local, LocalStorage::Zst);
        } else {
            let mut arg_slots = Vec::with_capacity(count);
            for _ in 0..count {
                let offset = -((num_args as i16) - cur_arg_idx);
                arg_slots.push(SlotRef::Arg(offset as i8));
                cur_arg_idx += 1;
            }
            storage.insert(local, LocalStorage::Slots(arg_slots));
        }
    }

    let mut next_vreg: u32 = 0;
    let mut alloc_vreg = || -> u32 {
        let v = next_vreg;
        next_vreg += 1;
        v
    };

    // Return place `_0` + copy-out slots for `&mut` parameters.
    let ret_slots_count = layouts[&mir::RETURN_PLACE].slot_count();
    if ret_slots_count == 0 {
        storage.insert(mir::RETURN_PLACE, LocalStorage::Zst);
    } else {
        let vregs = (0..ret_slots_count)
            .map(|_| SlotRef::Virtual(alloc_vreg()))
            .collect();
        storage.insert(mir::RETURN_PLACE, LocalStorage::Slots(vregs));
    }

    let mut_out_slots: usize = mut_ref_params
        .iter()
        .map(|l| layouts[l].slot_count())
        .sum();
    let total_returns = ret_slots_count + mut_out_slots;
    let num_returns: u8 = total_returns.try_into().unwrap_or_else(|_| {
        tcx.dcx()
            .span_fatal(body.span, "AVM function exceeds maximum return slot count (255)")
    });

    for (local, _) in body.local_decls.iter_enumerated() {
        if storage.contains_key(&local) {
            continue;
        }
        if checked_info.elided_flags.contains(&local) {
            storage.insert(local, LocalStorage::Elided);
        } else if let Some(&uint_ty) = checked_info.fused_tuples.get(&local) {
            let v = alloc_vreg();
            storage.insert(local, LocalStorage::CheckedFused { vreg: v, uint_ty });
        } else if let Some(&target_place) = borrow_aliases.get(&local) {
            storage.insert(local, LocalStorage::BorrowAlias(target_place));
        } else {
            let count = layouts[&local].slot_count();
            if count == 0 {
                storage.insert(local, LocalStorage::Zst);
            } else {
                let vregs = (0..count)
                    .map(|_| SlotRef::Virtual(alloc_vreg()))
                    .collect();
                storage.insert(local, LocalStorage::Slots(vregs));
            }
        }
    }

    let mut ctx = FnLowerCtx {
        tcx,
        instance,
        typing_env,
        body,
        layouts,
        storage,
        next_vreg,
    };

    // 7. Lower every basic block to virtual-local TEAL IR.
    let mut callees = Vec::new();
    let mut teal_blocks = Vec::with_capacity(body.basic_blocks.len());
    let bb_label = |bb: BasicBlock| -> String { format!("{fn_label}_bb{}", bb.as_usize()) };

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        let mut block = TealBlock::new(bb_label(bb));

        if panic_blocks.contains(&bb) {
            let start_idx = block.insts.len();
            block.push(TealOp::Err);
            attach_span(
                &mut block,
                start_idx,
                span_to_source_span(tcx, bb_data.terminator.source_info.span),
            );
            teal_blocks.push(block);
            continue;
        }

        for stmt in &bb_data.statements {
            let start_idx = block.insts.len();
            match &stmt.kind {
                StatementKind::Assign(assign) => {
                    let (place, rvalue) = &**assign;
                    ctx.lower_assign(place, rvalue, stmt.source_info.span, &mut block);
                }
                StatementKind::SetDiscriminant {
                    place,
                    variant_index,
                } => {
                    if let Ok(ResolvedPlace::Slots {
                        slots,
                        layout: AvmLayout::Enum { discriminants, .. },
                    }) = ctx.resolve_place(place, stmt.source_info.span)
                    {
                        let discr = discriminants[variant_index.as_usize()];
                        block.push(TealOp::PushInt(discr));
                        slots[0].emit_set(&mut block);
                    }
                }
                StatementKind::Intrinsic(intrinsic) => {
                    if matches!(&**intrinsic, NonDivergingIntrinsic::Assume(_)) {
                        // Optimizer hint only.
                    } else {
                        tcx.dcx().span_err(
                            stmt.source_info.span,
                            format!("unsupported MIR intrinsic in AVM backend: {intrinsic:?}"),
                        );
                    }
                }
                StatementKind::StorageLive(_)
                | StatementKind::StorageDead(_)
                | StatementKind::StorageAlloc(_)
                | StatementKind::FakeRead(_)
                | StatementKind::PlaceMention(_)
                | StatementKind::AscribeUserType(_, _)
                | StatementKind::Coverage(_)
                | StatementKind::ConstEvalCounter
                | StatementKind::BackwardIncompatibleDropHint { .. }
                | StatementKind::Nop => {}
            }
            if block.insts.len() > start_idx {
                attach_span(
                    &mut block,
                    start_idx,
                    span_to_source_span(tcx, stmt.source_info.span),
                );
            }
        }

        let term = &bb_data.terminator;
        let term_start_idx = block.insts.len();
        let next_bb = BasicBlock::from_usize(bb.as_usize() + 1);
        let has_next_bb = bb.as_usize() + 1 < body.basic_blocks.len();

        match &term.kind {
            TerminatorKind::Goto { target, .. } => {
                if !has_next_bb || *target != next_bb {
                    block.push(TealOp::Branch(bb_label(*target)));
                }
            }
            TerminatorKind::Return => {
                // Push normal return value `_0` slots first, then each `&mut` param's final slots.
                if let LocalStorage::Slots(ret_slots) = &ctx.storage[&mir::RETURN_PLACE] {
                    for &s in ret_slots {
                        s.emit_get(&mut block);
                    }
                }
                for &mp in &mut_ref_params {
                    if let LocalStorage::Slots(mp_slots) = &ctx.storage[&mp] {
                        for &s in mp_slots {
                            s.emit_get(&mut block);
                        }
                    }
                }
                block.push(TealOp::RetSub);
            }
            TerminatorKind::Unreachable => {
                block.push(TealOp::Err);
            }
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => {
                if checked_info.elided_asserts.contains(&bb) {
                    if !has_next_bb || *target != next_bb {
                        block.push(TealOp::Branch(bb_label(*target)));
                    }
                } else if let Some(const_bool) =
                    eval_const_bool(tcx, instance, cond, term.source_info.span)
                {
                    if const_bool == *expected {
                        if !has_next_bb || *target != next_bb {
                            block.push(TealOp::Branch(bb_label(*target)));
                        }
                    } else {
                        block.push(TealOp::Err);
                    }
                } else {
                    ctx.emit_operand(cond, term.source_info.span, &mut block);
                    if !*expected {
                        block.push(TealOp::LogicalNot);
                    }
                    block.push(TealOp::Assert);
                    if !has_next_bb || *target != next_bb {
                        block.push(TealOp::Branch(bb_label(*target)));
                    }
                }
            }
            TerminatorKind::SwitchInt { discr, targets } => {
                lower_switch_int(
                    &ctx,
                    discr,
                    targets,
                    &bb_label,
                    next_bb,
                    has_next_bb,
                    term.source_info.span,
                    &mut block,
                );
            }
            TerminatorKind::Call {
                func,
                args,
                destination,
                target,
                ..
            } => {
                let func_ty = ctx.subst_ty(func.ty(body, tcx));
                if let ty::FnDef(callee_def_id, callee_args) = func_ty.kind() {
                    if is_panicking_call(tcx, callee_def_id) {
                        block.push(TealOp::Err);
                    } else if let Some(intrin_name) = attrs::intrinsic_name(tcx, callee_def_id) {
                        // Lower `#[avm_macros::intrinsic("...")]` directly to TEAL opcodes!
                        for (arg_idx, arg) in args.iter().enumerate() {
                            if intrinsics::intrinsic_skips_arg(
                                tcx,
                                instance,
                                &intrin_name,
                                args,
                                arg_idx,
                                term.source_info.span,
                            ) {
                                continue;
                            }
                            let arg_ty = ctx.subst_ty(arg.node.ty(body, tcx));
                            if !crate::layout::is_rustc_zst(tcx, arg_ty)
                                || crate::layout::is_byte_slice_ref(arg_ty)
                            {
                                ctx.emit_operand(&arg.node, arg.span, &mut block);
                            }
                        }

                        if let Err(err) = intrinsics::emit_intrinsic(
                            tcx,
                            instance,
                            &intrin_name,
                            callee_args.skip_binder(),
                            args,
                            term.source_info.span,
                            &mut block,
                        ) {
                            tcx.dcx().span_err(term.source_info.span, err);
                        } else if !intrinsics::is_diverging_intrinsic(&intrin_name) {
                            if let Ok(dest_resolved) =
                                ctx.resolve_place(destination, term.source_info.span)
                            {
                                ctx.emit_write_resolved_from_stack(&dest_resolved, &mut block);
                            }
                            if let Some(target_bb) = target {
                                if !has_next_bb || *target_bb != next_bb {
                                    block.push(TealOp::Branch(bb_label(*target_bb)));
                                }
                            } else {
                                block.push(TealOp::Err);
                            }
                        }
                    } else if let Ok(Some(callee_inst)) = Instance::try_resolve(
                        tcx,
                        typing_env,
                        callee_def_id,
                        callee_args.skip_binder(),
                    ) {
                        // Normal Rust function call with SROA + copy-in/copy-out `&mut` support!
                        let mut mut_writebacks: Vec<ResolvedPlace<'tcx>> = Vec::new();

                        for arg in args {
                            let arg_ty = ctx.subst_ty(arg.node.ty(body, tcx));
                            let arg_layout = compute_layout(tcx, arg_ty).unwrap_or(AvmLayout::Zst);
                            if arg_layout.is_zst() {
                                continue;
                            }

                            if matches!(arg_layout, AvmLayout::MutRef { .. }) {
                                // Copy-in: push target place's current slots and record writeback.
                                match &arg.node {
                                    Operand::Copy(p) | Operand::Move(p) => {
                                        if let Ok(target_resolved) = ctx.resolve_place(p, arg.span)
                                        {
                                            ctx.emit_read_resolved(&target_resolved, &mut block);
                                            mut_writebacks.push(target_resolved);
                                        }
                                    }
                                    _ => {
                                        tcx.dcx().span_err(
                                            arg.span,
                                            "cannot pass constant as `&mut` argument on AVM",
                                        );
                                    }
                                }
                            } else {
                                ctx.emit_operand(&arg.node, arg.span, &mut block);
                            }
                        }

                        let callee_label = label_map
                            .entry(callee_inst)
                            .or_insert_with(|| {
                                let id = *next_fn_id;
                                *next_fn_id += 1;
                                sanitize_label(tcx.item_name(callee_def_id).as_str(), id)
                            })
                            .clone();

                        callees.push(callee_inst);
                        block.push(TealOp::CallSub(callee_label));

                        // Copy-out: pop mutated `&mut` values in reverse parameter order,
                        // then pop the normal return value into `destination`.
                        for target_resolved in mut_writebacks.into_iter().rev() {
                            ctx.emit_write_resolved_from_stack(&target_resolved, &mut block);
                        }

                        if let Ok(dest_resolved) =
                            ctx.resolve_place(destination, term.source_info.span)
                        {
                            ctx.emit_write_resolved_from_stack(&dest_resolved, &mut block);
                        }

                        if let Some(target_bb) = target {
                            if !has_next_bb || *target_bb != next_bb {
                                block.push(TealOp::Branch(bb_label(*target_bb)));
                            }
                        } else {
                            block.push(TealOp::Err);
                        }
                    } else {
                        let def_path = canonical_def_path(tcx, callee_def_id);
                        tcx.dcx().span_err(
                            term.source_info.span,
                            format!("failed to resolve call target `{def_path}` in AVM backend"),
                        );
                    }
                } else {
                    tcx.dcx().span_err(
                        term.source_info.span,
                        format!("indirect or dynamic call `{func_ty}` is not supported on AVM"),
                    );
                }
            }
            TerminatorKind::Drop { target, .. } => {
                if !has_next_bb || *target != next_bb {
                    block.push(TealOp::Branch(bb_label(*target)));
                }
            }
            other => {
                tcx.dcx().span_err(
                    term.source_info.span,
                    format!("unsupported MIR terminator in AVM backend: {other:?}"),
                );
            }
        }

        if block.insts.len() > term_start_idx {
            attach_span(
                &mut block,
                term_start_idx,
                span_to_source_span(tcx, term.source_info.span),
            );
        }

        teal_blocks.push(block);
    }

    let teal_fn = TealFn {
        name: fn_label.to_string(),
        args: num_args,
        returns: num_returns,
        locals: 0,
        blocks: teal_blocks,
    };

    (teal_fn, callees)
}

#[allow(clippy::too_many_arguments)]
fn lower_switch_int<'a, 'tcx>(
    ctx: &FnLowerCtx<'a, 'tcx>,
    discr: &Operand<'tcx>,
    targets: &mir::SwitchTargets,
    bb_label: &impl Fn(BasicBlock) -> String,
    next_bb: BasicBlock,
    has_next_bb: bool,
    span: Span,
    block: &mut TealBlock,
) {
    let discr_ty = ctx.subst_ty(discr.ty(ctx.body, ctx.tcx));
    let branches: Vec<(u128, BasicBlock)> = targets.iter().collect();
    let otherwise = targets.otherwise();

    if branches.is_empty() {
        if !has_next_bb || otherwise != next_bb {
            block.push(TealOp::Branch(bb_label(otherwise)));
        }
        return;
    }

    if branches.len() == 1 {
        let (val, target_bb) = branches[0];
        if val == 0 {
            ctx.emit_operand(discr, span, block);
            if has_next_bb && target_bb == next_bb {
                block.push(TealOp::BranchNonZero(bb_label(otherwise)));
            } else {
                block.push(TealOp::BranchZero(bb_label(target_bb)));
                if !has_next_bb || otherwise != next_bb {
                    block.push(TealOp::Branch(bb_label(otherwise)));
                }
            }
            return;
        }
        if val == 1 && discr_ty.is_bool() {
            ctx.emit_operand(discr, span, block);
            if has_next_bb && target_bb == next_bb {
                block.push(TealOp::BranchZero(bb_label(otherwise)));
            } else {
                block.push(TealOp::BranchNonZero(bb_label(target_bb)));
                if !has_next_bb || otherwise != next_bb {
                    block.push(TealOp::Branch(bb_label(otherwise)));
                }
            }
            return;
        }
        let val_u64 = u64::try_from(val).unwrap_or_else(|_| {
            ctx.tcx
                .dcx()
                .span_fatal(span, "SwitchInt value exceeds u64 range in AVM backend")
        });
        ctx.emit_operand(discr, span, block);
        block.push(TealOp::PushInt(val_u64));
        block.push(TealOp::Eq);
        if has_next_bb && target_bb == next_bb {
            block.push(TealOp::BranchZero(bb_label(otherwise)));
        } else {
            block.push(TealOp::BranchNonZero(bb_label(target_bb)));
            if !has_next_bb || otherwise != next_bb {
                block.push(TealOp::Branch(bb_label(otherwise)));
            }
        }
        return;
    }

    let mut u64_branches: Vec<(u64, BasicBlock)> = Vec::with_capacity(branches.len());
    let mut max_val: u64 = 0;
    for (val, target_bb) in branches {
        let v = u64::try_from(val).unwrap_or_else(|_| {
            ctx.tcx
                .dcx()
                .span_fatal(span, "SwitchInt value exceeds u64 range in AVM backend")
        });
        max_val = max_val.max(v);
        u64_branches.push((v, target_bb));
    }

    let table_len = (max_val as usize).saturating_add(1);
    if max_val < 255 && table_len <= u64_branches.len().saturating_mul(3) {
        let otherwise_label = bb_label(otherwise);
        let mut table = vec![otherwise_label.clone(); table_len];
        for (v, target_bb) in u64_branches {
            table[v as usize] = bb_label(target_bb);
        }
        ctx.emit_operand(discr, span, block);
        block.push(TealOp::Switch(table));
        if !has_next_bb || otherwise != next_bb {
            block.push(TealOp::Branch(otherwise_label));
        }
        return;
    }

    for (v, target_bb) in u64_branches {
        ctx.emit_operand(discr, span, block);
        block.push(TealOp::PushInt(v));
        block.push(TealOp::Eq);
        block.push(TealOp::BranchNonZero(bb_label(target_bb)));
    }
    if !has_next_bb || otherwise != next_bb {
        block.push(TealOp::Branch(bb_label(otherwise)));
    }
}

fn eval_const_bool<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    operand: &Operand<'tcx>,
    span: Span,
) -> Option<bool> {
    match operand {
        Operand::RuntimeChecks(checks) => Some(checks.value(tcx.sess)),
        Operand::Constant(constant) => {
            let typing_env = TypingEnv::fully_monomorphized();
            let c = instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, constant.const_),
            );
            let val = match c {
                Const::Val(cv, _) => cv,
                Const::Unevaluated(uv, _) => tcx.const_eval_resolve(typing_env, uv, span).ok()?,
                Const::Ty(_, _) => return None,
            };
            if let ConstValue::Scalar(scalar) = val
                && let Some(bits) = scalar.to_bits(scalar.size()).discard_err()
            {
                return Some(bits != 0);
            }
            None
        }
        Operand::Copy(_) | Operand::Move(_) => None,
    }
}

fn uint_max_value(uint_ty: UintTy) -> Option<u64> {
    match uint_ty {
        UintTy::U8 => Some(u64::from(u8::MAX)),
        UintTy::U16 => Some(u64::from(u16::MAX)),
        UintTy::U32 => Some(u64::from(u32::MAX)),
        UintTy::U64 | UintTy::Usize => None,
        UintTy::U128 => None,
    }
}
