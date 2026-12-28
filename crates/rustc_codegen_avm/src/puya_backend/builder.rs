//! Puya IR/SSA construction helpers used by MIR lowering.
//!
//! The builder intentionally operates on *values* (`Value` wrapping `puya_ir::IrNode`)
//! and SSA variables instead of an operand stack. It mirrors the small, generic subset
//! of Puya's IR construction API needed by rust-avm and keeps register/version
//! allocation, CFG predecessor wiring, block sealing and phi insertion in one place.

#![allow(dead_code)]

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use puya_common::{AvmBytesEncoding, AvmType, ProgramKind, SourceLocation};
use puya_ir::models::{
    BasicBlock, IntrinsicImmediate, IrNode, IrNodeKind, IrType, Parameter, Phi, PhiArgument,
    Program, Register, SlotAllocation, SlotAllocationStrategy, Subroutine, terminator_targets,
};
use puya_ir::avm_ops::AVMOp;
use puya_ir::types_::PrimitiveIrType;
use puya_ir::visitor::{IrVisitor, visit_invoke_subroutine_children};

/// Scalar value categories supported by the Phase 1 builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarKind {
    Uint64,
    Bool,
    Bytes,
}

impl ScalarKind {
    pub fn ir_type(self) -> IrType {
        match self {
            ScalarKind::Uint64 => IrType::uint64(),
            ScalarKind::Bool => IrType::bool_(),
            ScalarKind::Bytes => IrType::bytes(),
        }
    }
}

/// Maps an AVM stack slot type to the corresponding scalar Puya IR type.
pub fn ir_type_for_avm_slot(atype: AvmType) -> IrType {
    match atype {
        AvmType::Uint64 => IrType::uint64(),
        AvmType::Bytes => IrType::bytes(),
        AvmType::Any => IrType::Primitive(PrimitiveIrType::Any),
    }
}

pub fn uint64_type() -> IrType {
    ScalarKind::Uint64.ir_type()
}

pub fn bool_type() -> IrType {
    ScalarKind::Bool.ir_type()
}

pub fn bytes_type() -> IrType {
    ScalarKind::Bytes.ir_type()
}

/// A value-producing Puya IR node wrapper.
#[derive(Debug, Clone)]
pub struct Value {
    pub node: IrNode,
}

impl Value {
    pub fn new(node: IrNode) -> Self {
        Self { node }
    }

    pub fn register(reg: &Register) -> Self {
        Self::new(IrNode::new(None, IrNodeKind::Register(reg.clone())))
    }

    pub fn register_at(reg: &Register, loc: Option<SourceLocation>) -> Self {
        Self::new(IrNode::new(loc, IrNodeKind::Register(reg.clone())))
    }

    pub fn node(&self) -> &IrNode {
        &self.node
    }

    pub fn into_node(self) -> IrNode {
        self.node
    }

    pub fn ir_type(&self) -> Option<&IrType> {
        self.node.value_types.first()
    }

    pub fn types(&self) -> &[IrType] {
        &self.node.value_types
    }
}

impl From<IrNode> for Value {
    fn from(node: IrNode) -> Self {
        Self::new(node)
    }
}

impl From<Value> for IrNode {
    fn from(value: Value) -> Self {
        value.into_node()
    }
}

impl From<&Register> for Value {
    fn from(reg: &Register) -> Self {
        Self::register(reg)
    }
}

/// Allocates monotonically increasing SSA register versions per variable name.
#[derive(Debug, Clone, Default)]
pub struct RegisterAllocator {
    next_versions: HashMap<String, i64>,
}

impl RegisterAllocator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the allocator so it never reuses `reg` or an earlier version.
    pub fn observe(&mut self, reg: &Register) {
        let entry = self.next_versions.entry(reg.name.clone()).or_insert(0);
        if reg.version >= *entry {
            *entry = reg.version + 1;
        }
    }

    pub fn fresh(
        &mut self,
        name: impl Into<String>,
        ir_type: IrType,
        source_location: Option<SourceLocation>,
    ) -> Register {
        let name = name.into();
        let version = {
            let entry = self.next_versions.entry(name.clone()).or_insert(0);
            let version = *entry;
            *entry += 1;
            version
        };
        Register::new(name, version, ir_type, source_location)
    }

    pub fn fresh_named(
        &mut self,
        name: &str,
        ir_type: IrType,
        source_location: Option<SourceLocation>,
    ) -> Register {
        self.fresh(name.to_string(), ir_type, source_location)
    }

    pub fn current_next_version(&self, name: &str) -> i64 {
        self.next_versions.get(name).copied().unwrap_or(0)
    }
}

/// Creates a `Register` with an explicit name/version (thin convenience wrapper).
pub fn new_register(
    name: impl Into<String>,
    version: i64,
    ir_type: IrType,
    source_location: Option<SourceLocation>,
) -> Register {
    Register::new(name, version, ir_type, source_location)
}

// ---------------------------------------------------------------------------
// Constant and node helpers
// ---------------------------------------------------------------------------

