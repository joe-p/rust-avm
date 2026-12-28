//! rust-avm validation checks and diagnostics parity for the Puya backend.
//!
//! Ports checks that previously lived only in the former legacy pipeline validator
//! (static mode restrictions, box/state key lengths, run mode, etc.) onto Puya IR.
//! Puya's own validators cover most of these for `Intrinsic` nodes; this module
//! additionally covers high-level `BoxRead`/`BoxWrite` nodes and preserves the
//! legacy diagnostic wording (including the 64-byte state-key wording) expected by
//! `crates/cargo-avm/tests/validation_errors.rs`.

use std::collections::{HashMap, HashSet};

use puya_common::{LogLevel, SourceLocation};
use puya_ir::avm_ops::RunMode;
use puya_ir::types_::{IrType, PrimitiveIrType};
use puya_ir::visitor::{
    IrVisitor, visit_box_read_children, visit_box_write_children, visit_intrinsic_children,
};
use puya_ir::{AVMOp, IrNode, IrNodeKind, Program, Register};

/// Maximum AVM byte length of a box key (inclusive).
pub const MAX_BOX_KEY_LENGTH: usize = 64;
/// Minimum AVM byte length of a box key (inclusive).
pub const MIN_BOX_KEY_LENGTH: usize = 1;
/// Maximum AVM byte length of an application state key.
pub const MAX_STATE_KEY_LENGTH: usize = 64;

/// A rust-avm-specific validation error with an optional Puya source location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub message: String,
    pub location: Option<SourceLocation>,
}

impl ValidationIssue {
    pub fn new(message: impl Into<String>, location: Option<SourceLocation>) -> Self {
        Self {
            message: message.into(),
            location,
        }
    }

    /// Converts this issue into a Puya error log.
    pub fn to_log(&self) -> puya_common::Log {
        puya_common::Log::new(LogLevel::Error, self.message.clone(), self.location.clone())
    }
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ValidationIssue {}

/// Validates a Puya IR program for rust-avm-specific AVM restrictions that are
/// not (or differently worded) covered by `puya_ir::validation::validate_program`.
///
/// Checks performed (mirroring the former legacy pipeline validator):
/// - LogicSig-only operations (`arg`, `arg_0..3`, `args`) rejected in smart contracts.
/// - Contract-only operations (`log`, state/local/box ops, inner transactions, etc.)
///   rejected in logic signatures.
/// - Constant box keys must be 1..=64 bytes.
/// - Constant state keys must be <= 64 bytes.
/// - `BoxRead`/`BoxWrite` high-level nodes are checked for the same contract-only
///   mode restriction and box key bounds even if validation runs before aggregate
///   lowering turns them into `box_get`/`box_put` intrinsics.
pub fn validate_rust_avm_program(program: &Program, mode: RunMode) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for sub in program.all_subroutines() {
        let defs = collect_byte_constant_defs(sub);
        let mut validator = RustAvmValidator {
            mode,
            defs: &defs,
            issues: &mut issues,
        };
        validator.visit_all_blocks(&sub.body);
    }
    issues
}

fn collect_byte_constant_defs(sub: &puya_ir::Subroutine) -> HashMap<Register, Vec<IrNode>> {
    let mut defs: HashMap<Register, Vec<IrNode>> = HashMap::new();
    for block in &sub.body {
        for op in &block.ops {
            if let IrNodeKind::Assignment { targets, source } = &op.kind
                && targets.len() == 1
            {
                defs.entry(targets[0].clone())
                    .or_default()
                    .push((**source).clone());
            }
        }
    }
    defs
}

