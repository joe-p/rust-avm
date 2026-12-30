//! ARC-56 template variable collection from Puya IR / assembled output.
//!
//! Mirrors the former legacy `TemplateInt`/`TemplateBytes` scan: every
//! `TMPL_`-prefixed template variable name is stripped to its ARC-56 key and mapped to
//! `AVMUint64` or `AVMBytes` according to its AVM slot type, using a deterministic
//! `BTreeMap` for ARC-56 JSON emission.

use std::collections::BTreeMap;

use puya_common::AvmType;
use puya_ir::visitor::IrVisitor;
use puya_ir::{IrNode, IrNodeKind, IrType, Program};
use puya_teal::models::{BytesConstKey, IntConstKey, TealOpKind, TemplateVarOpCode};
use puya_ussemble::AssembleContext;
use rustc_middle::ty::{self, Ty, TyCtxt, TypingEnv, UintTy};

use crate::attrs;

/// ARC-56 template variable AVM execution types: stripped name -> `AVMUint64` / `AVMBytes`.
///
/// This legacy map is what TEAL/IR scanning can infer without Rust type information. Typed
/// template-variable capture keeps the concrete ARC-56 display type separately in
/// [`TemplateVarTypes`].
pub type TemplateVars = BTreeMap<String, &'static str>;

/// Typed ARC-56 template variable display types: stripped name -> ARC-56 type string
/// (e.g. `address`, `string`, `byte[32]`, `uint64`, `bool`, `AVMBytes`, or a struct name).
pub type TemplateVarTypes = BTreeMap<String, String>;

const ARC56_UINT64: &str = "AVMUint64";
const ARC56_BYTES: &str = "AVMBytes";

/// Strips the default `TMPL_` prefix once, yielding the ARC-56 `templateVariables` key.
pub fn strip_tmpl_prefix(name: &str) -> String {
    name.strip_prefix("TMPL_").unwrap_or(name).to_string()
}

/// Maps a pure Rust ADT description to an ARC-56 template-variable display type.
///
/// The raw native byte/string/bigint types use the reference AVM labels where the template
/// value is a native AVM slot rather than an ARC-4 encoded value:
/// - `Address` -> `address`
/// - native `String` -> `string`
/// - `FixedBytes<N>` -> `byte[N]`
/// - `Bytes` / `BigUInt` -> `AVMBytes`
/// - `AppId` / `AssetId` -> `uint64`
/// - `#[arc4_struct]` / `#[packed]` named structs -> their struct name
///
/// Returns `None` for ADTs with no known display mapping so callers can fall back to the AVM
/// execution label (`AVMUint64` / `AVMBytes`).
fn display_type_for_adt_path(
    path: &str,
    consts: &[Option<u64>],
    is_opaque_bytes: bool,
    is_named_struct: bool,
    struct_name: &str,
) -> Option<String> {
    if is_opaque_bytes {
        if path.ends_with("::Address") {
            return Some("address".to_string());
        }
        if path.ends_with("::String") {
            return Some("string".to_string());
        }
        if path.ends_with("::FixedBytes") {
            return consts
                .first()
                .copied()
                .flatten()
                .map(|n| format!("byte[{n}]"));
        }
        if path.ends_with("::Bytes") || path.ends_with("::BigUInt") {
            return Some(ARC56_BYTES.to_string());
        }
        // Other opaque byte handles map to native AVM bytes.
        return Some(ARC56_BYTES.to_string());
    }
    if path.ends_with("::arc4::UInt") {
        return consts
            .first()
            .copied()
            .flatten()
            .map(|bits| format!("uint{bits}"));
    }
    if path.ends_with("::arc4::UFixed") {
        let bits = consts.first().copied().flatten();
        let m = consts.get(1).copied().flatten();
        return match (bits, m) {
            (Some(bits), Some(m)) => Some(format!("ufixed{bits}x{m}")),
            _ => None,
        };
    }
    if path.ends_with("::arc4::Bool") {
        return Some("bool".to_string());
    }
    if path.ends_with("::arc4::String") {
        return Some("string".to_string());
    }
    if path.ends_with("::DynamicBytes") {
        return Some("byte[]".to_string());
    }
    if path.ends_with("::AppId") || path.ends_with("::AssetId") {
        return Some("uint64".to_string());
    }
    if is_named_struct {
        return Some(struct_name.to_string());
    }
    None
}