pub fn uint64_constant(value: u64, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::UInt64Constant {
            value,
            teal_alias: None,
            ir_type: IrType::uint64(),
        },
    ))
}

pub fn uint64_constant_aliased(
    value: u64,
    teal_alias: impl Into<String>,
    loc: Option<SourceLocation>,
) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::UInt64Constant {
            value,
            teal_alias: Some(teal_alias.into()),
            ir_type: IrType::uint64(),
        },
    ))
}

pub fn bool_constant(value: bool, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::UInt64Constant {
            value: u64::from(value),
            teal_alias: None,
            ir_type: IrType::bool_(),
        },
    ))
}

pub fn scalar_constant(value: u64, ir_type: IrType, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::UInt64Constant {
            value,
            teal_alias: None,
            ir_type,
        },
    ))
}

pub fn bytes_constant(
    value: impl Into<Vec<u8>>,
    encoding: AvmBytesEncoding,
    loc: Option<SourceLocation>,
) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::BytesConstant {
            value: value.into(),
            encoding,
            ir_type: IrType::bytes(),
        },
    ))
}

pub fn address_constant(value: impl Into<String>, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::AddressConstant {
            value: value.into(),
            ir_type: IrType::bytes(),
        },
    ))
}

pub fn method_constant(value: impl Into<String>, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::MethodConstant {
            value: value.into(),
            ir_type: IrType::bytes(),
        },
    ))
}

pub fn template_var(
    name: impl Into<String>,
    ir_type: IrType,
    loc: Option<SourceLocation>,
) -> Value {
    Value::new(IrNode::new(
        loc,
        IrNodeKind::TemplateVar {
            name: name.into(),
            ir_type,
        },
    ))
}

pub fn undefined(ir_type: IrType, loc: Option<SourceLocation>) -> Value {
    Value::new(IrNode::new(loc, IrNodeKind::Undefined { ir_type }))
}

pub fn value_tuple(
    values: Vec<Value>,
    ir_type: Option<IrType>,
    loc: Option<SourceLocation>,
) -> Value {
    let ir_type = ir_type.unwrap_or_else(|| {
        IrType::tuple(
            values
                .iter()
                .map(|value| {
                    value
                        .ir_type()
                        .cloned()
                        .unwrap_or_else(IrType::uint64)
                })
                .collect(),
            None,
        )
    });
    Value::new(IrNode::new(
        loc,
        IrNodeKind::ValueTuple {
            values: values.into_iter().map(Value::into_node).collect(),
            ir_type,
        },
    ))
}

// ---------------------------------------------------------------------------
// Function / SSA builder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct VariableInfo {
    ir_type: IrType,
}

/// Incremental SSA builder for one Puya IR `Subroutine`.
#[derive(Debug)]
pub struct FunctionBuilder {
    pub subroutine_id: String,
    pub short_name: String,
    pub source_location: Option<SourceLocation>,
    pub parameters: Vec<Register>,
    pub explicit_returns: Vec<IrType>,
    pub inline: Option<bool>,
    pub blocks: Vec<BasicBlock>,
    pub allocator: RegisterAllocator,
    current_block: Option<usize>,
    next_block_id: usize,
    sealed_blocks: HashSet<usize>,
    variables: HashMap<String, VariableInfo>,
    defs: HashMap<(usize, String), Register>,
    pending_phis: HashMap<(usize, String), Register>,
}

impl FunctionBuilder {
    pub fn new(
        id: impl Into<String>,
        short_name: impl Into<String>,
        source_location: Option<SourceLocation>,
        parameters: Vec<Register>,
        explicit_returns: Vec<IrType>,
        inline: Option<bool>,
    ) -> Self {
        let mut allocator = RegisterAllocator::new();
        for param in &parameters {
            allocator.observe(param);
        }
        let entry = BasicBlock::new(0, source_location.clone());
        Self {
            subroutine_id: id.into(),
            short_name: short_name.into(),
            source_location,
            parameters,
            explicit_returns,
            inline,
            blocks: vec![entry],
            allocator,
            current_block: Some(0),
            next_block_id: 1,
            sealed_blocks: HashSet::new(),
            variables: HashMap::new(),
            defs: HashMap::new(),
            pending_phis: HashMap::new(),
        }
    }

    pub fn with_scalar_params(
        id: impl Into<String>,
        short_name: impl Into<String>,
        source_location: Option<SourceLocation>,
        param_types: &[IrType],
        explicit_returns: Vec<IrType>,
        inline: Option<bool>,
    ) -> Self {
        let mut allocator = RegisterAllocator::new();
        let mut parameters = Vec::with_capacity(param_types.len());
        for (idx, ir_type) in param_types.iter().enumerate() {
            let reg = allocator.fresh(
                format!("arg_{idx}"),
                ir_type.clone(),
                source_location.clone(),
            );
            parameters.push(reg);
        }
        let entry = BasicBlock::new(0, source_location.clone());
        Self {
            subroutine_id: id.into(),
            short_name: short_name.into(),
            source_location,
            parameters,
            explicit_returns,
            inline,
            blocks: vec![entry],
            allocator,
            current_block: Some(0),
            next_block_id: 1,
            sealed_blocks: HashSet::new(),
            variables: HashMap::new(),
            defs: HashMap::new(),
            pending_phis: HashMap::new(),
        }
    }

