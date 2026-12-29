//! Fuses whole-box struct updates after `ssa.opt`.
//!
//! Phase 4.1's `arc4_decode_bridge` / `arc4_encode_bridge` lower a field-level
//! mutation of a boxed `#[arc4_struct]` / tuple into:
//!
//! ```text
//! raw = box_read(key)
//! fields = decode_bytes<Tuple>(raw)
//! new_field = <array mutation of fields[i]>
//! encoded = bytes_encode<Tuple>(..., new_field, ...)
//! box_write(key, encoded)
//! ```
//!
//! Puya's `ReplaceAggregateBoxOps` can only fuse mutations expressed directly as
//! `ReplaceValue` on a `BoxRead` result (with array mutation bases extracted via
//! `ExtractValue`). This pass rewrites the round trip above into that shape so
//! the subsequent Puya optimization pass turns it into in-place box operations.
//! Only same-block, single-box, flat-tuple updates are handled; everything else
//! is left untouched.

use std::collections::{HashMap, HashSet};

use puya_common::SourceLocation;
use puya_ir::avm_ops::AVMOp;
use puya_ir::models::{
    Encoding, IndexValue, IrNode, IrNodeKind, Program, Register, Subroutine,
};
use puya_ir::op_utils::{IRRegisterContext, MutatingRegisterContext};
use puya_ir::types_::IrType;

fn reg_node(reg: &Register, loc: Option<SourceLocation>) -> IrNode {
    IrNode::new_with_types(
        loc,
        IrNodeKind::Register(reg.clone()),
        vec![reg.ir_type.clone()],
    )
}

fn fresh_reg(
    ctx: &mut MutatingRegisterContext,
    desc: &str,
    ty: IrType,
    loc: Option<SourceLocation>,
) -> Register {
    let name = ctx.next_tmp_name(desc);
    ctx.new_register(name, ty, loc)
}

#[derive(Clone)]
struct Def {
    op_idx: usize,
    source: IrNode,
}

fn build_defs(ops: &[IrNode]) -> HashMap<Register, Def> {
    let mut defs = HashMap::new();
    for (idx, op) in ops.iter().enumerate() {
        if let IrNodeKind::Assignment { targets, source } = &op.kind
            && targets.len() == 1
        {
            defs.insert(
                targets[0].clone(),
                Def {
                    op_idx: idx,
                    source: (**source).clone(),
                },
            );
        }
    }
    defs
}

fn resolve_copy<'a>(reg: &'a Register, defs: &'a HashMap<Register, Def>) -> Option<&'a Def> {
    let mut current = defs.get(reg)?;
    let mut guard = 0;
    while let IrNodeKind::Register(inner) = &current.source.kind {
        guard += 1;
        if guard > 32 {
            break;
        }
        let Some(next) = defs.get(inner) else {
            break;
        };
        if next.op_idx == current.op_idx {
            break;
        }
        current = next;
    }
    Some(current)
}

fn is_copy_of(reg: &Register, target: &Register, defs: &HashMap<Register, Def>) -> bool {
    if reg == target {
        return true;
    }
    let mut current = reg;
    for _ in 0..32 {
        let Some(def) = defs.get(current) else {
            return false;
        };
        match &def.source.kind {
            IrNodeKind::Register(inner) => {
                if inner == target {
                    return true;
                }
                current = inner;
            }
            _ => return false,
        }
    }
    false
}

fn is_same_key(a: &IrNode, b: &IrNode, defs: &HashMap<Register, Def>) -> bool {
    let a = match &a.kind {
        IrNodeKind::Register(reg) => defs
            .get(reg)
            .map(|d| &d.source)
            .unwrap_or(a),
        _ => a,
    };
    let b = match &b.kind {
        IrNodeKind::Register(reg) => defs
            .get(reg)
            .map(|d| &d.source)
            .unwrap_or(b),
        _ => b,
    };
    a.kind == b.kind
}

