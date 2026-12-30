//! Rust-side cleanup of unfused high-level aggregate nodes after `ssa.opt`.
//!
//! Puya's `ReplaceAggregateBoxOps` pass fuses the high-level array reads/writes that
//! can be turned into in-place box operations during `ssa.opt`. Remaining
//! `ExtractValue`/`ReplaceValue`/`ArrayLength` nodes are lowered by Puya with
//! slower header-trimming or error-message forms than the direct offset operations
//! used by the Rust SDK. Rewriting these unfused fixed-element operations back to
//! direct raw AVM ops keeps non-box array paths at least as compact as before while
//! preserving the fused box paths.
//!
//! Unfused single-element `ArrayConcat` pushes are rewritten either to inline
//! constant-foldable raw byte ops (so constant array construction folds to a
//! literal, as before high-level IR deferred lowering) or to a compact shared
//! two-argument push helper (matching the legacy `static_array_push` calling
//! convention without an extra `num_items` argument at each site).

use std::collections::{HashMap, HashSet};

use puya_common::SourceLocation;
use puya_ir::avm_ops::AVMOp;
use puya_ir::builder::aggregates::ops::{
    op_add, op_as_u16_bytes, op_concat, op_extract_uint16, op_mul, op_replace,
};
use puya_ir::models::{
    Encoding, IndexValue, IrNode, IrNodeKind, Program, Register, Subroutine,
};
use puya_ir::op_utils::{MutatingRegisterContext, OpArg};
use puya_ir::types_::{IrType, PrimitiveIrType};

use super::puya_lib::{ARRAY_EXTEND_HELPER_ID, ARRAY_PUSH_HELPER_ID};

fn reg_node(reg: &Register, loc: Option<SourceLocation>) -> IrNode {
    IrNode::new_with_types(
        loc,
        IrNodeKind::Register(reg.clone()),
        vec![reg.ir_type.clone()],
    )
}

fn uint64_const(value: u64, loc: Option<SourceLocation>) -> IrNode {
    IrNode::new(
        loc,
        IrNodeKind::UInt64Constant {
            value,
            teal_alias: None,
            ir_type: IrType::uint64(),
        },
    )
}

fn const_u64_node(node: &IrNode, defs: &HashMap<Register, IrNode>) -> Option<u64> {
    match &node.kind {
        IrNodeKind::UInt64Constant { value, .. } => Some(*value),
        IrNodeKind::Register(reg) => defs.get(reg).and_then(|d| const_u64_node(d, defs)),
        _ => None,
    }
}

fn is_constant_ish(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    const_regs: &HashSet<Register>,
) -> bool {
    match &node.kind {
        IrNodeKind::BytesConstant { .. }
        | IrNodeKind::UInt64Constant { .. }
        | IrNodeKind::BigUIntConstant { .. }
        | IrNodeKind::AddressConstant { .. }
        | IrNodeKind::MethodConstant { .. } => true,
        IrNodeKind::Register(reg) => const_regs.contains(reg),
        IrNodeKind::Intrinsic {
            op: AVMOp::Bzero,
            args,
            ..
        } => args
            .first()
            .and_then(|a| const_u64_node(a, defs))
            .is_some(),
        _ => false,
    }
}

fn collect_defs(ops: &[IrNode]) -> HashMap<Register, IrNode> {
    let mut defs: HashMap<Register, Option<IrNode>> = HashMap::new();
    for op in ops {
        if let IrNodeKind::Assignment { targets, source } = &op.kind
            && targets.len() == 1
        {
            match defs.entry(targets[0].clone()) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(Some((**source).clone()));
                }
                std::collections::hash_map::Entry::Occupied(mut e) => {
                    e.insert(None);
                }
            }
        }
    }
    defs.into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect()
}

