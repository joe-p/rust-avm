//! Folds simple, side-effect-free CFG diamonds into branchless AVM `select`s.
//!
//! Rust MIR lowers value-producing `if` expressions to a
//! `ConditionalBranch` with two straight-line arms that reconverge at a merge
//! block carrying one or more phis. Puya lowers the equivalent AWST conditional
//! expressions to AVM `select`, which saves blocks, branches and stack
//! shuffles. This prepass recognizes the same shape on Puya IR before Puya's
//! optimizer runs:
//!
//! ```text
//!   head: ...; cond ? nt : zt
//!   arm_t: pure ops; goto merge      arm_f: pure ops; goto merge
//!   merge: r = phi(v_t <- arm_t, v_f <- arm_f) ...
//! ```
//!
//! becomes
//!
//! ```text
//!   head: ...; pure arm ops; r = select(v_f, v_t, cond); goto merge
//!   merge: ...
//! ```
//!
//! AVM `select` evaluates both operands eagerly, so an arm is only moved when
//! every operation in it is a cheap, non-trapping pure value computation (or an
//! already-materialized register/constant). Trapping operations (extracts,
//! division, overflow-prone arithmetic, ...), assertions, state/box writes,
//! logs, inner transactions and subroutine calls are never moved. The pass is
//! intentionally conservative: unsupported shapes are left untouched.

use std::collections::{HashMap, HashSet};

use puya_common::{AvmType, SourceLocation};
use puya_ir::{
    terminator_targets, AVMOp, BasicBlock, IrNode, IrNodeKind, IrType, Program, Register,
    Subroutine,
};

/// Upper bound for a constant-length `bzero` that may be evaluated eagerly.
/// AVM byte strings are capped at 4096 bytes, and larger `bzero`s would trap.
const MAX_EAGER_BZERO_BYTES: u64 = 4096;

/// Eagerly materializing a wide byte literal in the head block can cost more
/// than keeping the push inside a conditional arm.
const MAX_EAGER_LITERAL_BYTES: usize = 32;

/// A compact subroutine containing a chain of no-op select diamonds or a pair
/// of wide constant arms may be inlined at every call site, multiplying the
/// selects and their stack shuffles. Keeping the branches preserves a larger
/// outlined helper (or avoids eagerly pushing both wide constants).
const COMPACT_SUBROUTINE_MAX_BLOCKS: usize = 48;
const COMPACT_SUBROUTINE_MAX_OPS: usize = 24;
const MIN_REPEATED_UINT64_NOOP_CHAIN: usize = 3;
const MIN_REPEATED_BYTES_NOOP_CHAIN: usize = 2;

/// Folds every simple select diamond in `program`'s main subroutine and all of
/// its subroutines. Returns the number of diamonds folded.
pub fn fold_simple_diamonds(program: &mut Program) -> usize {
    let call_counts = compute_call_counts(program);
    let main_calls = call_counts.get(&program.main.id).copied().unwrap_or(0);
    let mut folded = fold_subroutine(&mut program.main, main_calls);
    for sub in &mut program.subroutines {
        let calls = call_counts.get(&sub.id).copied().unwrap_or(0);
        folded += fold_subroutine(sub, calls);
    }
    folded
}

fn compute_call_counts(program: &Program) -> HashMap<String, usize> {
    fn walk(node: &IrNode, counts: &mut HashMap<String, usize>) {
        if let IrNodeKind::InvokeSubroutine { target_id, .. } = &node.kind {
            *counts.entry(target_id.clone()).or_default() += 1;
        }
        for child in puya_ir::visitor::child_nodes(node) {
            walk(child, counts);
        }
    }
    let mut counts = HashMap::new();
    for sub in std::iter::once(&program.main).chain(program.subroutines.iter()) {
        for block in &sub.body {
            for op in &block.ops {
                walk(op, &mut counts);
            }
            if let Some(term) = &block.terminator {
                walk(term, &mut counts);
            }
        }
    }
    counts
}

fn fold_subroutine(sub: &mut Subroutine, call_count: usize) -> usize {
    let skip_policy = compact_subroutine_skip_policy(sub, call_count);
    let mut folded = 0usize;
    while let Some(plan) = find_diamond(sub, skip_policy) {
        if !apply_diamond(sub, plan) {
            break;
        }
        folded += 1;
    }
    folded
}

#[derive(Clone, Copy, Default)]
struct CompactSubroutineSkipPolicy {
    uint64_chain: bool,
    bytes_chain: bool,
    wide_constant_pair: bool,
}

impl CompactSubroutineSkipPolicy {
    fn skips(self, plan: &DiamondPlan) -> bool {
        if plan.phis.len() != 1 {
            return false;
        }
        if self.wide_constant_pair
            && plan.moved_ops.len() == 2
            && plan.moved_ops.iter().all(|op| {
                matches!(
                    &op.kind,
                    IrNodeKind::Assignment { source, .. }
                        if matches!(
                            &source.kind,
                            IrNodeKind::UInt64Constant { value, .. } if *value > 255
                        )
                )
            })
        {
            return true;
        }
        if !plan.moved_ops.is_empty() {
            return false;
        }
        match select_scalar_kind(&plan.phis[0].register.ir_type) {
            Some(AvmType::Uint64) => self.uint64_chain,
            Some(AvmType::Bytes) => self.bytes_chain,
            _ => false,
        }
    }
}

