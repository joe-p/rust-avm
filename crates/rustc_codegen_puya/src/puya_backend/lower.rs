//! Rustc MIR -> Puya IR lowering (Phase 2).
//!
//! Lowers monomorphized MIR to value-based Puya IR SSA registers and `Intrinsic`
//! nodes, preserving the legacy backend's SROA/enum/packed-struct layouts,
//! borrow-alias and `&mut` copy-in/copy-out lowering, panicking-block collapsing,
//! checked-arithmetic fusion, constant decoding, and AVM intrinsic dispatch via
//! [`super::intrinsics::lower_intrinsic`].

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use puya_common::collections::OrderedMap;
use puya_common::{
    AvmBytesEncoding, AvmType, ProgramKind, SourceAnnotations, SourceLocation, TemplateValue,
};
use puya_ir::avm_ops::{AVMOp, RunMode};
use puya_ir::models::{
    IntrinsicImmediate, IrNode, IrNodeKind, Phi, PhiArgument, Register, SlotAllocationStrategy,
    Subroutine,
};
use puya_ir::visitor_mem_replacer::MemoryReplacer;
use puya_ussemble::TemplateConstant;
use rustc_abi::VariantIdx;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::interpret::{GlobalAlloc, Scalar};
use rustc_middle::mir::{
    self, AggregateKind, BasicBlock as MirBlock, BinOp, Body, CastKind, Const, ConstValue, Local,
    Operand, Place, PlaceElem, Rvalue, StatementKind, TerminatorKind, UnOp,
};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypingEnv, UintTy};
use rustc_span::Span;

use crate::attrs;
use crate::contract_traits::{self, ContractTraits};
use crate::layout::{AvmLayout, PackedFieldKind, SroaField, compute_layout, is_byte_slice_ref, is_rustc_zst};
use crate::validate::validate_body;

use super::builder::{
    FunctionBuilder, ProgramBuilder, Value, bool_constant, bool_type, bytes_constant, bytes_type,
    inline_hint, uint64_constant, uint64_type,
};
use super::pipeline::{PipelineConfig, build_puya_options, run_pipeline_with_dcx};
use super::span::span_to_source_location;
use super::template_vars::{
    TemplateVarTypes, TemplateVars, collect_template_vars_from_teal,
    resolve_template_var_types,
};

/// Lowering error with a rustc span for diagnostics.
#[derive(Debug, Clone)]
pub struct LowerError {
    pub message: String,
    pub span: Span,
}

impl LowerError {
    fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }
}

type LowerResult<T> = Result<T, LowerError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PuyaEntryKind {
    Approval,
    Clear,
    LogicSig,
}

impl PuyaEntryKind {
    fn program_kind(self) -> ProgramKind {
        match self {
            PuyaEntryKind::Approval => ProgramKind::Approval,
            PuyaEntryKind::Clear => ProgramKind::ClearState,
            PuyaEntryKind::LogicSig => ProgramKind::LogicSignature,
        }
    }

    fn label(self) -> &'static str {
        match self {
            PuyaEntryKind::Approval => "approval",
            PuyaEntryKind::Clear => "clear",
            PuyaEntryKind::LogicSig => "main",
        }
    }

    fn default_autosalt(self) -> bool {
        matches!(self, PuyaEntryKind::LogicSig)
    }

    #[allow(dead_code)]
    fn run_mode(self) -> RunMode {
        match self {
            PuyaEntryKind::LogicSig => RunMode::Lsig,
            PuyaEntryKind::Approval | PuyaEntryKind::Clear => RunMode::App,
        }
    }
}

pub struct DiscoveredEntry<'tcx> {
    pub instance: Instance<'tcx>,
    pub kind: PuyaEntryKind,
}

fn classify_entry_point(tcx: TyCtxt<'_>, def_id: DefId) -> Option<PuyaEntryKind> {
    let codegen_attrs = tcx.codegen_fn_attrs(def_id);
    if let Some(symbol_name) = codegen_attrs.symbol_name {
        match symbol_name.as_str() {
            "__puya_approval" | "approval" => return Some(PuyaEntryKind::Approval),
            "__puya_clear" | "clear" => return Some(PuyaEntryKind::Clear),
            "__puya_logicsig" | "logicsig" => return Some(PuyaEntryKind::LogicSig),
            _ => {}
        }
    }
    let item_name = tcx.item_name(def_id);
    if tcx.parent(def_id).is_crate_root() {
        match item_name.as_str() {
            "approval" => return Some(PuyaEntryKind::Approval),
            "clear" => return Some(PuyaEntryKind::Clear),
            "logicsig" => return Some(PuyaEntryKind::LogicSig),
            _ => {}
        }
    }
    None
}

/// Discovers AVM entry points in the local crate.
pub fn discover_entries<'tcx>(tcx: TyCtxt<'tcx>) -> Vec<DiscoveredEntry<'tcx>> {
    let mut result = Vec::new();
    for local_def_id in tcx.hir_body_owners() {
        let def_id = local_def_id.to_def_id();
        if !matches!(tcx.def_kind(def_id), DefKind::Fn | DefKind::AssocFn) {
            continue;
        }
        if tcx.generics_of(def_id).own_requires_monomorphization() {
            continue;
        }
        let Some(kind) = classify_entry_point(tcx, def_id) else {
            continue;
        };
        result.push(DiscoveredEntry {
            instance: Instance::mono(tcx, def_id),
            kind,
        });
    }
    result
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

fn is_panicking_call(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    let def_path = crate::lower::canonical_def_path(tcx, def_id);
    def_path.starts_with("core::panicking::")
        || def_path.starts_with("core::panic::")
        || def_path.starts_with("std::panicking::")
        || def_path.starts_with("std::rt::begin_panic")
}

fn is_fmt_helper_call(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    let def_path = crate::lower::canonical_def_path(tcx, def_id);
    def_path.starts_with("core::fmt::")
}

fn block_id_for_mir(bb: MirBlock) -> usize {
    bb.as_usize()
}

fn substitute_span_error(mut err: LowerError, span: Span) -> LowerError {
    if err.span.is_dummy() {
        err.span = span;
    }
    err
}

/// Computes the set of basic blocks that unconditionally lead to a panic (`err`),
/// including multi-block `core::fmt::*` argument-building sequences leading into
/// `core::panicking::panic_fmt`.
fn find_panic_blocks<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
) -> HashSet<MirBlock> {
    let typing_env = TypingEnv::fully_monomorphized();
    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };

    let mut panic_blocks: HashSet<MirBlock> = HashSet::new();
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
    elided_asserts: HashSet<MirBlock>,
}

fn analyze_checked_arith<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    panic_blocks: &HashSet<MirBlock>,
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
    let mut flag_assert_blocks: HashMap<Local, Vec<MirBlock>> = HashMap::new();

    let mut tuple_has_checked_def: HashSet<Local> = HashSet::new();
    let mut tuple_disqualified: HashSet<Local> = HashSet::new();
    let mut tuple_assert_blocks: HashMap<Local, Vec<MirBlock>> = HashMap::new();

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

fn uint_max_value(uint_ty: UintTy) -> Option<u64> {
    match uint_ty {
        UintTy::U8 => Some(u64::from(u8::MAX)),
        UintTy::U16 => Some(u64::from(u16::MAX)),
        UintTy::U32 => Some(u64::from(u32::MAX)),
        UintTy::U64 | UintTy::Usize => None,
        UintTy::U128 => None,
    }
}

fn unsigned_mask(ty: Ty<'_>) -> Option<u64> {
    match ty.kind() {
        ty::Uint(UintTy::U8) => Some(u64::from(u8::MAX)),
        ty::Uint(UintTy::U16) => Some(u64::from(u16::MAX)),
        ty::Uint(UintTy::U32) => Some(u64::from(u32::MAX)),
        _ => None,
    }
}

/// Returns a sound inclusive upper bound for an unsigned scalar integer node when the
/// producer is known to stay within that bound.
///
/// This is deliberately conservative: arbitrary registers (function parameters, phis,
/// call results, unmasked arithmetic) return `None`, so narrowing casts from them still
/// emit their truncation mask. Bounds are only tracked from fixed-width AVM producers,
/// constants, and structurally bounded operations (e.g. bitwise AND with a mask).
fn scalar_upper_bound(node: &IrNode, bounds: &HashMap<Register, u64>) -> Option<u64> {
    if node
        .value_types
        .first()
        .is_some_and(|ty| ty == &bool_type())
    {
        return Some(1);
    }
    match &node.kind {
        IrNodeKind::UInt64Constant { value, .. } => Some(*value),
        IrNodeKind::Register(reg) => bounds.get(reg).copied(),
        IrNodeKind::Intrinsic { op, args, .. } => match op {
            AVMOp::ExtractUint16 => Some(u64::from(u16::MAX)),
            AVMOp::ExtractUint32 => Some(u64::from(u32::MAX)),
            AVMOp::Getbyte => Some(u64::from(u8::MAX)),
            AVMOp::Getbit => Some(1),
            // AVM byte slices are capped at 4096 bytes, so `len` fits in u16.
            AVMOp::Len => Some(4096),
            // `bitlen(u64) <= 64` and `bitlen(bytes) <= 4096 * 8 = 32768`.
            AVMOp::Bitlen => Some(32768),
            AVMOp::BitwiseAnd => {
                let mut bound: Option<u64> = None;
                for arg in args {
                    if let Some(arg_bound) = scalar_upper_bound(arg, bounds) {
                        bound = Some(match bound {
                            Some(prev) => prev.min(arg_bound),
                            None => arg_bound,
                        });
                    }
                }
                bound
            }
            AVMOp::Shr => args.first().and_then(|arg| scalar_upper_bound(arg, bounds)),
            _ => None,
        },
        _ => None,
    }
}

/// Returns `Some(mask)` when narrowing a value to `mask` still requires `& mask`, or
/// `None` when the value is already proven to fit within the target width.
fn narrowing_cast_mask(
    node: &IrNode,
    bounds: &HashMap<Register, u64>,
    mask: u64,
) -> Option<u64> {
    match scalar_upper_bound(node, bounds) {
        Some(bound) if bound <= mask => None,
        _ => Some(mask),
    }
}

fn try_const_u64_operand<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    operand: &Operand<'tcx>,
    span: Span,
) -> Option<u64> {
    let Operand::Constant(constant) = operand else {
        return None;
    };
    let typing_env = TypingEnv::fully_monomorphized();
    let c = instance.instantiate_mir_and_normalize_erasing_regions(
        tcx,
        typing_env,
        ty::EarlyBinder::bind(tcx, constant.const_),
    );
    let val = match c {
        Const::Val(cv, _) => cv,
        Const::Unevaluated(uv, _) => tcx.const_eval_resolve(typing_env, uv, span).ok()?,
        Const::Ty(_, ct) => {
            let vt = ct.try_to_value()?;
            let leaf = vt.try_to_leaf()?;
            return u64::try_from(leaf.to_bits(leaf.size())).ok();
        }
    };
    if let ConstValue::Scalar(scalar) = val
        && let Some(bits) = scalar.to_bits(scalar.size()).discard_err()
    {
        return u64::try_from(bits).ok();
    }
    None
}

fn eval_const_bool<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    typing_env: TypingEnv<'tcx>,
    operand: &Operand<'tcx>,
    span: Span,
) -> Option<bool> {
    match operand {
        Operand::RuntimeChecks(checks) => Some(checks.value(tcx.sess)),
        Operand::Constant(constant) => {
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
        _ => None,
    }
}

/// Evaluates a constant `SwitchInt` discriminant to its chosen MIR target.
///
/// Compile-time branches (such as macro-expanded `if T::IS_DYNAMIC` / `if T::IS_BOOL`)
/// remain in MIR as `SwitchInt` terms on constant operands; resolving them before
/// reachability analysis and lowering avoids emitting dead branch IR that Puya passes
/// would otherwise have to simplify (and which can contain intentionally-invalid
/// constant arithmetic such as sentinel `u64::MAX` offsets).
fn eval_const_switch_target<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    discr: &Operand<'tcx>,
    targets: &mir::SwitchTargets,
    span: Span,
) -> Option<MirBlock> {
    let value = try_const_u64_operand(tcx, instance, discr, span)?;
    for (case, target) in targets.iter() {
        if u64::try_from(case).ok() == Some(value) {
            return Some(target);
        }
    }
    Some(targets.otherwise())
}

/// Recovers the per-AVM-slot IR types for a local layout.
fn layout_slot_types<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    layout: &AvmLayout<'tcx>,
) -> Vec<puya_ir::models::IrType> {
    let _ = tcx;
    match layout {
        AvmLayout::Zst => Vec::new(),
        AvmLayout::ScalarUint => {
            if ty.is_bool() {
                vec![bool_type()]
            } else {
                vec![uint64_type()]
            }
        }
        AvmLayout::ScalarBytes | AvmLayout::PackedStruct { .. } => vec![bytes_type()],
        AvmLayout::SroaAggregate { fields, .. } => {
            let mut out = Vec::new();
            for f in fields {
                out.extend(layout_slot_types(tcx, f.ty, &f.layout));
            }
            out
        }
        AvmLayout::Enum {
            variants,
            total_slots,
            ..
        } => {
            let mut slots: Vec<Option<puya_ir::models::IrType>> = vec![None; *total_slots];
            if !slots.is_empty() {
                slots[0] = Some(uint64_type());
            }
            for vfields in variants {
                for f in vfields {
                    let ftypes = layout_slot_types(tcx, f.ty, &f.layout);
                    for (i, ftype) in ftypes.into_iter().enumerate() {
                        let idx = 1 + f.slot_offset + i;
                        if idx < slots.len() && slots[idx].is_none() {
                            slots[idx] = Some(ftype);
                        }
                    }
                }
            }
            slots
                .into_iter()
                .map(|slot| slot.unwrap_or_else(uint64_type))
                .collect()
        }
        AvmLayout::SharedRef { inner } | AvmLayout::MutRef { inner } => {
            let inner_ty = match ty.kind() {
                ty::Ref(_, inner_ty, _) => inner_ty,
                _ => ty,
            };
            layout_slot_types(tcx, inner_ty, inner)
        }
    }
}

#[derive(Clone, Debug)]
struct SlotRef {
    var: String,
    ir_type: puya_ir::models::IrType,
}

/// Storage assigned to a MIR local inside a lowered function.
#[derive(Clone, Debug)]
enum LocalStorage<'tcx> {
    Zst,
    Elided,
    CheckedFused { slot: SlotRef, uint_ty: UintTy },
    BorrowAlias(Place<'tcx>),
    Slots(Vec<SlotRef>),
}

/// Resolution result for a MIR `Place` after chasing borrow aliases, SROA projections,
/// enum downcasts, and packed-struct field offsets.
#[derive(Clone, Debug)]
enum ResolvedPlace<'tcx> {
    Zst,
    Elided,
    CheckedFusedValue(SlotRef),
    CheckedFusedOverflow,
    Slots {
        slots: Vec<SlotRef>,
        layout: AvmLayout<'tcx>,
    },
    PackedField {
        container_slot: SlotRef,
        byte_offset: u64,
        byte_len: u64,
        kind: PackedFieldKind,
        field_ty: Ty<'tcx>,
    },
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

/// Analyzes non-parameter reference locals (`&T` and `&mut T`) to build static `BorrowAlias`
/// mappings.
fn analyze_borrows<'tcx>(
    tcx: TyCtxt<'tcx>,
    body: &Body<'tcx>,
    layouts: &HashMap<Local, AvmLayout<'tcx>>,
    panic_blocks: &HashSet<MirBlock>,
) -> LowerResult<HashMap<Local, Place<'tcx>>> {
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
                return Err(LowerError::new(
                    span,
                    "mutable reference with multiple dynamic targets or call-returned `&mut` is not supported on AVM",
                ));
            }
            continue;
        }
        if let Some(target) = maybe_target {
            aliases.insert(local, target);
        }
    }
    Ok(aliases)
}

fn binop_to_avm(binop: BinOp) -> Result<AVMOp, String> {
    Ok(match binop {
        BinOp::Add | BinOp::AddUnchecked | BinOp::AddWithOverflow => AVMOp::Add,
        BinOp::Sub | BinOp::SubUnchecked | BinOp::SubWithOverflow => AVMOp::Sub,
        BinOp::Mul | BinOp::MulUnchecked | BinOp::MulWithOverflow => AVMOp::Mul,
        BinOp::Div => AVMOp::DivFloor,
        BinOp::Rem => AVMOp::Mod,
        BinOp::BitAnd => AVMOp::BitwiseAnd,
        BinOp::BitOr => AVMOp::BitwiseOr,
        BinOp::BitXor => AVMOp::BitwiseXor,
        BinOp::Shl | BinOp::ShlUnchecked => AVMOp::Shl,
        BinOp::Shr | BinOp::ShrUnchecked => AVMOp::Shr,
        BinOp::Eq => AVMOp::Eq,
        BinOp::Ne => AVMOp::Neq,
        BinOp::Lt => AVMOp::Lt,
        BinOp::Le => AVMOp::Lte,
        BinOp::Gt => AVMOp::Gt,
        BinOp::Ge => AVMOp::Gte,
        other => return Err(format!("unsupported binary operator `{other:?}` in AVM backend")),
    })
}

fn default_value(ir_type: &puya_ir::models::IrType, loc: Option<SourceLocation>) -> Value {
    if ir_type == &bool_type() {
        bool_constant(false, loc)
    } else if ir_type.avm_type() == Some(AvmType::Bytes) {
        bytes_constant(Vec::new(), AvmBytesEncoding::Base16, loc)
    } else {
        uint64_constant(0, loc)
    }
}