    pub fn current_block(&self) -> Option<usize> {
        self.current_block
    }

    pub fn block_index(&self, id: usize) -> Option<usize> {
        self.blocks.iter().position(|block| block.id == id)
    }

    pub fn block(&self, id: usize) -> Option<&BasicBlock> {
        self.blocks.iter().find(|block| block.id == id)
    }

    pub fn block_mut(&mut self, id: usize) -> Option<&mut BasicBlock> {
        self.blocks.iter_mut().find(|block| block.id == id)
    }

    fn require_current_block(&self) -> Result<usize, String> {
        self.current_block
            .ok_or_else(|| format!("no current block in subroutine {}", self.subroutine_id))
    }

    pub fn create_block(
        &mut self,
        comment: Option<&str>,
        source_location: Option<SourceLocation>,
    ) -> usize {
        let id = self.next_block_id;
        self.next_block_id += 1;
        self.create_block_with_id(id, comment, source_location)
            .expect("fresh block id must be unique")
    }

    pub fn create_block_with_id(
        &mut self,
        id: usize,
        comment: Option<&str>,
        source_location: Option<SourceLocation>,
    ) -> Result<usize, String> {
        if self.block_index(id).is_some() {
            return Err(format!(
                "duplicate block id {id} in subroutine {}",
                self.subroutine_id
            ));
        }
        let mut block = BasicBlock::new(id, source_location);
        block.comment = comment.map(str::to_string);
        self.blocks.push(block);
        if id >= self.next_block_id {
            self.next_block_id = id + 1;
        }
        Ok(id)
    }

    pub fn switch_to_block(&mut self, id: usize) -> Result<(), String> {
        if self.block_index(id).is_none() {
            return Err(format!(
                "unknown block {id} in subroutine {}",
                self.subroutine_id
            ));
        }
        self.current_block = Some(id);
        Ok(())
    }

    pub fn add_predecessor(&mut self, block_id: usize, predecessor: usize) -> Result<(), String> {
        if self.block_index(predecessor).is_none() {
            return Err(format!(
                "predecessor block {predecessor} does not exist in subroutine {}",
                self.subroutine_id
            ));
        }
        let block = self
            .block_mut(block_id)
            .ok_or_else(|| format!("unknown block {block_id}"))?;
        block.add_predecessor(predecessor);
        Ok(())
    }

    pub fn set_block_comment(&mut self, block_id: usize, comment: impl Into<String>) {
        if let Some(block) = self.block_mut(block_id) {
            block.comment = Some(comment.into());
        }
    }

    pub fn comment_current_block(&mut self, comment: impl Into<String>) -> Result<(), String> {
        let block_id = self.require_current_block()?;
        self.set_block_comment(block_id, comment);
        Ok(())
    }

    pub fn append_op(&mut self, node: IrNode) -> Result<(), String> {
        let block_id = self.require_current_block()?;
        let block = self
            .block_mut(block_id)
            .ok_or_else(|| format!("unknown current block {block_id}"))?;
        if block.terminator.is_some() {
            return Err(format!(
                "cannot append op to terminated block {block_id} in subroutine {}",
                self.subroutine_id
            ));
        }
        block.ops.push(node);
        Ok(())
    }

    pub fn append_terminator(&mut self, node: IrNode) -> Result<(), String> {
        let block_id = self.require_current_block()?;
        if self
            .block(block_id)
            .and_then(|block| block.terminator.as_ref())
            .is_some()
        {
            return Err(format!(
                "block {block_id} in subroutine {} already has a terminator",
                self.subroutine_id
            ));
        }
        let targets = terminator_targets(&node);
        for target in targets {
            if self.block_index(target).is_none() {
                return Err(format!(
                    "terminator targets unknown block {target} in subroutine {}",
                    self.subroutine_id
                ));
            }
        }
        {
            let block = self
                .block_mut(block_id)
                .ok_or_else(|| format!("unknown current block {block_id}"))?;
            block.terminator = Some(node);
        }
        for target in terminator_targets(
            self.block(block_id)
                .and_then(|block| block.terminator.as_ref())
                .expect("terminator just installed"),
        ) {
            self.add_predecessor(target, block_id)?;
        }
        Ok(())
    }

    // -- operations ---------------------------------------------------------

    pub fn emit_assignment(
        &mut self,
        targets: Vec<Register>,
        source: Value,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        if targets.is_empty() {
            return Err("assignment must have at least one target".to_string());
        }
        for target in &targets {
            self.allocator.observe(target);
        }
        self.append_op(IrNode::new(
            loc,
            IrNodeKind::Assignment {
                targets,
                source: Box::new(source.into_node()),
            },
        ))
    }

