//! Minimal embedded implementations of the `_puya_lib` subroutines referenced by
//! high-level aggregate/box IR nodes emitted from the Rust SDK bridge.
//!
//! The vendored `puya-ir` crate lowers `ArrayConcat`, `ArrayPop`, `ExtractValue`,
//! `ReplaceValue`, `BoxRead`/`BoxWrite` fusion, etc. into calls to canonical
//! `_puya_lib.*` subroutines. Puya's own compiler embeds those subroutines from
//! AWST; rust-avm cannot depend on `puya-awst`, so we construct semantically
//! identical Puya IR subroutines here and add them to the program before
//! optimization (unused ones are removed by Puya's dead-code elimination).

use puya_common::AvmBytesEncoding;
use puya_ir::avm_ops::AVMOp;
use puya_ir::builder::aggregates::ops::*;
use puya_ir::models::{
    BasicBlock, IntrinsicImmediate, IrNode, IrNodeKind, Register, Subroutine,
};
use puya_ir::op_utils::{IRRegisterContext, MutatingRegisterContext, OpArg, assign_intrinsic_op};
use puya_ir::types_::IrType;

pub const ARRAY_PUSH_HELPER_ID: &str = "_rust_avm.array_push_fixed";
pub const ARRAY_EXTEND_HELPER_ID: &str = "_rust_avm.array_extend_fixed";

fn reg_node(reg: &Register) -> IrNode {
    IrNode::new_with_types(
        None,
        IrNodeKind::Register(reg.clone()),
        vec![reg.ir_type.clone()],
    )
}

fn reg_arg(reg: &Register) -> OpArg {
    OpArg::Value(reg_node(reg))
}

fn build_subroutine(
    id: &str,
    params: &[(&str, IrType)],
    returns: Vec<IrType>,
    build: impl FnOnce(&mut MutatingRegisterContext, &[Register]) -> Vec<IrNode>,
) -> Subroutine {
    let parameters: Vec<Register> = params
        .iter()
        .map(|(name, ty)| Register::new(*name, 0, ty.clone(), None))
        .collect();
    let template = Subroutine::new(
        id,
        id,
        None,
        parameters.clone(),
        returns,
        Vec::new(),
        None,
    );
    let mut ctx = MutatingRegisterContext::new(id, template, Vec::new());
    let result = build(&mut ctx, &parameters);
    let ops = ctx.take_inserted_ops();
    let mut block = BasicBlock::new(0, None);
    block.ops = ops;
    block.terminator = Some(IrNode::new(
        None,
        IrNodeKind::SubroutineReturn { result },
    ));
    ctx.subroutine.body = vec![block];
    ctx.subroutine
}

fn empty_bytes_node() -> IrNode {
    IrNode::new(
        None,
        IrNodeKind::BytesConstant {
            value: Vec::new(),
            encoding: AvmBytesEncoding::Unknown,
            ir_type: IrType::sized_bytes(0),
        },
    )
}

fn intrinsic_void(ctx: &mut MutatingRegisterContext, op: AVMOp, args: Vec<IrNode>) {
    ctx.add_op(IrNode::intrinsic(None, op, Vec::new(), args, None, None));
}

fn dynamic_array_concat_fixed() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.arc4.dynamic_array_concat_fixed",
        &[
            ("array", bytes.clone()),
            ("new_items_bytes", bytes.clone()),
            ("new_items_count", u64t.clone()),
        ],
        vec![bytes.clone()],
        |ctx, p| {
            let array_len = op_extract_uint16(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                "array_length",
                None,
            );
            let new_array_length = op_add(
                ctx,
                None,
                reg_arg(&array_len),
                reg_arg(&p[2]),
                "add",
            );
            let new_len_u16 = op_as_u16_bytes(
                ctx,
                None,
                reg_arg(&new_array_length),
                "new_len_u16",
            );
            let result = op_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                reg_arg(&new_len_u16),
                "updated_array",
                None,
            );
            let concatenated = op_concat(
                ctx,
                None,
                reg_arg(&result),
                reg_arg(&p[1]),
                "concat",
                Some(bytes.clone()),
                None,
            );
            vec![reg_node(&concatenated)]
        },
    )
}