fn display_type_for_primitive(name: &str) -> Option<String> {
    let display = match name {
        "bool" => "bool",
        "u8" => "uint8",
        "u16" => "uint16",
        "u32" => "uint32",
        "u64" | "usize" => "uint64",
        _ => return None,
    };
    Some(display.to_string())
}

/// Derives the ARC-56 template-variable display type for a monomorphized Rust type.
///
/// This is intentionally independent of the AVM execution slot type: callers still lower the
/// template variable as `uint64` or `bytes` based on the intrinsic used. Returns `None` when no
/// concrete display mapping is known (fallback to the collected `AVMUint64`/`AVMBytes` label).
pub fn template_var_display_type<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<String> {
    let ty = tcx.normalize_erasing_regions(
        TypingEnv::fully_monomorphized(),
        ty::Unnormalized::new_wip(ty),
    );
    match ty.kind() {
        ty::Bool => display_type_for_primitive("bool"),
        ty::Uint(UintTy::U8) => display_type_for_primitive("u8"),
        ty::Uint(UintTy::U16) => display_type_for_primitive("u16"),
        ty::Uint(UintTy::U32) => display_type_for_primitive("u32"),
        ty::Uint(UintTy::U64) => display_type_for_primitive("u64"),
        ty::Uint(UintTy::Usize) => display_type_for_primitive("usize"),
        ty::Tuple(elems) if elems.is_empty() => Some("void".to_string()),
        ty::Tuple(elems) => {
            let mut parts = Vec::with_capacity(elems.len());
            for elem in elems {
                parts.push(template_var_display_type(tcx, elem)?);
            }
            Some(format!("({})", parts.join(",")))
        }
        ty::Array(elem, len_const) => {
            let len = len_const.try_to_target_usize(tcx)?;
            if matches!(elem.kind(), ty::Uint(UintTy::U8)) {
                Some(format!("byte[{len}]"))
            } else {
                Some(format!("{}[{len}]", template_var_display_type(tcx, elem)?))
            }
        }
        ty::Adt(adt_def, args) => {
            let path = crate::lower::canonical_def_path(tcx, adt_def.did());
            if (path.ends_with("::AvmVec")
                || path.ends_with("::Array")
                || path.ends_with("::ImmutableArray")
                || path.ends_with("::ReferenceArray"))
                && let Some(elem_ty) = args.types().next()
            {
                return Some(format!(
                    "{}[]",
                    template_var_display_type(tcx, elem_ty)?
                ));
            }
            if (path.ends_with("::FixedArray") || path.ends_with("::ImmutableFixedArray"))
                && let Some(elem_ty) = args.types().next()
            {
                let n = args
                    .consts()
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))?;
                return Some(format!(
                    "{}[{n}]",
                    template_var_display_type(tcx, elem_ty)?
                ));
            }
            let consts: Vec<Option<u64>> = args
                .consts()
                .take(2)
                .map(|c| c.try_to_target_usize(tcx))
                .collect();
            let named_struct = attrs::is_arc4_struct(tcx, adt_def.did())
                || attrs::is_packed_struct(tcx, adt_def.did());
            let struct_name = tcx.item_name(adt_def.did()).to_string();
            display_type_for_adt_path(
                &path,
                &consts,
                attrs::is_opaque_bytes(tcx, adt_def.did()),
                named_struct,
                &struct_name,
            )
        }
        _ => None,
    }
}

/// Resolves typed display metadata for the final collected template variables, falling back
/// to the AVM execution label for any variable without captured Rust type information.
pub fn resolve_template_var_types(
    template_vars: &TemplateVars,
    captured: &TemplateVarTypes,
) -> TemplateVarTypes {
    template_vars
        .iter()
        .map(|(name, avm_type)| {
            let display = captured
                .get(name)
                .cloned()
                .unwrap_or_else(|| (*avm_type).to_string());
            (name.clone(), display)
        })
        .collect()
}

/// Maps a Puya IR type to the ARC-56 `templateVariables.*.type` string.
///
/// Puya treats `bool` as a uint64 AVM stack value and all bytes-like types (primitive
/// bytes/string/account/biguint, sized bytes, non-bit encodings) as bytes, matching the
/// legacy `TemplateInt` -> `AVMUint64` / `TemplateBytes` -> `AVMBytes` mapping.
fn arc56_type_for_ir_type(ir_type: &IrType) -> &'static str {
    match ir_type.maybe_avm_type() {
        Ok(AvmType::Uint64) => ARC56_UINT64,
        Ok(AvmType::Bytes | AvmType::Any) | Err(_) => ARC56_BYTES,
    }
}