    pub fn assign(
        &mut self,
        target: Register,
        source: Value,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.emit_assignment(vec![target], source, loc)
    }

    pub fn assign_tuple(
        &mut self,
        targets: Vec<Register>,
        sources: Vec<Value>,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        if targets.len() != sources.len() {
            return Err(format!(
                "tuple assignment target/source count mismatch: {} vs {}",
                targets.len(),
                sources.len()
            ));
        }
        let tuple = value_tuple(sources, None, loc.clone());
        self.emit_assignment(targets, tuple, loc)
    }

    pub fn emit_assert(
        &mut self,
        condition: Value,
        message: Option<String>,
        explicit: bool,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_op(IrNode::new(
            loc,
            IrNodeKind::Assert {
                condition: Box::new(condition.into_node()),
                message,
                explicit,
            },
        ))
    }

    pub fn emit_intrinsic(
        &mut self,
        op: AVMOp,
        immediates: Vec<IntrinsicImmediate>,
        args: Vec<Value>,
        result_types: Option<Vec<IrType>>,
        error_message: Option<String>,
        loc: Option<SourceLocation>,
    ) -> Result<Value, String> {
        let node = IrNode::intrinsic(
            loc,
            op,
            immediates,
            args.into_iter().map(Value::into_node).collect(),
            error_message,
            result_types,
        );
        // Value-producing intrinsics are normally consumed as the source of an
        // `Assignment` (or nested inside an `Assert`/branch/return). Callers that
        // need a side-effecting standalone op should use `append_op` explicitly.
        Ok(Value::new(node))
    }

    pub fn emit_invoke_subroutine(
        &mut self,
        target_id: impl Into<String>,
        parameters_count: usize,
        returns_count: usize,
        returns: Vec<IrType>,
        args: Vec<Value>,
        loc: Option<SourceLocation>,
    ) -> Result<Value, String> {
        let node = IrNode::invoke(
            loc,
            target_id,
            parameters_count,
            returns_count,
            returns,
            args.into_iter().map(Value::into_node).collect(),
        );
        // A zero-return call is emitted as a standalone op; a call with results is
        // returned as a value and attached by the caller's `Assignment`.
        if returns_count == 0 {
            self.append_op(node.clone())?;
        }
        Ok(Value::new(node))
    }

    pub fn emit_undef(
        &mut self,
        ir_type: IrType,
        loc: Option<SourceLocation>,
    ) -> Result<Value, String> {
        let value = undefined(ir_type, loc.clone());
        let target = self
            .allocator
            .fresh("undef", value.ir_type().cloned().unwrap_or_else(uint64_type), loc.clone());
        self.assign(target.clone(), value, loc)?;
        Ok(Value::register_at(&target, None))
    }

    // -- terminators --------------------------------------------------------

