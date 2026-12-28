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

/// ARC-56 template variable map: stripped name -> `AVMUint64` / `AVMBytes`.
pub type TemplateVars = BTreeMap<String, &'static str>;

const ARC56_UINT64: &str = "AVMUint64";
const ARC56_BYTES: &str = "AVMBytes";

fn strip_tmpl_prefix(name: &str) -> String {
    name.strip_prefix("TMPL_").unwrap_or(name).to_string()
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
}