fn resolve_bytes_constant(
    node: &IrNode,
    defs: &HashMap<Register, Vec<IrNode>>,
    visited: &mut HashSet<Register>,
) -> Option<Vec<u8>> {
    match &node.kind {
        IrNodeKind::BytesConstant { value, .. } => Some(value.clone()),
        IrNodeKind::Register(reg) => {
            if !visited.insert(reg.clone()) {
                return None;
            }
            let assignments = defs.get(reg)?;
            // Registers may be coalesced/reassigned after destructuring; only resolve a
            // register to a constant when every assignment agrees on the same byte value.
            let mut resolved: Option<Vec<u8>> = None;
            for def in assignments {
                let mut branch_visited = visited.clone();
                let bytes = resolve_bytes_constant(def, defs, &mut branch_visited)?;
                match &resolved {
                    Some(prev) if prev != &bytes => return None,
                    Some(_) => {}
                    None => resolved = Some(bytes),
                }
            }
            resolved
        }
        _ => None,
    }
}

struct RustAvmValidator<'a> {
    mode: RunMode,
    defs: &'a HashMap<Register, Vec<IrNode>>,
    issues: &'a mut Vec<ValidationIssue>,
}

impl RustAvmValidator<'_> {
    fn push(&mut self, message: impl Into<String>, location: Option<SourceLocation>) {
        self.issues.push(ValidationIssue::new(message, location));
    }

    fn check_mode(&mut self, op_name: &str, supported: RunMode, location: Option<SourceLocation>) {
        match supported {
            RunMode::App if self.mode == RunMode::Lsig => {
                self.push(
                    format!(
                        "operation `{op_name}` is only allowed in smart contracts (not logic signatures)"
                    ),
                    location,
                );
            }
            RunMode::Lsig if self.mode == RunMode::App => {
                self.push(
                    format!("operation `{op_name}` is only allowed in logic signatures"),
                    location,
                );
            }
            _ => {}
        }
    }

    fn check_key_constant(
        &mut self,
        arg: &IrNode,
        expected_type: &IrType,
        fallback_location: &Option<SourceLocation>,
    ) {
        let mut visited = HashSet::new();
        let Some(bytes) = resolve_bytes_constant(arg, self.defs, &mut visited) else {
            return;
        };
        let len = bytes.len();
        let location = arg
            .source_location
            .clone()
            .or_else(|| fallback_location.clone());
        match expected_type {
            IrType::Primitive(PrimitiveIrType::BoxKey)
                if !(MIN_BOX_KEY_LENGTH..=MAX_BOX_KEY_LENGTH).contains(&len) =>
            {
                self.push(
                    format!("box key constant has invalid length {len} (must be 1-64 bytes)"),
                    location,
                );
            }
            IrType::Primitive(PrimitiveIrType::StateKey) if len > MAX_STATE_KEY_LENGTH => {
                self.push(
                    format!("state key constant has length {len} (exceeds 64-byte AVM limit)"),
                    location,
                );
            }
            _ => {}
        }
    }

    fn check_intrinsic(&mut self, node: &IrNode) {
        let IrNodeKind::Intrinsic {
            op,
            immediates,
            args,
            ..
        } = &node.kind
        else {
            return;
        };
        let variant = op.get_variant(immediates).ok();
        let supported = variant
            .as_ref()
            .map(|variant| variant.supported_modes)
            .unwrap_or_else(|| op.supported_modes());
        let op_name = op.to_string();
        self.check_mode(&op_name, supported, node.source_location.clone());
        if let Some(variant) = &variant {
            for (arg, expected_type) in args.iter().zip(variant.signature.args.iter()) {
                self.check_key_constant(arg, expected_type, &node.source_location);
            }
            return;
        }
        // Fallback for an op whose immediates could not be resolved into a variant:
        // apply the legacy box/state key argument positions.
        let (key_index, key_kind) = match op {
            AVMOp::AppBoxCreate
            | AVMOp::AppBoxDel
            | AVMOp::AppBoxExtract
            | AVMOp::AppBoxGet
            | AVMOp::AppBoxLen
            | AVMOp::AppBoxPut
            | AVMOp::AppBoxReplace
            | AVMOp::AppBoxResize
            | AVMOp::AppBoxSplice
            | AVMOp::BoxCreate
            | AVMOp::BoxDel
            | AVMOp::BoxExtract
            | AVMOp::BoxGet
            | AVMOp::BoxLen
            | AVMOp::BoxPut
            | AVMOp::BoxReplace
            | AVMOp::BoxResize
            | AVMOp::BoxSplice => (Some(0usize), Some(PrimitiveIrType::BoxKey)),
            AVMOp::AppGlobalGet
            | AVMOp::AppGlobalGetEx
            | AVMOp::AppGlobalDel
            | AVMOp::AppLocalGet
            | AVMOp::AppLocalGetEx
            | AVMOp::AppLocalDel => (Some(0usize), Some(PrimitiveIrType::StateKey)),
            AVMOp::AppGlobalPut | AVMOp::AppLocalPut => {
                (Some(1usize), Some(PrimitiveIrType::StateKey))
            }
            _ => (None, None),
        };
        if let (Some(index), Some(kind)) = (key_index, key_kind)
            && let Some(arg) = args.get(index)
        {
            self.check_key_constant(arg, &IrType::Primitive(kind), &node.source_location);
        }
    }
}