    pub fn emit_goto(
        &mut self,
        target: usize,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(loc, IrNodeKind::Goto { target }))
    }

    pub fn emit_conditional_branch(
        &mut self,
        condition: Value,
        non_zero: usize,
        zero: usize,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::ConditionalBranch {
                condition: Box::new(condition.into_node()),
                non_zero,
                zero,
            },
        ))
    }

    pub fn emit_switch(
        &mut self,
        value: Value,
        cases: Vec<(Value, usize)>,
        default: usize,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        let cases = cases
            .into_iter()
            .map(|(case, target)| (case.into_node(), target))
            .collect();
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::Switch {
                value: Box::new(value.into_node()),
                cases,
                default,
            },
        ))
    }

    pub fn emit_goto_nth(
        &mut self,
        value: Value,
        blocks: Vec<usize>,
        default: usize,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::GotoNth {
                value: Box::new(value.into_node()),
                blocks,
                default,
            },
        ))
    }

    pub fn emit_subroutine_return(
        &mut self,
        result: Vec<Value>,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::SubroutineReturn {
                result: result.into_iter().map(Value::into_node).collect(),
            },
        ))
    }

    pub fn emit_program_exit(
        &mut self,
        result: Value,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::ProgramExit {
                result: Box::new(result.into_node()),
            },
        ))
    }

    pub fn emit_fail(
        &mut self,
        message: Option<String>,
        explicit: bool,
        loc: Option<SourceLocation>,
    ) -> Result<(), String> {
        self.append_terminator(IrNode::new(
            loc,
            IrNodeKind::Fail {
                error_message: message,
                explicit,
            },
        ))
    }

    // -- variables / SSA phis ----------------------------------------------

    pub fn declare_variable(&mut self, name: impl Into<String>, ir_type: IrType) {
        self.variables.insert(name.into(), VariableInfo { ir_type });
    }

    pub fn define_variable_initial(
        &mut self,
        block_id: usize,
        name: impl Into<String>,
        register: Register,
    ) {
        let name = name.into();
        self.allocator.observe(&register);
        self.variables.insert(
            name.clone(),
            VariableInfo {
                ir_type: register.ir_type.clone(),
            },
        );
        self.defs.insert((block_id, name), register);
    }

    pub fn variable_register(&self, block_id: usize, name: &str) -> Option<&Register> {
        self.defs.get(&(block_id, name.to_string()))
    }

    pub fn write_variable(
        &mut self,
        name: &str,
        value: Value,
        loc: Option<SourceLocation>,
    ) -> Result<Register, String> {
        let block_id = self.require_current_block()?;
        let name = name.to_string();
        let ir_type = self
            .variables
            .get(&name)
            .map(|info| info.ir_type.clone())
            .or_else(|| value.ir_type().cloned())
            .ok_or_else(|| format!("cannot infer type for variable {name}"))?;
        self.variables
            .entry(name.clone())
            .or_insert(VariableInfo { ir_type: ir_type.clone() });
        let register = self.allocator.fresh(name.clone(), ir_type, loc.clone());
        self.emit_assignment(vec![register.clone()], value, loc)?;
        self.defs.insert((block_id, name), register.clone());
        Ok(register)
    }

    pub fn read_variable(
        &mut self,
        name: &str,
        loc: Option<SourceLocation>,
    ) -> Result<Value, String> {
        let block_id = self.require_current_block()?;
        let reg = self.read_variable_from(name, block_id, loc.clone())?;
        Ok(Value::register_at(&reg, loc))
    }

    pub fn read_variable_from(
        &mut self,
        name: &str,
        block_id: usize,
        loc: Option<SourceLocation>,
    ) -> Result<Register, String> {
        let key = (block_id, name.to_string());
        if let Some(register) = self.defs.get(&key) {
            return Ok(register.clone());
        }
        let block_idx = self
            .block_index(block_id)
            .ok_or_else(|| format!("unknown block {block_id}"))?;
        let ir_type = self
            .variables
            .get(name)
            .map(|info| info.ir_type.clone())
            .ok_or_else(|| format!("variable {name} was not declared"))?;
        let predecessors = self.blocks[block_idx].predecessors.clone();
        if predecessors.is_empty() {
            return Err(format!(
                "variable {name} is used before being defined in entry block {block_id}"
            ));
        }
        let sealed = self.sealed_blocks.contains(&block_id);
        if !sealed {
            let phi_reg = self.allocator.fresh(name.to_string(), ir_type, loc.clone());
            let phi = Phi {
                register: phi_reg.clone(),
                args: Vec::new(),
                source_location: loc,
            };
            self.blocks[block_idx].phis.push(phi);
            self.defs.insert(key.clone(), phi_reg.clone());
            self.pending_phis.insert(key, phi_reg.clone());
            return Ok(phi_reg);
        }
        if predecessors.len() == 1 {
            let pred = predecessors[0];
            let source = self.read_variable_from(name, pred, loc)?;
            self.defs.insert(key, source.clone());
            return Ok(source);
        }
        let mut args = Vec::with_capacity(predecessors.len());
        for pred in predecessors {
            let value = self.read_variable_from(name, pred, loc.clone())?;
            args.push(PhiArgument {
                value,
                through: pred,
                source_location: loc.clone(),
            });
        }
        let phi_reg = self.allocator.fresh(name.to_string(), ir_type, loc.clone());
        let phi = Phi {
            register: phi_reg.clone(),
            args,
            source_location: loc,
        };
        self.blocks[block_idx].phis.push(phi);
        self.defs.insert(key, phi_reg.clone());
        Ok(phi_reg)
    }

    pub fn seal_block(&mut self, block_id: usize) -> Result<(), String> {
        if self.sealed_blocks.contains(&block_id) {
            return Ok(());
        }
        let block_idx = self
            .block_index(block_id)
            .ok_or_else(|| format!("unknown block {block_id}"))?;
        let mut names: Vec<String> = self
            .pending_phis
            .keys()
            .filter(|(b, _)| *b == block_id)
            .map(|(_, name)| name.clone())
            .collect();
        names.sort();
        for name in names {
            let key = (block_id, name.clone());
            let phi_reg = self
                .pending_phis
                .remove(&key)
                .ok_or_else(|| format!("missing pending phi for {name} in block {block_id}"))?;
            let predecessors = self.blocks[block_idx].predecessors.clone();
            let mut args = Vec::with_capacity(predecessors.len());
            for pred in predecessors {
                let value = self.read_variable_from(&name, pred, None)?;
                args.push(PhiArgument {
                    value,
                    through: pred,
                    source_location: None,
                });
            }
            let phi = self.blocks[block_idx]
                .phis
                .iter_mut()
                .find(|phi| phi.register == phi_reg)
                .ok_or_else(|| format!("missing phi register {phi_reg} in block {block_id}"))?;
            phi.args = args;
        }
        self.sealed_blocks.insert(block_id);
        Ok(())
    }

    pub fn seal_all_blocks(&mut self) -> Result<(), String> {
        let block_ids: Vec<usize> = self.blocks.iter().map(|block| block.id).collect();
        for block_id in block_ids {
            self.seal_block(block_id)?;
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<Subroutine, String> {
        self.seal_all_blocks()?;
        let blocks = std::mem::take(&mut self.blocks);
        let sub = Subroutine::new(
            self.subroutine_id,
            self.short_name,
            self.source_location,
            self.parameters,
            self.explicit_returns,
            blocks,
            self.inline,
        );
        sub.validate_with_ssa()?;
        Ok(sub)
    }
}

// ---------------------------------------------------------------------------
// Program construction skeleton
// ---------------------------------------------------------------------------

/// Parses a contract `scratch_slots` reservation specification (e.g. `"1, 2, 3..20"`).
pub fn parse_reserved_slots(spec: &str) -> Result<BTreeSet<u32>, String> {
    let mut reserved = BTreeSet::new();
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok(reserved);
    }
    for part in trimmed.split(',') {
        let item = part.trim();
        if item.is_empty() {
            continue;
        }
        let (range_part, step_part) = match item.split_once(':') {
            Some((range, step)) => (range.trim(), Some(step.trim())),
            None => (item, None),
        };
        let step: i64 = match step_part {
            Some(step_s) => {
                let step: i64 = step_s
                    .parse()
                    .map_err(|_| format!("invalid scratch_slots step `{step_s}` in `{spec}`"))?;
                if step == 0 {
                    return Err(format!("scratch_slots range step cannot be 0 in `{spec}`"));
                }
                step
            }
            None => 1,
        };
        let (start, end_inclusive) = if let Some((start_s, end_s)) = range_part.split_once("..=") {
            let start: u64 = start_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range start `{start_s}` in `{spec}`")
            })?;
            let end: u64 = end_s
                .trim()
                .parse()
                .map_err(|_| format!("invalid scratch_slots range end `{end_s}` in `{spec}`"))?;
            if start > 255 || end > 255 {
                return Err(format!(
                    "scratch_slots index out of range 0..=255 in `{item}`"
                ));
            }
            (start, end)
        } else if let Some((start_s, end_s)) = range_part.split_once("..") {
            let start: u64 = start_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range start `{start_s}` in `{spec}`")
            })?;
            let end: u64 = end_s
                .trim()
                .parse()
                .map_err(|_| format!("invalid scratch_slots range end `{end_s}` in `{spec}`"))?;
            if start > 255 || end > 256 {
                return Err(format!(
                    "scratch_slots range `{item}` exceeds valid AVM scratch slot indices 0..=255"
                ));
            }
            if start >= end {
                continue;
            }
            (start, end - 1)
        } else {
            let slot: u64 = range_part.trim().parse().map_err(|_| {
                format!("invalid scratch_slots entry `{range_part}` in `{spec}`")
            })?;
            if slot > 255 {
                return Err(format!(
                    "scratch_slots index {slot} exceeds maximum AVM scratch slot 255"
                ));
            }
            (slot, slot)
        };
        if step > 0 {
            let mut cur = start as i64;
            let end_i = end_inclusive as i64;
            while cur <= end_i {
                reserved.insert(cur as u32);
                cur += step;
            }
        } else {
            let mut cur = start as i64;
            let end_i = end_inclusive as i64;
            while cur >= end_i {
                if !(0..=255).contains(&cur) {
                    return Err(format!(
                        "scratch_slots index {cur} exceeds maximum AVM scratch slot 255"
                    ));
                }
                reserved.insert(cur as u32);
                cur += step;
            }
        }
    }
    Ok(reserved)
}