fn resolved_place_slot_types(resolved: &ResolvedPlace<'_>) -> Vec<puya_ir::models::IrType> {
    match resolved {
        ResolvedPlace::Zst | ResolvedPlace::Elided | ResolvedPlace::CheckedFusedOverflow => {
            Vec::new()
        }
        ResolvedPlace::CheckedFusedValue(_) => vec![uint64_type()],
        ResolvedPlace::Slots { slots, .. } => {
            slots.iter().map(|slot| slot.ir_type.clone()).collect()
        }
        ResolvedPlace::PackedField { kind, .. } => match kind {
            PackedFieldKind::Bool => vec![bool_type()],
            PackedFieldKind::U8
            | PackedFieldKind::U16
            | PackedFieldKind::U32
            | PackedFieldKind::U64 => vec![uint64_type()],
            PackedFieldKind::FixedBytes => vec![bytes_type()],
        },
        ResolvedPlace::ByteIndex { .. } => vec![uint64_type()],
    }
}

struct FunctionLowerer<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    typing_env: TypingEnv<'tcx>,
    body: &'a Body<'tcx>,
    is_main: bool,
    label_map: &'a HashMap<Instance<'tcx>, String>,
    contract_traits: Option<&'a ContractTraits<'tcx>>,
    layouts: HashMap<Local, AvmLayout<'tcx>>,
    storage: HashMap<Local, LocalStorage<'tcx>>,
    panic_blocks: HashSet<MirBlock>,
    checked_info: CheckedArithInfo,
    mut_ref_params: Vec<Local>,
    reachable: HashSet<MirBlock>,
    var_types: HashMap<String, puya_ir::models::IrType>,
    defs: HashMap<(usize, String), Register>,
    pending_phis: BTreeMap<(usize, String), Register>,
    known_bounds: HashMap<Register, u64>,
    template_var_types: TemplateVarTypes,
    fb: FunctionBuilder,
}