fn arc56_type_for_avm_type(avm_type: AvmType) -> &'static str {
    match avm_type {
        AvmType::Uint64 => ARC56_UINT64,
        AvmType::Bytes | AvmType::Any => ARC56_BYTES,
    }
}

struct IrTemplateVarCollector<'a> {
    out: &'a mut TemplateVars,
}

impl IrVisitor for IrTemplateVarCollector<'_> {
    fn visit_template_var(&mut self, node: &IrNode) {
        if let IrNodeKind::TemplateVar { name, ir_type } = &node.kind {
            self.out
                .insert(strip_tmpl_prefix(name), arc56_type_for_ir_type(ir_type));
        }
    }
}

/// Recursively collects template variables from a Puya IR program into `out`.
///
/// Scans `main` and all `subroutines` (blocks in order, including nested expressions under
/// assignments, asserts, intrinsic/invoke arguments, branch conditions, returns, etc.) so
/// output is deterministic and matches the legacy TEAL scan order.
#[allow(dead_code)]
pub fn collect_template_vars_into_ir(program: &Program, out: &mut TemplateVars) {
    for subroutine in program.all_subroutines() {
        let mut collector = IrTemplateVarCollector { out };
        collector.visit_all_blocks(&subroutine.body);
    }
}

/// Collects template variables from a Puya IR program.
#[allow(dead_code)]
pub fn collect_template_vars_from_ir(program: &Program) -> TemplateVars {
    let mut out = TemplateVars::new();
    collect_template_vars_into_ir(program, &mut out);
    out
}

/// Merges template variables from multiple entry programs (e.g. approval + clear) in order.
///
/// Later entries overwrite earlier ones on the same key, matching the legacy
/// approve-then-clear scan semantics.
#[allow(dead_code)]
pub fn merge_template_vars<'a>(programs: impl IntoIterator<Item = &'a Program>) -> TemplateVars {
    let mut out = TemplateVars::new();
    for program in programs {
        collect_template_vars_into_ir(program, &mut out);
    }
    out
}