fn collect_const_regs(ops: &[IrNode], defs: &HashMap<Register, IrNode>) -> HashSet<Register> {
    let mut const_regs = HashSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for op in ops {
            let IrNodeKind::Assignment { targets, source } = &op.kind else {
                continue;
            };
            if targets.len() != 1 {
                continue;
            }
            let reg = &targets[0];
            if const_regs.contains(reg) {
                continue;
            }
            let is_const = match &source.kind {
                IrNodeKind::BytesConstant { .. }
                | IrNodeKind::UInt64Constant { .. }
                | IrNodeKind::BigUIntConstant { .. }
                | IrNodeKind::AddressConstant { .. }
                | IrNodeKind::MethodConstant { .. } => true,
                IrNodeKind::Register(src) => const_regs.contains(src),
                IrNodeKind::Intrinsic { op, args, .. } if is_const_foldable_op(*op) => {
                    !args.is_empty()
                        && args
                            .iter()
                            .all(|arg| is_constant_ish(arg, defs, &const_regs))
                }
                _ => false,
            };
            if is_const {
                const_regs.insert(reg.clone());
                changed = true;
            }
        }
    }
    const_regs
}

fn is_const_foldable_op(op: AVMOp) -> bool {
    matches!(
        op,
        AVMOp::Bzero
            | AVMOp::Extract
            | AVMOp::Extract3
            | AVMOp::ExtractUint16
            | AVMOp::ExtractUint32
            | AVMOp::ExtractUint64
            | AVMOp::Getbyte
            | AVMOp::Concat
            | AVMOp::Itob
            | AVMOp::Btoi
            | AVMOp::Add
            | AVMOp::Sub
            | AVMOp::Mul
            | AVMOp::Replace2
            | AVMOp::Replace3
            | AVMOp::Setbyte
            | AVMOp::Substring3
            | AVMOp::Len
    )
}

/// Computes a byte offset `base_offset + idx * elem_size`, emitting prelude ops
/// when the index is dynamic.
fn compute_offset(
    ctx: &mut MutatingRegisterContext,
    loc: Option<SourceLocation>,
    index: &IndexValue,
    elem_size: u64,
    base_offset: u64,
) -> Option<(Vec<IrNode>, IrNode)> {
    match index {
        IndexValue::Int(idx) if *idx >= 0 => {
            let prod = (*idx as u64).checked_mul(elem_size)?;
            let offset = base_offset.checked_add(prod)?;
            Some((Vec::new(), uint64_const(offset, loc)))
        }
        IndexValue::Int(_) => None,
        IndexValue::Value(idx_node) => {
            let mul = op_mul(
                ctx,
                loc.clone(),
                OpArg::Value((**idx_node).clone()),
                OpArg::Int(elem_size as i128),
                "array_offset",
            );
            if base_offset == 0 {
                let ops = ctx.take_inserted_ops();
                Some((ops, reg_node(&mul, loc)))
            } else {
                let add = op_add(
                    ctx,
                    loc.clone(),
                    OpArg::Value(reg_node(&mul, loc.clone())),
                    OpArg::Int(base_offset as i128),
                    "array_offset",
                );
                let ops = ctx.take_inserted_ops();
                Some((ops, reg_node(&add, loc)))
            }
        }
    }
}

fn array_header_info(base_type: &IrType) -> Option<(u64, u64, bool)> {
    let Encoding::Array {
        element,
        length_header,
        ..
    } = base_type.encoding()?
    else {
        return None;
    };
    if element.is_dynamic() || element.is_bit() {
        return None;
    }
    Some((
        element.checked_num_bytes() as u64,
        if *length_header { 2 } else { 0 },
        *length_header,
    ))
}

fn resolve_other_for_extend(
    items: &IrNode,
    num_items: &IrNode,
    defs: &HashMap<Register, IrNode>,
) -> Option<IrNode> {
    let items_src = match &items.kind {
        IrNodeKind::Register(reg) => defs.get(reg)?,
        _ => items,
    };
    let num_src = match &num_items.kind {
        IrNodeKind::Register(reg) => defs.get(reg)?,
        _ => num_items,
    };
    let IrNodeKind::Intrinsic {
        op: AVMOp::Extract,
        args: items_args,
        immediates,
        ..
    } = &items_src.kind
    else {
        return None;
    };
    if immediates.len() != 2
        || immediates[0] != puya_ir::models::IntrinsicImmediate::Int(2)
        || immediates[1] != puya_ir::models::IntrinsicImmediate::Int(0)
        || items_args.len() != 1
    {
        return None;
    }
    let IrNodeKind::Intrinsic {
        op: AVMOp::ExtractUint16,
        args: num_args,
        ..
    } = &num_src.kind
    else {
        return None;
    };
    if num_args.len() != 2 || num_args[0] != items_args[0] {
        return None;
    }
    match &num_args[1].kind {
        IrNodeKind::UInt64Constant { value: 0, .. } => Some(items_args[0].clone()),
        _ => None,
    }
}