struct InvokeCollector {
    targets: BTreeSet<String>,
}

impl IrVisitor for InvokeCollector {
    fn visit_invoke_subroutine(&mut self, node: &IrNode) {
        if let IrNodeKind::InvokeSubroutine { target_id, .. } = &node.kind {
            self.targets.insert(target_id.clone());
        }
        visit_invoke_subroutine_children(self, node);
    }
}

/// Returns the set of subroutine ids directly invoked anywhere in `sub`.
pub fn invoked_subroutine_ids(sub: &Subroutine) -> BTreeSet<String> {
    let mut collector = InvokeCollector {
        targets: BTreeSet::new(),
    };
    collector.visit_all_blocks(&sub.body);
    collector.targets
}

/// Collects the reachable subroutine closure starting at `main`, preserving the input
/// subroutine ordering for reachable entries and returning an error for dangling
/// `InvokeSubroutine` targets.
pub fn collect_reachable_subroutines(
    main: &Subroutine,
    subroutines: Vec<Subroutine>,
) -> Result<Vec<Subroutine>, String> {
    let mut by_id: HashMap<String, Subroutine> = HashMap::new();
    for sub in subroutines {
        let sub_id = sub.id.clone();
        if sub_id == main.id {
            return Err(format!("duplicate subroutine id: {sub_id}"));
        }
        if by_id.insert(sub_id.clone(), sub).is_some() {
            return Err(format!("duplicate subroutine id: {sub_id}"));
        }
    }
    let mut reachable: HashSet<String> = HashSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let enqueue_targets = |sub: &Subroutine,
                               queue: &mut VecDeque<String>,
                               reachable: &mut HashSet<String>|
     -> Result<(), String> {
        for target in invoked_subroutine_ids(sub) {
            if !reachable.contains(&target) && !by_id.contains_key(&target) {
                return Err(format!(
                    "subroutine {} invokes unknown subroutine {target}",
                    sub.id
                ));
            }
            if reachable.insert(target.clone()) {
                queue.push_back(target);
            }
        }
        Ok(())
    };
    enqueue_targets(main, &mut queue, &mut reachable)?;
    while let Some(id) = queue.pop_front() {
        order.push(id.clone());
        let Some(sub) = by_id.get(&id) else {
            continue;
        };
        enqueue_targets(sub, &mut queue, &mut reachable)?;
    }
    let mut result = Vec::with_capacity(order.len());
    for id in order {
        if let Some(sub) = by_id.remove(&id) {
            result.push(sub);
        }
    }
    Ok(result)
}