/// Repeated, compact subroutines full of simple register-to-register selects
/// are often inlined at every call site by Puya's optimizer, turning a small
/// branch chain into duplicated select/stack-shuffle sequences. Keep the
/// branches for that shape (unless the subroutine is explicitly outlined with
/// `#[inline(never)]`) while leaving isolated simple selects folded.
fn compact_subroutine_skip_policy(
    sub: &Subroutine,
    call_count: usize,
) -> CompactSubroutineSkipPolicy {
    if sub.inline == Some(false) {
        return CompactSubroutineSkipPolicy::default();
    }
    let op_count: usize = sub.body.iter().map(|block| block.ops.len()).sum();
    if sub.body.len() > COMPACT_SUBROUTINE_MAX_BLOCKS || op_count > COMPACT_SUBROUTINE_MAX_OPS {
        return CompactSubroutineSkipPolicy::default();
    }
    let by_id: HashMap<usize, &BasicBlock> = sub.body.iter().map(|b| (b.id, b)).collect();
    let preds = compute_predecessors(sub);
    let def_counts = compute_def_counts(sub);
    let mut uint64 = 0usize;
    let mut bytes = 0usize;
    for head in &sub.body {
        let Some(plan) = plan_diamond_at_head(head, &preds, &by_id, &def_counts) else {
            continue;
        };
        if !plan.moved_ops.is_empty() || plan.phis.len() != 1 {
            continue;
        }
        match select_scalar_kind(&plan.phis[0].register.ir_type) {
            Some(AvmType::Uint64) => uint64 += 1,
            Some(AvmType::Bytes) => bytes += 1,
            _ => {}
        }
    }
    CompactSubroutineSkipPolicy {
        uint64_chain: call_count >= 2 && uint64 >= MIN_REPEATED_UINT64_NOOP_CHAIN,
        bytes_chain: bytes >= MIN_REPEATED_BYTES_NOOP_CHAIN,
        wide_constant_pair: call_count >= 2,
    }
}

struct ArmPlan {
    /// Straight-line blocks belonging exclusively to this arm, in execution
    /// order. Excludes the merge block. Empty when the branch targets the merge
    /// directly.
    path: Vec<usize>,
    /// Predecessor id of the merge block on this arm (the last path block, or
    /// the head block for a direct edge to the merge).
    end_pred: usize,
    merge: usize,
}

struct PhiPlan {
    register: Register,
    false_value: Register,
    true_value: Register,
    source_location: Option<SourceLocation>,
}

struct DiamondPlan {
    head_id: usize,
    merge_id: usize,
    true_path: Vec<usize>,
    false_path: Vec<usize>,
    moved_ops: Vec<IrNode>,
    condition: IrNode,
    phis: Vec<PhiPlan>,
    head_term_location: Option<SourceLocation>,
}

fn find_diamond(
    sub: &Subroutine,
    skip_policy: CompactSubroutineSkipPolicy,
) -> Option<DiamondPlan> {
    let by_id: HashMap<usize, &BasicBlock> = sub.body.iter().map(|b| (b.id, b)).collect();
    let preds = compute_predecessors(sub);
    let def_counts = compute_def_counts(sub);

    for head in &sub.body {
        let Some(plan) = plan_diamond_at_head(head, &preds, &by_id, &def_counts) else {
            continue;
        };
        if skip_policy.skips(&plan) {
            continue;
        }
        return Some(plan);
    }
    None
}

fn plan_diamond_at_head(
    head: &BasicBlock,
    preds: &HashMap<usize, Vec<usize>>,
    by_id: &HashMap<usize, &BasicBlock>,
    def_counts: &HashMap<Register, usize>,
) -> Option<DiamondPlan> {
    let term = head.terminator.as_ref()?;
    let IrNodeKind::ConditionalBranch {
        condition,
        non_zero,
        zero,
    } = &term.kind
    else {
        return None;
    };
    if non_zero == zero || *non_zero == head.id || *zero == head.id {
        return None;
    }
    if !is_reusable_condition(condition) {
        return None;
    }
    let true_arm = trace_arm(head.id, *non_zero, preds, by_id)?;
    let false_arm = trace_arm(head.id, *zero, preds, by_id)?;
    if true_arm.merge != false_arm.merge {
        return None;
    }
    let merge_id = true_arm.merge;
    if merge_id == head.id || true_arm.end_pred == false_arm.end_pred {
        return None;
    }
    if paths_overlap(&true_arm.path, &false_arm.path)
        || true_arm.path.contains(&merge_id)
        || false_arm.path.contains(&merge_id)
        || true_arm.path.contains(&head.id)
        || false_arm.path.contains(&head.id)
    {
        return None;
    }
    if !arm_path_is_movable(&true_arm.path, by_id, def_counts)
        || !arm_path_is_movable(&false_arm.path, by_id, def_counts)
    {
        return None;
    }
    let merge = by_id.get(&merge_id).copied()?;
    let phis = plan_phis(merge, true_arm.end_pred, false_arm.end_pred)?;
    let mut moved_ops: Vec<IrNode> = Vec::new();
    for id in true_arm.path.iter().chain(false_arm.path.iter()) {
        if let Some(block) = by_id.get(id) {
            moved_ops.extend(block.ops.iter().cloned());
        }
    }
    let plan = DiamondPlan {
        head_id: head.id,
        merge_id,
        true_path: true_arm.path,
        false_path: false_arm.path,
        moved_ops,
        condition: (**condition).clone(),
        phis,
        head_term_location: term.source_location.clone(),
    };
    diamond_within_eager_budget(&plan).then_some(plan)
}