fn rewrite_subroutine(sub: &mut Subroutine) {
    let old_body = std::mem::take(&mut sub.body);
    let mut ctx = MutatingRegisterContext::new("agg", sub.clone(), Vec::new());
    let mut new_body = Vec::with_capacity(old_body.len());
    for block in old_body {
        let defs = collect_defs(&block.ops);
        let mut const_regs = collect_const_regs(&block.ops, &defs);
        let mut new_ops = Vec::with_capacity(block.ops.len());
        for op in &block.ops {
            let IrNodeKind::Assignment { targets, source } = &op.kind else {
                new_ops.push(op.clone());
                continue;
            };
            if targets.len() != 1 {
                new_ops.push(op.clone());
                continue;
            }
            let loc = op.source_location.clone();

            // Rewrite fixed-element `ExtractValue` over encoded arrays.
            if let IrNodeKind::ExtractValue {
                base,
                base_type,
                indexes,
                check_bounds,
                ..
            } = &source.kind
                && !*check_bounds
                && indexes.len() == 1
                && let Some((elem_size, base_offset, _)) = array_header_info(base_type)
                && let Some((prelude, offset_node)) =
                    compute_offset(&mut ctx, loc.clone(), &indexes[0], elem_size, base_offset)
            {
                let extract = IrNode::intrinsic(
                    loc.clone(),
                    AVMOp::Extract3,
                    Vec::new(),
                    vec![
                        (**base).clone(),
                        offset_node,
                        uint64_const(elem_size, loc.clone()),
                    ],
                    None,
                    Some(vec![IrType::Primitive(PrimitiveIrType::Bytes)]),
                );
                new_ops.extend(prelude);
                new_ops.push(IrNode::new(
                    loc,
                    IrNodeKind::Assignment {
                        targets: targets.clone(),
                        source: Box::new(extract),
                    },
                ));
                continue;
            }

            // Rewrite fixed-element `ReplaceValue` over encoded arrays.
            if let IrNodeKind::ReplaceValue {
                base,
                base_type,
                indexes,
                value,
            } = &source.kind
                && indexes.len() == 1
                && let Some((elem_size, base_offset, _)) = array_header_info(base_type)
                && let Some((prelude, offset_node)) =
                    compute_offset(&mut ctx, loc.clone(), &indexes[0], elem_size, base_offset)
            {
                let replace = IrNode::intrinsic(
                    loc.clone(),
                    AVMOp::Replace3,
                    Vec::new(),
                    vec![(**base).clone(), offset_node, (**value).clone()],
                    None,
                    Some(vec![IrType::Primitive(PrimitiveIrType::Bytes)]),
                );
                new_ops.extend(prelude);
                new_ops.push(IrNode::new(
                    loc,
                    IrNodeKind::Assignment {
                        targets: targets.clone(),
                        source: Box::new(replace),
                    },
                ));
                continue;
            }

            // Rewrite `ArrayLength` over length-header arrays to raw `extract_uint16 0`.
            if let IrNodeKind::ArrayLength {
                base,
                array_encoding,
                ..
            } = &source.kind
                && matches!(
                    array_encoding,
                    Encoding::Array {
                        length_header: true,
                        ..
                    }
                )
            {
                let extract_len = IrNode::intrinsic(
                    loc.clone(),
                    AVMOp::ExtractUint16,
                    Vec::new(),
                    vec![(**base).clone(), uint64_const(0, loc.clone())],
                    None,
                    Some(vec![IrType::uint64()]),
                );
                new_ops.push(IrNode::new(
                    loc,
                    IrNodeKind::Assignment {
                        targets: targets.clone(),
                        source: Box::new(extract_len),
                    },
                ));
                continue;
            }

            // Rewrite `Array::extend` bridge ArrayConcat back to the compact
            // two-argument extend helper (removing caller-side tail/count preludes).
            if let IrNodeKind::ArrayConcat {
                base,
                array_encoding,
                items,
                num_items,
                ..
            } = &source.kind
                && matches!(
                    array_encoding,
                    Encoding::Array {
                        length_header: true,
                        ..
                    }
                )
                && let Some(other) = resolve_other_for_extend(items, num_items, &defs)
            {
                let invoke = IrNode::invoke(
                    loc,
                    ARRAY_EXTEND_HELPER_ID,
                    2,
                    1,
                    vec![IrType::bytes()],
                    vec![(**base).clone(), other],
                );
                new_ops.push(IrNode::new(
                    op.source_location.clone(),
                    IrNodeKind::Assignment {
                        targets: targets.clone(),
                        source: Box::new(invoke),
                    },
                ));
                continue;
            }

            // Rewrite unfused single-item ArrayConcat pushes.
            if let IrNodeKind::ArrayConcat {
                base,
                array_encoding,
                items,
                item_encoding,
                num_items,
                ..
            } = &source.kind
                && matches!(
                    array_encoding,
                    Encoding::Array {
                        length_header: true,
                        ..
                    }
                )
                && !item_encoding.is_dynamic()
                && !item_encoding.is_bit()
                && const_u64_node(num_items, &defs) == Some(1)
            {
                let base_node = (**base).clone();
                let items_node = (**items).clone();
                let base_const = is_constant_ish(&base_node, &defs, &const_regs);
                if base_const {
                    // Inline raw push byte ops so Puya constant propagation can fold
                    // constant array construction to literal bytes.
                    let array_len = op_extract_uint16(
                        &mut ctx,
                        loc.clone(),
                        OpArg::Value(base_node.clone()),
                        OpArg::Int(0),
                        "array_length",
                        None,
                    );
                    let new_len = op_add(
                        &mut ctx,
                        loc.clone(),
                        OpArg::Value(reg_node(&array_len, loc.clone())),
                        OpArg::Int(1),
                        "new_length",
                    );
                    let new_len_u16 = op_as_u16_bytes(
                        &mut ctx,
                        loc.clone(),
                        OpArg::Value(reg_node(&new_len, loc.clone())),
                        "new_length_u16",
                    );
                    let updated = op_replace(
                        &mut ctx,
                        loc.clone(),
                        OpArg::Value(base_node),
                        OpArg::Int(0),
                        OpArg::Value(reg_node(&new_len_u16, loc.clone())),
                        "updated_array",
                        None,
                    );
                    let result = op_concat(
                        &mut ctx,
                        loc.clone(),
                        OpArg::Value(reg_node(&updated, loc.clone())),
                        OpArg::Value(items_node),
                        "concat",
                        Some(IrType::bytes()),
                        None,
                    );
                    let prelude = ctx.take_inserted_ops();
                    new_ops.extend(prelude);
                    const_regs.insert(array_len);
                    const_regs.insert(new_len);
                    const_regs.insert(new_len_u16);
                    const_regs.insert(updated);
                    const_regs.insert(result.clone());
                    new_ops.push(IrNode::new(
                        loc.clone(),
                        IrNodeKind::Assignment {
                            targets: targets.clone(),
                            source: Box::new(reg_node(&result, loc)),
                        },
                    ));
                    continue;
                }
                let invoke = IrNode::invoke(
                    loc,
                    ARRAY_PUSH_HELPER_ID,
                    2,
                    1,
                    vec![IrType::bytes()],
                    vec![base_node, items_node],
                );
                new_ops.push(IrNode::new(
                    op.source_location.clone(),
                    IrNodeKind::Assignment {
                        targets: targets.clone(),
                        source: Box::new(invoke),
                    },
                ));
                continue;
            }

            new_ops.push(op.clone());
        }
        let mut new_block = block;
        new_block.ops = new_ops;
        new_body.push(new_block);
    }
    ctx.subroutine.body = new_body;
    let _ = ctx.logs;
    *sub = ctx.subroutine;
}

/// Rewrites unfused fixed-element aggregate nodes after `ssa.opt`.
pub fn lower_unfused_aggregate_nodes(program: &mut Program) {
    rewrite_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        rewrite_subroutine(sub);
    }
}