fn dynamic_array_pop_fixed_size() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.arc4.dynamic_array_pop_fixed_size",
        &[
            ("array", bytes.clone()),
            ("fixed_byte_size", u64t.clone()),
        ],
        vec![bytes.clone()],
        |ctx, p| {
            let total_len = op_len(ctx, None, reg_arg(&p[0]), "len");
            let trimmed_end = op_sub(
                ctx,
                None,
                reg_arg(&total_len),
                reg_arg(&p[1]),
                "sub",
            );
            let result = op_substring3(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                reg_arg(&trimmed_end),
                "result",
            );
            let array_length = op_extract_uint16(
                ctx,
                None,
                reg_arg(&result),
                OpArg::Int(0),
                "array_length",
                None,
            );
            let length_minus_1 = op_sub(
                ctx,
                None,
                reg_arg(&array_length),
                OpArg::Int(1),
                "length_minus_1",
            );
            let new_len_u16 = op_as_u16_bytes(
                ctx,
                None,
                reg_arg(&length_minus_1),
                "new_len_u16",
            );
            let updated = op_replace(
                ctx,
                None,
                reg_arg(&result),
                OpArg::Int(0),
                reg_arg(&new_len_u16),
                "updated_array",
                None,
            );
            vec![reg_node(&updated)]
        },
    )
}

fn r_trim() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.arc4.r_trim",
        &[("b", bytes.clone()), ("n", u64t.clone())],
        vec![bytes.clone()],
        |ctx, p| {
            let total_len = op_len(ctx, None, reg_arg(&p[0]), "len");
            let end = op_sub(ctx, None, reg_arg(&total_len), reg_arg(&p[1]), "sub");
            let result = op_substring3(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                reg_arg(&end),
                "trimmed",
            );
            vec![reg_node(&result)]
        },
    )
}

fn dynamic_assert_index() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.arc4.dynamic_assert_index",
        &[("array", bytes.clone()), ("index", u64t.clone())],
        Vec::new(),
        |ctx, p| {
            let length = op_extract_uint16(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                "array_length",
                None,
            );
            let ok = op_lt(ctx, None, reg_arg(&p[1]), reg_arg(&length), "lt");
            op_assert_value(ctx, None, reg_node(&ok), "index out of bounds");
            Vec::new()
        },
    )
}

fn box_dynamic_array_pop_fixed_size() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.box_arc4.box_dynamic_array_pop_fixed_size",
        &[
            ("box_key", bytes.clone()),
            ("array_offset", u64t.clone()),
            ("fixed_byte_size", u64t.clone()),
        ],
        Vec::new(),
        |ctx, p| {
            let old_len = op_box_extract_u16(ctx, None, reg_arg(&p[0]), reg_arg(&p[1]));
            let new_len =
                op_sub(ctx, None, reg_arg(&old_len), OpArg::Int(1), "new_arr_len");
            let new_len_u16 =
                op_as_u16_bytes(ctx, None, reg_arg(&new_len), "new_arr_len_u16");
            let replace_op = op_box_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                reg_arg(&p[1]),
                reg_arg(&new_len_u16),
                None,
            );
            ctx.add_op(replace_op);
            let data_offset = op_add(
                ctx,
                None,
                reg_arg(&p[1]),
                OpArg::Int(2),
                "data_offset",
            );
            let len_bytes_prod = op_mul(
                ctx,
                None,
                reg_arg(&new_len),
                reg_arg(&p[2]),
                "mul",
            );
            let popped_offset = op_add(
                ctx,
                None,
                reg_arg(&data_offset),
                reg_arg(&len_bytes_prod),
                "popped_item_offset",
            );
            intrinsic_void(
                ctx,
                AVMOp::BoxSplice,
                vec![
                    reg_node(&p[0]),
                    reg_node(&popped_offset),
                    reg_node(&p[2]),
                    empty_bytes_node(),
                ],
            );
            let box_len_intr = IrNode::intrinsic(
                None,
                AVMOp::BoxLen,
                Vec::new(),
                vec![reg_node(&p[0])],
                None,
                None,
            );
            let values = ctx.materialise_value_provider(
                box_len_intr,
                &["box_size".to_string(), "exists".to_string()],
            );
            let box_size = values
                .first()
                .cloned()
                .unwrap_or_else(|| reg_node(&p[1]));
            let new_box_size = op_sub(
                ctx,
                None,
                OpArg::Value(box_size),
                reg_arg(&p[2]),
                "new_size",
            );
            intrinsic_void(
                ctx,
                AVMOp::BoxResize,
                vec![reg_node(&p[0]), reg_node(&new_box_size)],
            );
            Vec::new()
        },
    )
}