/// Keep branches when eagerly evaluating the arms is noticeably more complex
/// than the selects it would replace, or when an eager arm would push a wide
/// byte literal unconditionally.
fn diamond_within_eager_budget(plan: &DiamondPlan) -> bool {
    if plan.moved_ops.len() > 2 * plan.phis.len() + 2 {
        return false;
    }
    plan.moved_ops.iter().all(|op| match &op.kind {
        IrNodeKind::Assignment { source, .. } => !contains_wide_literal(source),
        _ => true,
    })
}

fn contains_wide_literal(node: &IrNode) -> bool {
    match &node.kind {
        IrNodeKind::BytesConstant { value, .. } => value.len() > MAX_EAGER_LITERAL_BYTES,
        _ => puya_ir::visitor::child_nodes(node)
            .into_iter()
            .any(contains_wide_literal),
    }
}

fn trace_arm(
    head_id: usize,
    target: usize,
    preds: &HashMap<usize, Vec<usize>>,
    by_id: &HashMap<usize, &BasicBlock>,
) -> Option<ArmPlan> {
    if !by_id.contains_key(&target) {
        return None;
    }
    let target_preds = preds.get(&target).map_or(&[][..], Vec::as_slice);
    if target_preds.len() > 1 {
        // Direct edge from the head to the merge block (empty arm).
        if target_preds.len() == 2 && target_preds.contains(&head_id) {
            return Some(ArmPlan {
                path: Vec::new(),
                end_pred: head_id,
                merge: target,
            });
        }
        return None;
    }
    if target_preds != [head_id] {
        return None;
    }

    let mut path: Vec<usize> = Vec::new();
    let mut current = target;
    loop {
        if path.contains(&current) {
            return None;
        }
        let block = by_id.get(&current)?;
        let term = block.terminator.as_ref()?;
        let IrNodeKind::Goto { target: next } = term.kind else {
            return None;
        };
        path.push(current);
        if next == head_id || next == current || path.contains(&next) {
            return None;
        }
        if !by_id.contains_key(&next) {
            return None;
        }
        let next_preds = preds.get(&next).map_or(&[][..], Vec::as_slice);
        if next_preds.len() > 1 {
            if next_preds.len() == 2 {
                return Some(ArmPlan {
                    path,
                    end_pred: current,
                    merge: next,
                });
            }
            return None;
        }
        if next_preds != [current] {
            return None;
        }
        current = next;
    }
}

fn paths_overlap(a: &[usize], b: &[usize]) -> bool {
    a.iter().any(|id| b.contains(id))
}

fn arm_path_is_movable(
    path: &[usize],
    by_id: &HashMap<usize, &BasicBlock>,
    def_counts: &HashMap<Register, usize>,
) -> bool {
    for id in path {
        let Some(block) = by_id.get(id) else {
            return false;
        };
        if !block.phis.is_empty() {
            return false;
        }
        for op in &block.ops {
            if !op_is_movable(op, def_counts) {
                return false;
            }
        }
    }
    true
}

fn op_is_movable(op: &IrNode, def_counts: &HashMap<Register, usize>) -> bool {
    let IrNodeKind::Assignment { targets, source } = &op.kind else {
        return false;
    };
    if targets.len() != 1 {
        return false;
    }
    if def_counts.get(&targets[0]).copied() != Some(1) {
        return false;
    }
    is_safe_eager_node(source)
}

/// Returns true when `node` may be evaluated unconditionally without changing
/// trap behavior or duplicating side effects.
fn is_safe_eager_node(node: &IrNode) -> bool {
    match &node.kind {
        IrNodeKind::Register(_)
        | IrNodeKind::UInt64Constant { .. }
        | IrNodeKind::BigUIntConstant { .. }
        | IrNodeKind::BytesConstant { .. }
        | IrNodeKind::AddressConstant { .. }
        | IrNodeKind::MethodConstant { .. }
        | IrNodeKind::TemplateVar { .. }
        | IrNodeKind::SlotConstant { .. }
        | IrNodeKind::ITxnConstant { .. } => true,
        IrNodeKind::Intrinsic { op, args, .. } => is_safe_eager_op(*op, args),
        _ => false,
    }
}

fn is_safe_eager_op(op: AVMOp, args: &[IrNode]) -> bool {
    if !args.iter().all(is_safe_eager_node) {
        return false;
    }
    match op {
        // Constant small `bzero` cannot trap; dynamic lengths can exceed 4096.
        AVMOp::Bzero => {
            args.len() == 1
                && const_uint64(&args[0])
                    .is_some_and(|len| len <= MAX_EAGER_BZERO_BYTES)
        }
        // Non-trapping, cheap, and side-effect-free operations.
        AVMOp::Itob
        | AVMOp::Len
        | AVMOp::Not
        | AVMOp::Eq
        | AVMOp::Neq
        | AVMOp::Lt
        | AVMOp::Lte
        | AVMOp::Gt
        | AVMOp::Gte => true,
        AVMOp::Select => args.len() == 3,
        _ => false,
    }
}

fn const_uint64(node: &IrNode) -> Option<u64> {
    match &node.kind {
        IrNodeKind::UInt64Constant { value, .. } => Some(*value),
        _ => None,
    }
}