fn modifies_box(op: &IrNode, box_modifying: &HashSet<String>) -> bool {
    match &op.kind {
        IrNodeKind::BoxWrite { .. } => true,
        IrNodeKind::InvokeSubroutine { target_id, .. } => box_modifying.contains(target_id),
        IrNodeKind::Intrinsic { op, .. } => matches!(
            op,
            AVMOp::BoxPut
                | AVMOp::BoxDel
                | AVMOp::BoxCreate
                | AVMOp::BoxResize
                | AVMOp::BoxSplice
                | AVMOp::BoxReplace
                | AVMOp::AppBoxCreate
                | AVMOp::AppBoxDel
                | AVMOp::AppBoxPut
                | AVMOp::AppBoxReplace
                | AVMOp::AppBoxResize
                | AVMOp::AppBoxSplice
        ),
        _ => false,
    }
}

#[derive(Clone)]
struct LeafField {
    path: Vec<usize>,
    encoding: Encoding,
    ir_type: IrType,
}

fn flatten_leaves(
    encoding: &Encoding,
    ir_type: &IrType,
    path: &mut Vec<usize>,
    out: &mut Vec<LeafField>,
) -> Option<()> {
    match (encoding, ir_type) {
        (
            Encoding::Tuple {
                elements: enc_elements,
                ..
            },
            IrType::Tuple {
                elements: ir_elements,
                ..
            },
        ) if enc_elements.len() == ir_elements.len() => {
            for (idx, (enc, ir)) in enc_elements.iter().zip(ir_elements).enumerate() {
                path.push(idx);
                flatten_leaves(enc, ir, path, out)?;
                path.pop();
            }
            Some(())
        }
        (Encoding::Tuple { .. }, _) | (_, IrType::Tuple { .. }) => None,
        _ => {
            if ir_type.arity() != 1 {
                return None;
            }
            out.push(LeafField {
                path: path.clone(),
                encoding: encoding.clone(),
                ir_type: ir_type.clone(),
            });
            Some(())
        }
    }
}

fn tuple_leaves(encoding: &Encoding, ir_type: &IrType) -> Option<Vec<LeafField>> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    flatten_leaves(encoding, ir_type, &mut path, &mut out)?;
    if out.is_empty() {
        return None;
    }
    Some(out)
}