fn box_dynamic_array_concat_fixed() -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        "_puya_lib.box_arc4.box_dynamic_array_concat_fixed",
        &[
            ("box_key", bytes.clone()),
            ("array_offset", u64t.clone()),
            ("new_items_bytes", bytes.clone()),
            ("new_items_count", u64t.clone()),
            ("fixed_element_size", u64t.clone()),
        ],
        Vec::new(),
        |ctx, p| {
            let old_len = op_box_extract_u16(ctx, None, reg_arg(&p[0]), reg_arg(&p[1]));
            let box_len_intr = IrNode::intrinsic(
                None,
                AVMOp::BoxLen,
                Vec::new(),
                vec![reg_node(&p[0])],
                None,
                None,
            );
            let values = ctx.materialise_value_provider(
                box_len_intr,
                &["box_size".to_string(), "exists".to_string()],
            );
            let box_size = values
                .first()
                .cloned()
                .unwrap_or_else(|| reg_node(&p[2]));
            let delta = op_mul(
                ctx,
                None,
                reg_arg(&p[3]),
                reg_arg(&p[4]),
                "delta",
            );
            let new_box_size = op_add(
                ctx,
                None,
                OpArg::Value(box_size),
                reg_arg(&delta),
                "new_box_size",
            );
            intrinsic_void(
                ctx,
                AVMOp::BoxResize,
                vec![reg_node(&p[0]), reg_node(&new_box_size)],
            );
            let new_len = op_add(
                ctx,
                None,
                reg_arg(&old_len),
                reg_arg(&p[3]),
                "new_arr_len",
            );
            let new_len_u16 = op_as_u16_bytes(ctx, None, reg_arg(&new_len), "new_arr_len_u16");
            let replace_op = op_box_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                reg_arg(&p[1]),
                reg_arg(&new_len_u16),
                None,
            );
            ctx.add_op(replace_op);
            let data_offset = op_add(
                ctx,
                None,
                reg_arg(&p[1]),
                OpArg::Int(2),
                "data_offset",
            );
            let tail_offset = op_mul(
                ctx,
                None,
                reg_arg(&old_len),
                reg_arg(&p[4]),
                "tail_offset",
            );
            let end_of_array_offset = op_add(
                ctx,
                None,
                reg_arg(&data_offset),
                reg_arg(&tail_offset),
                "end_of_array_offset",
            );
            intrinsic_void(
                ctx,
                AVMOp::BoxSplice,
                vec![
                    reg_node(&p[0]),
                    reg_node(&end_of_array_offset),
                    IrNode::new(
                        None,
                        IrNodeKind::UInt64Constant {
                            value: 0,
                            teal_alias: None,
                            ir_type: IrType::uint64(),
                        },
                    ),
                    reg_node(&p[2]),
                ],
            );
            Vec::new()
        },
    )
}

fn box_update_offset(sub_id: &str, is_inc: bool) -> Subroutine {
    let bytes = IrType::bytes();
    let u64t = IrType::uint64();
    build_subroutine(
        sub_id,
        &[
            ("box_key", bytes.clone()),
            ("offset", u64t.clone()),
            ("value", u64t.clone()),
        ],
        Vec::new(),
        |ctx, p| {
            let cur = op_box_extract_u16(ctx, None, reg_arg(&p[0]), reg_arg(&p[1]));
            let updated = if is_inc {
                op_add(ctx, None, reg_arg(&cur), reg_arg(&p[2]), "new_offset")
            } else {
                op_sub(ctx, None, reg_arg(&cur), reg_arg(&p[2]), "new_offset")
            };
            let updated_u16 = op_as_u16_bytes(ctx, None, reg_arg(&updated), "new_offset_u16");
            let replace_op = op_box_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                reg_arg(&p[1]),
                reg_arg(&updated_u16),
                None,
            );
            ctx.add_op(replace_op);
            Vec::new()
        },
    )
}

fn array_extend_fixed() -> Subroutine {
    let bytes = IrType::bytes();
    build_subroutine(
        ARRAY_EXTEND_HELPER_ID,
        &[("array", bytes.clone()), ("other", bytes.clone())],
        vec![bytes.clone()],
        |ctx, p| {
            let a_len = op_extract_uint16(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                "array_length",
                None,
            );
            let b_len = op_extract_uint16(
                ctx,
                None,
                reg_arg(&p[1]),
                OpArg::Int(0),
                "other_length",
                None,
            );
            let new_len = op_add(
                ctx,
                None,
                reg_arg(&a_len),
                reg_arg(&b_len),
                "new_length",
            );
            let new_len_u16 =
                op_as_u16_bytes(ctx, None, reg_arg(&new_len), "new_length_u16");
            let updated = op_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                reg_arg(&new_len_u16),
                "updated_array",
                None,
            );
            let tail = assign_intrinsic_op(
                ctx,
                "tail",
                AVMOp::Extract,
                vec![reg_arg(&p[1])],
                None,
                Some(vec![
                    IntrinsicImmediate::Int(2),
                    IntrinsicImmediate::Int(0),
                ]),
                None,
                None,
            );
            let result = op_concat(
                ctx,
                None,
                reg_arg(&updated),
                reg_arg(&tail),
                "concat",
                Some(bytes.clone()),
                None,
            );
            vec![reg_node(&result)]
        },
    )
}