fn is_reusable_condition(node: &IrNode) -> bool {
    let reusable = matches!(
        &node.kind,
        IrNodeKind::Register(_)
            | IrNodeKind::UInt64Constant { .. }
            | IrNodeKind::BigUIntConstant { .. }
            | IrNodeKind::BytesConstant { .. }
            | IrNodeKind::AddressConstant { .. }
            | IrNodeKind::MethodConstant { .. }
            | IrNodeKind::TemplateVar { .. }
            | IrNodeKind::SlotConstant { .. }
            | IrNodeKind::ITxnConstant { .. }
    );
    reusable && single_avm_type(node) == Some(AvmType::Uint64)
}

fn plan_phis(
    merge: &BasicBlock,
    true_end: usize,
    false_end: usize,
) -> Option<Vec<PhiPlan>> {
    if merge.phis.is_empty() {
        return None;
    }
    let phi_registers: HashSet<Register> =
        merge.phis.iter().map(|phi| phi.register.clone()).collect();
    let mut plans = Vec::with_capacity(merge.phis.len());
    for phi in &merge.phis {
        if phi.args.len() != 2 {
            return None;
        }
        let mut true_arg = None;
        let mut false_arg = None;
        for arg in &phi.args {
            if arg.through == true_end {
                if true_arg.is_some() {
                    return None;
                }
                true_arg = Some(arg);
            } else if arg.through == false_end {
                if false_arg.is_some() {
                    return None;
                }
                false_arg = Some(arg);
            } else {
                return None;
            }
        }
        let true_arg = true_arg?;
        let false_arg = false_arg?;
        if phi_registers.contains(&true_arg.value) || phi_registers.contains(&false_arg.value) {
            return None;
        }
        let result_kind = select_scalar_kind(&phi.register.ir_type)?;
        if select_scalar_kind(&true_arg.value.ir_type)? != result_kind
            || select_scalar_kind(&false_arg.value.ir_type)? != result_kind
        {
            return None;
        }
        plans.push(PhiPlan {
            register: phi.register.clone(),
            false_value: false_arg.value.clone(),
            true_value: true_arg.value.clone(),
            source_location: phi.source_location.clone(),
        });
    }
    Some(plans)
}

/// Returns the AVM stack type accepted by `select` for `ty`, if any.
fn select_scalar_kind(ty: &IrType) -> Option<AvmType> {
    match ty {
        IrType::Primitive(primitive) => match primitive.maybe_avm_type().ok()? {
            atype @ (AvmType::Uint64 | AvmType::Bytes) => Some(atype),
            _ => None,
        },
        IrType::SizedBytes { .. } | IrType::Encoded { .. } => match ty.avm_type()? {
            atype @ (AvmType::Uint64 | AvmType::Bytes) => Some(atype),
            _ => None,
        },
        _ => None,
    }
}

fn single_avm_type(node: &IrNode) -> Option<AvmType> {
    if node.types().len() != 1 {
        return None;
    }
    node.types()[0].avm_type()
}

fn compute_predecessors(sub: &Subroutine) -> HashMap<usize, Vec<usize>> {
    let mut preds: HashMap<usize, Vec<usize>> = HashMap::new();
    for block in &sub.body {
        let Some(term) = &block.terminator else {
            continue;
        };
        for target in terminator_targets(term) {
            let entry = preds.entry(target).or_default();
            if !entry.contains(&block.id) {
                entry.push(block.id);
            }
        }
    }
    preds
}

fn compute_def_counts(sub: &Subroutine) -> HashMap<Register, usize> {
    let mut counts: HashMap<Register, usize> = HashMap::new();
    for param in &sub.parameters {
        *counts.entry(param.clone()).or_default() += 1;
    }
    for block in &sub.body {
        for phi in &block.phis {
            *counts.entry(phi.register.clone()).or_default() += 1;
        }
        for op in &block.ops {
            if let IrNodeKind::Assignment { targets, .. } = &op.kind {
                for target in targets {
                    *counts.entry(target.clone()).or_default() += 1;
                }
            }
        }
    }
    counts
}

fn apply_diamond(sub: &mut Subroutine, plan: DiamondPlan) -> bool {
    let Some(head_idx) = sub.body.iter().position(|b| b.id == plan.head_id) else {
        return false;
    };
    let Some(merge_idx) = sub.body.iter().position(|b| b.id == plan.merge_id) else {
        return false;
    };

    let mut new_ops = plan.moved_ops;
    for phi in &plan.phis {
        let loc = phi.source_location.clone();
        let false_node = IrNode::new(
            loc.clone(),
            IrNodeKind::Register(phi.false_value.clone()),
        );
        let true_node = IrNode::new(
            loc.clone(),
            IrNodeKind::Register(phi.true_value.clone()),
        );
        let select = IrNode::intrinsic(
            loc.clone(),
            AVMOp::Select,
            Vec::new(),
            vec![false_node, true_node, plan.condition.clone()],
            None,
            Some(vec![phi.register.ir_type.clone()]),
        );
        new_ops.push(IrNode::new(
            loc,
            IrNodeKind::Assignment {
                targets: vec![phi.register.clone()],
                source: Box::new(select),
            },
        ));
    }

    let head = &mut sub.body[head_idx];
    head.ops.extend(new_ops);
    head.terminator = Some(IrNode::new(
        plan.head_term_location,
        IrNodeKind::Goto {
            target: plan.merge_id,
        },
    ));
    sub.body[merge_idx].phis.clear();

    let remove: HashSet<usize> = plan
        .true_path
        .into_iter()
        .chain(plan.false_path)
        .collect();
    sub.body.retain(|block| !remove.contains(&block.id));
    update_predecessors(sub);
    true
}