impl IrVisitor for RustAvmValidator<'_> {
    fn visit_intrinsic_op(&mut self, node: &IrNode) {
        self.check_intrinsic(node);
        visit_intrinsic_children(self, node);
    }

    fn visit_box_read(&mut self, node: &IrNode) {
        if let IrNodeKind::BoxRead { key, .. } = &node.kind {
            self.check_mode("box_get", RunMode::App, node.source_location.clone());
            self.check_key_constant(
                key,
                &IrType::Primitive(PrimitiveIrType::BoxKey),
                &node.source_location,
            );
        }
        visit_box_read_children(self, node);
    }

    fn visit_box_write(&mut self, node: &IrNode) {
        if let IrNodeKind::BoxWrite { key, .. } = &node.kind {
            self.check_mode("box_put", RunMode::App, node.source_location.clone());
            self.check_key_constant(
                key,
                &IrType::Primitive(PrimitiveIrType::BoxKey),
                &node.source_location,
            );
        }
        visit_box_write_children(self, node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use puya_common::AvmBytesEncoding;
    use puya_ir::models::{
        BasicBlock, IntrinsicImmediate, SlotAllocation, SlotAllocationStrategy, Subroutine,
    };

    fn uint64() -> IrType {
        IrType::uint64()
    }

    fn bytes() -> IrType {
        IrType::bytes()
    }

    fn loc(line: u32) -> Option<SourceLocation> {
        Some(SourceLocation {
            file: Some(std::path::PathBuf::from("src/lib.rs")),
            line,
            end_line: line,
            comment_lines: 0,
            column: Some(0),
            end_column: Some(1),
        })
    }

    fn bytes_const(value: Vec<u8>, location: Option<SourceLocation>) -> IrNode {
        IrNode::new(
            location,
            IrNodeKind::BytesConstant {
                value,
                encoding: AvmBytesEncoding::Utf8,
                ir_type: bytes(),
            },
        )
    }

    fn single_return_program(kind: puya_common::ProgramKind, mut block: BasicBlock) -> Program {
        block.terminator = Some(IrNode::new(
            loc(10),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(
                    loc(10),
                    IrNodeKind::UInt64Constant {
                        value: 1,
                        teal_alias: None,
                        ir_type: uint64(),
                    },
                )],
            },
        ));
        let main = Subroutine::new(
            "main",
            "main",
            loc(1),
            vec![],
            vec![uint64()],
            vec![block],
            None,
        );
        Program {
            kind,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: None,
            source_location: loc(1),
        }
    }

    fn intrinsic_op_block(node_loc: Option<SourceLocation>, node: IrNode) -> BasicBlock {
        let mut block = BasicBlock::new(0, node_loc.clone());
        block.ops.push(IrNode::new(
            node_loc,
            IrNodeKind::Assignment {
                targets: vec![Register::new("unused", 0, uint64(), None)],
                source: Box::new(node),
            },
        ));
        block
    }

    #[test]
    fn rejects_logicsig_only_arg_in_contract() {
        let node_loc = loc(7);
        let arg = IrNode::intrinsic(
            node_loc.clone(),
            AVMOp::Arg,
            vec![IntrinsicImmediate::Int(0)],
            vec![],
            None,
            None,
        );
        let block = intrinsic_op_block(node_loc.clone(), arg);
        let program = single_return_program(puya_common::ProgramKind::Approval, block);
        let issues = validate_rust_avm_program(&program, RunMode::App);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0]
                .message
                .contains("only allowed in logic signatures")
        );
        assert_eq!(issues[0].location.as_ref().unwrap().line, 7);
    }

    #[test]
    fn rejects_contract_only_log_in_logicsig() {
        let node_loc = loc(9);
        let log = IrNode::intrinsic(
            node_loc.clone(),
            AVMOp::Log,
            vec![],
            vec![bytes_const(b"hi".to_vec(), None)],
            None,
            None,
        );
        let block = intrinsic_op_block(node_loc.clone(), log);
        let program = single_return_program(puya_common::ProgramKind::LogicSignature, block);
        let issues = validate_rust_avm_program(&program, RunMode::Lsig);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0]
                .message
                .contains("only allowed in smart contracts")
        );
        assert_eq!(issues[0].location.as_ref().unwrap().line, 9);
    }

    #[test]
    fn rejects_invalid_box_and_state_key_constants() {
        let node_loc = loc(4);
        let box_create = IrNode::intrinsic(
            node_loc.clone(),
            AVMOp::BoxCreate,
            vec![],
            vec![
                bytes_const(vec![], None),
                IrNode::new(
                    None,
                    IrNodeKind::UInt64Constant {
                        value: 10,
                        teal_alias: None,
                        ir_type: uint64(),
                    },
                ),
            ],
            None,
            None,
        );
        let block = intrinsic_op_block(node_loc.clone(), box_create);
        let program = single_return_program(puya_common::ProgramKind::Approval, block);
        let issues = validate_rust_avm_program(&program, RunMode::App);
        assert!(
            issues.iter().any(|issue| issue
                .message
                .contains("box key constant has invalid length 0")),
            "{issues:?}"
        );

        let state_get = IrNode::intrinsic(
            node_loc.clone(),
            AVMOp::AppGlobalGet,
            vec![],
            vec![bytes_const(vec![b'k'; 65], None)],
            None,
            None,
        );
        let block = intrinsic_op_block(node_loc, state_get);
        let program = single_return_program(puya_common::ProgramKind::Approval, block);
        let issues = validate_rust_avm_program(&program, RunMode::App);
        assert!(
            issues.iter().any(
                |issue| issue.message.contains("state key constant has length 65")
                    && issue.message.contains("exceeds 64-byte AVM limit")
            ),
            "{issues:?}"
        );
    }

    #[test]
    fn checks_high_level_box_nodes_and_aliased_constants() {
        let node_loc = loc(5);
        let key_reg = Register::new("key", 0, bytes(), None);
        let mut block = BasicBlock::new(0, node_loc.clone());
        block.ops.push(IrNode::new(
            node_loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![key_reg.clone()],
                source: Box::new(bytes_const(vec![b'k'; 65], None)),
            },
        ));
        block.ops.push(IrNode::new(
            node_loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![Register::new("unused", 0, uint64(), None)],
                source: Box::new(IrNode::new(
                    node_loc.clone(),
                    IrNodeKind::BoxRead {
                        key: Box::new(IrNode::new(None, IrNodeKind::Register(key_reg))),
                        value_type: bytes(),
                        exists_assertion_message: String::new(),
                        declared_num_bytes: None,
                    },
                )),
            },
        ));
        let program = single_return_program(puya_common::ProgramKind::LogicSignature, block);
        let issues = validate_rust_avm_program(&program, RunMode::Lsig);
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("only allowed in smart contracts")),
            "{issues:?}"
        );
        assert!(
            issues.iter().any(|issue| issue
                .message
                .contains("box key constant has invalid length 65")),
            "{issues:?}"
        );
    }
}
