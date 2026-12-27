//! MIR -> `avm-teal-ir` lowering (Phase 2: `SwitchInt` (`bz`/`bnz`/`switch`), loops,
//! internal `callsub`/`proto` subroutines, panic-to-`err` collapsing, `u64` overflow fusing,
//! MIR validation, single-use stackification, and CFG liveness-based frame allocation).

use std::collections::{HashMap, HashSet, VecDeque};

use avm_teal_ir::{TealBlock, TealFn, TealOp, TealProgram};
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{
    self, BasicBlock, BinOp, Body, CastKind, Const, ConstValue, Local, NonDivergingIntrinsic,
    Operand, Place, PlaceElem, Rvalue, StatementKind, TerminatorKind, UnOp,
};
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypingEnv, UintTy};
use rustc_span::Span;

use crate::validate::validate_body;

/// Compiled TEAL programs produced for a crate (approval and optional clear-state).
#[derive(Clone, Debug, Default)]
pub struct CompiledAvmCrate {
    pub approval_teal: Option<String>,
    pub clear_teal: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    Approval,
    Clear,
}

/// Discovers AVM entry points in the local crate and lowers each reachable call graph
/// into a standalone TEAL v11 program.
pub fn codegen_avm_crate<'tcx>(tcx: TyCtxt<'tcx>) -> CompiledAvmCrate {
    let mut approval_entry: Option<(Instance<'tcx>, String)> = None;
    let mut clear_entry: Option<(Instance<'tcx>, String)> = None;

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
        }
    }

    let mut out = CompiledAvmCrate::default();

    if let Some((entry_instance, entry_label)) = approval_entry
        && let Some(program) = lower_entry_program(tcx, entry_instance, entry_label)
    {
        out.approval_teal = Some(avm_teal_ir::emit_teal(&program));
    }

    if let Some((entry_instance, entry_label)) = clear_entry
        && let Some(program) = lower_entry_program(tcx, entry_instance, entry_label)
    {
        out.clear_teal = Some(avm_teal_ir::emit_teal(&program));
    }

    out
}