fn collect_box_modifying_subroutines(program: &Program) -> HashSet<String> {
    let mut modifying: HashSet<String> = HashSet::new();
    let all: Vec<&Subroutine> = program.all_subroutines().collect();
    // Fixed point: a subroutine modifies boxes if it directly does so or calls
    // another box-modifying subroutine.
    loop {
        let mut changed = false;
        for sub in &all {
            if modifying.contains(&sub.id) {
                continue;
            }
            let direct = sub.body.iter().any(|b| {
                b.ops.iter().chain(b.terminator.iter()).any(|op| match &op.kind {
                    IrNodeKind::BoxWrite { .. } => true,
                    IrNodeKind::Intrinsic { op, .. } => matches!(
                        op,
                        AVMOp::BoxPut
                            | AVMOp::BoxDel
                            | AVMOp::BoxCreate
                            | AVMOp::BoxResize
                            | AVMOp::BoxSplice
                            | AVMOp::BoxReplace
                            | AVMOp::AppBoxCreate
                            | AVMOp::AppBoxDel
                            | AVMOp::AppBoxPut
                            | AVMOp::AppBoxReplace
                            | AVMOp::AppBoxResize
                            | AVMOp::AppBoxSplice
                    ),
                    IrNodeKind::InvokeSubroutine { target_id, .. } => {
                        modifying.contains(target_id)
                    }
                    _ => false,
                })
            });
            if direct {
                modifying.insert(sub.id.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    modifying
}

struct Found {
    raw_reg: Register,
    decode_idx: usize,
    decoded_regs: Vec<Register>,
    tuple_encoding: Encoding,
    tuple_ir_type: IrType,
    encode_idx: usize,
    encode_values: Vec<IrNode>,
    write_idx: usize,
    write_key: IrNode,
    write_delete_first: bool,
    write_loc: Option<SourceLocation>,
}

fn find_pattern(
    ops: &[IrNode],
    defs: &HashMap<Register, Def>,
    box_modifying: &HashSet<String>,
) -> Option<Found> {
    for (read_idx, op) in ops.iter().enumerate() {
        let IrNodeKind::Assignment { targets, source } = &op.kind else {
            continue;
        };
        let IrNodeKind::BoxRead { key: read_key, .. } = &source.kind else {
            continue;
        };
        if targets.len() != 1 {
            continue;
        }
        let raw_reg = targets[0].clone();
        // Find the DecodeBytes consuming this BoxRead result.
        let mut decode: Option<(usize, Vec<Register>, Encoding, IrType)> = None;
        for (idx, cand) in ops.iter().enumerate().skip(read_idx + 1) {
            let IrNodeKind::Assignment { targets, source } = &cand.kind else {
                continue;
            };
            let IrNodeKind::DecodeBytes {
                encoding,
                value,
                ir_type,
                ..
            } = &source.kind
            else {
                continue;
            };
            let uses_raw = match &value.kind {
                IrNodeKind::Register(reg) => is_copy_of(reg, &raw_reg, defs),
                _ => false,
            };
            if uses_raw {
                decode = Some((idx, targets.clone(), encoding.clone(), ir_type.clone()));
                break;
            }
        }
        let Some((decode_idx, decoded_regs, tuple_encoding, tuple_ir_type)) = decode else {
            continue;
        };
        let Some(leaves) = tuple_leaves(&tuple_encoding, &tuple_ir_type) else {
            continue;
        };
        if decoded_regs.len() != leaves.len() {
            continue;
        }
        // Find a matching BoxWrite of the same key after decode.
        for (write_idx, write_op) in ops.iter().enumerate().skip(decode_idx + 1) {
            let IrNodeKind::BoxWrite {
                key: write_key,
                value: write_value,
                delete_first,
            } = &write_op.kind
            else {
                continue;
            };
            if !is_same_key(read_key, write_key, defs) {
                continue;
            }
            if ops[read_idx + 1..write_idx]
                .iter()
                .any(|op| modifies_box(op, box_modifying))
            {
                continue;
            }
            let write_val_reg = match &write_value.kind {
                IrNodeKind::Register(reg) => reg,
                _ => continue,
            };
            let Some(encode_def) = resolve_copy(write_val_reg, defs) else {
                continue;
            };
            let IrNodeKind::BytesEncode {
                encoding: encode_encoding,
                values: encode_values,
                values_type: encode_values_type,
                ..
            } = &encode_def.source.kind
            else {
                continue;
            };
            if *encode_encoding != tuple_encoding
                || *encode_values_type != tuple_ir_type
                || encode_values.len() != decoded_regs.len()
            {
                continue;
            }
            // Ensure no other box-modifying op between read and write.
            return Some(Found {
                raw_reg,
                decode_idx,
                decoded_regs,
                tuple_encoding,
                tuple_ir_type,
                encode_idx: encode_def.op_idx,
                encode_values: encode_values.clone(),
                write_idx,
                write_key: (**write_key).clone(),
                write_delete_first: *delete_first,
                write_loc: write_op.source_location.clone(),
            });
        }
    }
    None
}

fn rewrite_subroutine(sub: &mut Subroutine, box_modifying: &HashSet<String>) -> bool {
    let mut changed = false;
    let mut ctx = MutatingRegisterContext::new("sf", sub.clone(), Vec::new());
    let mut body = std::mem::take(&mut sub.body);
    for block in &mut body {
        loop {
            let defs = build_defs(&block.ops);
            let Some(found) = find_pattern(&block.ops, &defs, box_modifying) else {
                break;
            };
            let leaves = tuple_leaves(&found.tuple_encoding, &found.tuple_ir_type).unwrap();
            // Determine changed fields.
            let mut changed_fields: Vec<usize> = Vec::new();
            for (i, value) in found.encode_values.iter().enumerate() {
                let unchanged = match &value.kind {
                    IrNodeKind::Register(reg) => {
                        is_copy_of(reg, &found.decoded_regs[i], &defs)
                    }
                    _ => value == &reg_node(&found.decoded_regs[i], None),
                };
                if !unchanged {
                    changed_fields.push(i);
                }
            }
            if changed_fields.is_empty() {
                break;
            }
            // For every changed field, check whether its new value is an array
            // mutation whose base is the decoded field register; if so, rewrite
            // that base to an ExtractValue on the raw tuple bytes.
            let mut insert_before: HashMap<usize, Vec<IrNode>> = HashMap::new();
            let mut patched_ops: HashMap<usize, IrNode> = HashMap::new();
            let mut field_encoded_values: Vec<(usize, IrNode)> = Vec::new();
            let mut insert_at = found.encode_idx;
            let loc = found.write_loc.clone();
            let tuple_base_type = IrType::encoded(found.tuple_encoding.clone());
            for &field_idx in &changed_fields {
                let leaf = &leaves[field_idx];
                let new_value = found.encode_values[field_idx].clone();
                let field_encoding = leaf.encoding.clone();
                let field_ir_type = leaf.ir_type.clone();
                let field_encoded_ty = IrType::encoded(field_encoding.clone());
                let mut encoded_value = None;
                if let IrNodeKind::Register(nreg) = &new_value.kind
                    && let Some(def) = defs.get(nreg)
                    && def.op_idx < found.write_idx
                    && def.op_idx > found.decode_idx
                {
                    let mut_extract = |ctx: &mut MutatingRegisterContext, path: &[usize]| {
                        let ext_reg = fresh_reg(
                            ctx,
                            "field_extract",
                            field_encoded_ty.clone(),
                            loc.clone(),
                        );
                        let indexes = path
                            .iter()
                            .map(|idx| IndexValue::Int(*idx as i64))
                            .collect();
                        let ext = IrNode::new(
                            loc.clone(),
                            IrNodeKind::ExtractValue {
                                base: Box::new(reg_node(&found.raw_reg, loc.clone())),
                                base_type: tuple_base_type.clone(),
                                indexes,
                                check_bounds: false,
                                ir_type: field_encoded_ty.clone(),
                            },
                        );
                        let assignment = IrNode::new(
                            loc.clone(),
                            IrNodeKind::Assignment {
                                targets: vec![ext_reg.clone()],
                                source: Box::new(ext),
                            },
                        );
                        (ext_reg, assignment)
                    };
                    match &def.source.kind {
                        IrNodeKind::ArrayConcat { base, .. }
                        | IrNodeKind::ArrayPop { base, .. }
                        | IrNodeKind::ReplaceValue { base, .. } => {
                            let base_is_field = match &base.kind {
                                IrNodeKind::Register(reg) => {
                                    is_copy_of(reg, &found.decoded_regs[field_idx], &defs)
                                }
                                _ => false,
                            };
                            if base_is_field
                                && field_ir_type == field_encoded_ty
                            {
                                let (ext_reg, assignment) =
                                    mut_extract(&mut ctx, &leaf.path);
                                insert_before
                                    .entry(def.op_idx)
                                    .or_default()
                                    .push(assignment);
                                let mut patched_source = def.source.clone();
                                match &mut patched_source.kind {
                                    IrNodeKind::ArrayConcat { base, .. }
                                    | IrNodeKind::ArrayPop { base, .. }
                                    | IrNodeKind::ReplaceValue { base, .. } => {
                                        **base = reg_node(&ext_reg, loc.clone());
                                    }
                                    _ => {}
                                }
                                patched_ops.insert(
                                    def.op_idx,
                                    IrNode::new(
                                        ops_loc(&block.ops[def.op_idx]),
                                        IrNodeKind::Assignment {
                                            targets: match &block.ops[def.op_idx].kind {
                                                IrNodeKind::Assignment { targets, .. } => {
                                                    targets.clone()
                                                }
                                                _ => Vec::new(),
                                            },
                                            source: Box::new(patched_source),
                                        },
                                    ),
                                );
                                encoded_value = Some(reg_node(nreg, loc.clone()));
                            }
                        }
                        _ => {}
                    }
                }
                let encoded = if let Some(v) = encoded_value {
                    v
                } else if let IrType::Encoded { encoding } = &field_ir_type {
                    if encoding == &field_encoding {
                        new_value
                    } else {
                        let reg = fresh_reg(
                            &mut ctx,
                            "field_encode",
                            IrType::bytes(),
                            loc.clone(),
                        );
                        let enc = IrNode::new(
                            loc.clone(),
                            IrNodeKind::BytesEncode {
                                encoding: field_encoding.clone(),
                                values: vec![new_value],
                                values_type: field_ir_type.clone(),
                                error_message_override: None,
                            },
                        );
                        insert_before.entry(insert_at).or_default().push(IrNode::new(
                            loc.clone(),
                            IrNodeKind::Assignment {
                                targets: vec![reg.clone()],
                                source: Box::new(enc),
                            },
                        ));
                        insert_at = found.write_idx;
                        reg_node(&reg, loc.clone())
                    }
                } else {
                    let reg = fresh_reg(
                        &mut ctx,
                        "field_encode",
                        IrType::bytes(),
                        loc.clone(),
                    );
                    let enc = IrNode::new(
                        loc.clone(),
                        IrNodeKind::BytesEncode {
                            encoding: field_encoding.clone(),
                            values: vec![new_value],
                            values_type: field_ir_type.clone(),
                            error_message_override: None,
                        },
                    );
                    insert_before.entry(insert_at).or_default().push(IrNode::new(
                        loc.clone(),
                        IrNodeKind::Assignment {
                            targets: vec![reg.clone()],
                            source: Box::new(enc),
                        },
                    ));
                    insert_at = found.write_idx;
                    reg_node(&reg, loc.clone())
                };
                field_encoded_values.push((field_idx, encoded));
            }
            if field_encoded_values.is_empty() {
                break;
            }
            // Build the ReplaceValue chain and update the BoxWrite value.
            let mut current = reg_node(&found.raw_reg, loc.clone());
            for (field_idx, encoded_value) in &field_encoded_values {
                let rep_reg = fresh_reg(
                    &mut ctx,
                    "box_update",
                    IrType::bytes(),
                    loc.clone(),
                );
                let indexes = leaves[*field_idx]
                    .path
                    .iter()
                    .map(|idx| IndexValue::Int(*idx as i64))
                    .collect();
                let rep = IrNode::new(
                    loc.clone(),
                    IrNodeKind::ReplaceValue {
                        base: Box::new(current.clone()),
                        base_type: tuple_base_type.clone(),
                        indexes,
                        value: Box::new(encoded_value.clone()),
                    },
                );
                insert_before.entry(found.write_idx).or_default().push(IrNode::new(
                    loc.clone(),
                    IrNodeKind::Assignment {
                        targets: vec![rep_reg.clone()],
                        source: Box::new(rep),
                    },
                ));
                current = reg_node(&rep_reg, loc.clone());
            }
            let mut patched_write = IrNode::new(
                found.write_loc.clone(),
                IrNodeKind::BoxWrite {
                    key: Box::new(found.write_key.clone()),
                    value: Box::new(current),
                    delete_first: found.write_delete_first,
                },
            );
            patched_write.source_location = found.write_loc.clone();
            patched_ops.insert(found.write_idx, patched_write);
            // Rebuild ops with insertions and patches.
            let mut new_ops = Vec::with_capacity(block.ops.len() + 4);
            for (idx, op) in block.ops.drain(..).enumerate() {
                if let Some(pre) = insert_before.get(&idx) {
                    new_ops.extend(pre.iter().cloned());
                }
                if let Some(patch) = patched_ops.get(&idx) {
                    new_ops.push(patch.clone());
                } else {
                    new_ops.push(op);
                }
            }
            block.ops = new_ops;
            changed = true;
            // Continue scanning the same block for other box update patterns.
            continue;
        }
    }
    ctx.subroutine.body = body;
    let _ = ctx.logs;
    *sub = ctx.subroutine;
    changed
}

fn ops_loc(op: &IrNode) -> Option<SourceLocation> {
    op.source_location.clone()
}

/// Rewrites boxed struct field/array updates into direct `ReplaceValue` form so
/// Puya's `ReplaceAggregateBoxOps` can fuse them. Returns whether anything changed.
pub fn fuse_box_struct_updates(program: &mut Program) -> bool {
    let box_modifying = collect_box_modifying_subroutines(program);
    let mut changed = rewrite_subroutine(&mut program.main, &box_modifying);
    for sub in &mut program.subroutines {
        changed |= rewrite_subroutine(sub, &box_modifying);
    }
    changed
}