/// Construction skeleton for a `puya_ir::Program`.
#[derive(Debug, Clone)]
pub struct ProgramBuilder {
    pub kind: ProgramKind,
    pub avm_version: u32,
    pub autosalt: Option<bool>,
    pub source_location: Option<SourceLocation>,
    pub reserved_slots: BTreeSet<u32>,
    pub slot_allocation_strategy: SlotAllocationStrategy,
    pub main: Option<Subroutine>,
    pub subroutines: Vec<Subroutine>,
}

impl ProgramBuilder {
    pub fn new(kind: ProgramKind, avm_version: u32) -> Self {
        Self {
            kind,
            avm_version,
            autosalt: None,
            source_location: None,
            reserved_slots: BTreeSet::new(),
            slot_allocation_strategy: SlotAllocationStrategy::None,
            main: None,
            subroutines: Vec::new(),
        }
    }

    pub fn with_autosalt(mut self, autosalt: Option<bool>) -> Self {
        self.autosalt = autosalt;
        self
    }

    pub fn with_source_location(mut self, source_location: Option<SourceLocation>) -> Self {
        self.source_location = source_location;
        self
    }

    pub fn reserve_slots_from_spec(&mut self, spec: &str) -> Result<(), String> {
        self.reserved_slots.extend(parse_reserved_slots(spec)?);
        Ok(())
    }

    pub fn reserve_slot(&mut self, slot: u32) {
        self.reserved_slots.insert(slot);
    }

    pub fn set_slot_allocation_strategy(&mut self, strategy: SlotAllocationStrategy) {
        self.slot_allocation_strategy = strategy;
    }

    pub fn set_main(&mut self, sub: Subroutine) {
        self.main = Some(sub);
    }

    pub fn add_subroutine(&mut self, sub: Subroutine) {
        self.subroutines.push(sub);
    }

    pub fn build(self) -> Result<Program, String> {
        let main = self
            .main
            .ok_or_else(|| "program builder missing main subroutine".to_string())?;
        let mut seen: HashSet<String> = HashSet::new();
        seen.insert(main.id.clone());
        for sub in &self.subroutines {
            if !seen.insert(sub.id.clone()) {
                return Err(format!("duplicate subroutine id: {}", sub.id));
            }
        }
        let mut all_ids = seen.clone();
        all_ids.extend(self.subroutines.iter().map(|sub| sub.id.clone()));
        let check_targets = |sub: &Subroutine| -> Result<(), String> {
            for target in invoked_subroutine_ids(sub) {
                if !all_ids.contains(&target) {
                    return Err(format!(
                        "subroutine {} invokes unknown subroutine {target}",
                        sub.id
                    ));
                }
            }
            Ok(())
        };
        check_targets(&main)?;
        for sub in &self.subroutines {
            check_targets(sub)?;
        }
        Ok(Program {
            kind: self.kind,
            main,
            subroutines: self.subroutines,
            avm_version: self.avm_version,
            slot_allocation: SlotAllocation {
                reserved: self.reserved_slots,
                strategy: self.slot_allocation_strategy,
            },
            autosalt: self.autosalt,
            source_location: self.source_location,
        })
    }
}

/// Returns `Some(true/false)` for explicit `#[inline(always)]`/`#[inline(never)]`
/// hints and `None` otherwise.
pub fn inline_hint(attr: rustc_attr_ir::InlineAttr) -> Option<bool> {
    match attr {
        rustc_attr_ir::InlineAttr::Always | rustc_attr_ir::InlineAttr::Force { .. } => Some(true),
        rustc_attr_ir::InlineAttr::Never => Some(false),
        rustc_attr_ir::InlineAttr::None | rustc_attr_ir::InlineAttr::Hint => None,
    }
}