fn array_push_fixed() -> Subroutine {
    let bytes = IrType::bytes();
    build_subroutine(
        ARRAY_PUSH_HELPER_ID,
        &[("array", bytes.clone()), ("item", bytes.clone())],
        vec![bytes.clone()],
        |ctx, p| {
            let array_len = op_extract_uint16(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                "array_length",
                None,
            );
            let new_len = op_add(
                ctx,
                None,
                reg_arg(&array_len),
                OpArg::Int(1),
                "new_length",
            );
            let new_len_u16 =
                op_as_u16_bytes(ctx, None, reg_arg(&new_len), "new_length_u16");
            let updated = op_replace(
                ctx,
                None,
                reg_arg(&p[0]),
                OpArg::Int(0),
                reg_arg(&new_len_u16),
                "updated_array",
                None,
            );
            let result = op_concat(
                ctx,
                None,
                reg_arg(&updated),
                reg_arg(&p[1]),
                "concat",
                Some(bytes.clone()),
                None,
            );
            vec![reg_node(&result)]
        },
    )
}

/// Returns all embedded `_puya_lib` subroutines required by high-level aggregate/box
/// operations emitted by the Rust bridge.
pub fn embedded_subroutines() -> Vec<Subroutine> {
    vec![
        array_push_fixed(),
        array_extend_fixed(),
        dynamic_array_concat_fixed(),
        dynamic_array_pop_fixed_size(),
        r_trim(),
        dynamic_assert_index(),
        box_dynamic_array_pop_fixed_size(),
        box_dynamic_array_concat_fixed(),
        box_update_offset("_puya_lib.box_arc4.box_update_offset_inc", true),
        box_update_offset("_puya_lib.box_arc4.box_update_offset_dec", false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op_position(sub: &Subroutine, op: AVMOp) -> Option<usize> {
        sub.body.first()?.ops.iter().position(|node| match &node.kind {
            IrNodeKind::Intrinsic { op: actual, .. } => *actual == op,
            IrNodeKind::Assignment { source, .. } => matches!(
                &source.kind,
                IrNodeKind::Intrinsic { op: actual, .. } if *actual == op
            ),
            _ => false,
        })
    }

    #[test]
    fn embedded_subroutines_validate_as_ssa() {
        let subs = embedded_subroutines();
        assert!(subs.iter().any(|s| s.id == ARRAY_PUSH_HELPER_ID));
        assert!(subs.iter().any(|s| s.id == ARRAY_EXTEND_HELPER_ID));
        assert!(subs.iter().any(|s| s.id == "_puya_lib.box_arc4.box_dynamic_array_concat_fixed"));
        assert!(subs.iter().any(|s| s.id == "_puya_lib.box_arc4.box_dynamic_array_pop_fixed_size"));
        for sub in subs {
            sub.validate_with_ssa()
                .unwrap_or_else(|err| panic!("embedded subroutine {} invalid: {err}", sub.id));
        }
    }

    #[test]
    fn box_large_array_helpers_preserve_resize_splice_ordering() {
        let subs = embedded_subroutines();
        let grow = subs
            .iter()
            .find(|s| s.id == "_puya_lib.box_arc4.box_dynamic_array_concat_fixed")
            .expect("grow helper");
        let resize = op_position(grow, AVMOp::BoxResize).expect("resize op");
        let splice = op_position(grow, AVMOp::BoxSplice).expect("splice op");
        assert!(
            resize < splice,
            "growth must box_resize before box_splice (resize={resize}, splice={splice})"
        );

        let shrink = subs
            .iter()
            .find(|s| s.id == "_puya_lib.box_arc4.box_dynamic_array_pop_fixed_size")
            .expect("shrink helper");
        let splice = op_position(shrink, AVMOp::BoxSplice).expect("splice op");
        let resize = op_position(shrink, AVMOp::BoxResize).expect("resize op");
        assert!(
            splice < resize,
            "shrink must box_splice before box_resize (splice={splice}, resize={resize})"
        );
    }
}
