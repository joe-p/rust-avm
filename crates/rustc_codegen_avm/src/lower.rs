//! MIR -> `avm-teal-ir` lowering (Phase 1: scalar `u64` arithmetic, control flow,
//! reachability-only mono-item collection, and subroutine calls).

use std::collections::{HashMap, HashSet, VecDeque};

use avm_teal_ir::{TealBlock, TealFn, TealOp, TealProgram};
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{
    self, BasicBlock, BinOp, Body, CastKind, Const, ConstValue, Local, Operand, Place, PlaceElem,
    Rvalue, StatementKind, TerminatorKind, UnOp,
};
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypingEnv};
use rustc_span::Span;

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

    if let Some((entry_instance, entry_label)) = approval_entry {
        let program = lower_entry_program(tcx, entry_instance, entry_label);
        out.approval_teal = Some(avm_teal_ir::emit_teal(&program));
    }

    if let Some((entry_instance, entry_label)) = clear_entry {
        let program = lower_entry_program(tcx, entry_instance, entry_label);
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

/// Walks the call graph starting ONLY from `entry` (reachability-only collection)
/// and lowers every reachable function into a [`TealProgram`].
fn lower_entry_program<'tcx>(
    tcx: TyCtxt<'tcx>,
    entry: Instance<'tcx>,
    entry_label: String,
) -> TealProgram {
    let mut visited: HashSet<Instance<'tcx>> = HashSet::new();
    let mut queue: VecDeque<Instance<'tcx>> = VecDeque::new();
    let mut label_map: HashMap<Instance<'tcx>, String> = HashMap::new();

    visited.insert(entry);
    queue.push_back(entry);
    label_map.insert(entry, entry_label.clone());

    let mut functions = Vec::new();
    let mut next_fn_id: usize = 0;

    while let Some(instance) = queue.pop_front() {
        let fn_label = label_map[&instance].clone();
        let (teal_fn, callees) = lower_instance(
            tcx,
            instance,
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

    TealProgram::new(entry_label, functions)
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

/// Checks if a local holds a `(uint, bool)` tuple produced by a checked arithmetic op.
fn is_checked_int_tuple<'tcx>(ty: Ty<'tcx>) -> bool {
    if let ty::Tuple(fields) = ty.kind() {
        fields.len() == 2 && fields[0].is_integral() && fields[1].is_bool()
    } else {
        false
    }
}

/// Frame slot assignment for a MIR local.
#[derive(Clone, Copy, Debug)]
enum LocalSlot {
    /// Zero-sized type: uses no frame slot and emits no stack operations.
    Zst,
    /// Single AVM uint64 stack slot (`frame_dig`/`frame_bury` offset: negative for args, >=0 for locals).
    Slot(i8),
    /// Result of `AddWithOverflow`/`SubWithOverflow`/`MulWithOverflow`:
    /// field `.0` lives in `Slot(i)`, field `.1` (overflow bool) is statically `0` because
    /// AVM `+`/`-`/`*` traps natively on overflow.
    CheckedTuple(i8),
}

fn lower_instance<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    fn_label: &str,
    label_map: &mut HashMap<Instance<'tcx>, String>,
    next_fn_id: &mut usize,
) -> (TealFn, Vec<Instance<'tcx>>) {
    let body: &Body<'tcx> = tcx.instance_mir(instance.def);
    let typing_env = TypingEnv::fully_monomorphized();

    let subst_ty = |ty: Ty<'tcx>| -> Ty<'tcx> {
        instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            typing_env,
            ty::EarlyBinder::bind(tcx, ty),
        )
    };

    // Map MIR locals to TEAL frame offsets:
    // - Arguments (1..=body.arg_count) live at negative offsets `-num_args .. -1`.
    // - Return place `_0` and local temporaries/vars live at non-negative offsets `0 .. num_locals-1`.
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

    let mut slots: HashMap<Local, LocalSlot> = HashMap::new();
    for (idx, &arg_local) in non_zst_args.iter().enumerate() {
        let offset = -((num_args as i16) - (idx as i16));
        slots.insert(arg_local, LocalSlot::Slot(offset as i8));
    }

    // Mark any ZST args explicitly.
    for i in 1..=body.arg_count {
        let local = Local::from_usize(i);
        slots.entry(local).or_insert(LocalSlot::Zst);
    }

    let mut next_local_slot: i16 = 0;
    let alloc_slot = |next_local_slot: &mut i16, span: Span| -> i8 {
        if *next_local_slot >= 127 {
            tcx.dcx().span_fatal(
                span,
                "AVM function exceeds maximum of 127 local frame slots",
            );
        }
        let s = *next_local_slot as i8;
        *next_local_slot += 1;
        s
    };

    // Allocate return place `_0` and all non-arg locals.
    let ret_ty = subst_ty(body.local_decls[mir::RETURN_PLACE].ty);
    let num_returns: u8 = if is_zst(tcx, ret_ty) {
        slots.insert(mir::RETURN_PLACE, LocalSlot::Zst);
        0
    } else {
        let s = alloc_slot(&mut next_local_slot, body.span);
        slots.insert(mir::RETURN_PLACE, LocalSlot::Slot(s));
        1
    };

    for (local, decl) in body.local_decls.iter_enumerated() {
        if slots.contains_key(&local) {
            continue;
        }
        let ty = subst_ty(decl.ty);
        if is_zst(tcx, ty) {
            slots.insert(local, LocalSlot::Zst);
        } else if is_checked_int_tuple(ty) {
            let s = alloc_slot(&mut next_local_slot, decl.source_info.span);
            slots.insert(local, LocalSlot::CheckedTuple(s));
        } else {
            let s = alloc_slot(&mut next_local_slot, decl.source_info.span);
            slots.insert(local, LocalSlot::Slot(s));
        }
    }

    let num_locals = next_local_slot as u8;
    let mut callees = Vec::new();
    let mut teal_blocks = Vec::with_capacity(body.basic_blocks.len());

    let bb_label = |bb: BasicBlock| -> String { format!("{fn_label}_bb{}", bb.as_usize()) };

    for (bb, bb_data) in body.basic_blocks.iter_enumerated() {
        let mut block = TealBlock::new(bb_label(bb));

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
                StatementKind::StorageLive(_)
                | StatementKind::StorageDead(_)
                | StatementKind::FakeRead(_)
                | StatementKind::PlaceMention(_)
                | StatementKind::AscribeUserType(_, _)
                | StatementKind::Coverage(_)
                | StatementKind::ConstEvalCounter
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
                match slots[&mir::RETURN_PLACE] {
                    LocalSlot::Zst => {}
                    LocalSlot::Slot(s) | LocalSlot::CheckedTuple(s) => {
                        block.push(TealOp::FrameDig(s));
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
            TerminatorKind::SwitchInt { discr, targets } => {
                let branches: Vec<(u128, BasicBlock)> = targets.iter().collect();
                let otherwise = targets.otherwise();

                if branches.len() == 1 && branches[0].0 == 0 {
                    // `if x == 0 { zero_bb } else { otherwise_bb }`
                    emit_operand(
                        tcx,
                        instance,
                        body,
                        &slots,
                        discr,
                        term.source_info.span,
                        &mut block,
                    );
                    block.push(TealOp::BranchZero(bb_label(branches[0].1)));
                    if !has_next_bb || otherwise != next_bb {
                        block.push(TealOp::Branch(bb_label(otherwise)));
                    }
                } else if branches.len() == 1 && branches[0].0 == 1 {
                    // `if x == 1 { one_bb } else { otherwise_bb }`
                    emit_operand(
                        tcx,
                        instance,
                        body,
                        &slots,
                        discr,
                        term.source_info.span,
                        &mut block,
                    );
                    block.push(TealOp::BranchNonZero(bb_label(branches[0].1)));
                    if !has_next_bb || otherwise != next_bb {
                        block.push(TealOp::Branch(bb_label(otherwise)));
                    }
                } else {
                    for (val, target_bb) in branches {
                        let val_u64 = u64::try_from(val).unwrap_or_else(|_| {
                            tcx.dcx().span_fatal(
                                term.source_info.span,
                                "SwitchInt value exceeds u64 range in AVM backend",
                            )
                        });
                        emit_operand(
                            tcx,
                            instance,
                            body,
                            &slots,
                            discr,
                            term.source_info.span,
                            &mut block,
                        );
                        block.push(TealOp::PushInt(val_u64));
                        block.push(TealOp::Eq);
                        block.push(TealOp::BranchNonZero(bb_label(target_bb)));
                    }
                    if !has_next_bb || otherwise != next_bb {
                        block.push(TealOp::Branch(bb_label(otherwise)));
                    }
                }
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
                    let def_path = tcx.def_path_debug_str(callee_def_id);
                    // Collapse all panicking calls directly to `err`.
                    if def_path.starts_with("core::panicking::")
                        || def_path.starts_with("core::panic::")
                    {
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
                        match slots[&destination.local] {
                            LocalSlot::Zst => {}
                            LocalSlot::Slot(s) | LocalSlot::CheckedTuple(s) => {
                                block.push(TealOp::FrameBury(s));
                            }
                        }

                        if let Some(target_bb) = target {
                            if !has_next_bb || *target_bb != next_bb {
                                block.push(TealOp::Branch(bb_label(*target_bb)));
                            }
                        } else {
                            block.push(TealOp::Err);
                        }
                    } else {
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
        locals: num_locals,
        blocks: teal_blocks,
    };

    (teal_fn, callees)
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
    let dest_slot = match slots[&place.local] {
        LocalSlot::Zst => return,
        LocalSlot::Slot(s) => {
            if !place.projection.is_empty() {
                tcx.dcx().span_err(
                    span,
                    format!("unsupported place projection in Phase 1: {place:?}"),
                );
                return;
            }
            s
        }
        LocalSlot::CheckedTuple(s) => s,
    };

    match rvalue {
        Rvalue::Use(op, _) => {
            emit_operand(tcx, instance, body, slots, op, span, block);
            block.push(TealOp::FrameBury(dest_slot));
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
            block.push(TealOp::FrameBury(dest_slot));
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
            block.push(TealOp::FrameBury(dest_slot));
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
                    ty::UintTy::U8 => {
                        block.push(TealOp::PushInt(0xff));
                        block.push(TealOp::BitwiseAnd);
                    }
                    ty::UintTy::U16 => {
                        block.push(TealOp::PushInt(0xffff));
                        block.push(TealOp::BitwiseAnd);
                    }
                    ty::UintTy::U32 => {
                        block.push(TealOp::PushInt(0xffff_ffff));
                        block.push(TealOp::BitwiseAnd);
                    }
                    ty::UintTy::U64 | ty::UintTy::Usize => {}
                    ty::UintTy::U128 => {
                        tcx.dcx()
                            .span_err(span, "u128 is not supported in Phase 1 AVM backend");
                    }
                }
            }
            block.push(TealOp::FrameBury(dest_slot));
        }
        other => {
            tcx.dcx().span_err(
                span,
                format!("unsupported MIR rvalue in Phase 1 AVM backend: {other:?}"),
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
            LocalSlot::Zst => {}
            LocalSlot::Slot(s) => {
                if !place.projection.is_empty() {
                    tcx.dcx().span_err(
                        span,
                        format!("unsupported operand projection in Phase 1: {place:?}"),
                    );
                    return;
                }
                block.push(TealOp::FrameDig(s));
            }
            LocalSlot::CheckedTuple(s) => {
                if let [PlaceElem::Field(field_idx, _)] = place.projection.as_slice() {
                    match field_idx.as_usize() {
                        0 => block.push(TealOp::FrameDig(s)),
                        // AVM `+`/`-`/`*` traps natively on overflow, so overflow flag is always 0.
                        1 => block.push(TealOp::PushInt(0)),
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
                        format!("unsupported constant value in Phase 1 AVM backend: {other:?}"),
                    );
                }
            }
        }
        Operand::RuntimeChecks(checks) => {
            block.push(TealOp::PushInt(u64::from(checks.value(tcx.sess))));
        }
    }
}