/// Helper to construct a `Parameter` with an allocated fresh register.
pub fn parameter_register(
    allocator: &mut RegisterAllocator,
    name: impl Into<String>,
    ir_type: IrType,
    loc: Option<SourceLocation>,
) -> Parameter {
    allocator.fresh(name, ir_type, loc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar_subroutine() -> Subroutine {
        let mut fb = FunctionBuilder::with_scalar_params(
            "sub",
            "sub",
            None,
            &[uint64_type(), uint64_type()],
            vec![uint64_type()],
            Some(false),
        );
        let a = Value::register(&fb.parameters[0].clone());
        let b = Value::register(&fb.parameters[1].clone());
        let sum = fb
            .emit_intrinsic(AVMOp::Add, vec![], vec![a, b], None, None, None)
            .unwrap();
        let target = fb.allocator.fresh("sum", uint64_type(), None);
        fb.assign(target.clone(), sum, None).unwrap();
        fb.emit_subroutine_return(vec![Value::register(&target)], None)
            .unwrap();
        fb.finish().unwrap()
    }

    fn simple_program() -> Program {
        let mut fb = FunctionBuilder::with_scalar_params(
            "main",
            "main",
            None,
            &[],
            vec![uint64_type()],
            None,
        );
        let c1 = uint64_constant(20, None);
        let r1 = fb.allocator.fresh("v", uint64_type(), None);
        fb.assign(r1.clone(), c1, None).unwrap();
        let c2 = uint64_constant(22, None);
        let r2 = fb.allocator.fresh("w", uint64_type(), None);
        fb.assign(r2.clone(), c2, None).unwrap();
        let args = vec![Value::register(&r1), Value::register(&r2)];
        let ret = fb
            .emit_invoke_subroutine("sub", 2, 1, vec![uint64_type()], args, None)
            .unwrap();
        let out = fb.allocator.fresh("out", uint64_type(), None);
        fb.assign(out.clone(), ret, None).unwrap();
        fb.emit_subroutine_return(vec![Value::register(&out)], None)
            .unwrap();
        let main = fb.finish().unwrap();
        let mut pb = ProgramBuilder::new(ProgramKind::Approval, 11);
        pb.set_main(main);
        pb.add_subroutine(scalar_subroutine());
        pb.build().unwrap()
    }

    #[test]
    fn builds_program_with_allocated_versions_and_call_graph() {
        let program = simple_program();
        assert_eq!(program.main.body.len(), 1);
        assert_eq!(program.subroutines.len(), 1);
        let mut allocator = RegisterAllocator::new();
        let first = allocator.fresh("same", uint64_type(), None);
        let second = allocator.fresh("same", uint64_type(), None);
        assert_eq!((first.version, second.version), (0, 1));
        let versions: Vec<i64> = program
            .main
            .get_assigned_registers()
            .into_iter()
            .map(|reg| reg.version)
            .collect();
        assert!(!versions.is_empty());
        let reachable =
            collect_reachable_subroutines(&program.main, program.subroutines.clone()).unwrap();
        assert_eq!(reachable.len(), 1);
        assert_eq!(reachable[0].id, "sub");
    }

    #[test]
    fn builds_cfg_with_conditional_branch_and_phi() {
        let mut fb = FunctionBuilder::with_scalar_params(
            "main",
            "main",
            None,
            &[],
            vec![uint64_type()],
            None,
        );
        let cond_reg = fb.allocator.fresh("cond", bool_type(), None);
        fb.assign(cond_reg.clone(), bool_constant(true, None), None)
            .unwrap();
        fb.declare_variable("x", uint64_type());
        let init_reg = fb.allocator.fresh("init", uint64_type(), None);
        fb.assign(init_reg.clone(), uint64_constant(1, None), None)
            .unwrap();
        fb.define_variable_initial(0, "x", init_reg);
        let then_block = fb.create_block(Some("then"), None);
        let else_block = fb.create_block(Some("else"), None);
        let join_block = fb.create_block(Some("join"), None);
        fb.emit_conditional_branch(
            Value::register(&cond_reg),
            then_block,
            else_block,
            None,
        )
        .unwrap();
        fb.switch_to_block(then_block).unwrap();
        fb.write_variable("x", uint64_constant(10, None), None)
            .unwrap();
        fb.emit_goto(join_block, None).unwrap();
        fb.switch_to_block(else_block).unwrap();
        fb.write_variable("x", uint64_constant(20, None), None)
            .unwrap();
        fb.emit_goto(join_block, None).unwrap();
        fb.switch_to_block(join_block).unwrap();
        let x = fb.read_variable("x", None).unwrap();
        fb.emit_subroutine_return(vec![x], None).unwrap();
        let sub = fb.finish().unwrap();
        let join = sub.block(join_block).unwrap();
        assert_eq!(join.phis.len(), 1);
        assert_eq!(join.phis[0].args.len(), 2);
        assert_eq!(join.predecessors, vec![then_block, else_block]);
    }

    #[test]
    fn parses_scratch_slots_specs() {
        let slots = parse_reserved_slots("1, 2, 3..6, 10..=11:1").unwrap();
        assert_eq!(
            slots.into_iter().collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 10, 11]
        );
        assert!(parse_reserved_slots("256").is_err());
        assert!(parse_reserved_slots("1..257").is_err());
        assert!(parse_reserved_slots("1..4:0").is_err());
        assert!(parse_reserved_slots("").unwrap().is_empty());
    }
}