fn classify_entry_point<'tcx>(tcx: TyCtxt<'tcx>, def_id: DefId) -> Option<EntryKind> {
    // Check explicit symbol_name (`#[unsafe(export_name = "...")]`, set by `#[avm_macros::approval]`
    // / `#[avm_macros::clear]`).
    let codegen_attrs = tcx.codegen_fn_attrs(def_id);
    if let Some(symbol_name) = codegen_attrs.symbol_name {
        match symbol_name.as_str() {
            "__avm_approval" | "approval" => return Some(EntryKind::Approval),
            "__avm_clear" | "clear" => return Some(EntryKind::Clear),
            _ => {}
        }
    }

    // Also match top-level `fn approval` / `fn clear` in the crate root module by item name.
    let item_name = tcx.item_name(def_id);
    if tcx.parent(def_id).is_crate_root() {
        match item_name.as_str() {
            "approval" => return Some(EntryKind::Approval),
            "clear" => return Some(EntryKind::Clear),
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
) -> Option<TealProgram> {
    let mut visited: HashSet<Instance<'tcx>> = HashSet::new();
    let mut queue: VecDeque<Instance<'tcx>> = VecDeque::new();
    let mut label_map: HashMap<Instance<'tcx>, String> = HashMap::new();
    let mut fn_spans: HashMap<String, Span> = HashMap::new();

    visited.insert(entry);
    queue.push_back(entry);
    label_map.insert(entry, entry_label.clone());

    let mut functions = Vec::new();
    let mut next_fn_id: usize = 0;

    while let Some(instance) = queue.pop_front() {
        let fn_label = label_map[&instance].clone();
        let body = tcx.instance_mir(instance.def);
        fn_spans.insert(fn_label.clone(), body.span);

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

    // If validation or lowering emitted compile-time diagnostics, do not emit broken TEAL.
    if tcx.dcx().has_errors().is_some() {
        return None;
    }

    let mut program = TealProgram::new(entry_label, functions);

    // Phase 2 IR passes: single-use stackification followed by CFG liveness frame allocation.
    avm_teal_ir::stackify_program(&mut program);
    if let Err(err) = avm_teal_ir::allocate_frames(&mut program) {
        let span = fn_spans
            .get(&err.fn_name)
            .copied()
            .unwrap_or(rustc_span::DUMMY_SP);
        tcx.dcx().span_err(span, err.to_string());
        return None;
    }

    Some(program)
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

fn is_zst<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let typing_env = TypingEnv::fully_monomorphized();
    tcx.layout_of(typing_env.as_query_input(ty))
        .map(|layout| layout.is_zst())
        .unwrap_or(false)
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
///
/// On Algorand AVM, `err` aborts and rolls back the entire transaction atomically, so
/// any block that inevitably reaches a panic can be collapsed directly to a single `err`
/// instruction and its `core::fmt` / `core::panicking` callees dead-stripped completely.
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

    // Base pass: blocks whose terminator directly calls `core::panicking::*` / `core::panic::*`.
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

    // Backward fixed point: propagate through `Goto`, `Drop`, `Assert`, `core::fmt::*` calls,
    // and `SwitchInt` where every outgoing branch is panic-doomed.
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

/// Information about fused checked-arithmetic tuples `(Uint, bool)` whose `.1` overflow flag
/// is consumed exclusively by `Assert { expected: false }`.
#[derive(Default)]
struct CheckedArithInfo {
    /// Checked tuple locals `(uint, bool)` eligible for native overflow fusing, mapped to their
    /// unsigned integer width.
    fused_tuples: HashMap<Local, UintTy>,
    /// 1-hop boolean locals assigned `flag = move/copy (tuple.1)` whose only use is an elided
    /// `Assert { expected: false }`.
    elided_flags: HashSet<Local>,
    /// Basic blocks whose `Assert` terminator is completely subsumed by native AVM trapping
    /// (or inline sub-64-bit bound check at the arithmetic site) and should lower to a fallthrough/`Goto`.
    elided_asserts: HashSet<BasicBlock>,
}

/// Analyzes non-panic blocks to identify `(Uint, bool)` checked arithmetic locals
/// (`AddWithOverflow`, `SubWithOverflow`, `MulWithOverflow`) that can be fused directly
/// with their subsequent `Assert { expected: false }` terminators.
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

    // 1. Find candidate `(Uint, bool)` locals.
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

    // Track single-def bool locals `flag = Use(Copy/Move(tuple.1))` for 1-hop asserts.
    let mut flag_def_count: HashMap<Local, usize> = HashMap::new();
    let mut flag_source_tuple: HashMap<Local, Local> = HashMap::new();
    let mut flag_non_assert_uses: HashSet<Local> = HashSet::new();
    let mut flag_assert_blocks: HashMap<Local, Vec<BasicBlock>> = HashMap::new();

    // Track per-candidate validity and assert blocks.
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

                // Check writes to candidate tuples.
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

                // Check 1-hop flag copy: `_flag = Use(Copy/Move(_tuple.1))`.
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

                // Inspect operands read by this rvalue.
                visit_rvalue_operands(rvalue, |op| {
                    if let Operand::Copy(p) | Operand::Move(p) = op {
                        if candidate_tuples.contains_key(&p.local) {
                            // Only `.0` reads are allowed in general rvalues; any other read
                            // (including `.1` or whole tuple) disqualifies fusing.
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

        // Inspect terminator operands.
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

    // Disqualify any tuple whose 1-hop flag was reassigned or used outside `Assert { expected: false }`.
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

/// Storage mapping for a MIR local before stackification and frame allocation.
#[derive(Clone, Copy, Debug)]
enum LocalSlot {
    /// Zero-sized type: uses no slot and emits no stack operations.
    Zst,
    /// Elided overflow boolean flag (subsumed by native AVM trapping).
    Elided,
    /// Function argument at a fixed negative frame offset (`-A .. -1`).
    Arg(i8),
    /// Non-argument scalar local lowered to a virtual local (`LocalGet`/`LocalSet`),
    /// later stackified or allocated to a physical slot (`0..127`) by `avm-teal-ir`.
    Virtual(u32),
    /// Fused checked-arithmetic tuple `(Uint, bool)`: field `.0` lives in `vreg`,
    /// and overflow traps natively at the arithmetic instruction.
    CheckedFused { vreg: u32, uint_ty: UintTy },
}

impl LocalSlot {
    fn emit_get(self, block: &mut TealBlock) {
        match self {
            LocalSlot::Zst | LocalSlot::Elided => {}
            LocalSlot::Arg(offset) => block.push(TealOp::FrameDig(offset)),
            LocalSlot::Virtual(vreg) | LocalSlot::CheckedFused { vreg, .. } => {
                block.push(TealOp::LocalGet(vreg));
            }
        }
    }

    fn emit_set(self, block: &mut TealBlock) {
        match self {
            LocalSlot::Zst | LocalSlot::Elided => {}
            LocalSlot::Arg(offset) => block.push(TealOp::FrameBury(offset)),
            LocalSlot::Virtual(vreg) | LocalSlot::CheckedFused { vreg, .. } => {
                block.push(TealOp::LocalSet(vreg));
            }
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

    // 1. Identify panic-doomed blocks before validation/lowering so panic-formatting blocks
    //    collapse cleanly to `err` and dead-strip `core::fmt` / `core::panicking`.
    let panic_blocks = find_panic_blocks(tcx, instance, body);

    // 2. Run the MIR validation pass on non-panic blocks & active locals.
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

    // 3. Analyze checked arithmetic tuples eligible for native AVM overflow fusing.
    let checked_info = analyze_checked_arith(tcx, instance, body, &panic_blocks);

    // 4. Assign MIR locals:
    //    - Non-ZST arguments -> fixed negative frame offsets `-num_args .. -1`.
    //    - Non-ZST return place & locals -> virtual locals `0..N` (stackified / allocated later).
    let mut non_zst_args: Vec<Local> = Vec::new();
    for i in 1..=body.arg_count {
        let local = Local::from_usize(i);
        let ty = subst_ty(body.local_decls[local].ty);
        if !is_zst(tcx, ty) {
            non_zst_args.push(local);
        }
    }

    let num_args: u8 = non_zst_args.len().try_into().unwrap_or_else(|_| {
        tcx.dcx()
            .span_fatal(body.span, "AVM function exceeds maximum argument count (127)")
    });
    if num_args > 127 {
        tcx.dcx()
            .span_err(body.span, "AVM function exceeds maximum argument count (127)");
    }

    let mut slots: HashMap<Local, LocalSlot> = HashMap::new();
    for (idx, &arg_local) in non_zst_args.iter().enumerate() {
        let offset = -((num_args as i16) - (idx as i16));
        slots.insert(arg_local, LocalSlot::Arg(offset as i8));
    }
    for i in 1..=body.arg_count {
        let local = Local::from_usize(i);
        slots.entry(local).or_insert(LocalSlot::Zst);
    }

    let mut next_vreg: u32 = 0;
    let mut alloc_vreg = || -> u32 {
        let v = next_vreg;
        next_vreg += 1;
        v
    };

    let ret_ty = subst_ty(body.local_decls[mir::RETURN_PLACE].ty);
    let num_returns: u8 = if is_zst(tcx, ret_ty) {
        slots.insert(mir::RETURN_PLACE, LocalSlot::Zst);
        0
    } else {
        let v = alloc_vreg();
        slots.insert(mir::RETURN_PLACE, LocalSlot::Virtual(v));
        1
    };

    for (local, decl) in body.local_decls.iter_enumerated() {
        if slots.contains_key(&local) {
            continue;
        }
        let ty = subst_ty(decl.ty);
        if is_zst(tcx, ty) {
            slots.insert(local, LocalSlot::Zst);
        } else if checked_info.elided_flags.contains(&local) {
            slots.insert(local, LocalSlot::Elided);
        } else if let Some(&uint_ty) = checked_info.fused_tuples.get(&local) {
            let v = alloc_vreg();
            slots.insert(local, LocalSlot::CheckedFused { vreg: v, uint_ty });
        } else {
            let v = alloc_vreg();
            slots.insert(local, LocalSlot::Virtual(v));
        }
    }

    // 5. Lower each basic block to virtual-local TEAL IR.
    let mut callees = Vec::new();
    let mut teal_blocks = Vec::with_capacity(body.basic_blocks.len());
    let bb_label = |bb: BasicBlock| -> String { format!("{fn_label}_bb{}", bb.as_usize()) };

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        let mut block = TealBlock::new(bb_label(bb));

        // Collapse panic-doomed blocks directly to a single `err` opcode.
        if panic_blocks.contains(&bb) {
            block.push(TealOp::Err);
            teal_blocks.push(block);
            continue;
        }

        for stmt in &bb_data.statements {
            match &stmt.kind {
                StatementKind::Assign(assign) => {
                    let (place, rvalue) = &**assign;
                    lower_assign(
                        tcx,
                        instance,
                        body,
                        &slots,
                        place,
                        rvalue,
                        stmt.source_info.span,
                        &mut block,
                    );
                }
                StatementKind::Intrinsic(intrinsic) => {
                    if matches!(&**intrinsic, NonDivergingIntrinsic::Assume(_)) {
                        // `assume` is an optimizer hint; no runtime opcode needed.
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
                other => {
                    tcx.dcx().span_err(
                        stmt.source_info.span,
                        format!("unsupported MIR statement in AVM backend: {other:?}"),
                    );
                }
            }
        }

        let term = &bb_data.terminator;
        let next_bb = BasicBlock::from_usize(bb.as_usize() + 1);
        let has_next_bb = bb.as_usize() + 1 < body.basic_blocks.len();

        match &term.kind {
            TerminatorKind::Goto { target, .. } => {
                if !has_next_bb || *target != next_bb {
                    block.push(TealOp::Branch(bb_label(*target)));
                }
            }
            TerminatorKind::Return => {
                slots[&mir::RETURN_PLACE].emit_get(&mut block);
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
                    // Subsumed by native AVM `+`/`-`/`*` trap (or inline sub-64-bit bound check).
                    if !has_next_bb || *target != next_bb {
                        block.push(TealOp::Branch(bb_label(*target)));
                    }
                } else if let Some(const_bool) = eval_const_bool(tcx, instance, cond, term.source_info.span) {
                    if const_bool == *expected {
                        if !has_next_bb || *target != next_bb {
                            block.push(TealOp::Branch(bb_label(*target)));
                        }
                    } else {
                        block.push(TealOp::Err);
                    }
                } else {
                    emit_operand(
                        tcx,
                        instance,
                        body,
                        &slots,
                        cond,
                        term.source_info.span,
                        &mut block,
                    );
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
                    tcx,
                    instance,
                    body,
                    &slots,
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
                let func_ty = subst_ty(func.ty(body, tcx));
                if let ty::FnDef(callee_def_id, callee_args) = func_ty.kind() {
                    if is_panicking_call(tcx, callee_def_id) {
                        block.push(TealOp::Err);
                    } else if let Ok(Some(callee_inst)) = Instance::try_resolve(
                        tcx,
                        typing_env,
                        callee_def_id,
                        callee_args.skip_binder(),
                    ) {
                        // Push non-ZST arguments in order.
                        for arg in args {
                            let arg_ty = subst_ty(arg.node.ty(body, tcx));
                            if !is_zst(tcx, arg_ty) {
                                emit_operand(
                                    tcx,
                                    instance,
                                    body,
                                    &slots,
                                    &arg.node,
                                    arg.span,
                                    &mut block,
                                );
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

                        // Store return value if destination is non-ZST.
                        slots[&destination.local].emit_set(&mut block);

                        if let Some(target_bb) = target {
                            if !has_next_bb || *target_bb != next_bb {
                                block.push(TealOp::Branch(bb_label(*target_bb)));
                            }
                        } else {
                            block.push(TealOp::Err);
                        }
                    } else {
                        let def_path = tcx.def_path_debug_str(callee_def_id);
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

        teal_blocks.push(block);
    }

    let teal_fn = TealFn {
        name: fn_label.to_string(),
        args: num_args,
        returns: num_returns,
        locals: 0, // Populated by `avm_teal_ir::allocate_frames`.
        blocks: teal_blocks,
    };

    (teal_fn, callees)
}

/// Lowers a MIR `SwitchInt` terminator using `bz`, `bnz`, AVM `switch` jump tables
/// (for dense multi-arm switches), or compare-and-branch chains (for sparse switches).
#[allow(clippy::too_many_arguments)]
fn lower_switch_int<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    slots: &HashMap<Local, LocalSlot>,
    discr: &Operand<'tcx>,
    targets: &mir::SwitchTargets,
    bb_label: &impl Fn(BasicBlock) -> String,
    next_bb: BasicBlock,
    has_next_bb: bool,
    span: Span,
    block: &mut TealBlock,
) {
    let typing_env = TypingEnv::fully_monomorphized();
    let discr_ty = instance.instantiate_mir_and_normalize_erasing_regions(
        tcx,
        typing_env,
        ty::EarlyBinder::bind(tcx, discr.ty(body, tcx)),
    );

    let branches: Vec<(u128, BasicBlock)> = targets.iter().collect();
    let otherwise = targets.otherwise();

    if branches.is_empty() {
        if !has_next_bb || otherwise != next_bb {
            block.push(TealOp::Branch(bb_label(otherwise)));
        }
        return;
    }

    // 1-arm switch: emit compact `bz` / `bnz` (taking advantage of fallthrough to `next_bb`).
    if branches.len() == 1 {
        let (val, target_bb) = branches[0];
        if val == 0 {
            emit_operand(tcx, instance, body, slots, discr, span, block);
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
            // `bnz` is sound for `val == 1` ONLY when `discr` is a `bool` (domain {0, 1}).
            emit_operand(tcx, instance, body, slots, discr, span, block);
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
        // Single non-zero integer arm (`match x { k => ..., _ => ... }`).
        let val_u64 = u64::try_from(val).unwrap_or_else(|_| {
            tcx.dcx()
                .span_fatal(span, "SwitchInt value exceeds u64 range in AVM backend")
        });
        emit_operand(tcx, instance, body, slots, discr, span, block);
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

    // Multi-arm switch: validate u64 range.
    let mut u64_branches: Vec<(u64, BasicBlock)> = Vec::with_capacity(branches.len());
    let mut max_val: u64 = 0;
    for (val, target_bb) in branches {
        let v = u64::try_from(val).unwrap_or_else(|_| {
            tcx.dcx()
                .span_fatal(span, "SwitchInt value exceeds u64 range in AVM backend")
        });
        max_val = max_val.max(v);
        u64_branches.push((v, target_bb));
    }

    // Use native AVM `switch` jump table when values are dense and fit within AVM's 255-label limit.
    // A `switch` with M targets costs `2 + 2M` bytes vs ~8N bytes for an N-arm compare chain.
    let table_len = (max_val as usize).saturating_add(1);
    if max_val < 255 && table_len <= u64_branches.len().saturating_mul(3) {
        let otherwise_label = bb_label(otherwise);
        let mut table = vec![otherwise_label.clone(); table_len];
        for (v, target_bb) in u64_branches {
            table[v as usize] = bb_label(target_bb);
        }
        emit_operand(tcx, instance, body, slots, discr, span, block);
        block.push(TealOp::Switch(table));
        if !has_next_bb || otherwise != next_bb {
            block.push(TealOp::Branch(otherwise_label));
        }
        return;
    }

    // Sparse multi-arm fallback: compare-and-branch chain.
    for (v, target_bb) in u64_branches {
        emit_operand(tcx, instance, body, slots, discr, span, block);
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
        UintTy::U64 | UintTy::Usize => None, // Native AVM u64 traps automatically.
        UintTy::U128 => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_assign<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    slots: &HashMap<Local, LocalSlot>,
    place: &Place<'tcx>,
    rvalue: &Rvalue<'tcx>,
    span: Span,
    block: &mut TealBlock,
) {
    let dest_slot = slots[&place.local];
    match dest_slot {
        LocalSlot::Zst | LocalSlot::Elided => return,
        LocalSlot::Arg(_) | LocalSlot::Virtual(_) => {
            if !place.projection.is_empty() {
                tcx.dcx().span_err(
                    span,
                    format!("unsupported place projection in AVM backend: {place:?}"),
                );
                return;
            }
        }
        LocalSlot::CheckedFused { .. } => {}
    }

    match rvalue {
        Rvalue::Use(op, _) => {
            emit_operand(tcx, instance, body, slots, op, span, block);
            dest_slot.emit_set(block);
        }
        Rvalue::BinaryOp(binop, ops) => {
            let (lhs, rhs) = &**ops;
            emit_operand(tcx, instance, body, slots, lhs, span, block);
            emit_operand(tcx, instance, body, slots, rhs, span, block);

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
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported binary operator `{other:?}` in AVM backend"),
                    );
                    return;
                }
            };

            block.push(teal_op);

            // For sub-64-bit fused checked add/mul (u8/u16/u32), trap if the uint64 result
            // exceeds the narrower integer type's maximum. (`SubWithOverflow` underflow traps
            // natively on AVM `-`, and `u64`/`usize` add/sub/mul all trap natively on AVM.)
            if let LocalSlot::CheckedFused { uint_ty, .. } = dest_slot
                && matches!(binop, BinOp::AddWithOverflow | BinOp::MulWithOverflow)
                && let Some(max_val) = uint_max_value(uint_ty)
            {
                block.push(TealOp::Dup);
                block.push(TealOp::PushInt(max_val));
                block.push(TealOp::Le);
                block.push(TealOp::Assert);
            }

            // If this is a non-fused `*WithOverflow` (i.e. `.1` was read outside `Assert`),
            // emit a clear error rather than silently fabricating a `0` overflow flag.
            if matches!(
                binop,
                BinOp::AddWithOverflow | BinOp::SubWithOverflow | BinOp::MulWithOverflow
            ) && !matches!(dest_slot, LocalSlot::CheckedFused { .. })
            {
                tcx.dcx().span_err(
                    span,
                    "explicit overflowing arithmetic tuple result is not yet supported outside overflow assertions",
                );
                return;
            }

            dest_slot.emit_set(block);
        }
        Rvalue::UnaryOp(unop, op) => {
            emit_operand(tcx, instance, body, slots, op, span, block);
            let typing_env = TypingEnv::fully_monomorphized();
            let op_ty = instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, op.ty(body, tcx)),
            );
            match unop {
                UnOp::Not => {
                    if op_ty.is_bool() {
                        block.push(TealOp::LogicalNot);
                    } else {
                        block.push(TealOp::BitwiseNot);
                        // Mask bitwise-not on sub-64-bit unsigned ints so upper bits stay 0.
                        if let ty::Uint(uint_ty) = op_ty.kind()
                            && let Some(mask) = uint_max_value(uint_ty)
                        {
                            block.push(TealOp::PushInt(mask));
                            block.push(TealOp::BitwiseAnd);
                        }
                    }
                }
                other => {
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported unary operator `{other:?}` in AVM backend"),
                    );
                    return;
                }
            }
            dest_slot.emit_set(block);
        }
        Rvalue::Cast(CastKind::IntToInt, op, target_ty) => {
            emit_operand(tcx, instance, body, slots, op, span, block);
            let typing_env = TypingEnv::fully_monomorphized();
            let target_ty = instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, *target_ty),
            );
            // Mask when narrowing to sub-64-bit unsigned integers.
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
                        tcx.dcx()
                            .span_err(span, "u128 is not supported in AVM backend");
                    }
                }
            }
            dest_slot.emit_set(block);
        }
        Rvalue::Cast(CastKind::Subtype, op, _) => {
            emit_operand(tcx, instance, body, slots, op, span, block);
            dest_slot.emit_set(block);
        }
        other => {
            tcx.dcx().span_err(
                span,
                format!("unsupported MIR rvalue in AVM backend: {other:?}"),
            );
        }
    }
}

fn emit_operand<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    _body: &Body<'tcx>,
    slots: &HashMap<Local, LocalSlot>,
    operand: &Operand<'tcx>,
    span: Span,
    block: &mut TealBlock,
) {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => match slots[&place.local] {
            LocalSlot::Zst | LocalSlot::Elided => {}
            LocalSlot::Arg(offset) => {
                if !place.projection.is_empty() {
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported operand projection in AVM backend: {place:?}"),
                    );
                    return;
                }
                block.push(TealOp::FrameDig(offset));
            }
            LocalSlot::Virtual(vreg) => {
                if !place.projection.is_empty() {
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported operand projection in AVM backend: {place:?}"),
                    );
                    return;
                }
                block.push(TealOp::LocalGet(vreg));
            }
            LocalSlot::CheckedFused { vreg, .. } => {
                if let [PlaceElem::Field(field_idx, _)] = place.projection.as_slice() {
                    match field_idx.as_usize() {
                        0 => block.push(TealOp::LocalGet(vreg)),
                        1 => {
                            // Unreachable for properly fused tuples (their `.1` assert was elided).
                            block.push(TealOp::PushInt(0));
                        }
                        _ => unreachable!("checked tuple only has 2 fields"),
                    }
                } else {
                    tcx.dcx().span_err(
                        span,
                        format!("unexpected projection on checked arithmetic tuple: {place:?}"),
                    );
                }
            }
        },
        Operand::Constant(constant) => {
            let typing_env = TypingEnv::fully_monomorphized();
            let c = instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, constant.const_),
            );
            let val = match c {
                Const::Val(cv, _) => cv,
                Const::Unevaluated(uv, _) => match tcx.const_eval_resolve(typing_env, uv, span) {
                    Ok(cv) => cv,
                    Err(_) => {
                        tcx.dcx()
                            .span_err(span, "failed to evaluate constant in AVM backend");
                        return;
                    }
                },
                Const::Ty(_, _) => {
                    tcx.dcx()
                        .span_err(span, "uninstantiated type constant in AVM backend");
                    return;
                }
            };

            match val {
                ConstValue::Scalar(scalar) => match scalar.to_bits(scalar.size()).discard_err() {
                    Some(bits) => {
                        let v = u64::try_from(bits).unwrap_or_else(|_| {
                            tcx.dcx()
                                .span_fatal(span, "integer constant exceeds u64 in AVM backend")
                        });
                        block.push(TealOp::PushInt(v));
                    }
                    None => {
                        tcx.dcx()
                            .span_err(span, "pointer or uninit constant is not supported on AVM");
                    }
                },
                ConstValue::ZeroSized => {}
                other => {
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported constant value in AVM backend: {other:?}"),
                    );
                }
            }
        }
        Operand::RuntimeChecks(checks) => {
            block.push(TealOp::PushInt(u64::from(checks.value(tcx.sess))));
        }
    }
}