impl<'a, 'tcx> FunctionLowerer<'a, 'tcx> {
    fn subst_ty(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.instance.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            self.typing_env,
            ty::EarlyBinder::bind(self.tcx, ty),
        )
    }

    fn span_location(&self, span: Span) -> Option<SourceLocation> {
        span_to_source_location(self.tcx, span)
    }

    fn contract_def_id_for_intrinsic(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
    ) -> LowerResult<DefId> {
        let Some(ty) = callee_args.types().next() else {
            return Err(LowerError::new(
                span,
                "contract traits intrinsic requires a contract type argument",
            ));
        };
        let ty = self.tcx.normalize_erasing_regions(
            TypingEnv::fully_monomorphized(),
            ty::Unnormalized::new_wip(ty),
        );
        let ty::Adt(adt_def, _) = ty.kind() else {
            return Err(LowerError::new(
                span,
                "contract traits intrinsic type argument must be a contract struct",
            ));
        };
        if !adt_def.is_struct() {
            return Err(LowerError::new(
                span,
                "contract traits intrinsic type argument must be a contract struct",
            ));
        }
        Ok(adt_def.did())
    }

    fn contract_traits_bool(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
        query: impl FnOnce(&ContractTraits<'tcx>) -> bool,
    ) -> LowerResult<bool> {
        let contract_def_id = self.contract_def_id_for_intrinsic(callee_args, span)?;
        if let Some(discovered) = self.contract_traits
            && discovered.contract_def_id == contract_def_id
        {
            return Ok(query(discovered));
        }
        let discovered = contract_traits::discover_contract_traits(
            self.tcx,
            TypingEnv::fully_monomorphized(),
            contract_def_id,
        );
        if let Some(diagnostic) = discovered.diagnostics.first() {
            return Err(LowerError::new(
                diagnostic.span,
                diagnostic.message.clone(),
            ));
        }
        Ok(query(&discovered))
    }

    fn contract_traits_has_create(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
    ) -> LowerResult<bool> {
        self.contract_traits_bool(callee_args, span, |discovered| discovered.has_create())
    }

    fn contract_traits_have_non_default_oc(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
    ) -> LowerResult<bool> {
        self.contract_traits_bool(callee_args, span, |discovered| {
            discovered.have_non_default_oc()
        })
    }

    fn contract_traits_all_default_disallow(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
    ) -> LowerResult<bool> {
        self.contract_traits_bool(callee_args, span, |discovered| {
            discovered.all_methods_default_disallow()
        })
    }

    fn contract_traits_dispatch_targets(
        &self,
        callee_args: ty::GenericArgs<'tcx>,
        span: Span,
        checked: bool,
    ) -> LowerResult<Vec<String>> {
        let contract_def_id = self.contract_def_id_for_intrinsic(callee_args, span)?;
        let fresh;
        let discovered = match self.contract_traits {
            Some(discovered) if discovered.contract_def_id == contract_def_id => discovered,
            _ => {
                fresh = contract_traits::discover_contract_traits(
                    self.tcx,
                    TypingEnv::fully_monomorphized(),
                    contract_def_id,
                );
                if let Some(diagnostic) = fresh.diagnostics.first() {
                    return Err(LowerError::new(
                        diagnostic.span,
                        diagnostic.message.clone(),
                    ));
                }
                &fresh
            }
        };
        let use_checked = checked && discovered.all_methods_default_disallow();
        let mut targets = Vec::new();
        for record in discovered.dispatch_records() {
            let normal_instance = record
                .dispatch_instance
                .expect("dispatch_records filters resolved instances");
            let preferred_instance = if use_checked {
                record
                    .dispatch_unchecked_instance
                    .unwrap_or(normal_instance)
            } else {
                normal_instance
            };
            let label = self
                .label_map
                .get(&preferred_instance)
                .or_else(|| self.label_map.get(&normal_instance))
                .cloned()
                .ok_or_else(|| {
                    LowerError::new(
                        span,
                        format!(
                            "contract trait dispatch subroutine for `{}` missing from Puya call graph collection",
                            record.trait_path
                        ),
                    )
                })?;
            targets.push(label);
        }
        Ok(targets)
    }

    fn lower_contract_traits_bool_constant(
        &mut self,
        value: bool,
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let dest = self.resolve_place(destination, span)?;
        self.write_resolved(
            &dest,
            vec![bool_constant(value, loc.clone())],
            span,
            loc.clone(),
        )?;
        match target {
            Some(target_bb) => self.emit_goto(*target_bb, span, loc),
            None => self.emit_fail(None, true, span, loc),
        }
    }

    fn lower_contract_traits_have_create(
        &mut self,
        callee_args: ty::GenericArgs<'tcx>,
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let value = self.contract_traits_has_create(callee_args, span)?;
        self.lower_contract_traits_bool_constant(value, destination, target, span, loc)
    }

    fn lower_contract_traits_dispatch_false(
        &mut self,
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let dest = self.resolve_place(destination, span)?;
        self.write_resolved(
            &dest,
            vec![bool_constant(false, loc.clone())],
            span,
            loc.clone(),
        )?;
        match target {
            Some(target_bb) => self.emit_goto(*target_bb, span, loc),
            None => self.emit_fail(None, true, span, loc),
        }
    }

    fn lower_contract_traits_dispatch(
        &mut self,
        targets: Vec<String>,
        resolved_nodes: Vec<IrNode>,
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        if resolved_nodes.len() != 1 {
            return Err(LowerError::new(
                span,
                "__puya_contract_traits_dispatch requires one selector argument",
            ));
        }
        let selector = self.materialize_value(
            Value::new(resolved_nodes.into_iter().next().unwrap()),
            span,
            loc.clone(),
        )?;
        let dest = self.resolve_place(destination, span)?;
        // The MIR call block was conservatively pre-registered as a predecessor of the
        // continuation block (`terminator_lowering_targets`). The dispatch chain branches
        // through synthetic blocks instead, so drop that phantom edge before wiring the
        // synthetic true/false result blocks to the continuation.
        if let Some(target_bb) = target
            && let Some(current_id) = self.fb.current_block()
            && let Some(target_block) = self.fb.block_mut(block_id_for_mir(*target_bb))
        {
            target_block
                .predecessors
                .retain(|predecessor| *predecessor != current_id);
        }
        for target_id in targets {
            let call_value = self
                .fb
                .emit_invoke_subroutine(
                    target_id,
                    1,
                    1,
                    vec![bool_type()],
                    vec![selector.clone()],
                    loc.clone(),
                )
                .map_err(|message| LowerError::new(span, message))?;
            let ret_reg = self
                .fb
                .allocator
                .fresh("dispatch_ret", bool_type(), loc.clone());
            self.fb
                .emit_assignment(vec![ret_reg.clone()], call_value, loc.clone())
                .map_err(|message| LowerError::new(span, message))?;
            let true_block = self
                .fb
                .create_block(Some("trait_dispatch_true"), loc.clone());
            let next_block = self
                .fb
                .create_block(Some("trait_dispatch_next"), loc.clone());
            self.fb
                .emit_conditional_branch(
                    Value::register_at(&ret_reg, loc.clone()),
                    true_block,
                    next_block,
                    loc.clone(),
                )
                .map_err(|message| LowerError::new(span, message))?;
            self.fb
                .switch_to_block(true_block)
                .map_err(|message| LowerError::new(span, message))?;
            self.write_resolved(
                &dest,
                vec![bool_constant(true, loc.clone())],
                span,
                loc.clone(),
            )?;
            match target {
                Some(target_bb) => self.emit_goto(*target_bb, span, loc.clone())?,
                None => self.emit_fail(None, true, span, loc.clone())?,
            }
            self.fb
                .switch_to_block(next_block)
                .map_err(|message| LowerError::new(span, message))?;
        }
        self.write_resolved(
            &dest,
            vec![bool_constant(false, loc.clone())],
            span,
            loc.clone(),
        )?;
        match target {
            Some(target_bb) => self.emit_goto(*target_bb, span, loc),
            None => self.emit_fail(None, true, span, loc),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        tcx: TyCtxt<'tcx>,
        instance: Instance<'tcx>,
        body: &'a Body<'tcx>,
        sub_id: String,
        short_name: String,
        is_main: bool,
        label_map: &'a HashMap<Instance<'tcx>, String>,
        contract_traits: Option<&'a ContractTraits<'tcx>>,
        panic_blocks: HashSet<MirBlock>,
    ) -> LowerResult<Self> {
        let typing_env = TypingEnv::fully_monomorphized();
        let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
            instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, ty),
            )
        };

        let checked_info = analyze_checked_arith(tcx, instance, body, &panic_blocks);

        let mut layouts: HashMap<Local, AvmLayout<'tcx>> = HashMap::new();
        for (local, decl) in body.local_decls.iter_enumerated() {
            let ty = subst_ty(decl.ty);
            if checked_info.elided_flags.contains(&local)
                || checked_info.fused_tuples.contains_key(&local)
            {
                layouts.insert(local, AvmLayout::ScalarUint);
                continue;
            }
            match compute_layout(tcx, ty) {
                Ok(layout) => {
                    layouts.insert(local, layout);
                }
                Err(()) => {
                    layouts.insert(local, AvmLayout::Zst);
                }
            }
        }

        if matches!(layouts.get(&mir::RETURN_PLACE), Some(AvmLayout::MutRef { .. })) {
            return Err(LowerError::new(
                body.span,
                "returning `&mut T` from a function is not supported on AVM",
            ));
        }

        let borrow_aliases = analyze_borrows(tcx, body, &layouts, &panic_blocks)?;

        let mut mut_ref_params: Vec<Local> = Vec::new();
        for i in 1..=body.arg_count {
            let local = Local::from_usize(i);
            let layout = &layouts[&local];
            if matches!(layout, AvmLayout::MutRef { .. }) && !layout.is_zst() {
                mut_ref_params.push(local);
            }
        }

        let mut storage: HashMap<Local, LocalStorage<'tcx>> = HashMap::new();
        let mut param_slots: Vec<SlotRef> = Vec::new();
        let mut non_param_vars: Vec<SlotRef> = Vec::new();

        for (local, decl) in body.local_decls.iter_enumerated() {
            let is_arg = local.as_usize() >= 1 && local.as_usize() <= body.arg_count;
            let ty = subst_ty(decl.ty);
            if is_arg {
                if checked_info.elided_flags.contains(&local) {
                    storage.insert(local, LocalStorage::Elided);
                    continue;
                }
                if let Some(&uint_ty) = checked_info.fused_tuples.get(&local) {
                    let slot = SlotRef {
                        var: format!("l{}_s0", local.as_usize()),
                        ir_type: uint64_type(),
                    };
                    parameter_slots_push(&mut param_slots, &slot);
                    storage.insert(local, LocalStorage::CheckedFused { slot, uint_ty });
                    continue;
                }
                let layout = layouts[&local].clone();
                if layout.is_zst() {
                    storage.insert(local, LocalStorage::Zst);
                    continue;
                }
                let types = layout_slot_types(tcx, ty, &layout);
                let mut slots = Vec::with_capacity(layout.slot_count());
                for (slot_idx, slot_ty) in types.into_iter().enumerate() {
                    let slot = SlotRef {
                        var: format!("l{}_s{}", local.as_usize(), slot_idx),
                        ir_type: slot_ty,
                    };
                    parameter_slots_push(&mut param_slots, &slot);
                    slots.push(slot);
                }
                storage.insert(local, LocalStorage::Slots(slots));
                continue;
            }

            if checked_info.elided_flags.contains(&local) {
                storage.insert(local, LocalStorage::Elided);
                continue;
            }
            if let Some(&uint_ty) = checked_info.fused_tuples.get(&local) {
                let slot = SlotRef {
                    var: format!("l{}_s0", local.as_usize()),
                    ir_type: uint64_type(),
                };
                non_param_vars.push(slot.clone());
                storage.insert(local, LocalStorage::CheckedFused { slot, uint_ty });
                continue;
            }
            if let Some(&target_place) = borrow_aliases.get(&local) {
                storage.insert(local, LocalStorage::BorrowAlias(target_place));
                continue;
            }
            let layout = layouts[&local].clone();
            if layout.is_zst() {
                storage.insert(local, LocalStorage::Zst);
                continue;
            }
            let types = layout_slot_types(tcx, ty, &layout);
            let mut slots = Vec::with_capacity(layout.slot_count());
            for (slot_idx, slot_ty) in types.into_iter().enumerate() {
                let slot = SlotRef {
                    var: format!("l{}_s{}", local.as_usize(), slot_idx),
                    ir_type: slot_ty,
                };
                non_param_vars.push(slot.clone());
                slots.push(slot);
            }
            storage.insert(local, LocalStorage::Slots(slots));
        }

        let return_slot_types = match storage.get(&mir::RETURN_PLACE) {
            Some(LocalStorage::Slots(slots)) => slots
                .iter()
                .map(|slot| slot.ir_type.clone())
                .collect::<Vec<_>>(),
            Some(LocalStorage::CheckedFused { .. }) => vec![uint64_type()],
            _ => Vec::new(),
        };
        let mut explicit_returns: Vec<puya_ir::models::IrType> = if is_main {
            if return_slot_types.len() == 1 {
                return_slot_types.clone()
            } else if return_slot_types.is_empty() {
                vec![uint64_type()]
            } else {
                return Err(LowerError::new(
                    body.span,
                    "entry point must return at most one AVM slot",
                ));
            }
        } else {
            let mut rets = return_slot_types;
            for mp in &mut_ref_params {
                if let Some(LocalStorage::Slots(slots)) = storage.get(mp) {
                    rets.extend(slots.iter().map(|slot| slot.ir_type.clone()));
                }
            }
            rets
        };
        if is_main && explicit_returns.len() != 1 {
            explicit_returns = vec![uint64_type()];
        }

        let param_loc = span_to_source_location(tcx, body.span);
        let mut parameters: Vec<Register> = Vec::with_capacity(param_slots.len());
        for slot in &param_slots {
            parameters.push(Register::new(
                slot.var.clone(),
                0,
                slot.ir_type.clone(),
                param_loc.clone(),
            ));
        }
        let inline = inline_hint(tcx.codegen_fn_attrs(instance.def_id()).inline);
        let mut fb = FunctionBuilder::new(
            sub_id,
            short_name,
            param_loc.clone(),
            parameters.clone(),
            explicit_returns,
            inline,
        );
        if let Some(entry) = fb.block_mut(0) {
            entry.source_location = param_loc;
        }
        let mut var_types: HashMap<String, puya_ir::models::IrType> = HashMap::new();
        let mut defs: HashMap<(usize, String), Register> = HashMap::new();
        for (idx, slot) in param_slots.iter().enumerate() {
            var_types.insert(slot.var.clone(), slot.ir_type.clone());
            defs.insert((0, slot.var.clone()), parameters[idx].clone());
        }
        for slot in &non_param_vars {
            var_types.insert(slot.var.clone(), slot.ir_type.clone());
        }

        let mut lowerer = Self {
            tcx,
            instance,
            typing_env,
            body,
            is_main,
            label_map,
            contract_traits,
            layouts,
            storage,
            panic_blocks,
            checked_info,
            mut_ref_params,
            reachable: HashSet::new(),
            var_types,
            defs,
            pending_phis: BTreeMap::new(),
            known_bounds: HashMap::new(),
            template_var_types: TemplateVarTypes::new(),
            fb,
        };
        lowerer.reachable = lowerer.compute_reachable_blocks();
        let reachable: Vec<MirBlock> = lowerer
            .body
            .basic_blocks
            .indices()
            .filter(|bb| lowerer.reachable.contains(bb))
            .collect();
        for bb in &reachable {
            let id = block_id_for_mir(*bb);
            if id == 0 {
                continue;
            }
            let bb_data = &lowerer.body.basic_blocks[*bb];
            let loc = span_to_source_location(tcx, bb_data.terminator.source_info.span);
            lowerer
                .fb
                .create_block_with_id(id, None, loc)
                .map_err(|message| LowerError::new(body.span, message))?;
        }
        // Pre-populate predecessor edges so SSA reads in blocks whose MIR predecessors
        // have higher block ids (e.g. loop backedges) do not hit the builder's
        // "entry block" fallback before those predecessor terminators are emitted.
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for bb in &reachable {
            for target in lowerer.terminator_lowering_targets(*bb) {
                if lowerer.reachable.contains(&target) {
                    edges.push((block_id_for_mir(target), block_id_for_mir(*bb)));
                }
            }
        }
        for (target, pred) in edges {
            lowerer
                .fb
                .add_predecessor(target, pred)
                .map_err(|message| LowerError::new(body.span, message))?;
        }
        Ok(lowerer)
    }

    fn terminator_lowering_targets(&self, bb: MirBlock) -> Vec<MirBlock> {
        if self.panic_blocks.contains(&bb) {
            return Vec::new();
        }
        let term = &self.body.basic_blocks[bb].terminator;
        match &term.kind {
            TerminatorKind::Goto { target, .. } | TerminatorKind::Drop { target, .. } => {
                vec![*target]
            }
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => {
                if self.checked_info.elided_asserts.contains(&bb) {
                    vec![*target]
                } else if let Some(const_bool) = eval_const_bool(
                    self.tcx,
                    self.instance,
                    self.typing_env,
                    cond,
                    term.source_info.span,
                ) {
                    if const_bool == *expected {
                        vec![*target]
                    } else {
                        Vec::new()
                    }
                } else {
                    vec![*target]
                }
            }
            TerminatorKind::SwitchInt { discr, targets } => {
                if let Some(target) = eval_const_switch_target(
                    self.tcx,
                    self.instance,
                    discr,
                    targets,
                    term.source_info.span,
                ) {
                    vec![target]
                } else {
                    let mut out = vec![targets.otherwise()];
                    for (_, target) in targets.iter() {
                        out.push(target);
                    }
                    out
                }
            }
            TerminatorKind::Call { func, target, .. } => {
                let mut enqueue = true;
                let func_ty = self.subst_ty(func.ty(self.body, self.tcx));
                if let ty::FnDef(callee_def_id, _) = func_ty.kind() {
                    if is_panicking_call(self.tcx, callee_def_id) {
                        enqueue = false;
                    } else if let Some(name) = attrs::intrinsic_name(self.tcx, callee_def_id)
                        && super::intrinsics::is_diverging_intrinsic(&name)
                    {
                        enqueue = false;
                    }
                }
                if enqueue && let Some(target) = target {
                    vec![*target]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    fn compute_reachable_blocks(&self) -> HashSet<MirBlock> {
        let mut reachable = HashSet::new();
        let mut queue: VecDeque<MirBlock> = VecDeque::new();
        queue.push_back(MirBlock::from_usize(0));
        while let Some(bb) = queue.pop_front() {
            if !reachable.insert(bb) {
                continue;
            }
            for target in self.terminator_lowering_targets(bb) {
                if !reachable.contains(&target) {
                    queue.push_back(target);
                }
            }
        }
        reachable
    }

    fn read_slot(
        &mut self,
        slot: &SlotRef,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Value> {
        let block = self
            .fb
            .current_block()
            .ok_or_else(|| LowerError::new(span, "no current block"))?;
        let reg = self.read_var_from(&slot.var, block, span, loc.clone())?;
        Ok(Value::register_at(&reg, loc))
    }

    fn write_slot(
        &mut self,
        slot: &SlotRef,
        value: Value,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let block = self
            .fb
            .current_block()
            .ok_or_else(|| LowerError::new(span, "no current block"))?;
        let reg = self.fb.allocator.fresh(
            slot.var.clone(),
            slot.ir_type.clone(),
            loc.clone(),
        );
        if let Some(bound) = scalar_upper_bound(&value.node, &self.known_bounds) {
            self.known_bounds.insert(reg.clone(), bound);
        }
        self.fb
            .emit_assignment(vec![reg.clone()], value, loc)
            .map_err(|message| LowerError::new(span, message))?;
        self.defs.insert((block, slot.var.clone()), reg);
        Ok(())
    }

    fn read_var_from(
        &mut self,
        name: &str,
        block: usize,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Register> {
        let key = (block, name.to_string());
        if let Some(register) = self.defs.get(&key) {
            return Ok(register.clone());
        }
        let ir_type = self
            .var_types
            .get(name)
            .cloned()
            .ok_or_else(|| LowerError::new(span, format!("unknown variable {name}")))?;
        let preds_empty = self
            .fb
            .block(block)
            .ok_or_else(|| LowerError::new(span, format!("unknown block {block}")))?
            .predecessors
            .is_empty();
        if preds_empty {
            let default = default_value(&ir_type, loc.clone());
            let reg = self.fb.allocator.fresh(name.to_string(), ir_type, loc.clone());
            self.fb
                .block_mut(block)
                .ok_or_else(|| LowerError::new(span, format!("unknown block {block}")))?
                .ops
                .push(IrNode::new(
                    loc,
                    IrNodeKind::Assignment {
                        targets: vec![reg.clone()],
                        source: Box::new(default.into_node()),
                    },
                ));
            self.defs.insert(key, reg.clone());
            return Ok(reg);
        }
        let phi_reg = self
            .fb
            .allocator
            .fresh(name.to_string(), ir_type, loc.clone());
        self.fb
            .block_mut(block)
            .ok_or_else(|| LowerError::new(span, format!("unknown block {block}")))?
            .phis
            .push(Phi {
                register: phi_reg.clone(),
                args: Vec::new(),
                source_location: loc,
            });
        self.defs.insert(key.clone(), phi_reg.clone());
        self.pending_phis.insert(key, phi_reg.clone());
        Ok(phi_reg)
    }

    fn resolve_pending_phis(&mut self) -> LowerResult<()> {
        let span = self.body.span;
        let mut resolved_count = 0usize;
        while let Some((key, phi_reg)) = self
            .pending_phis
            .iter()
            .next()
            .map(|(key, reg)| (key.clone(), reg.clone()))
        {
            let (block, name) = key.clone();
            self.pending_phis.remove(&key);
            resolved_count += 1;
            if resolved_count > 1_000_000 {
                return Err(LowerError::new(
                    span,
                    "Puya SSA phi resolution did not converge",
                ));
            }
            let preds = self
                .fb
                .block(block)
                .ok_or_else(|| LowerError::new(span, format!("unknown block {block}")))?
                .predecessors
                .clone();
            let mut args = Vec::with_capacity(preds.len());
            for pred in preds {
                let value = self.read_var_from(&name, pred, span, None)?;
                args.push(PhiArgument {
                    value,
                    through: pred,
                    source_location: None,
                });
            }
            let block_ref = self
                .fb
                .block_mut(block)
                .ok_or_else(|| LowerError::new(span, format!("unknown block {block}")))?;
            let phi = block_ref
                .phis
                .iter_mut()
                .find(|phi| phi.register == phi_reg)
                .ok_or_else(|| LowerError::new(span, "missing pending phi in block"))?;
            phi.args = args;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_avm_value(
        &mut self,
        op: AVMOp,
        immediates: Vec<IntrinsicImmediate>,
        args: Vec<Value>,
        result_types: Option<Vec<puya_ir::models::IrType>>,
        error_message: Option<String>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Value> {
        self.fb
            .emit_intrinsic(op, immediates, args, result_types, error_message, loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_assert(
        &mut self,
        condition: Value,
        message: Option<String>,
        explicit: bool,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        self.fb
            .emit_assert(condition, message, explicit, loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_goto(
        &mut self,
        target: MirBlock,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        self.fb
            .emit_goto(block_id_for_mir(target), loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_fail(
        &mut self,
        message: Option<String>,
        explicit: bool,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        self.fb
            .emit_fail(message, explicit, loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_conditional_branch(
        &mut self,
        condition: Value,
        non_zero: MirBlock,
        zero: MirBlock,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        self.fb
            .emit_conditional_branch(
                condition,
                block_id_for_mir(non_zero),
                block_id_for_mir(zero),
                loc,
            )
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_switch(
        &mut self,
        value: Value,
        cases: Vec<(Value, MirBlock)>,
        default: MirBlock,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let cases = cases
            .into_iter()
            .map(|(case, target)| (case, block_id_for_mir(target)))
            .collect();
        self.fb
            .emit_switch(value, cases, block_id_for_mir(default), loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn emit_goto_nth(
        &mut self,
        value: Value,
        blocks: Vec<MirBlock>,
        default: MirBlock,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let blocks = blocks.into_iter().map(block_id_for_mir).collect();
        self.fb
            .emit_goto_nth(value, blocks, block_id_for_mir(default), loc)
            .map_err(|message| LowerError::new(span, message))
    }

    fn materialize_value(
        &mut self,
        value: Value,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Value> {
        if matches!(
            value.node.kind,
            IrNodeKind::Register(_)
                | IrNodeKind::UInt64Constant { .. }
                | IrNodeKind::BigUIntConstant { .. }
                | IrNodeKind::BytesConstant { .. }
                | IrNodeKind::AddressConstant { .. }
                | IrNodeKind::MethodConstant { .. }
                | IrNodeKind::TemplateVar { .. }
                | IrNodeKind::SlotConstant { .. }
                | IrNodeKind::ITxnConstant { .. }
        ) {
            return Ok(value);
        }
        let ir_type = value.ir_type().cloned().unwrap_or_else(uint64_type);
        let reg = self
            .fb
            .allocator
            .fresh("tmp_val", ir_type, loc.clone());
        if let Some(bound) = scalar_upper_bound(&value.node, &self.known_bounds) {
            self.known_bounds.insert(reg.clone(), bound);
        }
        self.fb
            .assign(reg.clone(), value, loc.clone())
            .map_err(|message| LowerError::new(span, message))?;
        Ok(Value::register_at(&reg, loc))
    }

    /// Resolves a MIR `Place` (including borrow alias chains, SROA fields, enum downcasts,
    /// and packed-struct field offsets) into a concrete [`ResolvedPlace`].
    fn resolve_place(
        &self,
        place: &Place<'tcx>,
        span: Span,
    ) -> LowerResult<ResolvedPlace<'tcx>> {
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
                    cur_local = target.local;
                    projs = target.projection.iter().collect();
                    continue;
                }
            }
            break;
        }

        let Some(storage) = self.storage.get(&cur_local) else {
            return Err(LowerError::new(
                span,
                "place references a local without AVM storage",
            ));
        };
        match storage {
            LocalStorage::Zst => Ok(ResolvedPlace::Zst),
            LocalStorage::Elided => Ok(ResolvedPlace::Elided),
            LocalStorage::CheckedFused { slot, .. } => match projs.as_slice() {
                    [] => Ok(ResolvedPlace::CheckedFusedValue(slot.clone())),
                    [PlaceElem::Field(f, _)] if f.as_usize() == 0 => {
                        Ok(ResolvedPlace::CheckedFusedValue(slot.clone()))
                    }
                    [PlaceElem::Field(f, _)] if f.as_usize() == 1 => {
                        Ok(ResolvedPlace::CheckedFusedOverflow)
                    }
                    _ => Err(LowerError::new(
                        span,
                        "unexpected projection on checked arithmetic tuple",
                    )),
                },
            LocalStorage::BorrowAlias(_) => Err(LowerError::new(
                span,
                "cyclic or unresolved borrow alias on place",
            )),
            LocalStorage::Slots(base_slots) => {
                let mut cur_layout = self.layouts[&cur_local].clone();
                let mut cur_slots = base_slots.clone();
                let mut active_variant: Option<VariantIdx> = None;
                let mut packed_state: Option<(
                    SlotRef,
                    u64,
                    u64,
                    PackedFieldKind,
                    Ty<'tcx>,
                    AvmLayout<'tcx>,
                )> = None;

                for elem in projs {
                    if let Some((
                        container_slot,
                        acc_offset,
                        _,
                        _,
                        _,
                        cur_packed_layout,
                    )) = packed_state.clone()
                    {
                        match elem {
                            PlaceElem::Field(field_idx, _) => {
                                if let AvmLayout::PackedStruct { fields, .. } = &cur_packed_layout
                                {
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
                                return Err(LowerError::new(
                                    span,
                                    "unsupported nested projection inside packed struct",
                                ));
                            }
                            _ => {
                                return Err(LowerError::new(
                                    span,
                                    "unsupported projection on packed field",
                                ));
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
                                    cur_slots = cur_slots
                                        [f.slot_offset..f.slot_offset + f.slot_count]
                                        .to_vec();
                                    cur_layout = f.layout.clone();
                                }
                                AvmLayout::Enum { variants, .. } => {
                                    let vidx =
                                        active_variant.unwrap_or(VariantIdx::ZERO).as_usize();
                                    let f = &variants[vidx][f_idx];
                                    if f.slot_count == 0 {
                                        return Ok(ResolvedPlace::Zst);
                                    }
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
                                        cur_slots[0].clone(),
                                        pf.offset,
                                        pf.len,
                                        pf.kind.clone(),
                                        pf.ty,
                                        next_layout,
                                    ));
                                }
                                AvmLayout::ScalarUint | AvmLayout::ScalarBytes => {
                                    // Transparent 1-field newtype (e.g. `AppId.0`).
                                }
                                AvmLayout::Zst => return Ok(ResolvedPlace::Zst),
                                other => {
                                    return Err(LowerError::new(
                                        span,
                                        format!(
                                            "unsupported field projection on layout `{other:?}`"
                                        ),
                                    ));
                                }
                            }
                        }
                        PlaceElem::Index(idx_local) => {
                            if matches!(cur_layout, AvmLayout::ScalarBytes)
                                && cur_slots.len() == 1
                            {
                                return Ok(ResolvedPlace::ByteIndex {
                                    container_slot: cur_slots[0].clone(),
                                    index: ByteIndexKind::Local(idx_local),
                                });
                            }
                            return Err(LowerError::new(
                                span,
                                "unsupported dynamic index projection in AVM backend",
                            ));
                        }
                        PlaceElem::ConstantIndex {
                            offset, from_end, ..
                        } => {
                            if matches!(cur_layout, AvmLayout::ScalarBytes)
                                && cur_slots.len() == 1
                                && !from_end
                            {
                                return Ok(ResolvedPlace::ByteIndex {
                                    container_slot: cur_slots[0].clone(),
                                    index: ByteIndexKind::Const(offset),
                                });
                            }
                            if let AvmLayout::SroaAggregate { fields, .. } = &cur_layout {
                                let idx = if from_end {
                                    fields
                                        .len()
                                        .checked_sub(offset as usize)
                                        .ok_or_else(|| {
                                            LowerError::new(
                                                span,
                                                "constant index projection out of bounds",
                                            )
                                        })?
                                } else {
                                    offset as usize
                                };
                                let f = fields.get(idx).ok_or_else(|| {
                                    LowerError::new(
                                        span,
                                        "constant index projection out of bounds",
                                    )
                                })?;
                                if f.slot_count == 0 {
                                    return Ok(ResolvedPlace::Zst);
                                }
                                cur_slots = cur_slots
                                    [f.slot_offset..f.slot_offset + f.slot_count]
                                    .to_vec();
                                cur_layout = f.layout.clone();
                                continue;
                            }
                            return Err(LowerError::new(
                                span,
                                "unsupported constant index projection in AVM backend",
                            ));
                        }
                        PlaceElem::Subslice { from, to, from_end } => {
                            if let AvmLayout::SroaAggregate { fields, .. } = &cur_layout {
                                let start = from as usize;
                                let end = if from_end {
                                    fields
                                        .len()
                                        .checked_sub(to as usize)
                                        .ok_or_else(|| {
                                            LowerError::new(
                                                span,
                                                "subslice projection out of bounds",
                                            )
                                        })?
                                } else {
                                    to as usize
                                };
                                if start >= end {
                                    return Ok(ResolvedPlace::Zst);
                                }
                                let sub_fields = fields.get(start..end).ok_or_else(|| {
                                    LowerError::new(span, "subslice projection out of bounds")
                                })?;
                                let first_slot = sub_fields[0].slot_offset;
                                let last = sub_fields.last().unwrap();
                                let total_slots =
                                    (last.slot_offset + last.slot_count) - first_slot;
                                if total_slots == 0 {
                                    return Ok(ResolvedPlace::Zst);
                                }
                                let rebased: Vec<SroaField<'tcx>> = sub_fields
                                    .iter()
                                    .cloned()
                                    .map(|mut sf| {
                                        sf.slot_offset -= first_slot;
                                        sf
                                    })
                                    .collect();
                                cur_slots =
                                    cur_slots[first_slot..first_slot + total_slots].to_vec();
                                cur_layout = AvmLayout::SroaAggregate {
                                    fields: rebased,
                                    total_slots,
                                };
                                continue;
                            }
                            return Err(LowerError::new(
                                span,
                                "unsupported subslice projection in AVM backend",
                            ));
                        }
                        other => {
                            return Err(LowerError::new(
                                span,
                                format!("unsupported place projection `{other:?}` in AVM backend"),
                            ));
                        }
                    }
                }

                if let Some((container_slot, byte_offset, byte_len, kind, field_ty, _)) =
                    packed_state
                {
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
        }
    }

    fn read_resolved(
        &mut self,
        resolved: &ResolvedPlace<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Vec<Value>> {
        match resolved {
            ResolvedPlace::Zst | ResolvedPlace::Elided => Ok(Vec::new()),
            ResolvedPlace::CheckedFusedOverflow => Ok(vec![uint64_constant(0, loc)]),
            ResolvedPlace::CheckedFusedValue(slot) => {
                Ok(vec![self.read_slot(slot, span, loc)?])
            }
            ResolvedPlace::Slots { slots, .. } => {
                let mut values = Vec::with_capacity(slots.len());
                for slot in slots {
                    values.push(self.read_slot(slot, span, loc.clone())?);
                }
                Ok(values)
            }
            ResolvedPlace::PackedField {
                container_slot,
                byte_offset,
                byte_len,
                kind,
                ..
            } => {
                let container = self.read_slot(container_slot, span, loc.clone())?;
                let value = match kind {
                    PackedFieldKind::U64 => {
                        let offset = uint64_constant(*byte_offset, loc.clone());
                        self.emit_avm_value(
                            AVMOp::ExtractUint64,
                            vec![],
                            vec![container, offset],
                            Some(vec![uint64_type()]),
                            None,
                            span,
                            loc,
                        )?
                    }
                    PackedFieldKind::U32 => {
                        let offset = uint64_constant(*byte_offset, loc.clone());
                        self.emit_avm_value(
                            AVMOp::ExtractUint32,
                            vec![],
                            vec![container, offset],
                            Some(vec![uint64_type()]),
                            None,
                            span,
                            loc,
                        )?
                    }
                    PackedFieldKind::U16 => {
                        let offset = uint64_constant(*byte_offset, loc.clone());
                        self.emit_avm_value(
                            AVMOp::ExtractUint16,
                            vec![],
                            vec![container, offset],
                            Some(vec![uint64_type()]),
                            None,
                            span,
                            loc,
                        )?
                    }
                    PackedFieldKind::U8 => {
                        let offset = uint64_constant(*byte_offset, loc.clone());
                        self.emit_avm_value(
                            AVMOp::Getbyte,
                            vec![],
                            vec![container, offset],
                            Some(vec![uint64_type()]),
                            None,
                            span,
                            loc,
                        )?
                    }
                    PackedFieldKind::Bool => {
                        let offset = uint64_constant(*byte_offset, loc.clone());
                        let byte = self.emit_avm_value(
                            AVMOp::Getbyte,
                            vec![],
                            vec![container, offset],
                            Some(vec![uint64_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        self.emit_avm_value(
                            AVMOp::Neq,
                            vec![],
                            vec![byte, uint64_constant(0, loc.clone())],
                            Some(vec![bool_type()]),
                            None,
                            span,
                            loc,
                        )?
                    }
                    PackedFieldKind::FixedBytes => {
                        if *byte_offset <= u64::from(u8::MAX) && *byte_len <= u64::from(u8::MAX) {
                            self.emit_avm_value(
                                AVMOp::Extract,
                                vec![
                                    IntrinsicImmediate::Int(*byte_offset as i128),
                                    IntrinsicImmediate::Int(*byte_len as i128),
                                ],
                                vec![container],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc,
                            )?
                        } else {
                            self.emit_avm_value(
                                AVMOp::Extract3,
                                vec![],
                                vec![
                                    container,
                                    uint64_constant(*byte_offset, loc.clone()),
                                    uint64_constant(*byte_len, loc.clone()),
                                ],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc,
                            )?
                        }
                    }
                };
                Ok(vec![value])
            }
            ResolvedPlace::ByteIndex {
                container_slot,
                index,
            } => {
                let container = self.read_slot(container_slot, span, loc.clone())?;
                let idx_value = match index {
                    ByteIndexKind::Const(idx) => uint64_constant(*idx, loc.clone()),
                    ByteIndexKind::Local(local) => {
                        let slot = match self.storage.get(local) {
                            Some(LocalStorage::Slots(slots)) if !slots.is_empty() => {
                                slots[0].clone()
                            }
                            _ => {
                                return Err(LowerError::new(
                                    span,
                                    "byte index local has no AVM slot",
                                ));
                            }
                        };
                        self.read_slot(&slot, span, loc.clone())?
                    }
                };
                let value = self.emit_avm_value(
                    AVMOp::Getbyte,
                    vec![],
                    vec![container, idx_value],
                    Some(vec![uint64_type()]),
                    None,
                    span,
                    loc,
                )?;
                Ok(vec![value])
            }
        }
    }

    fn write_resolved(
        &mut self,
        resolved: &ResolvedPlace<'tcx>,
        values: Vec<Value>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        match resolved {
            ResolvedPlace::Zst
            | ResolvedPlace::Elided
            | ResolvedPlace::CheckedFusedOverflow => Ok(()),
            ResolvedPlace::CheckedFusedValue(slot) => {
                let value = values.into_iter().next().ok_or_else(|| {
                    LowerError::new(span, "missing value for checked arithmetic result")
                })?;
                self.write_slot(slot, value, span, loc)
            }
            ResolvedPlace::Slots { slots, .. } => {
                if values.len() != slots.len() {
                    return Err(LowerError::new(
                        span,
                        format!(
                            "value/slot count mismatch writing resolved place: {} vs {}",
                            values.len(),
                            slots.len()
                        ),
                    ));
                }
                for (slot, value) in slots.iter().zip(values) {
                    self.write_slot(slot, value, span, loc.clone())?;
                }
                Ok(())
            }
            ResolvedPlace::PackedField {
                container_slot,
                byte_offset,
                kind,
                ..
            } => {
                let value = values.into_iter().next().ok_or_else(|| {
                    LowerError::new(span, "missing value for packed field write")
                })?;
                let container = self.read_slot(container_slot, span, loc.clone())?;
                let offset = uint64_constant(*byte_offset, loc.clone());
                let (updated, use_setbyte) = match kind {
                    PackedFieldKind::U8 | PackedFieldKind::Bool => {
                        let updated = self.emit_avm_value(
                            AVMOp::Setbyte,
                            vec![],
                            vec![container, offset, value],
                            Some(vec![bytes_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        (updated, true)
                    }
                    PackedFieldKind::U16 | PackedFieldKind::U32 | PackedFieldKind::U64 => {
                        let itob = self.emit_avm_value(
                            AVMOp::Itob,
                            vec![],
                            vec![value],
                            Some(vec![bytes_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        let replacement = match kind {
                            PackedFieldKind::U16 => self.emit_avm_value(
                                AVMOp::Extract,
                                vec![
                                    IntrinsicImmediate::Int(6),
                                    IntrinsicImmediate::Int(2),
                                ],
                                vec![itob],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?,
                            PackedFieldKind::U32 => self.emit_avm_value(
                                AVMOp::Extract,
                                vec![
                                    IntrinsicImmediate::Int(4),
                                    IntrinsicImmediate::Int(4),
                                ],
                                vec![itob],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?,
                            _ => itob,
                        };
                        let updated = self.emit_avm_value(
                            AVMOp::Replace3,
                            vec![],
                            vec![container, offset, replacement],
                            Some(vec![bytes_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        (updated, false)
                    }
                    PackedFieldKind::FixedBytes => {
                        let updated = self.emit_avm_value(
                            AVMOp::Replace3,
                            vec![],
                            vec![container, offset, value],
                            Some(vec![bytes_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        (updated, false)
                    }
                };
                let _ = use_setbyte;
                self.write_slot(container_slot, updated, span, loc)
            }
            ResolvedPlace::ByteIndex {
                container_slot,
                index,
            } => {
                let value = values.into_iter().next().ok_or_else(|| {
                    LowerError::new(span, "missing value for byte index write")
                })?;
                let container = self.read_slot(container_slot, span, loc.clone())?;
                let idx_value = match index {
                    ByteIndexKind::Const(idx) => uint64_constant(*idx, loc.clone()),
                    ByteIndexKind::Local(local) => {
                        let slot = match self.storage.get(local) {
                            Some(LocalStorage::Slots(slots)) if !slots.is_empty() => {
                                slots[0].clone()
                            }
                            _ => {
                                return Err(LowerError::new(
                                    span,
                                    "byte index local has no AVM slot",
                                ));
                            }
                        };
                        self.read_slot(&slot, span, loc.clone())?
                    }
                };
                let updated = self.emit_avm_value(
                    AVMOp::Setbyte,
                    vec![],
                    vec![container, idx_value, value],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc.clone(),
                )?;
                self.write_slot(container_slot, updated, span, loc)
            }
        }
    }

    fn encode_packed_field(
        &mut self,
        kind: &PackedFieldKind,
        value: Value,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Value> {
        match kind {
            PackedFieldKind::U64 => self.emit_avm_value(
                AVMOp::Itob,
                vec![],
                vec![value],
                Some(vec![bytes_type()]),
                None,
                span,
                loc,
            ),
            PackedFieldKind::U32 => {
                let itob = self.emit_avm_value(
                    AVMOp::Itob,
                    vec![],
                    vec![value],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc.clone(),
                )?;
                self.emit_avm_value(
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(4), IntrinsicImmediate::Int(4)],
                    vec![itob],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc,
                )
            }
            PackedFieldKind::U16 => {
                let itob = self.emit_avm_value(
                    AVMOp::Itob,
                    vec![],
                    vec![value],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc.clone(),
                )?;
                self.emit_avm_value(
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(6), IntrinsicImmediate::Int(2)],
                    vec![itob],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc,
                )
            }
            PackedFieldKind::U8 | PackedFieldKind::Bool => {
                let itob = self.emit_avm_value(
                    AVMOp::Itob,
                    vec![],
                    vec![value],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc.clone(),
                )?;
                self.emit_avm_value(
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(7), IntrinsicImmediate::Int(1)],
                    vec![itob],
                    Some(vec![bytes_type()]),
                    None,
                    span,
                    loc,
                )
            }
            PackedFieldKind::FixedBytes => Ok(value),
        }
    }

    fn lower_operand(
        &mut self,
        operand: &Operand<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Vec<Value>> {
        match operand {
            Operand::Copy(place) | Operand::Move(place) => {
                let resolved = self.resolve_place(place, span)?;
                self.read_resolved(&resolved, span, loc)
            }
            Operand::Constant(constant) => self.lower_constant(constant, span, loc),
            Operand::RuntimeChecks(checks) => Ok(vec![uint64_constant(
                u64::from(checks.value(self.tcx.sess)),
                loc,
            )]),
        }
    }

    fn lower_operand_single(
        &mut self,
        operand: &Operand<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Value> {
        let mut values = self.lower_operand(operand, span, loc)?;
        if values.len() != 1 {
            return Err(LowerError::new(
                span,
                "expected a single AVM value operand",
            ));
        }
        Ok(values.remove(0))
    }

    fn lower_constant(
        &mut self,
        constant: &mir::ConstOperand<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Vec<Value>> {
        let c = self.instance.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            self.typing_env,
            ty::EarlyBinder::bind(self.tcx, constant.const_),
        );
        let const_ty = self.subst_ty(constant.const_.ty());
        let val = match c {
            Const::Val(cv, _) => cv,
            Const::Unevaluated(uv, _) => {
                match self
                    .tcx
                    .const_eval_resolve(self.typing_env, uv, span)
                {
                    Ok(cv) => cv,
                    Err(_) => {
                        return Err(LowerError::new(
                            span,
                            "failed to evaluate constant in AVM backend",
                        ));
                    }
                }
            }
            Const::Ty(_, ct) => {
                if let Some(vt) = ct.try_to_value() {
                    if let Some(leaf) = vt.try_to_leaf() {
                        ConstValue::Scalar(Scalar::Int(leaf))
                    } else if let Some(raw) = vt.try_to_raw_bytes(self.tcx) {
                        return Ok(vec![bytes_constant(
                            raw.to_vec(),
                            AvmBytesEncoding::Base16,
                            loc,
                        )]);
                    } else {
                        self.tcx.valtree_to_const_val(vt)
                    }
                } else {
                    return Err(LowerError::new(
                        span,
                        "uninstantiated type constant in AVM backend",
                    ));
                }
            }
        };
        self.const_values(val, const_ty, span, loc)
    }

    fn const_values(
        &self,
        val: ConstValue,
        ty: Ty<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<Vec<Value>> {
        match val {
            ConstValue::ZeroSized => Ok(Vec::new()),
            ConstValue::Slice { alloc_id, meta } => {
                let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id) else {
                    return Err(LowerError::new(
                        span,
                        "non-memory slice constant is not supported on AVM",
                    ));
                };
                let bytes = mem
                    .inner()
                    .inspect_with_uninit_and_ptr_outside_interpreter(0..meta as usize)
                    .to_vec();
                Ok(vec![bytes_constant(bytes, AvmBytesEncoding::Base16, loc)])
            }
            ConstValue::Scalar(Scalar::Int(int)) => {
                let size = int.size().bytes() as usize;
                let bits = int.to_bits(int.size());
                let v = u64::try_from(bits).map_err(|_| {
                    LowerError::new(span, "integer constant exceeds u64 in AVM backend")
                })?;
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
                    if let Some(values) = self.emit_scalar_bytes_layout(
                        &le[..size.min(8)],
                        0,
                        &avm_layout,
                        rustc_layout,
                        loc.clone(),
                    ) {
                        return Ok(values);
                    }
                }
                if ty.is_bool() {
                    Ok(vec![bool_constant(v != 0, loc)])
                } else {
                    Ok(vec![uint64_constant(v, loc)])
                }
            }
            ConstValue::Scalar(Scalar::Ptr(ptr, _)) => {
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
                            .inspect_with_uninit_and_ptr_outside_interpreter(
                                start..start + n as usize,
                            )
                            .to_vec();
                        return Ok(vec![bytes_constant(
                            bytes,
                            AvmBytesEncoding::Base16,
                            loc,
                        )]);
                    }
                    if let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id)
                        && let Ok(avm_layout) = compute_layout(self.tcx, inner)
                        && let Ok(inner_layout) =
                            self.tcx.layout_of(self.typing_env.as_query_input(inner))
                        && let Some(values) = self.emit_indirect_layout(
                            mem.inner(),
                            offset.bytes() as usize,
                            &avm_layout,
                            inner_layout,
                            loc.clone(),
                        )
                    {
                        return Ok(values);
                    }
                }
                Err(LowerError::new(
                    span,
                    "pointer constant is not supported on AVM",
                ))
            }
            ConstValue::Indirect { alloc_id, offset } => {
                let GlobalAlloc::Memory(mem) = self.tcx.global_alloc(alloc_id) else {
                    return Err(LowerError::new(
                        span,
                        "unsupported indirect constant in AVM backend",
                    ));
                };
                if let ty::Array(elem, len_const) = ty.kind()
                    && matches!(elem.kind(), ty::Uint(UintTy::U8))
                    && let Some(n) = len_const.try_to_target_usize(self.tcx)
                {
                    let start = offset.bytes() as usize;
                    let bytes = mem
                        .inner()
                        .inspect_with_uninit_and_ptr_outside_interpreter(
                            start..start + n as usize,
                        )
                        .to_vec();
                    return Ok(vec![bytes_constant(bytes, AvmBytesEncoding::Base16, loc)]);
                }
                if let Ok(avm_layout) = compute_layout(self.tcx, ty)
                    && let Ok(rustc_layout) =
                        self.tcx.layout_of(self.typing_env.as_query_input(ty))
                    && let Some(values) = self.emit_indirect_layout(
                        mem.inner(),
                        offset.bytes() as usize,
                        &avm_layout,
                        rustc_layout,
                        loc.clone(),
                    )
                {
                    return Ok(values);
                }
                Err(LowerError::new(
                    span,
                    "unsupported indirect constant value in AVM backend",
                ))
            }
        }
    }

    /// Decodes a `ConstValue::Scalar(Scalar::Int)` byte slice into the exact AVM stack slots
    /// required by `avm_layout` (handles niche-encoded enums like `Option<Ordering>` /
    /// `Option<bool>` and small multi-field SROA structs/tuples packed into a single scalar).
    fn emit_scalar_bytes_layout(
        &self,
        raw_all: &[u8],
        base_offset: usize,
        avm_layout: &AvmLayout<'tcx>,
        rustc_layout: rustc_abi::TyAndLayout<'tcx, Ty<'tcx>>,
        loc: Option<SourceLocation>,
    ) -> Option<Vec<Value>> {
        match avm_layout {
            AvmLayout::Zst => Some(Vec::new()),
            AvmLayout::ScalarUint => {
                let size = rustc_layout.size.bytes() as usize;
                if size > 8 || base_offset + size > raw_all.len() {
                    return None;
                }
                let mut buf = [0u8; 8];
                buf[..size].copy_from_slice(&raw_all[base_offset..base_offset + size]);
                let value = u64::from_le_bytes(buf);
                if rustc_layout.ty.is_bool() {
                    Some(vec![bool_constant(value != 0, loc)])
                } else {
                    Some(vec![uint64_constant(value, loc)])
                }
            }
            AvmLayout::ScalarBytes => {
                let size = rustc_layout.size.bytes() as usize;
                if base_offset + size > raw_all.len() {
                    return None;
                }
                Some(vec![bytes_constant(
                    raw_all[base_offset..base_offset + size].to_vec(),
                    AvmBytesEncoding::Base16,
                    loc,
                )])
            }
            AvmLayout::SroaAggregate { fields, .. } => {
                let mut out = Vec::new();
                for (i, f) in fields.iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = rustc_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return None;
                    };
                    let vals = self.emit_scalar_bytes_layout(
                        raw_all,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        loc.clone(),
                    )?;
                    out.extend(vals);
                }
                Some(out)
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
                            return None;
                        }
                        let mut buf = [0u8; 8];
                        buf[..tag_size].copy_from_slice(
                            &raw_all[base_offset + tag_off..base_offset + tag_off + tag_size],
                        );
                        let raw_tag = u64::from_le_bytes(buf);
                        match tag_encoding {
                            rustc_abi::TagEncoding::Direct => {
                                let pos = discriminants.iter().position(|&d| d == raw_tag)?;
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
                    rustc_abi::Variants::Empty => return None,
                };

                let v_idx = active_vidx.as_usize();
                let discr = *discriminants.get(v_idx)?;
                let mut out = vec![uint64_constant(discr, loc.clone())];
                let layout_cx =
                    rustc_middle::ty::layout::LayoutCx::new(self.tcx, self.typing_env);
                let var_layout = rustc_layout.for_variant(&layout_cx, active_vidx);
                let mut emitted_payload = 0usize;
                for (i, f) in variants[v_idx].iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = var_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return None;
                    };
                    let vals = self.emit_scalar_bytes_layout(
                        raw_all,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        loc.clone(),
                    )?;
                    out.extend(vals);
                    emitted_payload += f.slot_count;
                }
                while 1 + emitted_payload < *total_slots {
                    out.push(uint64_constant(0, loc.clone()));
                    emitted_payload += 1;
                }
                Some(out)
            }
            _ => None,
        }
    }

    fn emit_indirect_layout(
        &self,
        alloc: &rustc_middle::mir::interpret::Allocation,
        base_offset: usize,
        avm_layout: &AvmLayout<'tcx>,
        rustc_layout: rustc_abi::TyAndLayout<'tcx, Ty<'tcx>>,
        loc: Option<SourceLocation>,
    ) -> Option<Vec<Value>> {
        match avm_layout {
            AvmLayout::Zst => Some(Vec::new()),
            AvmLayout::ScalarUint => {
                let size = rustc_layout.size.bytes() as usize;
                if size > 8 {
                    return None;
                }
                let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                    base_offset..base_offset + size,
                );
                let mut buf = [0u8; 8];
                buf[..size].copy_from_slice(raw);
                let value = u64::from_le_bytes(buf);
                if rustc_layout.ty.is_bool() {
                    Some(vec![bool_constant(value != 0, loc)])
                } else {
                    Some(vec![uint64_constant(value, loc)])
                }
            }
            AvmLayout::ScalarBytes => {
                let size = rustc_layout.size.bytes() as usize;
                if let ty::Ref(_, inner, _) = rustc_layout.ty.kind() {
                    let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                        base_offset..base_offset + size,
                    );
                    match inner.kind() {
                        ty::Str => {
                            if size != 16 {
                                return None;
                            }
                            let ptr_off =
                                u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let len = u64::from_le_bytes(raw[8..16].try_into().unwrap()) as usize;
                            if len == 0 {
                                return Some(vec![bytes_constant(
                                    Vec::new(),
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            let prov = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))?;
                            if let GlobalAlloc::Memory(target) =
                                self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + len,
                                    )
                                    .to_vec();
                                return Some(vec![bytes_constant(
                                    bytes,
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            return None;
                        }
                        ty::Slice(elem) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
                            if size != 16 {
                                return None;
                            }
                            let ptr_off =
                                u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let len = u64::from_le_bytes(raw[8..16].try_into().unwrap()) as usize;
                            if len == 0 {
                                return Some(vec![bytes_constant(
                                    Vec::new(),
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            let prov = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))?;
                            if let GlobalAlloc::Memory(target) =
                                self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + len,
                                    )
                                    .to_vec();
                                return Some(vec![bytes_constant(
                                    bytes,
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            return None;
                        }
                        ty::Array(elem, len_const)
                            if matches!(elem.kind(), ty::Uint(UintTy::U8)) =>
                        {
                            let n = len_const.try_to_target_usize(self.tcx)? as usize;
                            if n == 0 {
                                return Some(vec![bytes_constant(
                                    Vec::new(),
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            if size != 8 {
                                return None;
                            }
                            let ptr_off =
                                u64::from_le_bytes(raw[0..8].try_into().unwrap()) as usize;
                            let prov = alloc
                                .provenance()
                                .get_ptr(rustc_abi::Size::from_bytes(base_offset as u64))?;
                            if let GlobalAlloc::Memory(target) =
                                self.tcx.global_alloc(prov.alloc_id())
                            {
                                let bytes = target
                                    .inner()
                                    .inspect_with_uninit_and_ptr_outside_interpreter(
                                        ptr_off..ptr_off + n,
                                    )
                                    .to_vec();
                                return Some(vec![bytes_constant(
                                    bytes,
                                    AvmBytesEncoding::Base16,
                                    loc,
                                )]);
                            }
                            return None;
                        }
                        _ => return None,
                    }
                }
                let raw = alloc
                    .inspect_with_uninit_and_ptr_outside_interpreter(
                        base_offset..base_offset + size,
                    )
                    .to_vec();
                Some(vec![bytes_constant(raw, AvmBytesEncoding::Base16, loc)])
            }
            AvmLayout::PackedStruct { fields, .. } => {
                let mut packed = Vec::new();
                if !self.read_indirect_packed(
                    alloc,
                    base_offset,
                    fields,
                    rustc_layout,
                    &mut packed,
                ) {
                    return None;
                }
                Some(vec![bytes_constant(
                    packed,
                    AvmBytesEncoding::Base16,
                    loc,
                )])
            }
            AvmLayout::SroaAggregate { fields, .. } => {
                let mut out = Vec::new();
                for (i, f) in fields.iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = rustc_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return None;
                    };
                    let vals = self.emit_indirect_layout(
                        alloc,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        loc.clone(),
                    )?;
                    out.extend(vals);
                }
                Some(out)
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
                            return None;
                        }
                        let raw = alloc.inspect_with_uninit_and_ptr_outside_interpreter(
                            base_offset + tag_off..base_offset + tag_off + tag_size,
                        );
                        let mut buf = [0u8; 8];
                        buf[..tag_size].copy_from_slice(raw);
                        let raw_tag = u64::from_le_bytes(buf);
                        match tag_encoding {
                            rustc_abi::TagEncoding::Direct => {
                                let pos = discriminants.iter().position(|&d| d == raw_tag)?;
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
                    rustc_abi::Variants::Empty => return None,
                };

                let v_idx = active_vidx.as_usize();
                let discr = *discriminants.get(v_idx)?;
                let mut out = vec![uint64_constant(discr, loc.clone())];
                let layout_cx =
                    rustc_middle::ty::layout::LayoutCx::new(self.tcx, self.typing_env);
                let variant_layout = rustc_layout.for_variant(&layout_cx, active_vidx);
                let mut emitted_payload = 0usize;
                for (i, f) in variants[v_idx].iter().enumerate() {
                    if f.slot_count == 0 {
                        continue;
                    }
                    let f_off = variant_layout.fields.offset(i).bytes() as usize;
                    let Ok(f_rustc) = self.tcx.layout_of(self.typing_env.as_query_input(f.ty))
                    else {
                        return None;
                    };
                    let vals = self.emit_indirect_layout(
                        alloc,
                        base_offset + f_off,
                        &f.layout,
                        f_rustc,
                        loc.clone(),
                    )?;
                    out.extend(vals);
                    emitted_payload += f.slot_count;
                }
                let max_payload = total_slots.saturating_sub(1);
                for _ in emitted_payload..max_payload {
                    out.push(uint64_constant(0, loc.clone()));
                }
                Some(out)
            }
            _ => None,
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

    fn lower_assign(
        &mut self,
        place: &Place<'tcx>,
        rvalue: &Rvalue<'tcx>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        if place.projection.is_empty()
            && matches!(self.storage.get(&place.local), Some(LocalStorage::BorrowAlias(_)))
        {
            return Ok(());
        }

        let dest = self.resolve_place(place, span)?;
        if matches!(dest, ResolvedPlace::Zst | ResolvedPlace::Elided) {
            return Ok(());
        }

        match rvalue {
            Rvalue::Use(op, _) => {
                let values = self.lower_operand(op, span, loc.clone())?;
                self.write_resolved(&dest, values, span, loc)
            }
            Rvalue::Ref(_, _, target) | Rvalue::Reborrow(_, _, target) => {
                let src = self.resolve_place(target, span)?;
                let values = self.read_resolved(&src, span, loc.clone())?;
                self.write_resolved(&dest, values, span, loc)
            }
            Rvalue::CopyForDeref(target) => {
                let src = self.resolve_place(target, span)?;
                let values = self.read_resolved(&src, span, loc.clone())?;
                self.write_resolved(&dest, values, span, loc)
            }
            Rvalue::Discriminant(target) => {
                let src = self.resolve_place(target, span)?;
                let value = match &src {
                    ResolvedPlace::Slots { slots, .. } if !slots.is_empty() => {
                        self.read_slot(&slots[0].clone(), span, loc.clone())?
                    }
                    ResolvedPlace::Zst => uint64_constant(0, loc.clone()),
                    _ => {
                        return Err(LowerError::new(
                            span,
                            "unsupported discriminant read on place",
                        ));
                    }
                };
                self.write_resolved(&dest, vec![value], span, loc)
            }
            Rvalue::Aggregate(agg_kind, ops) => {
                self.lower_aggregate(&dest, agg_kind, ops, span, loc)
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
                    if let Some(0) = try_const_u64_operand(self.tcx, self.instance, op, span) {
                        let n_val = uint64_constant(n, loc.clone());
                        let value = self.emit_avm_value(
                            AVMOp::Bzero,
                            vec![],
                            vec![n_val],
                            Some(vec![bytes_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        return self.write_resolved(&dest, vec![value], span, loc);
                    }
                    if let Some(byte_val) =
                        try_const_u64_operand(self.tcx, self.instance, op, span)
                        && n <= 4096
                    {
                        let value = bytes_constant(
                            vec![byte_val as u8; n as usize],
                            AvmBytesEncoding::Base16,
                            loc.clone(),
                        );
                        return self.write_resolved(&dest, vec![value], span, loc);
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
                        let raw_values = self.lower_operand(op, span, loc.clone())?;
                        if raw_values.len() < first.slot_count {
                            return Err(LowerError::new(
                                span,
                                "array repeat operand slot count mismatch",
                            ));
                        }
                        let mut first_values = Vec::with_capacity(first.slot_count);
                        for value in raw_values.into_iter().take(first.slot_count) {
                            first_values.push(self.materialize_value(value, span, loc.clone())?);
                        }
                        let slots_clone = slots.clone();
                        let fields_clone = fields.clone();
                        for f in &fields_clone {
                            if f.slot_count == 0 {
                                continue;
                            }
                            let target_slots =
                                &slots_clone[f.slot_offset..f.slot_offset + f.slot_count];
                            for (idx, target_slot) in target_slots.iter().enumerate() {
                                let value = first_values[idx % first_values.len()].clone();
                                self.write_slot(target_slot, value, span, loc.clone())?;
                            }
                        }
                        return Ok(());
                    }
                    return Ok(());
                }
                Err(LowerError::new(
                    span,
                    "unsupported array repeat rvalue in AVM backend",
                ))
            }
            Rvalue::BinaryOp(binop, ops) => {
                let (lhs_op, rhs_op) = &**ops;
                let lhs = self.lower_operand_single(lhs_op, span, loc.clone())?;
                let rhs = self.lower_operand_single(rhs_op, span, loc.clone())?;
                let avm_op = binop_to_avm(*binop)
                    .map_err(|message| LowerError::new(span, message))?;
                let result = self.emit_avm_value(
                    avm_op,
                    vec![],
                    vec![lhs, rhs],
                    None,
                    None,
                    span,
                    loc.clone(),
                )?;
                let fused_uint_ty = match self.storage.get(&place.local) {
                    Some(LocalStorage::CheckedFused { uint_ty, .. }) => Some(*uint_ty),
                    _ => None,
                };
                if let Some(uint_ty) = fused_uint_ty {
                    if matches!(binop, BinOp::AddWithOverflow | BinOp::MulWithOverflow)
                        && let Some(max_val) = uint_max_value(uint_ty)
                    {
                        let tmp_reg =
                            self.fb
                                .allocator
                                .fresh("checked_arith", uint64_type(), loc.clone());
                        self.fb
                            .assign(tmp_reg.clone(), result, loc.clone())
                            .map_err(|message| LowerError::new(span, message))?;
                        let lhs_val = Value::register_at(&tmp_reg, loc.clone());
                        let cmp = self.emit_avm_value(
                            AVMOp::Lte,
                            vec![],
                            vec![lhs_val, uint64_constant(max_val, loc.clone())],
                            Some(vec![bool_type()]),
                            None,
                            span,
                            loc.clone(),
                        )?;
                        self.emit_assert(cmp, None, true, span, loc.clone())?;
                        let value = Value::register_at(&tmp_reg, loc.clone());
                        self.write_resolved(&dest, vec![value], span, loc)
                    } else {
                        self.write_resolved(&dest, vec![result], span, loc)
                    }
                } else if matches!(
                    binop,
                    BinOp::AddWithOverflow | BinOp::SubWithOverflow | BinOp::MulWithOverflow
                ) {
                    Err(LowerError::new(
                        span,
                        "explicit overflowing arithmetic tuple result is not yet supported outside overflow assertions",
                    ))
                } else {
                    self.write_resolved(&dest, vec![result], span, loc)
                }
            }
            Rvalue::UnaryOp(unop, op) => {
                let op_ty = self.subst_ty(op.ty(self.body, self.tcx));
                let value = self.lower_operand_single(op, span, loc.clone())?;
                let result = match unop {
                    UnOp::Not => {
                        if op_ty.is_bool() {
                            self.emit_avm_value(
                                AVMOp::Not,
                                vec![],
                                vec![value],
                                None,
                                None,
                                span,
                                loc.clone(),
                            )?
                        } else {
                            let inverted = self.emit_avm_value(
                                AVMOp::BitwiseNot,
                                vec![],
                                vec![value],
                                Some(vec![uint64_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?;
                            if let Some(mask) = unsigned_mask(op_ty) {
                                self.emit_avm_value(
                                    AVMOp::BitwiseAnd,
                                    vec![],
                                    vec![inverted, uint64_constant(mask, loc.clone())],
                                    Some(vec![uint64_type()]),
                                    None,
                                    span,
                                    loc.clone(),
                                )?
                            } else {
                                inverted
                            }
                        }
                    }
                    UnOp::Neg => {
                        let zero = uint64_constant(0, loc.clone());
                        self.emit_avm_value(
                            AVMOp::Sub,
                            vec![],
                            vec![zero, value],
                            None,
                            None,
                            span,
                            loc.clone(),
                        )?
                    }
                    other => {
                        return Err(LowerError::new(
                            span,
                            format!("unsupported unary operator `{other:?}` in AVM backend"),
                        ));
                    }
                };
                self.write_resolved(&dest, vec![result], span, loc)
            }
            Rvalue::Cast(cast_kind, op, target_ty) => {
                let target_ty = self.subst_ty(*target_ty);
                match cast_kind {
                    CastKind::IntToInt => {
                        let value = self.lower_operand_single(op, span, loc.clone())?;
                        let target_mask = if let ty::Uint(uint_ty) = target_ty.kind() {
                            match uint_ty {
                                UintTy::U8 => Some(0xff),
                                UintTy::U16 => Some(0xffff),
                                UintTy::U32 => Some(0xffff_ffff),
                                UintTy::U64 | UintTy::Usize => None,
                                UintTy::U128 => {
                                    return Err(LowerError::new(
                                        span,
                                        "u128 is not supported in AVM backend",
                                    ));
                                }
                            }
                        } else {
                            None
                        };
                        let result = match target_mask.and_then(|mask| {
                            narrowing_cast_mask(&value.node, &self.known_bounds, mask)
                        }) {
                            Some(mask) => self.emit_avm_value(
                                AVMOp::BitwiseAnd,
                                vec![],
                                vec![value, uint64_constant(mask, loc.clone())],
                                Some(vec![uint64_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?,
                            None => value,
                        };
                        self.write_resolved(&dest, vec![result], span, loc)
                    }
                    CastKind::Subtype
                    | CastKind::Transmute
                    | CastKind::PointerCoercion(PointerCoercion::Unsize, _) => {
                        let values = self.lower_operand(op, span, loc.clone())?;
                        self.write_resolved(&dest, values, span, loc)
                    }
                    other => Err(LowerError::new(
                        span,
                        format!("unsupported cast kind `{other:?}` in Puya backend"),
                    )),
                }
            }
            Rvalue::WrapUnsafeBinder(op, _) => {
                let values = self.lower_operand(op, span, loc.clone())?;
                self.write_resolved(&dest, values, span, loc)
            }
            other => Err(LowerError::new(
                span,
                format!("unsupported MIR rvalue in AVM backend: {other:?}"),
            )),
        }
    }

    fn lower_aggregate(
        &mut self,
        dest: &ResolvedPlace<'tcx>,
        agg_kind: &AggregateKind<'tcx>,
        ops: &rustc_index::IndexVec<rustc_abi::FieldIdx, Operand<'tcx>>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        match dest {
            ResolvedPlace::Slots { slots, layout } => match layout {
                AvmLayout::PackedStruct { fields, .. } => {
                    let mut acc: Option<Value> = None;
                    for (idx, op) in ops.iter().enumerate() {
                        let pf = &fields[idx];
                        if pf.len == 0 {
                            continue;
                        }
                        let op_values = self.lower_operand(op, span, loc.clone())?;
                        let value = op_values.into_iter().next().ok_or_else(|| {
                            LowerError::new(span, "packed struct field operand missing")
                        })?;
                        let encoded =
                            self.encode_packed_field(&pf.kind, value, span, loc.clone())?;
                        acc = Some(match acc {
                            None => encoded,
                            Some(prev) => self.emit_avm_value(
                                AVMOp::Concat,
                                vec![],
                                vec![prev, encoded],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?,
                        });
                    }
                    let value = acc.unwrap_or_else(|| {
                        bytes_constant(Vec::new(), AvmBytesEncoding::Base16, loc.clone())
                    });
                    self.write_resolved(dest, vec![value], span, loc)
                }
                AvmLayout::SroaAggregate { fields, .. } => {
                    let fields = fields.clone();
                    let slots = slots.clone();
                    for (idx, op) in ops.iter().enumerate() {
                        let f = &fields[idx];
                        if f.slot_count == 0 {
                            continue;
                        }
                        let values = self.lower_operand(op, span, loc.clone())?;
                        if values.len() != f.slot_count {
                            return Err(LowerError::new(
                                span,
                                "aggregate field value/slot count mismatch",
                            ));
                        }
                        let sub_slots =
                            &slots[f.slot_offset..f.slot_offset + f.slot_count];
                        for (slot, value) in sub_slots.iter().zip(values) {
                            self.write_slot(slot, value, span, loc.clone())?;
                        }
                    }
                    Ok(())
                }
                AvmLayout::Enum {
                    discriminants,
                    variants,
                    ..
                } => {
                    let slots = slots.clone();
                    let discriminants = discriminants.clone();
                    let variants = variants.clone();
                    let variant_idx = match agg_kind {
                        AggregateKind::Adt(_, vidx, _, _, _) => vidx.as_usize(),
                        _ => 0,
                    };
                    let discr = *discriminants.get(variant_idx).ok_or_else(|| {
                        LowerError::new(span, "enum aggregate variant out of range")
                    })?;
                    if slots.is_empty() {
                        return Err(LowerError::new(
                            span,
                            "enum aggregate destination has no discriminant slot",
                        ));
                    }
                    self.write_slot(
                        &slots[0],
                        uint64_constant(discr, loc.clone()),
                        span,
                        loc.clone(),
                    )?;
                    let vfields = variants.get(variant_idx).ok_or_else(|| {
                        LowerError::new(span, "enum aggregate variant out of range")
                    })?;
                    for (idx, op) in ops.iter().enumerate() {
                        let f = &vfields[idx];
                        if f.slot_count == 0 {
                            continue;
                        }
                        let values = self.lower_operand(op, span, loc.clone())?;
                        if values.len() != f.slot_count {
                            return Err(LowerError::new(
                                span,
                                "enum field value/slot count mismatch",
                            ));
                        }
                        let start = 1 + f.slot_offset;
                        let sub_slots = &slots[start..start + f.slot_count];
                        for (slot, value) in sub_slots.iter().zip(values) {
                            self.write_slot(slot, value, span, loc.clone())?;
                        }
                    }
                    Ok(())
                }
                AvmLayout::ScalarBytes => {
                    if let AggregateKind::Array(elem_ty) = agg_kind {
                        let elem_ty = self.subst_ty(*elem_ty);
                        if matches!(elem_ty.kind(), ty::Uint(UintTy::U8)) {
                            let mut all_const = Vec::with_capacity(ops.len());
                            let mut is_all_const = true;
                            for op in ops {
                                if let Some(b) =
                                    try_const_u64_operand(self.tcx, self.instance, op, span)
                                {
                                    all_const.push(b as u8);
                                } else {
                                    is_all_const = false;
                                    break;
                                }
                            }
                            let value = if is_all_const {
                                bytes_constant(all_const, AvmBytesEncoding::Base16, loc.clone())
                            } else {
                                let mut acc: Option<Value> = None;
                                for op in ops {
                                    let operand = self.lower_operand_single(
                                        op,
                                        span,
                                        loc.clone(),
                                    )?;
                                    let itob = self.emit_avm_value(
                                        AVMOp::Itob,
                                        vec![],
                                        vec![operand],
                                        Some(vec![bytes_type()]),
                                        None,
                                        span,
                                        loc.clone(),
                                    )?;
                                    let byte = self.emit_avm_value(
                                        AVMOp::Extract,
                                        vec![
                                            IntrinsicImmediate::Int(7),
                                            IntrinsicImmediate::Int(1),
                                        ],
                                        vec![itob],
                                        Some(vec![bytes_type()]),
                                        None,
                                        span,
                                        loc.clone(),
                                    )?;
                                    acc = Some(match acc {
                                        None => byte,
                                        Some(prev) => self.emit_avm_value(
                                            AVMOp::Concat,
                                            vec![],
                                            vec![prev, byte],
                                            Some(vec![bytes_type()]),
                                            None,
                                            span,
                                            loc.clone(),
                                        )?,
                                    });
                                }
                                acc.unwrap_or_else(|| {
                                    bytes_constant(
                                        Vec::new(),
                                        AvmBytesEncoding::Base16,
                                        loc.clone(),
                                    )
                                })
                            };
                            return self.write_resolved(dest, vec![value], span, loc);
                        }
                    }
                    if ops.len() == 1 {
                        let values = self.lower_operand(
                            &ops[rustc_abi::FieldIdx::ZERO],
                            span,
                            loc.clone(),
                        )?;
                        return self.write_resolved(dest, values, span, loc);
                    }
                    Err(LowerError::new(
                        span,
                        "unsupported aggregate for bytes layout",
                    ))
                }
                AvmLayout::ScalarUint => {
                    for op in ops {
                        let op_ty = self.subst_ty(op.ty(self.body, self.tcx));
                        if !is_rustc_zst(self.tcx, op_ty) {
                            let values = self.lower_operand(op, span, loc.clone())?;
                            return self.write_resolved(dest, values, span, loc);
                        }
                    }
                    Ok(())
                }
                AvmLayout::Zst => Ok(()),
                other => Err(LowerError::new(
                    span,
                    format!("unsupported aggregate layout `{other:?}`"),
                )),
            },
            ResolvedPlace::PackedField { field_ty, .. } => {
                if let Ok(AvmLayout::PackedStruct { fields, .. }) =
                    compute_layout(self.tcx, *field_ty)
                {
                    let mut acc: Option<Value> = None;
                    for (idx, op) in ops.iter().enumerate() {
                        let pf = &fields[idx];
                        if pf.len == 0 {
                            continue;
                        }
                        let op_values = self.lower_operand(op, span, loc.clone())?;
                        let value = op_values.into_iter().next().ok_or_else(|| {
                            LowerError::new(span, "packed struct field operand missing")
                        })?;
                        let encoded =
                            self.encode_packed_field(&pf.kind, value, span, loc.clone())?;
                        acc = Some(match acc {
                            None => encoded,
                            Some(prev) => self.emit_avm_value(
                                AVMOp::Concat,
                                vec![],
                                vec![prev, encoded],
                                Some(vec![bytes_type()]),
                                None,
                                span,
                                loc.clone(),
                            )?,
                        });
                    }
                    let value = acc.unwrap_or_else(|| {
                        bytes_constant(Vec::new(), AvmBytesEncoding::Base16, loc.clone())
                    });
                    self.write_resolved(dest, vec![value], span, loc)
                } else {
                    Err(LowerError::new(
                        span,
                        "unsupported aggregate into packed field",
                    ))
                }
            }
            _ => Err(LowerError::new(
                span,
                "unsupported aggregate destination place",
            )),
        }
    }

    fn lower_statement(&mut self, stmt: &mir::Statement<'tcx>) -> LowerResult<()> {
        let span = stmt.source_info.span;
        let loc = self.span_location(span);
        match &stmt.kind {
            StatementKind::Assign(assign) => {
                let (place, rvalue) = &**assign;
                self.lower_assign(place, rvalue, span, loc)
            }
            StatementKind::SetDiscriminant {
                place,
                variant_index,
            } => {
                let resolved = self.resolve_place(place, span)?;
                if let ResolvedPlace::Slots { slots, layout } = &resolved
                    && let AvmLayout::Enum { discriminants, .. } = layout
                    && let Some(slot0) = slots.first().cloned()
                {
                    let discr = *discriminants.get(variant_index.as_usize()).ok_or_else(|| {
                        LowerError::new(span, "SetDiscriminant variant out of range")
                    })?;
                    self.write_slot(
                        &slot0,
                        uint64_constant(discr, loc.clone()),
                        span,
                        loc,
                    )?;
                }
                Ok(())
            }
            StatementKind::Intrinsic(intrinsic) => match &**intrinsic {
                mir::NonDivergingIntrinsic::Assume(_) => Ok(()),
                other => Err(LowerError::new(
                    span,
                    format!("unsupported MIR intrinsic in AVM backend: {other:?}"),
                )),
            },
            StatementKind::StorageLive(_)
            | StatementKind::StorageDead(_)
            | StatementKind::StorageAlloc(_)
            | StatementKind::FakeRead(_)
            | StatementKind::PlaceMention(_)
            | StatementKind::AscribeUserType(_, _)
            | StatementKind::Coverage(_)
            | StatementKind::ConstEvalCounter
            | StatementKind::BackwardIncompatibleDropHint { .. }
            | StatementKind::Nop => Ok(()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_intrinsic_call(
        &mut self,
        name: &str,
        callee_args: ty::GenericArgs<'tcx>,
        args: &[rustc_span::Spanned<Operand<'tcx>>],
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let allow_multi_slot_args = name == "arc4_encode_bridge";
        if name == "__puya_contract_traits_have_create" {
            return self.lower_contract_traits_have_create(
                callee_args,
                destination,
                target,
                span,
                loc,
            );
        }
        if name == "__puya_contract_traits_have_non_default_oc" {
            let value = self.contract_traits_have_non_default_oc(callee_args, span)?;
            return self.lower_contract_traits_bool_constant(
                value,
                destination,
                target,
                span,
                loc,
            );
        }
        if name == "__puya_contract_traits_all_default_disallow" {
            let value = self.contract_traits_all_default_disallow(callee_args, span)?;
            return self.lower_contract_traits_bool_constant(
                value,
                destination,
                target,
                span,
                loc,
            );
        }
        let is_contract_trait_dispatch = matches!(
            name,
            "__puya_contract_traits_dispatch" | "__puya_contract_traits_dispatch_checked"
        );
        let contract_trait_dispatch_targets = if is_contract_trait_dispatch {
            let checked = name == "__puya_contract_traits_dispatch_checked";
            let targets = self.contract_traits_dispatch_targets(callee_args, span, checked)?;
            if targets.is_empty() {
                return self.lower_contract_traits_dispatch_false(
                    destination,
                    target,
                    span,
                    loc,
                );
            }
            Some(targets)
        } else {
            None
        };
        let mut resolved_nodes = Vec::new();
        for (arg_idx, arg) in args.iter().enumerate() {
            if super::intrinsics::intrinsic_skips_arg(
                self.tcx,
                self.instance,
                name,
                args,
                arg_idx,
                span,
            ) {
                continue;
            }
            let arg_ty = self.subst_ty(arg.node.ty(self.body, self.tcx));
            if is_rustc_zst(self.tcx, arg_ty) && !is_byte_slice_ref(arg_ty) {
                continue;
            }
            let mut values = self.lower_operand(&arg.node, arg.span, loc.clone())?;
            if values.is_empty() {
                continue;
            }
            if values.len() != 1 && !allow_multi_slot_args {
                return Err(LowerError::new(
                    arg.span,
                    "intrinsic argument occupies multiple AVM slots",
                ));
            }
            if allow_multi_slot_args {
                resolved_nodes.extend(values.into_iter().map(Value::into_node));
            } else {
                resolved_nodes.push(values.remove(0).into_node());
            }
        }

        if is_contract_trait_dispatch {
            let targets = contract_trait_dispatch_targets.unwrap_or_default();
            return self.lower_contract_traits_dispatch(
                targets,
                resolved_nodes,
                destination,
                target,
                span,
                loc,
            );
        }

        let (lower_name, resolved_nodes) = if name == "arc4_array_extend_bridge" {
            if resolved_nodes.len() != 2 {
                return Err(LowerError::new(
                    span,
                    "arc4_array_extend_bridge requires two arguments",
                ));
            }
            let other = resolved_nodes.pop().unwrap();
            let base = resolved_nodes.pop().unwrap();
            let items_reg = self
                .fb
                .allocator
                .fresh("extend_items", bytes_type(), loc.clone());
            let items_node = IrNode::intrinsic(
                loc.clone(),
                AVMOp::Extract,
                vec![IntrinsicImmediate::Int(2), IntrinsicImmediate::Int(0)],
                vec![other.clone()],
                None,
                None,
            );
            self.fb
                .emit_assignment(
                    vec![items_reg.clone()],
                    Value::new(items_node),
                    loc.clone(),
                )
                .map_err(|message| LowerError::new(span, message))?;
            let count_reg = self
                .fb
                .allocator
                .fresh("extend_count", uint64_type(), loc.clone());
            let count_node = IrNode::intrinsic(
                loc.clone(),
                AVMOp::ExtractUint16,
                Vec::new(),
                vec![
                    other,
                    IrNode::new(
                        loc.clone(),
                        IrNodeKind::UInt64Constant {
                            value: 0,
                            teal_alias: None,
                            ir_type: uint64_type(),
                        },
                    ),
                ],
                None,
                None,
            );
            self.fb
                .emit_assignment(
                    vec![count_reg.clone()],
                    Value::new(count_node),
                    loc.clone(),
                )
                .map_err(|message| LowerError::new(span, message))?;
            let items_node = IrNode::new_with_types(
                loc.clone(),
                IrNodeKind::Register(items_reg.clone()),
                vec![items_reg.ir_type.clone()],
            );
            let count_node = IrNode::new_with_types(
                loc.clone(),
                IrNodeKind::Register(count_reg.clone()),
                vec![count_reg.ir_type.clone()],
            );
            (
                "arc4_array_concat_bridge",
                vec![base, items_node, count_node],
            )
        } else {
            (name, resolved_nodes)
        };
        let diverging = super::intrinsics::is_diverging_intrinsic(lower_name);
        let dest_resolved = if diverging {
            None
        } else {
            Some(self.resolve_place(destination, span)?)
        };
        let result_types = dest_resolved
            .as_ref()
            .map(resolved_place_slot_types)
            .filter(|types| !types.is_empty());

        let raw_box_read = if lower_name == "box_read_bridge" {
            callee_args
                .types()
                .next()
                .and_then(|ty| {
                    let ty = self.tcx.normalize_erasing_regions(
                        TypingEnv::fully_monomorphized(),
                        ty::Unnormalized::new_wip(ty),
                    );
                    super::arc4_bridge::derive_bridge_type(self.tcx, ty).ok()
                })
                .is_some_and(|(encoding, _)| {
                    matches!(
                        encoding,
                        puya_ir::models::Encoding::Array {
                            element,
                            size: None,
                            length_header: true,
                        } if matches!(element.as_ref(), puya_ir::models::Encoding::UInt { n: 8 })
                            || matches!(element.as_ref(), puya_ir::models::Encoding::Utf8)
                    )
                })
        } else {
            false
        };
        let mut node = if raw_box_read {
            let key = resolved_nodes.into_iter().next().ok_or_else(|| {
                LowerError::new(span, "box_read_bridge requires a bytes argument")
            })?;
            let box_get = IrNode::intrinsic(
                loc.clone(),
                AVMOp::BoxGet,
                Vec::new(),
                vec![key],
                None,
                Some(vec![bytes_type(), bool_type()]),
            );
            let value_reg = self
                .fb
                .allocator
                .fresh("box_get_value", bytes_type(), loc.clone());
            let exists_reg = self
                .fb
                .allocator
                .fresh("box_get_exists", bool_type(), loc.clone());
            self.fb
                .emit_assignment(
                    vec![value_reg.clone(), exists_reg.clone()],
                    Value::new(box_get),
                    loc.clone(),
                )
                .map_err(|message| LowerError::new(span, message))?;
            let exists_node = IrNode::new_with_types(
                loc.clone(),
                IrNodeKind::Register(exists_reg),
                vec![bool_type()],
            );
            let assert = IrNode::new(
                loc.clone(),
                IrNodeKind::Assert {
                    condition: Box::new(exists_node),
                    message: None,
                    explicit: true,
                },
            );
            self.fb
                .append_op(assert)
                .map_err(|message| LowerError::new(span, message))?;
            IrNode::new_with_types(
                loc.clone(),
                IrNodeKind::Register(value_reg),
                vec![bytes_type()],
            )
        } else {
            super::intrinsics::lower_intrinsic(
                self.tcx,
                self.instance,
                lower_name,
                callee_args,
                args,
                resolved_nodes,
                result_types,
                span,
                loc.clone(),
                &mut self.template_var_types,
            )
            .map_err(|message| LowerError::new(span, message))?
        };
        if node.source_location.is_none() {
            node.source_location = loc.clone();
        }

        if matches!(
            node.kind,
            IrNodeKind::Fail { .. } | IrNodeKind::ProgramExit { .. }
        ) {
            self.fb
                .append_terminator(node)
                .map_err(|message| LowerError::new(span, message))?;
            return Ok(());
        }

        if matches!(node.kind, IrNodeKind::Assert { .. }) {
            self.fb
                .append_op(node)
                .map_err(|message| LowerError::new(span, message))?;
        } else if diverging {
            if !node.is_control_op() {
                self.fb
                    .append_op(node)
                    .map_err(|message| LowerError::new(span, message))?;
            }
            self.emit_fail(None, true, span, loc)?;
            return Ok(());
        } else if node.value_types.is_empty() {
            if node.is_op()
                || matches!(
                    node.kind,
                    IrNodeKind::Intrinsic { .. }
                        | IrNodeKind::InvokeSubroutine { .. }
                        | IrNodeKind::BoxWrite { .. }
                        | IrNodeKind::WriteSlot { .. }
                )
            {
                self.fb
                    .append_op(node)
                    .map_err(|message| LowerError::new(span, message))?;
            }
        } else {
            let dest = dest_resolved.unwrap();
            let dest_slots = resolved_place_slot_types(&dest).len();
            let result_types = node.value_types.clone();
            if dest_slots == 0 {
                if !matches!(
                    node.kind,
                    IrNodeKind::Register(_)
                        | IrNodeKind::UInt64Constant { .. }
                        | IrNodeKind::BigUIntConstant { .. }
                        | IrNodeKind::BytesConstant { .. }
                        | IrNodeKind::AddressConstant { .. }
                        | IrNodeKind::MethodConstant { .. }
                        | IrNodeKind::TemplateVar { .. }
                        | IrNodeKind::SlotConstant { .. }
                        | IrNodeKind::ITxnConstant { .. }
                        | IrNodeKind::Undefined { .. }
                        | IrNodeKind::ValueTuple { .. }
                ) {
                    self.fb
                        .append_op(node)
                        .map_err(|message| LowerError::new(span, message))?;
                }
            } else if result_types.len() == 1 {
                let value = Value::new(node);
                self.write_resolved(&dest, vec![value], span, loc.clone())?;
            } else {
                let mut regs = Vec::with_capacity(result_types.len());
                for ty in &result_types {
                    regs.push(self.fb.allocator.fresh("intr_ret", ty.clone(), loc.clone()));
                }
                let source_node = node.clone();
                self.fb
                    .emit_assignment(regs.clone(), Value::new(node), loc.clone())
                    .map_err(|message| LowerError::new(span, message))?;
                if let IrNodeKind::ValueTuple { values, .. } = &source_node.kind
                    && values.len() == regs.len()
                {
                    for (reg, value) in regs.iter().zip(values) {
                        if let Some(bound) = scalar_upper_bound(value, &self.known_bounds) {
                            self.known_bounds.insert(reg.clone(), bound);
                        }
                    }
                } else if regs.len() == 1
                    && let Some(bound) = scalar_upper_bound(&source_node, &self.known_bounds)
                {
                    self.known_bounds.insert(regs[0].clone(), bound);
                }
                let values: Vec<Value> = regs
                    .iter()
                    .map(|reg| Value::register_at(reg, loc.clone()))
                    .collect();
                self.write_resolved(&dest, values, span, loc.clone())?;
            }
        }

        match target {
            Some(target_bb) => self.emit_goto(*target_bb, span, loc),
            None => self.emit_fail(None, true, span, loc),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_call(
        &mut self,
        func: &Operand<'tcx>,
        args: &[rustc_span::Spanned<Operand<'tcx>>],
        destination: &Place<'tcx>,
        target: &Option<MirBlock>,
        span: Span,
        loc: Option<SourceLocation>,
    ) -> LowerResult<()> {
        let func_ty = self.subst_ty(func.ty(self.body, self.tcx));
        let ty::FnDef(callee_def_id, callee_args) = func_ty.kind() else {
            return Err(LowerError::new(
                span,
                "indirect or dynamic call is not supported on AVM",
            ));
        };
        if is_panicking_call(self.tcx, callee_def_id) {
            return self.emit_fail(None, false, span, loc);
        }
        if let Some(intrinsic_name) = attrs::intrinsic_name(self.tcx, callee_def_id) {
            return self.lower_intrinsic_call(
                &intrinsic_name,
                callee_args.skip_binder(),
                args,
                destination,
                target,
                span,
                loc,
            );
        }

        let callee_inst = Instance::try_resolve(
            self.tcx,
            self.typing_env,
            callee_def_id,
            callee_args.skip_binder(),
        )
        .map_err(|_| {
            let def_path = crate::lower::canonical_def_path(self.tcx, callee_def_id);
            LowerError::new(
                span,
                format!("failed to resolve call target `{def_path}` in AVM backend"),
            )
        })?
        .ok_or_else(|| {
            let def_path = crate::lower::canonical_def_path(self.tcx, callee_def_id);
            LowerError::new(
                span,
                format!("failed to resolve call target `{def_path}` in AVM backend"),
            )
        })?;
        let target_id = self
            .label_map
            .get(&callee_inst)
            .cloned()
            .ok_or_else(|| {
                LowerError::new(span, "call target missing from Puya call graph collection")
            })?;

        let mut call_args: Vec<Value> = Vec::new();
        let mut mut_writebacks: Vec<(ResolvedPlace<'tcx>, Vec<puya_ir::models::IrType>)> =
            Vec::new();
        for arg in args {
            let arg_ty = self.subst_ty(arg.node.ty(self.body, self.tcx));
            let arg_layout = compute_layout(self.tcx, arg_ty).unwrap_or(AvmLayout::Zst);
            if arg_layout.is_zst() {
                continue;
            }
            if matches!(arg_layout, AvmLayout::MutRef { .. }) {
                match &arg.node {
                    Operand::Copy(place) | Operand::Move(place) => {
                        let target_resolved = self.resolve_place(place, arg.span)?;
                        let values = self.read_resolved(
                            &target_resolved,
                            arg.span,
                            loc.clone(),
                        )?;
                        let types = resolved_place_slot_types(&target_resolved);
                        call_args.extend(values);
                        mut_writebacks.push((target_resolved, types));
                    }
                    _ => {
                        return Err(LowerError::new(
                            arg.span,
                            "cannot pass constant as `&mut` argument on AVM",
                        ));
                    }
                }
            } else {
                let values = self.lower_operand(&arg.node, arg.span, loc.clone())?;
                call_args.extend(values);
            }
        }

        let dest_resolved = self.resolve_place(destination, span)?;
        let normal_types = resolved_place_slot_types(&dest_resolved);
        let mut return_types = normal_types.clone();
        for (_, types) in &mut_writebacks {
            return_types.extend(types.iter().cloned());
        }
        let returns_count = return_types.len();
        let call_value = self
            .fb
            .emit_invoke_subroutine(
                target_id,
                call_args.len(),
                returns_count,
                return_types.clone(),
                call_args,
                loc.clone(),
            )
            .map_err(|message| LowerError::new(span, message))?;

        let mut result_values: Vec<Value> = Vec::new();
        if returns_count > 0 {
            let mut regs = Vec::with_capacity(returns_count);
            for ty in &return_types {
                regs.push(self.fb.allocator.fresh("call_ret", ty.clone(), loc.clone()));
            }
            self.fb
                .emit_assignment(regs.clone(), call_value, loc.clone())
                .map_err(|message| LowerError::new(span, message))?;
            result_values = regs
                .iter()
                .map(|reg| Value::register_at(reg, loc.clone()))
                .collect();
        }

        let normal_count = normal_types.len();
        if result_values.len() < normal_count {
            return Err(LowerError::new(span, "call result count mismatch"));
        }
        let normal_values = result_values[..normal_count].to_vec();
        let mut offset = normal_count;
        let mut records: Vec<(ResolvedPlace<'tcx>, Vec<Value>)> = Vec::new();
        for (wb, types) in mut_writebacks {
            let count = types.len();
            if offset + count > result_values.len() {
                return Err(LowerError::new(span, "call result count mismatch"));
            }
            let values = result_values[offset..offset + count].to_vec();
            offset += count;
            records.push((wb, values));
        }
        for (wb, values) in records.into_iter().rev() {
            self.write_resolved(&wb, values, span, loc.clone())?;
        }
        self.write_resolved(&dest_resolved, normal_values, span, loc.clone())?;

        match target {
            Some(target_bb) => self.emit_goto(*target_bb, span, loc),
            None => self.emit_fail(None, false, span, loc),
        }
    }

    fn lower_terminator(
        &mut self,
        bb: MirBlock,
        terminator: &mir::Terminator<'tcx>,
    ) -> LowerResult<()> {
        let span = terminator.source_info.span;
        let loc = self.span_location(span);
        match &terminator.kind {
            TerminatorKind::Goto { target, .. } => self.emit_goto(*target, span, loc),
            TerminatorKind::Return => {
                let mut result = Vec::new();
                if self.is_main {
                    if let Some(LocalStorage::Slots(slots)) =
                        self.storage.get(&mir::RETURN_PLACE)
                    {
                        let slots = slots.clone();
                        if slots.is_empty() {
                            result.push(uint64_constant(1, loc.clone()));
                        } else if slots.len() == 1 {
                            result.push(self.read_slot(&slots[0], span, loc.clone())?);
                        } else {
                            return Err(LowerError::new(
                                span,
                                "entry point returns multiple AVM slots",
                            ));
                        }
                    } else if let Some(LocalStorage::CheckedFused { slot, .. }) =
                        self.storage.get(&mir::RETURN_PLACE)
                    {
                        let slot = slot.clone();
                        result.push(self.read_slot(&slot, span, loc.clone())?);
                    } else {
                        result.push(uint64_constant(1, loc.clone()));
                    }
                } else {
                    if let Some(LocalStorage::Slots(slots)) =
                        self.storage.get(&mir::RETURN_PLACE)
                    {
                        let slots = slots.clone();
                        for slot in &slots {
                            result.push(self.read_slot(slot, span, loc.clone())?);
                        }
                    } else if let Some(LocalStorage::CheckedFused { slot, .. }) =
                        self.storage.get(&mir::RETURN_PLACE)
                    {
                        let slot = slot.clone();
                        result.push(self.read_slot(&slot, span, loc.clone())?);
                    }
                    let mut_ref_params = self.mut_ref_params.clone();
                    for mp in &mut_ref_params {
                        if let Some(LocalStorage::Slots(slots)) = self.storage.get(mp) {
                            let slots = slots.clone();
                            for slot in &slots {
                                result.push(self.read_slot(slot, span, loc.clone())?);
                            }
                        }
                    }
                }
                self.fb
                    .emit_subroutine_return(result, loc)
                    .map_err(|message| LowerError::new(span, message))
            }
            TerminatorKind::Unreachable => self.emit_fail(None, false, span, loc),
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => {
                let elided = self.checked_info.elided_asserts.contains(&bb);
                if elided {
                    return self.emit_goto(*target, span, loc);
                }
                if let Some(const_bool) =
                    eval_const_bool(self.tcx, self.instance, self.typing_env, cond, span)
                {
                    if const_bool == *expected {
                        return self.emit_goto(*target, span, loc);
                    }
                    return self.emit_fail(None, true, span, loc);
                }
                let mut condition = self.lower_operand_single(cond, span, loc.clone())?;
                if !*expected {
                    condition = self.emit_avm_value(
                        AVMOp::Not,
                        vec![],
                        vec![condition],
                        Some(vec![bool_type()]),
                        None,
                        span,
                        loc.clone(),
                    )?;
                }
                self.emit_assert(condition, None, true, span, loc.clone())?;
                self.emit_goto(*target, span, loc)
            }
            TerminatorKind::SwitchInt { discr, targets } => {
                if let Some(target_bb) = eval_const_switch_target(
                    self.tcx,
                    self.instance,
                    discr,
                    targets,
                    span,
                ) {
                    return self.emit_goto(target_bb, span, loc);
                }
                let discr_ty = self.subst_ty(discr.ty(self.body, self.tcx));
                let value = self.lower_operand_single(discr, span, loc.clone())?;
                let branches: Vec<(u128, MirBlock)> = targets.iter().collect();
                let otherwise = targets.otherwise();
                if branches.is_empty() {
                    return self.emit_goto(otherwise, span, loc);
                }
                if branches.len() == 1 {
                    let (val, target_bb) = branches[0];
                    if val == 0 {
                        return self.emit_conditional_branch(
                            value, otherwise, target_bb, span, loc,
                        );
                    }
                    if val == 1 && discr_ty.is_bool() {
                        return self.emit_conditional_branch(
                            value, target_bb, otherwise, span, loc,
                        );
                    }
                    let val_u64 = u64::try_from(val).map_err(|_| {
                        LowerError::new(span, "SwitchInt value exceeds u64 range in AVM backend")
                    })?;
                    let eq = self.emit_avm_value(
                        AVMOp::Eq,
                        vec![],
                        vec![value, uint64_constant(val_u64, loc.clone())],
                        Some(vec![bool_type()]),
                        None,
                        span,
                        loc.clone(),
                    )?;
                    return self.emit_conditional_branch(
                        eq, target_bb, otherwise, span, loc,
                    );
                }

                let mut u64_branches: Vec<(u64, MirBlock)> = Vec::with_capacity(branches.len());
                let mut max_val: u64 = 0;
                for (val, target_bb) in branches {
                    let v = u64::try_from(val).map_err(|_| {
                        LowerError::new(span, "SwitchInt value exceeds u64 range in AVM backend")
                    })?;
                    max_val = max_val.max(v);
                    u64_branches.push((v, target_bb));
                }
                let table_len = (max_val as usize).saturating_add(1);
                if max_val < 255 && table_len <= u64_branches.len().saturating_mul(3) {
                    let mut table = vec![otherwise; table_len];
                    for (v, target_bb) in &u64_branches {
                        table[*v as usize] = *target_bb;
                    }
                    return self.emit_goto_nth(value, table, otherwise, span, loc);
                }
                let cases: Vec<(Value, MirBlock)> = u64_branches
                    .into_iter()
                    .map(|(v, target_bb)| (uint64_constant(v, loc.clone()), target_bb))
                    .collect();
                self.emit_switch(value, cases, otherwise, span, loc)
            }
            TerminatorKind::Call {
                func,
                args,
                destination,
                target,
                ..
            } => self.lower_call(func, args, destination, target, span, loc),
            TerminatorKind::Drop { target, .. } => self.emit_goto(*target, span, loc),
            TerminatorKind::UnwindResume | TerminatorKind::UnwindTerminate(_) => {
                self.emit_fail(None, false, span, loc)
            }
            other => Err(LowerError::new(
                span,
                format!("unsupported MIR terminator in AVM backend: {other:?}"),
            )),
        }
    }

    fn lower(mut self) -> LowerResult<(Subroutine, TemplateVarTypes)> {
        let reachable: Vec<MirBlock> = self
            .body
            .basic_blocks
            .indices()
            .filter(|bb| self.reachable.contains(bb))
            .collect();
        for bb in reachable {
            let bb_id = block_id_for_mir(bb);
            let bb_data = &self.body.basic_blocks[bb];
            let term_loc = self.span_location(bb_data.terminator.source_info.span);
            self.fb
                .switch_to_block(bb_id)
                .map_err(|message| LowerError::new(bb_data.terminator.source_info.span, message))?;
            if let Some(block) = self.fb.block_mut(bb_id) {
                block.source_location = term_loc.clone();
            }
            if self.panic_blocks.contains(&bb) {
                self.fb
                    .emit_fail(None, false, term_loc)
                    .map_err(|message| {
                        LowerError::new(bb_data.terminator.source_info.span, message)
                    })?;
                continue;
            }
            for stmt in &bb_data.statements {
                self.lower_statement(stmt)?;
            }
            self.lower_terminator(bb, &bb_data.terminator)?;
        }
        self.resolve_pending_phis()?;
        let mut sub = self
            .fb
            .finish()
            .map_err(|message| LowerError::new(self.body.span, message))?;
        simplify_trivial_ssa(&mut sub);
        sort_blocks_rpo(&mut sub);
        sub.validate_with_ssa()
            .map_err(|message| LowerError::new(self.body.span, message))?;
        Ok((sub, self.template_var_types))
    }
}

fn parameter_slots_push(param_slots: &mut Vec<SlotRef>, slot: &SlotRef) {
    param_slots.push(slot.clone());
}

/// Orders blocks in reverse postorder from the entry so that SSA definitions precede
/// their uses in body order (Puya's optimizer assumes this for copy propagation and
/// inlining register-offset accounting).
fn sort_blocks_rpo(sub: &mut Subroutine) {
    if sub.body.is_empty() {
        return;
    }
    let entry_id = sub.body[0].id;
    let mut visited: HashSet<usize> = HashSet::new();
    let mut postorder: Vec<usize> = Vec::with_capacity(sub.body.len());
    fn dfs(
        id: usize,
        blocks: &HashMap<usize, usize>,
        body: &[puya_ir::models::BasicBlock],
        visited: &mut HashSet<usize>,
        postorder: &mut Vec<usize>,
    ) {
        if !visited.insert(id) {
            return;
        }
        let Some(&idx) = blocks.get(&id) else {
            return;
        };
        for succ in body[idx].successor_ids() {
            dfs(succ, blocks, body, visited, postorder);
        }
        postorder.push(id);
    }
    let block_indices: HashMap<usize, usize> = sub
        .body
        .iter()
        .enumerate()
        .map(|(idx, block)| (block.id, idx))
        .collect();
    let snapshot = sub.body.clone();
    dfs(
        entry_id,
        &block_indices,
        &snapshot,
        &mut visited,
        &mut postorder,
    );
    let mut order: Vec<usize> = postorder.into_iter().rev().collect();
    for block in &sub.body {
        if !visited.contains(&block.id) {
            order.push(block.id);
        }
    }
    let old = std::mem::take(&mut sub.body);
    let mut by_id: HashMap<usize, puya_ir::models::BasicBlock> =
        old.into_iter().map(|block| (block.id, block)).collect();
    sub.body = order
        .into_iter()
        .filter_map(|id| by_id.remove(&id))
        .collect();
}

fn resolve_register(
    map: &HashMap<Register, Register>,
    start: &Register,
) -> Option<Register> {
    let mut current = start.clone();
    let mut seen: HashSet<Register> = HashSet::new();
    while let Some(next) = map.get(&current) {
        if next == &current || !seen.insert(current.clone()) {
            return None;
        }
        current = next.clone();
    }
    Some(current)
}

/// Eliminates single-value/local phis and register-to-register copy assignments that the
/// generic SSA builder emits for memory-like locals. Puya's copy propagation pass assumes
/// these chains are already collapsed and otherwise reports "chained replacement detected".
fn simplify_trivial_ssa(sub: &mut Subroutine) {
    for _ in 0..64 {
        let mut raw_map: HashMap<Register, Register> = HashMap::new();
        for block in &sub.body {
            for op in &block.ops {
                if let IrNodeKind::Assignment { targets, source } = &op.kind
                    && targets.len() == 1
                    && let IrNodeKind::Register(src) = &source.kind
                    && targets[0] != *src
                {
                    raw_map.insert(targets[0].clone(), src.clone());
                }
            }
        }
        let mut candidate_phis: HashSet<Register> = HashSet::new();
        for block in &sub.body {
            for phi in &block.phis {
                let mut unique: Vec<Register> = Vec::new();
                for arg in &phi.args {
                    let resolved = resolve_register(&raw_map, &arg.value)
                        .unwrap_or_else(|| arg.value.clone());
                    if resolved == phi.register {
                        continue;
                    }
                    if !unique.contains(&resolved) {
                        unique.push(resolved);
                    }
                }
                if unique.len() == 1 {
                    let target = unique[0].clone();
                    if target != phi.register {
                        raw_map.insert(phi.register.clone(), target);
                        candidate_phis.insert(phi.register.clone());
                    }
                }
            }
        }
        if raw_map.is_empty() && candidate_phis.is_empty() {
            break;
        }
        let mut resolved: HashMap<Register, Register> = HashMap::new();
        for key in raw_map.keys() {
            if let Some(final_reg) = resolve_register(&raw_map, key)
                && final_reg != *key
            {
                resolved.insert(key.clone(), final_reg);
            }
        }
        let removed_phis: HashSet<Register> = candidate_phis
            .into_iter()
            .filter(|reg| resolved.contains_key(reg))
            .collect();
        let mut modified = false;
        for block in &mut sub.body {
            let before = block.phis.len();
            block
                .phis
                .retain(|phi| !removed_phis.contains(&phi.register));
            if block.phis.len() != before {
                modified = true;
            }
        }
        if !resolved.is_empty() {
            let replaced = MemoryReplacer::apply(&mut sub.body, resolved);
            if replaced > 0 {
                modified = true;
            }
        }
        for block in &mut sub.body {
            let before = block.ops.len();
            block.ops.retain(|op| {
                !matches!(
                    &op.kind,
                    IrNodeKind::Assignment { targets, source }
                        if targets.len() == 1
                            && matches!(&source.kind, IrNodeKind::Register(src) if targets[0] == *src)
                )
            });
            if block.ops.len() != before {
                modified = true;
            }
        }
        if !modified {
            break;
        }
    }
}

fn collect_callees<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
) -> Vec<(Instance<'tcx>, String)> {
    let typing_env = TypingEnv::fully_monomorphized();
    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };
    let panic_blocks = find_panic_blocks(tcx, instance, body);
    let mut result = Vec::new();
    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        if panic_blocks.contains(&bb) {
            continue;
        }
        let TerminatorKind::Call { func, .. } = &bb_data.terminator.kind else {
            continue;
        };
        let func_ty = subst_ty(func.ty(body, tcx));
        let ty::FnDef(callee_def_id, callee_args) = func_ty.kind() else {
            continue;
        };
        if is_panicking_call(tcx, callee_def_id)
            || is_fmt_helper_call(tcx, callee_def_id)
            || attrs::intrinsic_name(tcx, callee_def_id).is_some()
        {
            continue;
        }
        if let Ok(Some(callee_instance)) = Instance::try_resolve(
            tcx,
            typing_env,
            callee_def_id,
            callee_args.skip_binder(),
        ) {
            result.push((callee_instance, tcx.item_name(callee_def_id).to_string()));
        }
    }
    result
}

fn find_scratch_slots_spec<'tcx>(tcx: TyCtxt<'tcx>) -> Option<(DefId, String)> {
    for local_def_id in tcx.hir_crate_items(()).definitions() {
        let def_id = local_def_id.to_def_id();
        if let Some(spec) = attrs::contract_scratch_slots(tcx, def_id) {
            return Some((def_id, spec));
        }
    }
    None
}

fn lower_program_for_entry<'tcx>(
    tcx: TyCtxt<'tcx>,
    entry: Instance<'tcx>,
    entry_label: &str,
    kind: PuyaEntryKind,
) -> Result<Option<(puya_ir::models::Program, TemplateVarTypes)>, LowerError> {
    let body = tcx.instance_mir(entry.def);
    let mut label_map: HashMap<Instance<'tcx>, String> = HashMap::new();
    let mut short_names: HashMap<Instance<'tcx>, String> = HashMap::new();
    let mut order: Vec<Instance<'tcx>> = Vec::new();
    let mut queue: VecDeque<Instance<'tcx>> = VecDeque::new();
    label_map.insert(entry, "main".to_string());
    short_names.insert(entry, entry_label.to_string());
    queue.push_back(entry);
    let mut next_sub_id = 0usize;

    let contract_traits = if kind == PuyaEntryKind::Approval {
        if let Some((contract_def_id, _contract_name)) =
            contract_traits::find_local_contract_struct(tcx)
        {
            if let Some(diagnostic) = contract_traits::validate_contract_shell(tcx, contract_def_id) {
                tcx.dcx().span_err(diagnostic.span, diagnostic.message);
                return Ok(None);
            }
            let discovered = contract_traits::discover_contract_traits(
                tcx,
                TypingEnv::fully_monomorphized(),
                contract_def_id,
            );
            if contract_traits::emit_diagnostics(tcx, &discovered.diagnostics) {
                return Ok(None);
            }
            Some(discovered)
        } else {
            None
        }
    } else {
        None
    };
    if let Some(discovered) = &contract_traits {
        let enqueue_checked = discovered.all_methods_default_disallow();
        for record in discovered.dispatch_records() {
            let normal = (
                record.dispatch_instance,
                record.dispatch_def_id,
                "__puya_contract_trait_dispatch",
            );
            let checked = (
                if enqueue_checked {
                    record.dispatch_unchecked_instance
                } else {
                    None
                },
                if enqueue_checked {
                    record.dispatch_unchecked_def_id
                } else {
                    None
                },
                "__puya_contract_trait_dispatch_unchecked",
            );
            for (dispatch_instance, dispatch_def_id, fallback_name) in [normal, checked] {
                let Some(dispatch_instance) = dispatch_instance else {
                    continue;
                };
                if label_map.contains_key(&dispatch_instance) {
                    continue;
                }
                let item_name = dispatch_def_id
                    .map(|did| tcx.item_name(did).to_string())
                    .unwrap_or_else(|| fallback_name.to_string());
                let id = sanitize_label(&item_name, next_sub_id);
                next_sub_id += 1;
                label_map.insert(dispatch_instance, id.clone());
                short_names.insert(dispatch_instance, id);
                queue.push_back(dispatch_instance);
            }
        }
    }

    while let Some(instance) = queue.pop_front() {
        let instance_body = tcx.instance_mir(instance.def);
        // Validate each reachable body before traversing its callees: invalid bodies
        // (e.g. dynamic dispatch / function pointers) must emit MIR diagnostics rather
        // than attempting to resolve/instantiate virtual call targets in the call graph.
        let panic_blocks = find_panic_blocks(tcx, instance, instance_body);
        if !validate_body(tcx, instance, instance_body, &panic_blocks) {
            return Ok(None);
        }
        order.push(instance);
        for (callee, item_name) in collect_callees(tcx, instance, instance_body) {
            if label_map.contains_key(&callee) {
                continue;
            }
            let id = sanitize_label(&item_name, next_sub_id);
            next_sub_id += 1;
            label_map.insert(callee, id.clone());
            short_names.insert(callee, id);
            queue.push_back(callee);
        }
    }
    let avm_version = attrs::contract_avm_version(tcx).unwrap_or(11);
    let autosalt = attrs::contract_autosalt(tcx).unwrap_or(kind.default_autosalt());
    let mut program_builder = ProgramBuilder::new(kind.program_kind(), avm_version)
        .with_autosalt(Some(autosalt))
        .with_source_location(span_to_source_location(tcx, body.span));
    program_builder.set_slot_allocation_strategy(SlotAllocationStrategy::None);
    if let Some((contract_def_id, spec)) = find_scratch_slots_spec(tcx) {
        program_builder
            .reserve_slots_from_spec(&spec)
            .map_err(|message| LowerError::new(tcx.def_span(contract_def_id), message))?;
    }

    let mut template_var_types = TemplateVarTypes::new();
    for instance in order {
        let instance_body = tcx.instance_mir(instance.def);
        let panic_blocks = find_panic_blocks(tcx, instance, instance_body);
        let is_main = instance == entry;
        let sub_id = label_map[&instance].clone();
        let short_name = short_names[&instance].clone();
        let lowerer = FunctionLowerer::new(
            tcx,
            instance,
            instance_body,
            sub_id,
            short_name,
            is_main,
            &label_map,
            contract_traits.as_ref(),
            panic_blocks,
        )?;
        let (sub, display_types) = lowerer.lower()?;
        template_var_types.extend(display_types);
        if is_main {
            program_builder.set_main(sub);
        } else {
            program_builder.add_subroutine(sub);
        }
    }
    if tcx.dcx().has_errors().is_some() {
        return Ok(None);
    }
    let program = program_builder
        .build()
        .map_err(|message| LowerError::new(body.span, message))?;
    Ok(Some((program, template_var_types)))
}

/// Loads deploy-time template variable overrides for compiling a child-contract variant.
///
/// `cargo-puya`/`compile_contract!` co-ordinates this through `PUYA_TEMPLATE_CONSTANTS_FILE`:
/// each line is `raw_template_name<TAB>{int|bytes}<TAB>decimal-or-hex-value`.
fn load_template_constants_from_env(
    tcx: TyCtxt<'_>,
    span: Span,
) -> Option<OrderedMap<String, TemplateConstant>> {
    let path = std::env::var_os("PUYA_TEMPLATE_CONSTANTS_FILE")?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            tcx.dcx().span_err(
                span,
                format!(
                    "failed to read PUYA_TEMPLATE_CONSTANTS_FILE `{}`: {err}",
                    std::path::Path::new(&path).display()
                ),
            );
            return None;
        }
    };
    let mut constants: OrderedMap<String, TemplateConstant> = OrderedMap::new();
    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let name = parts.next().unwrap_or("");
        let kind = parts.next().unwrap_or("");
        let value = parts.next().unwrap_or("");
        if name.is_empty() || parts.next().is_some() {
            tcx.dcx().span_err(
                span,
                format!(
                    "malformed template constant line {} in `{}`",
                    line_idx + 1,
                    std::path::Path::new(&path).display()
                ),
            );
            return None;
        }
        let template_value = match kind {
            "int" => match value.parse::<i128>() {
                Ok(v) => TemplateValue::Int(v),
                Err(_) => {
                    tcx.dcx().span_err(
                        span,
                        format!("invalid integer template constant `{value}` for `{name}`"),
                    );
                    return None;
                }
            },
            "bytes" => match decode_hex_bytes(value) {
                Some(bytes) => TemplateValue::Bytes(bytes),
                None => {
                    tcx.dcx().span_err(
                        span,
                        format!("invalid hex template constant for `{name}`"),
                    );
                    return None;
                }
            },
            _ => {
                tcx.dcx().span_err(
                    span,
                    format!("invalid template constant kind `{kind}` for `{name}`"),
                );
                return None;
            }
        };
        constants.insert(name.to_string(), (template_value, None));
    }
    Some(constants)
}

fn decode_hex_bytes(input: &str) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

fn compile_entry<'tcx>(
    tcx: TyCtxt<'tcx>,
    entry: Instance<'tcx>,
    kind: PuyaEntryKind,
    crate_name: &str,
) -> Option<(String, String, Vec<u8>, TemplateVars, TemplateVarTypes)> {
    let entry_label = kind.label();
    let (mut program, captured_template_var_types) =
        match lower_program_for_entry(tcx, entry, entry_label, kind) {
            Ok(Some(program)) => program,
            Ok(None) => return None,
            Err(err) => {
                tcx.dcx().span_err(err.span, err.message);
                return None;
            }
        };
    let avm_version = program.avm_version;
    let options = build_puya_options(avm_version);
    let suffix = match kind {
        PuyaEntryKind::Approval => format!("{crate_name}.approval.teal"),
        PuyaEntryKind::Clear => format!("{crate_name}.clear.teal"),
        PuyaEntryKind::LogicSig => format!("{crate_name}.teal"),
    };
    let mut config = PipelineConfig::new(options, SourceAnnotations::new(), entry_label)
        .with_teal_filename(Some(suffix));
    if let Some(constants) = load_template_constants_from_env(tcx, rustc_span::DUMMY_SP) {
        config = config.with_template_constants(Some(constants));
    }
    let output = run_pipeline_with_dcx(tcx, &mut program, config)?;
    let template_vars = collect_template_vars_from_teal(&output.teal_program);
    let template_var_types =
        resolve_template_var_types(&template_vars, &captured_template_var_types);
    let bytecode = output.assembled.bytecode.clone();
    Some((
        output.teal,
        output.source_map,
        bytecode,
        template_vars,
        template_var_types,
    ))
}

/// Puya backend crate compilation entry point (equivalent of legacy `codegen_avm_crate`).
pub fn compile_avm_crate_puya<'tcx>(tcx: TyCtxt<'tcx>) -> crate::lower::CompiledAvmCrate {
    let entries = discover_entries(tcx);
    let mut approval_entry = None;
    let mut clear_entry = None;
    let mut logicsig_entry = None;
    for entry in entries {
        match entry.kind {
            PuyaEntryKind::Approval => approval_entry = Some(entry),
            PuyaEntryKind::Clear => clear_entry = Some(entry),
            PuyaEntryKind::LogicSig => logicsig_entry = Some(entry),
        }
    }
    let crate_name = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE).to_string();
    let mut out = crate::lower::CompiledAvmCrate::default();
    let mut template_vars: TemplateVars = BTreeMap::new();

    if let Some(entry) = logicsig_entry {
        if let Some((teal, map, bytecode, vars, display_types)) =
            compile_entry(tcx, entry.instance, PuyaEntryKind::LogicSig, &crate_name)
        {
            out.logicsig_teal = Some(teal);
            out.logicsig_sourcemap = Some(map);
            out.logicsig_bytecode = Some(bytecode);
            template_vars.extend(vars);
            out.template_var_types.extend(display_types);
        }
        return out;
    }

    if let Some(entry) = approval_entry
        && let Some((teal, map, bytecode, vars, display_types)) =
            compile_entry(tcx, entry.instance, PuyaEntryKind::Approval, &crate_name)
    {
        out.approval_teal = Some(teal);
        out.approval_sourcemap = Some(map);
        out.approval_bytecode = Some(bytecode);
        template_vars.extend(vars);
        out.template_var_types.extend(display_types);
    }

    if let Some(entry) = clear_entry
        && let Some((teal, map, bytecode, vars, display_types)) =
            compile_entry(tcx, entry.instance, PuyaEntryKind::Clear, &crate_name)
    {
        out.clear_teal = Some(teal);
        out.clear_sourcemap = Some(map);
        out.clear_bytecode = Some(bytecode);
        template_vars.extend(vars);
        out.template_var_types.extend(display_types);
    }

    if tcx.dcx().has_errors().is_none() {
        out.arc56_json = crate::arc56::emit_arc56_json(tcx, &out.template_var_types);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uint64_register(name: &str, version: i64) -> Register {
        Register::new(name, version, uint64_type(), None)
    }

    fn register_node(reg: &Register) -> IrNode {
        IrNode::new(None, IrNodeKind::Register(reg.clone()))
    }

    fn intrinsic_node(op: AVMOp, args: Vec<IrNode>, result_ty: puya_ir::models::IrType) -> IrNode {
        IrNode::intrinsic(None, op, vec![], args, None, Some(vec![result_ty]))
    }

    #[test]
    fn narrowing_cast_still_masks_arbitrary_u64() {
        let reg = uint64_register("x", 0);
        let node = register_node(&reg);
        let bounds = HashMap::new();
        assert_eq!(narrowing_cast_mask(&node, &bounds, 0xffff), Some(0xffff));
        assert_eq!(narrowing_cast_mask(&node, &bounds, 0xff), Some(0xff));
        assert_eq!(
            narrowing_cast_mask(&node, &bounds, 0xffff_ffff),
            Some(0xffff_ffff)
        );
    }

    #[test]
    fn narrowing_cast_skips_mask_for_bounded_producers() {
        let bounds = HashMap::new();
        let bytes = IrNode::new(None, IrNodeKind::Undefined { ir_type: bytes_type() });

        let extract_u16 = intrinsic_node(AVMOp::ExtractUint16, vec![bytes.clone()], uint64_type());
        assert_eq!(narrowing_cast_mask(&extract_u16, &bounds, 0xffff), None);
        assert_eq!(narrowing_cast_mask(&extract_u16, &bounds, 0xff), Some(0xff));

        let extract_u32 = intrinsic_node(AVMOp::ExtractUint32, vec![bytes.clone()], uint64_type());
        assert_eq!(
            narrowing_cast_mask(&extract_u32, &bounds, 0xffff_ffff),
            None
        );
        assert_eq!(narrowing_cast_mask(&extract_u32, &bounds, 0xffff), Some(0xffff));

        let getbyte = intrinsic_node(AVMOp::Getbyte, vec![bytes.clone()], uint64_type());
        assert_eq!(narrowing_cast_mask(&getbyte, &bounds, 0xff), None);

        let len = intrinsic_node(AVMOp::Len, vec![bytes.clone()], uint64_type());
        assert_eq!(narrowing_cast_mask(&len, &bounds, 0xffff), None);
        assert_eq!(narrowing_cast_mask(&len, &bounds, 0xff), Some(0xff));

        let bitlen = intrinsic_node(AVMOp::Bitlen, vec![bytes.clone()], uint64_type());
        assert_eq!(narrowing_cast_mask(&bitlen, &bounds, 0xffff), None);
        assert_eq!(narrowing_cast_mask(&bitlen, &bounds, 0xff), Some(0xff));

        let getbit = intrinsic_node(AVMOp::Getbit, vec![bytes], bool_type());
        assert_eq!(narrowing_cast_mask(&getbit, &bounds, 0xff), None);
    }

    #[test]
    fn narrowing_cast_propagates_bounds_through_registers_and_and_masks() {
        let reg = uint64_register("bounded", 0);
        let node = register_node(&reg);
        let mut bounds = HashMap::new();
        bounds.insert(reg.clone(), 0xffff);
        assert_eq!(narrowing_cast_mask(&node, &bounds, 0xffff), None);
        assert_eq!(narrowing_cast_mask(&node, &bounds, 0xff), Some(0xff));

        let arbitrary = register_node(&uint64_register("arbitrary", 0));
        let mask_ffff = IrNode::new(
            None,
            IrNodeKind::UInt64Constant {
                value: 0xffff,
                teal_alias: None,
                ir_type: uint64_type(),
            },
        );
        let masked = intrinsic_node(
            AVMOp::BitwiseAnd,
            vec![arbitrary.clone(), mask_ffff],
            uint64_type(),
        );
        assert_eq!(narrowing_cast_mask(&masked, &bounds, 0xffff), None);
        assert_eq!(narrowing_cast_mask(&masked, &bounds, 0xff), Some(0xff));

        let small_const = IrNode::new(
            None,
            IrNodeKind::UInt64Constant {
                value: 7,
                teal_alias: None,
                ir_type: uint64_type(),
            },
        );
        assert_eq!(narrowing_cast_mask(&small_const, &bounds, 0xff), None);

        let large_const = IrNode::new(
            None,
            IrNodeKind::UInt64Constant {
                value: 0x1_0000,
                teal_alias: None,
                ir_type: uint64_type(),
            },
        );
        assert_eq!(
            narrowing_cast_mask(&large_const, &bounds, 0xffff),
            Some(0xffff)
        );
    }
}