fn update_predecessors(sub: &mut Subroutine) {
    let preds = compute_predecessors(sub);
    for block in &mut sub.body {
        block.predecessors = preds.get(&block.id).cloned().unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use puya_common::{AvmBytesEncoding, ProgramKind, PuyaOptions, SourceAnnotations};
    use puya_ir::avm_ops::RunMode;
    use puya_ir::context::IrCompileContext;
    use puya_ir::models::PhiArgument;
    use puya_ir::validation::validate_program;
    use puya_ir::{Phi, SlotAllocation, SlotAllocationStrategy};

    fn reg(name: &str, version: i64, ir_type: IrType) -> Register {
        Register::new(name, version, ir_type, None)
    }

    fn reg_node(r: &Register) -> IrNode {
        IrNode::new(None, IrNodeKind::Register(r.clone()))
    }

    fn assign(target: &Register, source: IrNode) -> IrNode {
        IrNode::new(
            None,
            IrNodeKind::Assignment {
                targets: vec![target.clone()],
                source: Box::new(source),
            },
        )
    }

    fn uint_const(value: u64, ir_type: IrType) -> IrNode {
        IrNode::new(
            None,
            IrNodeKind::UInt64Constant {
                value,
                teal_alias: None,
                ir_type,
            },
        )
    }

    fn bytes_const(value: &[u8]) -> IrNode {
        IrNode::new(
            None,
            IrNodeKind::BytesConstant {
                value: value.to_vec(),
                encoding: AvmBytesEncoding::Unknown,
                ir_type: IrType::bytes(),
            },
        )
    }

    fn intrinsic(op: AVMOp, args: Vec<IrNode>, returns: Vec<IrType>) -> IrNode {
        IrNode::intrinsic(None, op, Vec::new(), args, None, Some(returns))
    }

    fn goto(target: usize) -> IrNode {
        IrNode::new(None, IrNodeKind::Goto { target })
    }

    fn branch(condition: IrNode, non_zero: usize, zero: usize) -> IrNode {
        IrNode::new(
            None,
            IrNodeKind::ConditionalBranch {
                condition: Box::new(condition),
                non_zero,
                zero,
            },
        )
    }

    fn block(
        id: usize,
        predecessors: Vec<usize>,
        phis: Vec<Phi>,
        ops: Vec<IrNode>,
        terminator: IrNode,
    ) -> BasicBlock {
        BasicBlock {
            id,
            label: None,
            comment: None,
            source_location: None,
            predecessors,
            phis,
            ops,
            terminator: Some(terminator),
        }
    }

    fn phi(
        register: Register,
        args: Vec<(Register, usize)>,
    ) -> Phi {
        Phi {
            register,
            args: args
                .into_iter()
                .map(|(value, through)| PhiArgument {
                    value,
                    through,
                    source_location: None,
                })
                .collect(),
            source_location: None,
        }
    }

    fn make_program(main: Subroutine) -> Program {
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: Vec::new(),
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: None,
            source_location: None,
        }
    }

    fn validate(program: &Program) {
        for sub in std::iter::once(&program.main).chain(program.subroutines.iter()) {
            sub.validate_with_ssa()
                .unwrap_or_else(|e| panic!("SSA validation failed: {e}"));
        }
        let mut ctx = IrCompileContext::new(
            PuyaOptions {
                optimization_level: 2,
                ..Default::default()
            },
            SourceAnnotations::new(),
        );
        validate_program(&mut ctx, program, RunMode::App).expect("program should validate");
    }

    fn select_assignments(sub: &Subroutine) -> usize {
        sub.body
            .iter()
            .flat_map(|b| b.ops.iter())
            .filter(|op| {
                matches!(
                    &op.kind,
                    IrNodeKind::Assignment { source, .. }
                        if matches!(
                            &source.kind,
                            IrNodeKind::Intrinsic { op: AVMOp::Select, .. }
                        )
                )
            })
            .count()
    }

    fn conditional_branches(sub: &Subroutine) -> usize {
        sub.body
            .iter()
            .filter(|b| {
                matches!(
                    b.terminator.as_ref().map(|t| &t.kind),
                    Some(IrNodeKind::ConditionalBranch { .. })
                )
            })
            .count()
    }

    fn bytes_constant_diamond_sub() -> Subroutine {
        let bytes = IrType::bytes();
        let cond = reg("cond", 0, IrType::bool_());
        let true_val = reg("true_val", 0, bytes.clone());
        let false_val = reg("false_val", 1, bytes.clone());
        let merged = reg("merged", 2, bytes.clone());
        let result = reg("result", 0, bytes.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            // True arm with an extra goto-only trampoline block.
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&true_val, bytes_const(b"yes"))],
                goto(3),
            ),
            block(3, vec![1], vec![], vec![], goto(4)),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&false_val, bytes_const(b""))],
                goto(4),
            ),
            block(
                4,
                vec![2, 3],
                vec![phi(merged.clone(), vec![(false_val, 2), (true_val, 3)])],
                vec![assign(&result, reg_node(&merged))],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&result)],
                    },
                ),
            ),
        ];
        Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![bytes],
            body,
            None,
        )
    }

    #[test]
    fn folds_bytes_constant_diamond_to_select() {
        let mut program = make_program(bytes_constant_diamond_sub());
        let folded = fold_simple_diamonds(&mut program);
        assert_eq!(folded, 1);
        let sub = &program.main;
        assert_eq!(conditional_branches(sub), 0);
        assert_eq!(select_assignments(sub), 1);
        assert_eq!(sub.body.len(), 2, "arm blocks should be removed");
        // The merge block no longer has phis; the select assignment defines the
        // former phi register directly in the head block.
        assert!(sub.body.iter().all(|b| b.phis.is_empty()));
        let head = &sub.body[0];
        assert!(matches!(
            head.terminator.as_ref().map(|t| &t.kind),
            Some(IrNodeKind::Goto { target: 4 })
        ));
        assert!(head.ops.iter().any(|op| matches!(
            &op.kind,
            IrNodeKind::Assignment { source, .. }
                if matches!(
                    &source.kind,
                    IrNodeKind::Intrinsic { op: AVMOp::Select, args, .. }
                        if args.len() == 3
                )
        )));
        validate(&program);
    }

    #[test]
    fn folds_u64_direct_true_arm_with_multiple_phis() {
        let uint64 = IrType::uint64();
        let cond = reg("exists", 0, IrType::bool_());
        let raw_val = reg("raw", 0, uint64.clone());
        let raw_bytes = reg("raw_b", 0, IrType::bytes());
        let zero_u64 = reg("zero_u64", 1, uint64.clone());
        let zero_bytes = reg("zero_bytes", 0, IrType::bytes());
        let merged_u64 = reg("merged_u64", 2, uint64.clone());
        let merged_bytes = reg("merged_bytes", 2, IrType::bytes());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 3, 1),
            ),
            // False arm: constant zero + bzero computation.
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&zero_bytes, intrinsic(
                    AVMOp::Bzero,
                    vec![uint_const(4, uint64.clone())],
                    vec![IrType::bytes()],
                ))],
                goto(2),
            ),
            block(
                2,
                vec![1],
                vec![],
                vec![assign(&zero_u64, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![0, 2],
                vec![
                    phi(merged_u64.clone(), vec![(raw_val.clone(), 0), (zero_u64, 2)]),
                    phi(merged_bytes.clone(), vec![(raw_bytes.clone(), 0), (zero_bytes, 2)]),
                ],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged_u64), reg_node(&merged_bytes)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond, raw_val, raw_bytes],
            vec![uint64, IrType::bytes()],
            body,
            None,
        );
        let mut program = make_program(sub);
        let folded = fold_simple_diamonds(&mut program);
        assert_eq!(folded, 1);
        let sub = &program.main;
        assert_eq!(select_assignments(sub), 2);
        assert_eq!(conditional_branches(sub), 0);
        assert_eq!(sub.body.len(), 2);
        validate(&program);
    }

    #[test]
    fn folds_pure_computation_arm() {
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let computed = reg("computed", 0, uint64.clone());
        let other = reg("other", 1, uint64.clone());
        let merged = reg("merged", 2, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![assign(&other, uint_const(7, uint64.clone()))],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![
                    assign(&computed, intrinsic(
                        AVMOp::Not,
                        vec![reg_node(&other)],
                        vec![IrType::bool_()],
                    )),
                ],
                goto(3),
            ),
            block(2, vec![0], vec![], vec![], goto(3)),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(computed, 1), (other, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        let folded = fold_simple_diamonds(&mut program);
        assert_eq!(folded, 1);
        assert_eq!(select_assignments(&program.main), 1);
        validate(&program);
    }

    fn arm_source_program(
        extra_params: Vec<Register>,
        arm_result_ty: IrType,
        arm_source: IrNode,
        fallback_const: IrNode,
    ) -> Program {
        let cond = reg("cond", 0, IrType::bool_());
        let arm_val = reg("arm_val", 0, arm_result_ty.clone());
        let fallback = reg("fallback", 1, arm_result_ty.clone());
        let merged = reg("merged", 2, arm_result_ty.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&arm_val, arm_source)],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&fallback, fallback_const)],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(arm_val, 1), (fallback, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let mut params = vec![cond];
        params.extend(extra_params);
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            params,
            vec![arm_result_ty],
            body,
            None,
        );
        make_program(sub)
    }

    #[test]
    fn does_not_fold_trapping_extract_arm() {
        let uint64 = IrType::uint64();
        let input = reg("input", 0, IrType::bytes());
        let source = intrinsic(AVMOp::Btoi, vec![reg_node(&input)], vec![uint64.clone()]);
        let mut program = arm_source_program(
            vec![input],
            uint64.clone(),
            source,
            uint_const(0, uint64),
        );
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
        assert_eq!(select_assignments(&program.main), 0);
    }

    #[test]
    fn does_not_fold_trapping_arithmetic_arm() {
        let uint64 = IrType::uint64();
        let input = reg("input", 0, uint64.clone());
        let source = intrinsic(
            AVMOp::DivFloor,
            vec![reg_node(&input), uint_const(0, uint64.clone())],
            vec![uint64.clone()],
        );
        let mut program = arm_source_program(
            vec![input],
            uint64.clone(),
            source,
            uint_const(0, uint64),
        );
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_dynamic_bzero_arm() {
        let uint64 = IrType::uint64();
        let length = reg("length", 0, uint64.clone());
        let source = intrinsic(
            AVMOp::Bzero,
            vec![reg_node(&length)],
            vec![IrType::bytes()],
        );
        let mut program = arm_source_program(
            vec![length],
            IrType::bytes(),
            source,
            bytes_const(b""),
        );
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_side_effect_arm() {
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let arm_val = reg("arm_val", 0, uint64.clone());
        let fallback = reg("fallback", 1, uint64.clone());
        let merged = reg("merged", 2, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![
                    assign(&arm_val, uint_const(1, uint64.clone())),
                    IrNode::new(
                        None,
                        IrNodeKind::Assert {
                            condition: Box::new(reg_node(&cond)),
                            message: None,
                            explicit: false,
                        },
                    ),
                ],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&fallback, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(arm_val, 1), (fallback, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_non_pure_condition() {
        let uint64 = IrType::uint64();
        let callee = Subroutine::new(
            "callee",
            "callee",
            None,
            vec![],
            vec![IrType::bool_()],
            vec![block(
                0,
                vec![],
                vec![],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&reg("out", 0, IrType::bool_()))],
                    },
                ),
            )],
            None,
        );
        let arm_val = reg("arm_val", 0, uint64.clone());
        let fallback = reg("fallback", 1, uint64.clone());
        let merged = reg("merged", 2, uint64.clone());
        let inline_call = IrNode::invoke(None, "callee", 0, 1, vec![IrType::bool_()], vec![]);
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(inline_call, 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&arm_val, uint_const(1, uint64.clone()))],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&fallback, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(arm_val, 1), (fallback, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        program.subroutines.push(callee);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_mismatched_arm_types() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let cond = reg("cond", 0, IrType::bool_());
        let true_val = reg("true_val", 0, bytes);
        let false_val = reg("false_val", 1, uint64.clone());
        let merged = reg("merged", 2, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&true_val, bytes_const(b"x"))],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&false_val, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(true_val, 1), (false_val, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_multiple_definition_arm_register() {
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let shared = reg("shared", 0, uint64.clone());
        let fallback = reg("fallback", 1, uint64.clone());
        let merged = reg("merged", 2, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![assign(&shared, uint_const(5, uint64.clone()))],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                // Reassigns `shared` a second time (non-SSA / multi-def).
                vec![assign(&shared, uint_const(1, uint64.clone()))],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&fallback, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(shared, 1), (fallback, 2)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    #[test]
    fn does_not_fold_shared_tail_with_multiple_predecessors() {
        // Both arms reconverge at a shared tail block that has two
        // predecessors and no phis; the pass refuses to guess which arm value
        // reaches the later phi/return.
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let kept = reg("kept", 0, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![assign(&kept, uint_const(9, uint64.clone()))],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&kept)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
    }

    fn noop_chain_subroutine(
        name: &str,
        ir_type: IrType,
        diamonds: usize,
        inline: Option<bool>,
    ) -> Subroutine {
        assert!(diamonds >= 1);
        let bool_ty = IrType::bool_();
        let conds: Vec<Register> = (0..diamonds)
            .map(|i| reg(&format!("cond{i}"), 0, bool_ty.clone()))
            .collect();
        let true_vals: Vec<Register> = (0..diamonds)
            .map(|i| reg(&format!("true{i}"), 0, ir_type.clone()))
            .collect();
        let false_vals: Vec<Register> = (0..diamonds)
            .map(|i| reg(&format!("false{i}"), 0, ir_type.clone()))
            .collect();
        let merged_vals: Vec<Register> = (0..diamonds)
            .map(|i| reg(&format!("merged{i}"), 0, ir_type.clone()))
            .collect();
        let mut params = Vec::new();
        params.extend(conds.iter().cloned());
        params.extend(true_vals.iter().cloned());
        params.extend(false_vals.iter().cloned());

        let mut body = Vec::new();
        for i in 0..diamonds {
            let head_id = 3 * i;
            let true_id = head_id + 1;
            let false_id = head_id + 2;
            let merge_id = head_id + 3;
            let (phis, predecessors) = if i == 0 {
                (Vec::new(), Vec::new())
            } else {
                let prev_true_id = 3 * (i - 1) + 1;
                let prev_false_id = 3 * (i - 1) + 2;
                (
                    vec![phi(
                        merged_vals[i - 1].clone(),
                        vec![
                            (false_vals[i - 1].clone(), prev_false_id),
                            (true_vals[i - 1].clone(), prev_true_id),
                        ],
                    )],
                    vec![prev_true_id, prev_false_id],
                )
            };
            body.push(block(
                head_id,
                predecessors,
                phis,
                vec![],
                branch(reg_node(&conds[i]), true_id, false_id),
            ));
            body.push(block(true_id, vec![head_id], vec![], vec![], goto(merge_id)));
            body.push(block(false_id, vec![head_id], vec![], vec![], goto(merge_id)));
        }
        let last = diamonds - 1;
        let final_id = 3 * diamonds;
        body.push(block(
            final_id,
            vec![3 * last + 1, 3 * last + 2],
            vec![phi(
                merged_vals[last].clone(),
                vec![
                    (false_vals[last].clone(), 3 * last + 2),
                    (true_vals[last].clone(), 3 * last + 1),
                ],
            )],
            vec![],
            IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: merged_vals.iter().map(reg_node).collect(),
                },
            ),
        ));
        let mut sub = Subroutine::new(
            name,
            name,
            None,
            params,
            vec![ir_type; diamonds],
            body,
            None,
        );
        sub.inline = inline;
        sub
    }

    #[test]
    fn skips_uint64_noop_chain_in_repeated_compact_subroutine() {
        let mut sub = noop_chain_subroutine("helper", IrType::uint64(), 3, None);
        assert_eq!(fold_subroutine(&mut sub, 2), 0);
        assert_eq!(conditional_branches(&sub), 3);
        assert_eq!(select_assignments(&sub), 0);
    }

    #[test]
    fn folds_uint64_noop_chain_when_explicitly_not_inlined() {
        let mut sub = noop_chain_subroutine("helper", IrType::uint64(), 3, Some(false));
        assert_eq!(fold_subroutine(&mut sub, 2), 3);
        assert_eq!(conditional_branches(&sub), 0);
        assert_eq!(select_assignments(&sub), 3);
        validate(&make_program(sub));
    }

    #[test]
    fn skips_bytes_noop_chain_in_repeated_compact_subroutine() {
        let mut sub = noop_chain_subroutine("helper", IrType::bytes(), 2, None);
        assert_eq!(fold_subroutine(&mut sub, 2), 0);
        assert_eq!(conditional_branches(&sub), 2);
        assert_eq!(select_assignments(&sub), 0);
    }

    #[test]
    fn skips_bytes_noop_chain_in_single_call_compact_subroutine() {
        let mut sub = noop_chain_subroutine("helper", IrType::bytes(), 2, None);
        assert_eq!(fold_subroutine(&mut sub, 1), 0);
        assert_eq!(conditional_branches(&sub), 2);
        assert_eq!(select_assignments(&sub), 0);
    }

    fn constant_pair_subroutine(
        name: &str,
        true_value: u64,
        false_value: u64,
        inline: Option<bool>,
    ) -> Subroutine {
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let true_val = reg("true_val", 0, uint64.clone());
        let false_val = reg("false_val", 0, uint64.clone());
        let merged = reg("merged", 0, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![assign(&true_val, uint_const(true_value, uint64.clone()))],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&false_val, uint_const(false_value, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(
                    merged.clone(),
                    vec![(false_val, 2), (true_val, 1)],
                )],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let mut sub = Subroutine::new(
            name,
            name,
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        sub.inline = inline;
        sub
    }

    #[test]
    fn skips_wide_constant_pair_in_repeated_compact_subroutine() {
        let mut sub = constant_pair_subroutine("helper", 79800, 63100, None);
        assert_eq!(fold_subroutine(&mut sub, 2), 0);
        assert_eq!(conditional_branches(&sub), 1);
        assert_eq!(select_assignments(&sub), 0);
    }

    #[test]
    fn folds_wide_constant_pair_in_single_call_subroutine() {
        let mut sub = constant_pair_subroutine("helper", 79800, 63100, None);
        assert_eq!(fold_subroutine(&mut sub, 1), 1);
        assert_eq!(select_assignments(&sub), 1);
    }

    #[test]
    fn folds_zero_constant_pair_in_repeated_compact_subroutine() {
        let mut sub = constant_pair_subroutine("helper", 28500, 0, None);
        assert_eq!(fold_subroutine(&mut sub, 2), 1);
        assert_eq!(select_assignments(&sub), 1);
    }

    #[test]
    fn folds_short_uint64_noop_chain_in_repeated_subroutine() {
        let mut sub = noop_chain_subroutine("helper", IrType::uint64(), 2, None);
        assert_eq!(fold_subroutine(&mut sub, 2), 2);
        assert_eq!(select_assignments(&sub), 2);
    }

    #[test]
    fn folds_noop_chain_in_single_call_subroutine() {
        let mut sub = noop_chain_subroutine("helper", IrType::uint64(), 3, None);
        assert_eq!(fold_subroutine(&mut sub, 1), 3);
        assert_eq!(select_assignments(&sub), 3);
    }

    #[test]
    fn does_not_fold_wide_literal_arm() {
        let bytes = IrType::bytes();
        let wide = IrNode::new(
            None,
            IrNodeKind::BytesConstant {
                value: vec![0u8; MAX_EAGER_LITERAL_BYTES + 1],
                encoding: AvmBytesEncoding::Unknown,
                ir_type: bytes.clone(),
            },
        );
        let mut program = arm_source_program(vec![], bytes, wide, bytes_const(b""));
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
        assert_eq!(select_assignments(&program.main), 0);
    }

    #[test]
    fn does_not_fold_op_heavy_arm() {
        let uint64 = IrType::uint64();
        let cond = reg("cond", 0, IrType::bool_());
        let a1 = reg("a1", 0, uint64.clone());
        let a2 = reg("a2", 0, uint64.clone());
        let a3 = reg("a3", 0, uint64.clone());
        let a4 = reg("a4", 0, uint64.clone());
        let fallback = reg("fallback", 0, uint64.clone());
        let merged = reg("merged", 0, uint64.clone());
        let body = vec![
            block(
                0,
                vec![],
                vec![],
                vec![],
                branch(reg_node(&cond), 1, 2),
            ),
            block(
                1,
                vec![0],
                vec![],
                vec![
                    assign(&a1, uint_const(1, uint64.clone())),
                    assign(&a2, uint_const(2, uint64.clone())),
                    assign(&a3, uint_const(3, uint64.clone())),
                    assign(&a4, uint_const(4, uint64.clone())),
                ],
                goto(3),
            ),
            block(
                2,
                vec![0],
                vec![],
                vec![assign(&fallback, uint_const(0, uint64.clone()))],
                goto(3),
            ),
            block(
                3,
                vec![1, 2],
                vec![phi(merged.clone(), vec![(a4, 1), (fallback, 2)])],
                vec![],
                IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&merged)],
                    },
                ),
            ),
        ];
        let sub = Subroutine::new(
            "main",
            "main",
            None,
            vec![cond],
            vec![uint64],
            body,
            None,
        );
        let mut program = make_program(sub);
        assert_eq!(fold_simple_diamonds(&mut program), 0);
        assert_eq!(conditional_branches(&program.main), 1);
        assert_eq!(select_assignments(&program.main), 0);
    }
}