/// Collects template variables from a Puya TEAL program (raw `TemplateVar` ops and pooled
/// `intcblock`/`bytecblock` string constants), matching the legacy TEAL scan.
#[allow(dead_code)]
pub fn collect_template_vars_from_teal(program: &puya_teal::TealProgram) -> TemplateVars {
    let mut out = TemplateVars::new();
    for subroutine in program.all_subroutines() {
        for block in &subroutine.blocks {
            for op in &block.ops {
                match &op.kind {
                    TealOpKind::TemplateVar { name, op_code } => {
                        let ty = match op_code {
                            TemplateVarOpCode::Int => ARC56_UINT64,
                            TemplateVarOpCode::Byte => ARC56_BYTES,
                        };
                        out.insert(strip_tmpl_prefix(name), ty);
                    }
                    TealOpKind::IntBlock { constants } => {
                        for key in constants.keys() {
                            if let IntConstKey::Str(name) = key {
                                out.insert(strip_tmpl_prefix(name), ARC56_UINT64);
                            }
                        }
                    }
                    TealOpKind::BytesBlock { constants } => {
                        for key in constants.keys() {
                            if let BytesConstKey::Str(name) = key {
                                out.insert(strip_tmpl_prefix(name), ARC56_BYTES);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// Collects template variables from the `AssembleContext` used to assemble an entry.
///
/// `AssembleContext::template_variable_types` holds the exact types gathered by
/// `puya_ussemble` for the assembled program, keyed by the raw `TMPL_...` names.
#[allow(dead_code)]
pub fn collect_template_vars_from_assemble_context(ctx: &AssembleContext) -> TemplateVars {
    ctx.template_variable_types
        .iter()
        .map(|(name, ty)| (strip_tmpl_prefix(name), arc56_type_for_avm_type(*ty)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use puya_common::collections::OrderedMap;
    use puya_common::{AvmBytesEncoding, ProgramKind};
    use puya_ir::{
        AVMOp, BasicBlock, IntrinsicImmediate, PrimitiveIrType, SlotAllocation,
        SlotAllocationStrategy, Subroutine,
    };
    use puya_teal::models::{TealBlock, TealOp, TealProgram, TealSubroutine};

    fn tmpl(name: &str, ir_type: IrType) -> IrNode {
        IrNode::new(
            None,
            IrNodeKind::TemplateVar {
                name: name.to_string(),
                ir_type,
            },
        )
    }

    fn uint64() -> IrType {
        IrType::Primitive(PrimitiveIrType::Uint64)
    }

    fn bool_ty() -> IrType {
        IrType::Primitive(PrimitiveIrType::Bool)
    }

    fn bytes() -> IrType {
        IrType::Primitive(PrimitiveIrType::Bytes)
    }

    fn block(id: usize, ops: Vec<IrNode>, terminator: Option<IrNode>) -> BasicBlock {
        let mut block = BasicBlock::new(id, None);
        block.ops = ops;
        block.terminator = terminator;
        block
    }

    fn subroutine(id: &str, blocks: Vec<BasicBlock>) -> Subroutine {
        Subroutine::new(id, id, None, vec![], vec![], blocks, None)
    }

    fn program(main: Subroutine, subroutines: Vec<Subroutine>) -> Program {
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines,
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: std::collections::BTreeSet::new(),
                strategy: SlotAllocationStrategy::Dynamic,
            },
            autosalt: None,
            source_location: None,
        }
    }

    #[test]
    fn collects_nested_template_vars_with_prefix_stripping_and_types() {
        let intrinsic = IrNode::new(
            None,
            IrNodeKind::Intrinsic {
                op: AVMOp::Add,
                immediates: vec![IntrinsicImmediate::Int(1)],
                args: vec![tmpl("TMPL_BOOL", bool_ty()), tmpl("TMPL_U64", uint64())],
                error_message: None,
                op_signature_args: 2,
                op_signature_returns: 1,
            },
        );
        let assert = IrNode::new(
            None,
            IrNodeKind::Assert {
                condition: Box::new(intrinsic),
                message: None,
                explicit: true,
            },
        );
        let assignment = IrNode::new(
            None,
            IrNodeKind::Assignment {
                targets: vec![],
                source: Box::new(tmpl("TMPL_BYTES", bytes())),
            },
        );
        let invoke = IrNode::new(
            None,
            IrNodeKind::InvokeSubroutine {
                target_id: "helper".to_string(),
                parameters_count: 1,
                returns_count: 0,
                args: vec![tmpl("TMPL_SIZED", IrType::sized_bytes(32))],
            },
        );
        let branch = IrNode::new(
            None,
            IrNodeKind::ConditionalBranch {
                condition: Box::new(tmpl(
                    "TMPL_ACCOUNT",
                    IrType::Primitive(PrimitiveIrType::Account),
                )),
                non_zero: 0,
                zero: 0,
            },
        );

        let sub_ret = IrNode::new(
            None,
            IrNodeKind::ProgramExit {
                result: Box::new(IrNode::new(
                    None,
                    IrNodeKind::ValueTuple {
                        values: vec![
                            tmpl("RAW_NAME", uint64()),
                            tmpl(
                                "TMPL_ENCODED_BOOL",
                                IrType::encoded(puya_ir::Encoding::Bool),
                            ),
                            tmpl(
                                "TMPL_ENCODED_UTF8",
                                IrType::encoded(puya_ir::Encoding::Utf8),
                            ),
                            tmpl("TMPL_SLOT", IrType::slot(bytes())),
                        ],
                        ir_type: uint64(),
                    },
                )),
            },
        );

        let main = subroutine(
            "main",
            vec![block(0, vec![assert, assignment, invoke], Some(branch))],
        );
        let sub = subroutine("helper", vec![block(0, vec![], Some(sub_ret))]);
        let prog = program(main, vec![sub]);

        let vars = collect_template_vars_from_ir(&prog);

        // Deterministic BTreeMap ordering with TMPL_ stripped (only once, when present).
        let keys: Vec<&str> = vars.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec![
                "ACCOUNT",
                "BOOL",
                "BYTES",
                "ENCODED_BOOL",
                "ENCODED_UTF8",
                "RAW_NAME",
                "SIZED",
                "SLOT",
                "U64",
            ]
        );
        assert_eq!(vars["ACCOUNT"], "AVMBytes");
        assert_eq!(vars["BOOL"], "AVMUint64");
        assert_eq!(vars["BYTES"], "AVMBytes");
        assert_eq!(vars["ENCODED_BOOL"], "AVMUint64");
        assert_eq!(vars["ENCODED_UTF8"], "AVMBytes");
        assert_eq!(vars["RAW_NAME"], "AVMUint64");
        assert_eq!(vars["SIZED"], "AVMBytes");
        assert_eq!(vars["SLOT"], "AVMUint64");
        assert_eq!(vars["U64"], "AVMUint64");
    }

    #[test]
    fn merges_multiple_entry_programs_in_order() {
        let approval = program(
            subroutine(
                "approval",
                vec![block(
                    0,
                    vec![IrNode::new(
                        None,
                        IrNodeKind::Assignment {
                            targets: vec![],
                            source: Box::new(tmpl("TMPL_SHARED", uint64())),
                        },
                    )],
                    Some(IrNode::new(
                        None,
                        IrNodeKind::ProgramExit {
                            result: Box::new(tmpl("TMPL_APP_ONLY", bytes())),
                        },
                    )),
                )],
            ),
            vec![],
        );
        let clear = program(
            subroutine(
                "clear",
                vec![block(
                    0,
                    vec![],
                    Some(IrNode::new(
                        None,
                        IrNodeKind::ProgramExit {
                            result: Box::new(IrNode::new(
                                None,
                                IrNodeKind::ValueTuple {
                                    values: vec![
                                        tmpl("TMPL_SHARED", bytes()),
                                        tmpl("TMPL_CLEAR_ONLY", uint64()),
                                    ],
                                    ir_type: uint64(),
                                },
                            )),
                        },
                    )),
                )],
            ),
            vec![],
        );

        let vars = merge_template_vars([&approval, &clear]);
        let keys: Vec<&str> = vars.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["APP_ONLY", "CLEAR_ONLY", "SHARED"]);
        assert_eq!(vars["APP_ONLY"], "AVMBytes");
        assert_eq!(vars["CLEAR_ONLY"], "AVMUint64");
        // Later entry program wins on duplicate keys (legacy approval-then-clear behavior).
        assert_eq!(vars["SHARED"], "AVMBytes");
    }

    #[test]
    fn collects_from_teal_and_assemble_context() {
        let mut int_constants = OrderedMap::new();
        int_constants.insert(IntConstKey::Str("TMPL_POOLED_INT".to_string()), None);
        int_constants.insert(IntConstKey::Int(7), None);
        let mut bytes_constants = OrderedMap::new();
        bytes_constants.insert(
            BytesConstKey::Str("TMPL_POOLED_BYTES".to_string()),
            (AvmBytesEncoding::Utf8, None),
        );

        let main_block = TealBlock {
            label: "main".to_string(),
            ops: vec![
                TealOp::new(TealOpKind::TemplateVar {
                    name: "TMPL_RAW_INT".to_string(),
                    op_code: TemplateVarOpCode::Int,
                }),
                TealOp::new(TealOpKind::TemplateVar {
                    name: "RAW_BYTES".to_string(),
                    op_code: TemplateVarOpCode::Byte,
                }),
                TealOp::new(TealOpKind::IntBlock {
                    constants: int_constants,
                }),
                TealOp::new(TealOpKind::BytesBlock {
                    constants: bytes_constants,
                }),
            ],
            x_stack_in: vec![],
            entry_stack_height: 0,
            exit_stack_height: 0,
        };
        let teal_program = TealProgram {
            kind: ProgramKind::Approval,
            avm_version: 11,
            main: TealSubroutine {
                is_main: true,
                signature: puya_mir::Signature {
                    name: "main".to_string(),
                    parameters: vec![],
                    returns: vec![],
                },
                blocks: vec![main_block],
                source_location: None,
            },
            subroutines: vec![],
            autosalt: false,
        };

        let vars = collect_template_vars_from_teal(&teal_program);
        let keys: Vec<&str> = vars.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec!["POOLED_BYTES", "POOLED_INT", "RAW_BYTES", "RAW_INT"]
        );
        assert_eq!(vars["POOLED_BYTES"], "AVMBytes");
        assert_eq!(vars["POOLED_INT"], "AVMUint64");
        assert_eq!(vars["RAW_BYTES"], "AVMBytes");
        assert_eq!(vars["RAW_INT"], "AVMUint64");

        let mut ctx = AssembleContext::default();
        ctx.template_variable_types
            .insert("TMPL_CTX_INT".to_string(), AvmType::Uint64);
        ctx.template_variable_types
            .insert("CTX_BYTES".to_string(), AvmType::Bytes);
        let ctx_vars = collect_template_vars_from_assemble_context(&ctx);
        assert_eq!(
            ctx_vars.into_iter().collect::<Vec<_>>(),
            vec![
                ("CTX_BYTES".to_string(), "AVMBytes"),
                ("CTX_INT".to_string(), "AVMUint64"),
            ]
        );
    }
    #[test]
    fn display_type_mapping_covers_typed_template_vars() {
        assert_eq!(display_type_for_primitive("u64").as_deref(), Some("uint64"));
        assert_eq!(display_type_for_primitive("u8").as_deref(), Some("uint8"));
        assert_eq!(display_type_for_primitive("bool").as_deref(), Some("bool"));
        assert_eq!(display_type_for_primitive("i64"), None);
        let opaque = |path: &str, consts: &[Option<u64>]| {
            display_type_for_adt_path(path, consts, true, false, "")
        };
        assert_eq!(
            opaque("puya_sdk::types::Address", &[]).as_deref(),
            Some("address")
        );
        assert_eq!(
            opaque("puya_sdk::types::String", &[]).as_deref(),
            Some("string")
        );
        assert_eq!(
            opaque("puya_sdk::types::FixedBytes", &[Some(32)]).as_deref(),
            Some("byte[32]")
        );
        assert_eq!(
            opaque("puya_sdk::types::Bytes", &[]).as_deref(),
            Some("AVMBytes")
        );
        assert_eq!(
            opaque("puya_sdk::types::BigUInt", &[]).as_deref(),
            Some("AVMBytes")
        );
        assert_eq!(
            display_type_for_adt_path("puya_sdk::types::AppId", &[], false, false, "").as_deref(),
            Some("uint64")
        );
        assert_eq!(
            display_type_for_adt_path("puya_sdk::types::AssetId", &[], false, false, "").as_deref(),
            Some("uint64")
        );
        assert_eq!(
            display_type_for_adt_path("puya_sdk::arc4::UInt", &[Some(64)], false, false, "")
                .as_deref(),
            Some("uint64")
        );
        assert_eq!(
            display_type_for_adt_path(
                "puya_sdk::arc4::UFixed",
                &[Some(64), Some(2)],
                false,
                false,
                ""
            )
            .as_deref(),
            Some("ufixed64x2")
        );
        assert_eq!(
            display_type_for_adt_path("puya_sdk::arc4::Bool", &[], false, false, "").as_deref(),
            Some("bool")
        );
        assert_eq!(
            display_type_for_adt_path("puya_sdk::arc4::String", &[], false, false, "").as_deref(),
            Some("string")
        );
        assert_eq!(
            display_type_for_adt_path(
                "contract::ATuple",
                &[],
                false,
                true,
                "ATuple"
            )
            .as_deref(),
            Some("ATuple")
        );
        assert_eq!(
            display_type_for_adt_path("contract::Custom", &[], false, false, "Custom"),
            None
        );
    }

    #[test]
    fn resolves_typed_display_types_with_avm_fallback() {
        let mut vars = TemplateVars::new();
        vars.insert("CALLER".to_string(), "AVMBytes");
        vars.insert("COUNT".to_string(), "AVMUint64");
        vars.insert("RAW".to_string(), "AVMBytes");
        let mut captured = TemplateVarTypes::new();
        captured.insert("CALLER".to_string(), "address".to_string());
        captured.insert("COUNT".to_string(), "uint64".to_string());
        // Captured keys absent from the final TEAL scan are ignored.
        captured.insert("DEAD".to_string(), "bool".to_string());

        let resolved = resolve_template_var_types(&vars, &captured);
        assert_eq!(
            resolved.into_iter().collect::<Vec<_>>(),
            vec![
                ("CALLER".to_string(), "address".to_string()),
                ("COUNT".to_string(), "uint64".to_string()),
                ("RAW".to_string(), "AVMBytes".to_string()),
            ]
        );
    }

}
