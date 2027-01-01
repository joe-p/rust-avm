//! puya-rs gap passes on Puya IR (ICF, crypto constant folding, ...).
//!
//! These passes are pure functions over `puya_ir::Program` so they can run as a
//! prepass before Puya's own optimizer without requiring a compiler context.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use puya_common::{Address, AvmBytesEncoding};
use puya_ir::visitor::{IrVisitor, walk_node_mut};
use puya_ir::{
    AVMOp, BasicBlock, IntrinsicImmediate, IrNode, IrNodeKind, IrType, Program, Register,
    Subroutine, terminator_targets,
};

/// Maximum byte length of AVM stack byte strings (also bounds constant folding
/// work on malformed IR).
const MAX_FOLD_BYTES: usize = 4096;

// ---------------------------------------------------------------------------
// ICF: identical code folding for Puya IR subroutines
// ---------------------------------------------------------------------------

/// Folds structurally identical subroutines in `program` to a single canonical
/// copy and rewrites all `InvokeSubroutine` targets, repeating to a fixed point
/// so transitive callers can also fold.
///
/// Structural comparison is alpha-equivalent: subroutine ids/names, block
/// labels/comments, source locations and register names/versions are ignored
/// where they do not affect semantics. `inline`, `pure` and
/// `is_routing_wrapper` are part of the key, so `#[inline(never)]`
/// (`inline == Some(false)`) subroutines are never merged with inlineable ones.
/// The earliest subroutine in program order is kept as the canonical survivor.
///
/// Returns the total number of duplicate subroutines eliminated.
#[allow(dead_code)]
pub fn fold_identical_subroutines(program: &mut Program) -> usize {
    let mut total_folded = 0usize;

    loop {
        if program.subroutines.len() < 2 {
            break;
        }

        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for (idx, sub) in program.subroutines.iter().enumerate() {
            let key = canonical_subroutine_key(sub);
            if !groups.contains_key(&key) {
                order.push(key.clone());
            }
            groups.entry(key).or_default().push(idx);
        }

        let mut redirects: HashMap<String, String> = HashMap::new();
        let mut remove = vec![false; program.subroutines.len()];
        let mut folded_this_round = 0usize;

        for key in order {
            let Some(indices) = groups.get(&key) else {
                continue;
            };
            if indices.len() < 2 {
                continue;
            }
            let survivor_idx = indices.iter().copied().min().unwrap_or(indices[0]);
            let survivor_id = program.subroutines[survivor_idx].id.clone();
            for &dup_idx in indices {
                if dup_idx == survivor_idx {
                    continue;
                }
                let dup_id = program.subroutines[dup_idx].id.clone();
                if dup_id != survivor_id {
                    redirects.insert(dup_id, survivor_id.clone());
                }
                remove[dup_idx] = true;
                folded_this_round += 1;
            }
        }

        if folded_this_round == 0 {
            break;
        }

        let mut idx = 0usize;
        program.subroutines.retain(|_| {
            let keep = !remove[idx];
            idx += 1;
            keep
        });

        if !redirects.is_empty() {
            rewrite_invoke_targets(&mut program.main, &redirects);
            for sub in &mut program.subroutines {
                rewrite_invoke_targets(sub, &redirects);
            }
        }

        total_folded += folded_this_round;
    }

    total_folded
}

fn rewrite_invoke_targets(sub: &mut Subroutine, redirects: &HashMap<String, String>) {
    let rewrite_node = |node: &mut IrNode| {
        walk_node_mut(node, &mut |node| {
            if let IrNodeKind::InvokeSubroutine { target_id, .. } = &mut node.kind {
                let mut current = target_id.clone();
                let mut hops = 0usize;
                while let Some(next) = redirects.get(&current) {
                    if *next == current || hops > redirects.len() {
                        break;
                    }
                    current = next.clone();
                    hops += 1;
                }
                if current != *target_id {
                    *target_id = current;
                }
            }
        });
    };
    for block in &mut sub.body {
        for op in &mut block.ops {
            rewrite_node(op);
        }
        if let Some(term) = &mut block.terminator {
            rewrite_node(term);
        }
    }
}

fn canonical_block_order(sub: &Subroutine) -> Vec<usize> {
    let by_id: HashMap<usize, &BasicBlock> =
        sub.body.iter().map(|block| (block.id, block)).collect();
    let mut order = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    let mut queue: VecDeque<usize> = VecDeque::new();

    if let Some(entry) = sub.body.first() {
        queue.push_back(entry.id);
    }
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        let Some(block) = by_id.get(&id) else {
            continue;
        };
        order.push(id);
        if let Some(term) = &block.terminator {
            for succ in terminator_targets(term) {
                if by_id.contains_key(&succ) && !seen.contains(&succ) {
                    queue.push_back(succ);
                }
            }
        }
    }
    // Include any unreachable blocks in their original body order so malformed
    // or partially-dead subroutines still get a deterministic key.
    for block in &sub.body {
        if seen.insert(block.id) {
            order.push(block.id);
        }
    }
    order
}

struct CanonEncoder {
    out: String,
    regs: HashMap<Register, u32>,
    next_reg: u32,
    wildcard_external_invokes: bool,
}

impl CanonEncoder {
    fn with_wildcard_external_invokes(wildcard_external_invokes: bool) -> Self {
        Self {
            out: String::new(),
            regs: HashMap::new(),
            next_reg: 0,
            wildcard_external_invokes,
        }
    }

    fn reg_idx(&mut self, reg: &Register) -> u32 {
        if let Some(idx) = self.regs.get(reg) {
            return *idx;
        }
        let idx = self.next_reg;
        self.next_reg += 1;
        self.regs.insert(reg.clone(), idx);
        idx
    }

    fn emit_block_ref(&mut self, id: usize, block_map: &HashMap<usize, usize>) {
        match block_map.get(&id) {
            Some(idx) => {
                let _ = write!(self.out, "B{idx}");
            }
            None => {
                let _ = write!(self.out, "X{id}");
            }
        }
    }

    fn emit_index_value(
        &mut self,
        index: &puya_ir::IndexValue,
        block_map: &HashMap<usize, usize>,
        self_id: &str,
    ) {
        match index {
            puya_ir::IndexValue::Int(v) => {
                let _ = write!(self.out, "I{v}");
            }
            puya_ir::IndexValue::Value(value) => {
                self.out.push_str("V(");
                self.emit_node(value, block_map, self_id);
                self.out.push(')');
            }
        }
    }

    fn emit_node(&mut self, node: &IrNode, block_map: &HashMap<usize, usize>, self_id: &str) {
        match &node.kind {
            IrNodeKind::Register(reg) => {
                let idx = self.reg_idx(reg);
                let _ = write!(self.out, "Reg({idx},{:?})", reg.ir_type);
            }
            IrNodeKind::Undefined { ir_type } => {
                let _ = write!(self.out, "Undefined({ir_type:?})");
            }
            IrNodeKind::UInt64Constant {
                value,
                teal_alias,
                ir_type,
            } => {
                let _ = write!(self.out, "UInt64({value},{teal_alias:?},{ir_type:?})");
            }
            IrNodeKind::BigUIntConstant { value, ir_type } => {
                let _ = write!(self.out, "BigUInt({value:?},{ir_type:?})");
            }
            IrNodeKind::BytesConstant {
                value,
                encoding,
                ir_type,
            } => {
                let _ = write!(self.out, "Bytes({value:?},{encoding:?},{ir_type:?})");
            }
            IrNodeKind::AddressConstant { value, ir_type } => {
                let _ = write!(self.out, "Address({value:?},{ir_type:?})");
            }
            IrNodeKind::MethodConstant { value, ir_type } => {
                let _ = write!(self.out, "Method({value:?},{ir_type:?})");
            }
            IrNodeKind::TemplateVar { name, ir_type } => {
                let _ = write!(self.out, "TemplateVar({name:?},{ir_type:?})");
            }
            IrNodeKind::SlotConstant { value, ir_type } => {
                let _ = write!(self.out, "SlotConstant({value},{ir_type:?})");
            }
            IrNodeKind::ITxnConstant { value, ir_type } => {
                let _ = write!(self.out, "ITxnConstant({value},{ir_type:?})");
            }
            IrNodeKind::CompiledContractReference {
                artifact,
                field,
                template_variables,
                program_page,
                ir_type,
            } => {
                let _ = write!(
                    self.out,
                    "ContractRef({artifact:?},{field:?},{program_page:?},{ir_type:?},"
                );
                for (name, value) in template_variables {
                    let _ = write!(self.out, "{name:?}=");
                    self.emit_node(value, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::CompiledLogicSigReference {
                artifact,
                template_variables,
                ir_type,
            } => {
                let _ = write!(self.out, "LogicSigRef({artifact:?},{ir_type:?},");
                for (name, value) in template_variables {
                    let _ = write!(self.out, "{name:?}=");
                    self.emit_node(value, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::InnerTransactionField {
                field,
                group_index,
                is_last_in_group,
                array_index,
                ir_type,
            } => {
                let _ = write!(self.out, "InnerTxnField({field:?},{ir_type:?},");
                self.emit_node(group_index, block_map, self_id);
                self.out.push(',');
                self.emit_node(is_last_in_group, block_map, self_id);
                self.out.push(',');
                if let Some(index) = array_index {
                    self.emit_node(index, block_map, self_id);
                } else {
                    self.out.push_str("None");
                }
                self.out.push(')');
            }
            IrNodeKind::ArrayLength {
                base,
                base_type,
                array_encoding,
            } => {
                let _ = write!(self.out, "ArrayLength({base_type:?},{array_encoding:?},");
                self.emit_node(base, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::ArrayPop {
                base,
                base_type,
                array_encoding,
            } => {
                let _ = write!(self.out, "ArrayPop({base_type:?},{array_encoding:?},");
                self.emit_node(base, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::ArrayConcat {
                base,
                base_type,
                array_encoding,
                items,
                item_encoding,
                num_items,
            } => {
                let _ = write!(
                    self.out,
                    "ArrayConcat({base_type:?},{array_encoding:?},{item_encoding:?},"
                );
                self.emit_node(base, block_map, self_id);
                self.out.push(',');
                self.emit_node(items, block_map, self_id);
                self.out.push(',');
                self.emit_node(num_items, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::ExtractValue {
                base,
                base_type,
                indexes,
                check_bounds,
                ir_type,
            } => {
                let _ = write!(
                    self.out,
                    "ExtractValue({base_type:?},{ir_type:?},{check_bounds},"
                );
                self.emit_node(base, block_map, self_id);
                self.out.push('[');
                for index in indexes {
                    self.emit_index_value(index, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push_str("])");
            }
            IrNodeKind::ReplaceValue {
                base,
                base_type,
                indexes,
                value,
            } => {
                let _ = write!(self.out, "ReplaceValue({base_type:?},");
                self.emit_node(base, block_map, self_id);
                self.out.push('[');
                for index in indexes {
                    self.emit_index_value(index, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push_str("],");
                self.emit_node(value, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::BoxRead {
                key,
                value_type,
                exists_assertion_message,
                declared_num_bytes,
            } => {
                let _ = write!(
                    self.out,
                    "BoxRead({value_type:?},{exists_assertion_message:?},{declared_num_bytes:?},"
                );
                self.emit_node(key, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::BoxWrite {
                key,
                value,
                delete_first,
            } => {
                let _ = write!(self.out, "BoxWrite({delete_first},");
                self.emit_node(key, block_map, self_id);
                self.out.push(',');
                self.emit_node(value, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::BytesEncode {
                encoding,
                values,
                values_type,
                error_message_override,
            } => {
                let _ = write!(
                    self.out,
                    "BytesEncode({encoding:?},{values_type:?},{error_message_override:?},"
                );
                for value in values {
                    self.emit_node(value, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::DecodeBytes {
                encoding,
                value,
                ir_type,
                error_message_override,
            } => {
                let _ = write!(
                    self.out,
                    "DecodeBytes({encoding:?},{ir_type:?},{error_message_override:?},"
                );
                self.emit_node(value, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::NewSlot { ir_type } => {
                let _ = write!(self.out, "NewSlot({ir_type:?})");
            }
            IrNodeKind::ReadSlot { slot } => {
                self.out.push_str("ReadSlot(");
                self.emit_node(slot, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::WriteSlot { slot, value } => {
                self.out.push_str("WriteSlot(");
                self.emit_node(slot, block_map, self_id);
                self.out.push(',');
                self.emit_node(value, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::Assert {
                condition,
                message,
                explicit,
            } => {
                let _ = write!(self.out, "Assert({message:?},{explicit},");
                self.emit_node(condition, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::Intrinsic {
                op,
                immediates,
                args,
                error_message,
                op_signature_args,
                op_signature_returns,
            } => {
                let _ = write!(
                    self.out,
                    "Intrinsic({},{immediates:?},{error_message:?},{op_signature_args},{op_signature_returns},",
                    op.code()
                );
                for arg in args {
                    self.emit_node(arg, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::InvokeSubroutine {
                target_id,
                parameters_count,
                returns_count,
                args,
            } => {
                let _ = write!(self.out, "Invoke({parameters_count},{returns_count},");
                if target_id == self_id {
                    self.out.push_str("SELF");
                } else if self.wildcard_external_invokes {
                    self.out.push_str("EXT");
                } else {
                    let _ = write!(self.out, "EXT{target_id:?}");
                }
                self.out.push(',');
                for arg in args {
                    self.emit_node(arg, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::ValueTuple { values, ir_type } => {
                let _ = write!(self.out, "ValueTuple({ir_type:?},");
                for value in values {
                    self.emit_node(value, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::Assignment { targets, source } => {
                self.out.push_str("Assignment([");
                for target in targets {
                    let idx = self.reg_idx(target);
                    let _ = write!(self.out, "R{idx}:{:?},", target.ir_type);
                }
                self.out.push_str("],");
                self.emit_node(source, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::ConditionalBranch {
                condition,
                non_zero,
                zero,
            } => {
                self.out.push_str("CondBranch(");
                self.emit_node(condition, block_map, self_id);
                self.out.push(',');
                self.emit_block_ref(*non_zero, block_map);
                self.out.push(',');
                self.emit_block_ref(*zero, block_map);
                self.out.push(')');
            }
            IrNodeKind::Goto { target } => {
                self.out.push_str("Goto(");
                self.emit_block_ref(*target, block_map);
                self.out.push(')');
            }
            IrNodeKind::GotoNth {
                value,
                blocks,
                default,
            } => {
                self.out.push_str("GotoNth(");
                self.emit_node(value, block_map, self_id);
                self.out.push_str(",[");
                for block in blocks {
                    self.emit_block_ref(*block, block_map);
                    self.out.push(',');
                }
                self.out.push_str("],");
                self.emit_block_ref(*default, block_map);
                self.out.push(')');
            }
            IrNodeKind::Switch {
                value,
                cases,
                default,
            } => {
                self.out.push_str("Switch(");
                self.emit_node(value, block_map, self_id);
                self.out.push_str(",[");
                for (case, target) in cases {
                    self.emit_node(case, block_map, self_id);
                    self.out.push(':');
                    self.emit_block_ref(*target, block_map);
                    self.out.push(',');
                }
                self.out.push_str("],");
                self.emit_block_ref(*default, block_map);
                self.out.push(')');
            }
            IrNodeKind::SubroutineReturn { result } => {
                self.out.push_str("Ret(");
                for value in result {
                    self.emit_node(value, block_map, self_id);
                    self.out.push(',');
                }
                self.out.push(')');
            }
            IrNodeKind::ProgramExit { result } => {
                self.out.push_str("Exit(");
                self.emit_node(result, block_map, self_id);
                self.out.push(')');
            }
            IrNodeKind::Fail {
                error_message,
                explicit,
            } => {
                let _ = write!(self.out, "Fail({error_message:?},{explicit})");
            }
            IrNodeKind::Phi => self.out.push_str("Phi"),
            IrNodeKind::PhiArgument => self.out.push_str("PhiArgument"),
            IrNodeKind::Unexpected => self.out.push_str("Unexpected"),
        }
        let _ = write!(self.out, "|types={:?}", node.value_types);
    }

    fn emit_block(&mut self, block: &BasicBlock, block_map: &HashMap<usize, usize>, self_id: &str) {
        let _ = write!(self.out, "Block{{phis={}", block.phis.len());
        for phi in &block.phis {
            let reg_idx = self.reg_idx(&phi.register);
            let _ = write!(self.out, "(phi=R{reg_idx}:{:?}", phi.register.ir_type);
            let mut args: Vec<_> = phi
                .args
                .iter()
                .map(|arg| (arg, block_map.get(&arg.through).copied()))
                .collect();
            args.sort_by_key(|(arg, mapped)| (*mapped, arg.through));
            for (arg, _) in args {
                let value_idx = self.reg_idx(&arg.value);
                self.out.push_str(";arg=");
                self.emit_block_ref(arg.through, block_map);
                let _ = write!(self.out, ":R{value_idx}:{:?}", arg.value.ir_type);
            }
            self.out.push_str(");");
        }
        self.out.push_str("];ops=[");
        for op in &block.ops {
            self.emit_node(op, block_map, self_id);
            self.out.push(';');
        }
        self.out.push_str("];term=");
        if let Some(terminator) = &block.terminator {
            self.emit_node(terminator, block_map, self_id);
        } else {
            self.out.push_str("NONE");
        }
        self.out.push_str("};");
    }
}

fn canonical_subroutine_key(sub: &Subroutine) -> String {
    canonical_subroutine_key_with_wildcard(sub, false)
}

fn canonical_subroutine_key_with_wildcard(sub: &Subroutine, wildcard: bool) -> String {
    let block_ids = canonical_block_order(sub);
    let mut block_map: HashMap<usize, usize> = HashMap::new();
    for (idx, id) in block_ids.iter().enumerate() {
        block_map.insert(*id, idx);
    }

    let mut enc = CanonEncoder::with_wildcard_external_invokes(wildcard);
    for param in &sub.parameters {
        enc.reg_idx(param);
    }

    enc.out.push_str("Sub{inline=");
    enc.out.push_str(match sub.inline {
        Some(true) => "T",
        Some(false) => "F",
        None => "N",
    });
    let _ = write!(
        enc.out,
        ";pure={};wrap={};params=[",
        sub.pure, sub.is_routing_wrapper
    );
    for param in &sub.parameters {
        let idx = enc.reg_idx(param);
        let _ = write!(
            enc.out,
            "P{idx}:{}:{:?};",
            param.implicit_return, param.ir_type
        );
    }
    enc.out.push_str("];rets=[");
    for ret in &sub.explicit_returns {
        let _ = write!(enc.out, "{ret:?},");
    }
    enc.out.push_str("];blocks={");
    let _ = write!(enc.out, "{}[", block_ids.len());
    for id in block_ids {
        if let Some(block) = sub.body.iter().find(|block| block.id == id) {
            enc.emit_block(block, &block_map, &sub.id);
        }
    }
    enc.out.push_str("]}");
    enc.out
}

// ---------------------------------------------------------------------------
// Sink guarded constant-offset byte extractions to their single use block
// ---------------------------------------------------------------------------

fn constant_u64_def(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    visiting: &mut HashSet<Register>,
) -> Option<u64> {
    match &node.kind {
        IrNodeKind::UInt64Constant { value, .. } => Some(*value),
        IrNodeKind::Register(reg) => {
            if !visiting.insert(reg.clone()) {
                return None;
            }
            let result = defs
                .get(reg)
                .and_then(|source| constant_u64_def(source, defs, visiting));
            visiting.remove(reg);
            result
        }
        _ => None,
    }
}

fn len_proof_base(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    visiting: &mut HashSet<Register>,
) -> Option<Register> {
    match &node.kind {
        IrNodeKind::Intrinsic {
            op: AVMOp::Len,
            args,
            ..
        } if args.len() == 1 => match &args[0].kind {
            IrNodeKind::Register(base) => Some(base.clone()),
            _ => None,
        },
        IrNodeKind::Register(reg) => {
            if !visiting.insert(reg.clone()) {
                return None;
            }
            let result = defs
                .get(reg)
                .and_then(|source| len_proof_base(source, defs, visiting));
            visiting.remove(reg);
            result
        }
        _ => None,
    }
}

fn condition_proves_min_len(
    condition: &IrNode,
    base: &Register,
    min_len: u64,
    defs: &HashMap<Register, IrNode>,
) -> bool {
    let condition_source = match &condition.kind {
        IrNodeKind::Register(reg) => defs.get(reg),
        _ => Some(condition),
    };
    let Some(IrNodeKind::Intrinsic { op, args, .. }) = condition_source.map(|node| &node.kind)
    else {
        return false;
    };
    if args.len() != 2 {
        return false;
    }
    let const_arg = |idx: usize, defs: &HashMap<Register, IrNode>| {
        let mut visiting = HashSet::new();
        constant_u64_def(&args[idx], defs, &mut visiting)
    };
    let len_arg = |idx: usize, defs: &HashMap<Register, IrNode>| {
        let mut visiting = HashSet::new();
        len_proof_base(&args[idx], defs, &mut visiting)
    };
    match op {
        AVMOp::Eq => {
            (len_arg(0, defs).as_ref() == Some(base)
                && const_arg(1, defs).is_some_and(|value| value >= min_len))
                || (len_arg(1, defs).as_ref() == Some(base)
                    && const_arg(0, defs).is_some_and(|value| value >= min_len))
        }
        AVMOp::Gte => {
            len_arg(0, defs).as_ref() == Some(base)
                && const_arg(1, defs).is_some_and(|value| value >= min_len)
        }
        AVMOp::Lte => {
            len_arg(1, defs).as_ref() == Some(base)
                && const_arg(0, defs).is_some_and(|value| value >= min_len)
        }
        _ => false,
    }
}

fn has_dominating_length_guard(
    sub: &Subroutine,
    def_block_id: usize,
    def_op_idx: usize,
    base: &Register,
    min_len: u64,
    defs: &HashMap<Register, IrNode>,
) -> bool {
    let Some(block) = sub.body.iter().find(|block| block.id == def_block_id) else {
        return false;
    };
    // Same-block guards cover the common strict ABI argument validation before
    // tuple decode; keep the pass conservative rather than moving a trapping
    // extraction ahead of its guard.
    block.ops[..def_op_idx.min(block.ops.len())]
        .iter()
        .any(|op| match &op.kind {
            IrNodeKind::Assert { condition, .. } => {
                condition_proves_min_len(condition, base, min_len, defs)
            }
            _ => false,
        })
}

fn extract_op_parts(
    source: &IrNode,
    defs: &HashMap<Register, IrNode>,
) -> Option<(Register, u64, u64)> {
    match &source.kind {
        IrNodeKind::Intrinsic {
            op: AVMOp::Extract,
            immediates,
            args,
            ..
        } if args.len() == 1 && immediates.len() == 2 => {
            let IrNodeKind::Register(base) = &args[0].kind else {
                return None;
            };
            let offset = usize::try_from(immediates[0].as_int()?).ok()?;
            let len = usize::try_from(immediates[1].as_int()?).ok()?;
            if len == 0 {
                return None;
            }
            Some((base.clone(), offset as u64, len as u64))
        }
        IrNodeKind::Intrinsic {
            op: AVMOp::Extract3,
            args,
            ..
        } if args.len() == 3 => {
            let IrNodeKind::Register(base) = &args[0].kind else {
                return None;
            };
            let mut visiting = HashSet::new();
            let offset = constant_u64_def(&args[1], defs, &mut visiting)?;
            let mut visiting = HashSet::new();
            let len = constant_u64_def(&args[2], defs, &mut visiting)?;
            if len == 0 {
                return None;
            }
            Some((base.clone(), offset, len))
        }
        _ => None,
    }
}

fn resolve_extract_chain(
    defs: &HashMap<Register, IrNode>,
    base: Register,
    mut offset: u64,
    len: u64,
    flattened_parents: &mut HashSet<Register>,
) -> (Register, u64, u64, u64) {
    let mut base = base;
    let mut visiting: HashSet<Register> = HashSet::new();
    let Some(mut max_end) = offset.checked_add(len) else {
        return (base, offset, len, u64::MAX);
    };
    for _ in 0..8 {
        if !visiting.insert(base.clone()) {
            break;
        }
        let Some(source) = defs.get(&base) else {
            break;
        };
        let Some((parent_base, parent_offset, parent_len)) = extract_op_parts(source, defs) else {
            break;
        };
        if offset
            .checked_add(len)
            .is_none_or(|child_end| child_end > parent_len)
        {
            break;
        }
        let Some(new_max_end) = parent_offset.checked_add(max_end.max(parent_len)) else {
            break;
        };
        let Some(new_offset) = offset.checked_add(parent_offset) else {
            break;
        };
        flattened_parents.insert(base.clone());
        offset = new_offset;
        max_end = new_max_end;
        base = parent_base;
    }
    (base, offset, len, max_end)
}

fn make_extract_source(original: &IrNode, base: &Register, offset: u64, len: u64) -> IrNode {
    let loc = original.source_location.clone();
    let value_types = original.value_types.clone();
    let base_node = IrNode::new_with_types(
        loc.clone(),
        IrNodeKind::Register(base.clone()),
        vec![base.ir_type.clone()],
    );
    if offset <= u64::from(u8::MAX) && len <= u64::from(u8::MAX) {
        IrNode::new_with_types(
            loc,
            IrNodeKind::Intrinsic {
                op: AVMOp::Extract,
                immediates: vec![
                    IntrinsicImmediate::Int(offset as i128),
                    IntrinsicImmediate::Int(len as i128),
                ],
                args: vec![base_node],
                error_message: None,
                op_signature_args: 1,
                op_signature_returns: 1,
            },
            value_types,
        )
    } else {
        let offset_node = uint64_constant_node(offset, loc.clone());
        let len_node = uint64_constant_node(len, loc.clone());
        IrNode::intrinsic(
            loc,
            AVMOp::Extract3,
            Vec::new(),
            vec![base_node, offset_node, len_node],
            None,
            Some(value_types),
        )
    }
}

fn make_extract_uint_source(original: &IrNode, op: AVMOp, base: &Register, offset: u64) -> IrNode {
    let loc = original.source_location.clone();
    let base_node = IrNode::new_with_types(
        loc.clone(),
        IrNodeKind::Register(base.clone()),
        vec![base.ir_type.clone()],
    );
    let offset_node = uint64_constant_node(offset, loc.clone());
    IrNode::intrinsic(
        loc,
        op,
        Vec::new(),
        vec![base_node, offset_node],
        None,
        Some(original.value_types.clone()),
    )
}

fn make_getbyte_source(original: &IrNode, base: &Register, index: u64) -> IrNode {
    let loc = original.source_location.clone();
    let base_node = IrNode::new_with_types(
        loc.clone(),
        IrNodeKind::Register(base.clone()),
        vec![base.ir_type.clone()],
    );
    let index_node = uint64_constant_node(index, loc.clone());
    IrNode::intrinsic(
        loc,
        AVMOp::Getbyte,
        Vec::new(),
        vec![base_node, index_node],
        None,
        Some(original.value_types.clone()),
    )
}

fn guarded_slice_op(
    source: &IrNode,
    defs: &HashMap<Register, IrNode>,
    flattened_parents: &mut HashSet<Register>,
) -> Option<(Register, u64, u64, IrNode, bool)> {
    if let Some((base, offset, len)) = extract_op_parts(source, defs) {
        let (base, offset, len, max_end) =
            resolve_extract_chain(defs, base, offset, len, flattened_parents);
        let new_source = make_extract_source(source, &base, offset, len);
        return Some((base, max_end, len, new_source, false));
    }
    let IrNodeKind::Intrinsic { op, args, .. } = &source.kind else {
        return None;
    };
    let register_arg = |node: &IrNode| match &node.kind {
        IrNodeKind::Register(reg) => Some(reg.clone()),
        _ => None,
    };
    match op {
        AVMOp::ExtractUint16 | AVMOp::ExtractUint32 | AVMOp::ExtractUint64 if args.len() == 2 => {
            let width = match op {
                AVMOp::ExtractUint16 => 2,
                AVMOp::ExtractUint32 => 4,
                AVMOp::ExtractUint64 => 8,
                _ => unreachable!(),
            };
            let base = register_arg(&args[0])?;
            let original_base = base.clone();
            let mut visiting = HashSet::new();
            let offset = constant_u64_def(&args[1], defs, &mut visiting)?;
            let (base, offset, len, max_end) =
                resolve_extract_chain(defs, base, offset, width, flattened_parents);
            let non_flattened = base == original_base;
            let new_source = make_extract_uint_source(source, *op, &base, offset);
            Some((base, max_end, len, new_source, non_flattened))
        }
        AVMOp::Getbyte if args.len() == 2 => {
            let base = register_arg(&args[0])?;
            let original_base = base.clone();
            let mut visiting = HashSet::new();
            let index = constant_u64_def(&args[1], defs, &mut visiting)?;
            let (base, offset, len, max_end) =
                resolve_extract_chain(defs, base, index, 1, flattened_parents);
            let non_flattened = base == original_base;
            let new_source = make_getbyte_source(source, &base, offset);
            Some((base, max_end, len, new_source, non_flattened))
        }
        _ => None,
    }
}

/// Sinks guarded constant-offset `extract`/`extract3` assignments from their
/// definition block into the single block that consumes them. This removes
/// long cross-block live ranges created by decoding large fixed ARC-4 tuples
/// (and similar byte slicing), shrinking frame pre-allocation slots and the
/// number of frame/stack shuffles in the memory IR.
#[allow(dead_code)]
pub fn sink_guarded_byte_extracts(program: &mut Program) -> usize {
    fn process_subroutine(sub: &mut Subroutine, next_id: &mut usize) -> usize {
        let defs = collect_unique_defs(sub);
        let block_map: HashMap<usize, &BasicBlock> =
            sub.body.iter().map(|block| (block.id, block)).collect();
        let mut flattened_parents: HashSet<Register> = HashSet::new();
        struct SinkCandidate {
            def_block_id: usize,
            target: Register,
            use_block_id: usize,
            source: IrNode,
            new_target: Register,
        }
        let mut candidates: Vec<SinkCandidate> = Vec::new();
        for block in &sub.body {
            for (op_idx, op) in block.ops.iter().enumerate() {
                let IrNodeKind::Assignment { targets, source } = &op.kind else {
                    continue;
                };
                if targets.len() != 1 {
                    continue;
                }
                let target = &targets[0];
                let Some((base_reg, max_required, _len, new_source, non_flattened_extension)) =
                    guarded_slice_op(source, &defs, &mut flattened_parents)
                else {
                    continue;
                };
                if max_required > 4096 {
                    continue;
                }
                if !has_dominating_length_guard(
                    sub,
                    block.id,
                    op_idx,
                    &base_reg,
                    max_required,
                    &defs,
                ) {
                    continue;
                }
                let mut use_blocks: HashSet<usize> = HashSet::new();
                let mut used_in_phi = false;
                for candidate_block in &sub.body {
                    for phi in &candidate_block.phis {
                        if phi.args.iter().any(|arg| &arg.value == target) {
                            used_in_phi = true;
                        }
                    }
                    for op in &candidate_block.ops {
                        if count_register_reads_in_node(op, target) > 0 {
                            use_blocks.insert(candidate_block.id);
                        }
                    }
                    if let Some(term) = &candidate_block.terminator
                        && count_register_reads_in_node(term, target) > 0
                    {
                        use_blocks.insert(candidate_block.id);
                    }
                }
                if used_in_phi || use_blocks.len() != 1 || use_blocks.contains(&block.id) {
                    continue;
                }
                let use_block_id = *use_blocks.iter().next().unwrap();
                let Some(use_block) = block_map.get(&use_block_id).copied() else {
                    continue;
                };
                if non_flattened_extension {
                    let node_has_call = |node: &IrNode| {
                        fn visit(node: &IrNode) -> bool {
                            if matches!(&node.kind, IrNodeKind::InvokeSubroutine { .. }) {
                                return true;
                            }
                            puya_ir::visitor::child_nodes(node).into_iter().any(visit)
                        }
                        visit(node)
                    };
                    if use_block.ops.iter().any(node_has_call)
                        || use_block.terminator.as_ref().is_some_and(node_has_call)
                    {
                        continue;
                    }
                }
                let new_target = Register::new(
                    format!("__puya_sunk_extract_{}", *next_id),
                    0,
                    target.ir_type.clone(),
                    target.source_location.clone(),
                );
                *next_id += 1;
                candidates.push(SinkCandidate {
                    def_block_id: block.id,
                    target: target.clone(),
                    use_block_id,
                    source: new_source,
                    new_target,
                });
            }
        }
        let mut applied = 0usize;
        for candidate in candidates {
            // Replace all reads of the original target in its single use block.
            let Some(use_block_idx) = sub.body.iter().position(|b| b.id == candidate.use_block_id)
            else {
                continue;
            };
            let new_reg_node = IrNode::new_with_types(
                candidate.new_target.source_location.clone(),
                IrNodeKind::Register(candidate.new_target.clone()),
                vec![candidate.new_target.ir_type.clone()],
            );
            let mut replaced = 0usize;
            {
                let use_block = &mut sub.body[use_block_idx];
                let replace_in_node = |node: &mut IrNode, replaced: &mut usize| {
                    walk_node_mut(node, &mut |node| {
                        if let IrNodeKind::Register(reg) = &node.kind
                            && *reg == candidate.target
                        {
                            *node = IrNode::new_with_types(
                                new_reg_node.source_location.clone(),
                                IrNodeKind::Register(candidate.new_target.clone()),
                                new_reg_node.value_types.clone(),
                            );
                            *replaced += 1;
                        }
                    });
                };
                for op in &mut use_block.ops {
                    replace_in_node(op, &mut replaced);
                }
                if let Some(term) = &mut use_block.terminator {
                    replace_in_node(term, &mut replaced);
                }
            }
            if replaced == 0 {
                continue;
            }
            let new_assignment = IrNode::new(
                candidate.source.source_location.clone(),
                IrNodeKind::Assignment {
                    targets: vec![candidate.new_target.clone()],
                    source: Box::new(candidate.source),
                },
            );
            sub.body[use_block_idx].ops.insert(0, new_assignment);
            if let Some(def_block) = sub.body.iter_mut().find(|b| b.id == candidate.def_block_id) {
                def_block.ops.retain(|op| {
                    !matches!(
                        &op.kind,
                        IrNodeKind::Assignment { targets, .. }
                            if targets.len() == 1 && targets[0] == candidate.target
                    )
                });
            }
            applied += 1;
        }
        if applied > 0 {
            // Remove now-unused pure extraction assignments left behind by
            // flattening nested extract chains.
            loop {
                let mut removed_any = false;
                let mut uses: HashMap<Register, usize> = HashMap::new();
                for block in &sub.body {
                    for phi in &block.phis {
                        for arg in &phi.args {
                            *uses.entry(arg.value.clone()).or_default() += 1;
                        }
                    }
                    for op in &block.ops {
                        collect_register_read_counts(op, &mut uses);
                    }
                    if let Some(term) = &block.terminator {
                        collect_register_read_counts(term, &mut uses);
                    }
                }
                for block in &mut sub.body {
                    let before = block.ops.len();
                    block.ops.retain(|op| {
                        let IrNodeKind::Assignment { targets, source } = &op.kind else {
                            return true;
                        };
                        if targets.len() != 1
                            || !flattened_parents.contains(&targets[0])
                            || uses.get(&targets[0]).copied().unwrap_or(0) > 0
                        {
                            return true;
                        }
                        !matches!(
                            &source.kind,
                            IrNodeKind::Intrinsic {
                                op: AVMOp::Extract | AVMOp::Extract3,
                                ..
                            }
                        )
                    });
                    if block.ops.len() != before {
                        removed_any = true;
                    }
                }
                if !removed_any {
                    break;
                }
            }
        }
        applied
    }
    let mut total = 0usize;
    let mut next_id = 0usize;
    total += process_subroutine(&mut program.main, &mut next_id);
    for sub in &mut program.subroutines {
        total += process_subroutine(sub, &mut next_id);
    }
    total
}

// ---------------------------------------------------------------------------
// Chained selector Switch merging (inherent match + inlined trait fallback)
// ---------------------------------------------------------------------------

fn is_app_arg0_txna(node: &IrNode) -> bool {
    matches!(
        &node.kind,
        IrNodeKind::Intrinsic {
            op: AVMOp::Txna,
            immediates,
            args,
            ..
        } if args.is_empty()
            && immediates.len() == 2
            && matches!(&immediates[0], IntrinsicImmediate::Str(field) if field == "ApplicationArgs")
            && matches!(immediates[1], IntrinsicImmediate::Int(0))
    )
}

fn selector_provenance(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    visiting: &mut HashSet<Register>,
) -> Option<String> {
    if is_app_arg0_txna(node) {
        return Some("txna.ApplicationArgs.0".to_string());
    }
    match &node.kind {
        IrNodeKind::Register(reg) => {
            if !visiting.insert(reg.clone()) {
                return None;
            }
            let result = defs
                .get(reg)
                .and_then(|source| selector_provenance(source, defs, visiting));
            visiting.remove(reg);
            result
        }
        _ => None,
    }
}

fn selectors_equivalent(first: &IrNode, second: &IrNode, defs: &HashMap<Register, IrNode>) -> bool {
    if first.frozen_key() == second.frozen_key() {
        return true;
    }
    let mut visiting = HashSet::new();
    match (
        selector_provenance(first, defs, &mut visiting),
        selector_provenance(second, defs, &mut visiting),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn count_register_reads_in_node(node: &IrNode, reg: &Register) -> usize {
    let mut count = usize::from(matches!(&node.kind, IrNodeKind::Register(r) if r == reg));
    for child in puya_ir::visitor::child_nodes(node) {
        count += count_register_reads_in_node(child, reg);
    }
    count
}

fn collect_register_read_counts(node: &IrNode, counts: &mut HashMap<Register, usize>) {
    if let IrNodeKind::Register(reg) = &node.kind {
        *counts.entry(reg.clone()).or_default() += 1;
    }
    for child in puya_ir::visitor::child_nodes(node) {
        collect_register_read_counts(child, counts);
    }
}

struct SwitchMerge {
    switch_block_idx: usize,
    intermediate_block_ids: Vec<usize>,
    new_cases: Vec<(IrNode, usize)>,
    new_default: usize,
    retained_target_ids: Vec<usize>,
    dropped_target_ids: Vec<usize>,
}

fn find_chained_selector_switch(
    sub: &Subroutine,
    defs: &HashMap<Register, IrNode>,
) -> Option<SwitchMerge> {
    let by_id: HashMap<usize, &BasicBlock> =
        sub.body.iter().map(|block| (block.id, block)).collect();
    for (switch_block_idx, switch_block) in sub.body.iter().enumerate() {
        let Some(IrNodeKind::Switch {
            value: first_value,
            cases: first_cases,
            default: first_default,
        }) = switch_block.terminator.as_ref().map(|term| &term.kind)
        else {
            continue;
        };
        let switch_block_id = switch_block.id;
        let mut intermediate_block_ids = Vec::new();
        let mut prev_id = switch_block_id;
        let mut next_id = *first_default;
        let mut final_block_id = None;
        for _ in 0..8 {
            if next_id == switch_block_id || intermediate_block_ids.contains(&next_id) {
                break;
            }
            let Some(block) = by_id.get(&next_id).copied() else {
                break;
            };
            if !block.phis.is_empty()
                || block.predecessors.len() != 1
                || block.predecessors[0] != prev_id
            {
                break;
            }
            if block.ops.is_empty()
                && let Some(IrNodeKind::Goto { target }) =
                    block.terminator.as_ref().map(|term| &term.kind)
            {
                intermediate_block_ids.push(block.id);
                prev_id = block.id;
                next_id = *target;
                continue;
            }
            if matches!(
                block.terminator.as_ref().map(|term| &term.kind),
                Some(IrNodeKind::Switch { .. })
            ) {
                final_block_id = Some(block.id);
                break;
            }
            break;
        }
        let Some(second_block_id) = final_block_id else {
            continue;
        };
        let Some(second_block) = by_id.get(&second_block_id).copied() else {
            continue;
        };
        // Intermediate selector block may load the selector once (or be empty
        // if the selector is already available). Reject other side effects.
        let selector_target_reg = match second_block.ops.as_slice() {
            [] => None,
            [op] => match &op.kind {
                IrNodeKind::Assignment { targets, source } if targets.len() == 1 => {
                    if !(is_app_arg0_txna(source)
                        || matches!(&source.kind, IrNodeKind::Register(_)))
                    {
                        continue;
                    }
                    Some(targets[0].clone())
                }
                _ => continue,
            },
            _ => continue,
        };
        let Some(IrNodeKind::Switch {
            value: second_value,
            cases: second_cases,
            default: second_default,
        }) = second_block.terminator.as_ref().map(|term| &term.kind)
        else {
            continue;
        };
        if !selectors_equivalent(first_value, second_value, defs) {
            continue;
        }
        if let Some(reg) = &selector_target_reg {
            let mut uses = 0usize;
            for block in &sub.body {
                for phi in &block.phis {
                    for arg in &phi.args {
                        uses += usize::from(&arg.value == reg);
                    }
                }
                for op in &block.ops {
                    uses += count_register_reads_in_node(op, reg);
                }
                if let Some(term) = &block.terminator {
                    uses += count_register_reads_in_node(term, reg);
                }
            }
            // One use is the second Switch scrutinee itself.
            if uses != 1 {
                continue;
            }
        }
        let mut first_targets: HashSet<usize> = first_cases.iter().map(|(_, t)| *t).collect();
        first_targets.insert(switch_block_id);
        let all_intermediates: Vec<usize> = intermediate_block_ids
            .iter()
            .copied()
            .chain(std::iter::once(second_block_id))
            .collect();
        for id in &all_intermediates {
            first_targets.insert(*id);
        }
        let second_targets: Vec<usize> = second_cases
            .iter()
            .map(|(_, t)| *t)
            .chain(std::iter::once(*second_default))
            .collect();
        if second_targets
            .iter()
            .any(|target| first_targets.contains(target))
        {
            continue;
        }
        let mut seen_cases: HashSet<puya_ir::models::FrozenNode> = first_cases
            .iter()
            .map(|(case, _)| case.frozen_key())
            .collect();
        let mut new_cases = first_cases.clone();
        let mut retained_targets: HashSet<usize> = HashSet::new();
        retained_targets.insert(*second_default);
        for (case, target) in second_cases {
            if seen_cases.insert(case.frozen_key()) {
                new_cases.push((case.clone(), *target));
                retained_targets.insert(*target);
            }
        }
        let retained_target_ids: Vec<usize> = second_targets
            .iter()
            .copied()
            .filter(|target| retained_targets.contains(target))
            .collect();
        let dropped_target_ids: Vec<usize> = second_targets
            .iter()
            .copied()
            .filter(|target| !retained_targets.contains(target))
            .collect();
        intermediate_block_ids.push(second_block_id);
        return Some(SwitchMerge {
            switch_block_idx,
            intermediate_block_ids,
            new_cases,
            new_default: *second_default,
            retained_target_ids,
            dropped_target_ids,
        });
    }
    None
}

/// Merges a selector `Switch` whose default falls through (possibly through
/// empty single-predecessor `Goto` blocks) to another `Switch` on the same
/// selector value (or an equivalent `txna ApplicationArgs 0` reload) into one
/// combined switch. This folds the inherent selector dispatch and the inlined
/// guardless trait-dispatch switch into a single `match`.
///
/// Duplicate case keys keep the first switch's target (explicit inherent
/// overrides win). Targets shared between the two switches, phis on the
/// intermediate blocks, and non-trivial intermediate ops are skipped.
#[allow(dead_code)]
pub fn merge_chained_selector_switches(program: &mut Program) -> usize {
    fn process_subroutine(sub: &mut Subroutine) -> usize {
        let mut total = 0usize;
        loop {
            let defs = collect_unique_defs(sub);
            let Some(merge) = find_chained_selector_switch(sub, &defs) else {
                break;
            };
            let switch_block_id = sub.body[merge.switch_block_idx].id;
            let first_value = match sub.body[merge.switch_block_idx]
                .terminator
                .as_ref()
                .map(|term| &term.kind)
            {
                Some(IrNodeKind::Switch { value, .. }) => (**value).clone(),
                _ => break,
            };
            let loc = sub.body[merge.switch_block_idx]
                .terminator
                .as_ref()
                .and_then(|term| term.source_location.clone());
            let new_switch = IrNode::new(
                loc,
                IrNodeKind::Switch {
                    value: Box::new(first_value),
                    cases: merge.new_cases,
                    default: merge.new_default,
                },
            );
            sub.body[merge.switch_block_idx].terminator = Some(new_switch);
            let removed_ids: HashSet<usize> =
                merge.intermediate_block_ids.iter().copied().collect();
            for &target_id in &merge.retained_target_ids {
                let Some(target) = sub.body.iter_mut().find(|block| block.id == target_id) else {
                    continue;
                };
                let mut replaced = false;
                for pred in &mut target.predecessors {
                    if removed_ids.contains(pred) {
                        *pred = switch_block_id;
                        replaced = true;
                    }
                }
                let mut deduped: Vec<usize> = Vec::new();
                for pred in target.predecessors.drain(..) {
                    if !deduped.contains(&pred) {
                        deduped.push(pred);
                    }
                }
                target.predecessors = deduped;
                if replaced && !target.predecessors.contains(&switch_block_id) {
                    target.predecessors.push(switch_block_id);
                }
                for phi in &mut target.phis {
                    let mut rewritten = false;
                    for arg in &mut phi.args {
                        if removed_ids.contains(&arg.through) {
                            arg.through = switch_block_id;
                            rewritten = true;
                        }
                    }
                    if rewritten {
                        let mut seen = HashSet::new();
                        phi.args.retain(|arg| seen.insert(arg.through));
                    }
                }
            }
            for &target_id in &merge.dropped_target_ids {
                let Some(target) = sub.body.iter_mut().find(|block| block.id == target_id) else {
                    continue;
                };
                target
                    .predecessors
                    .retain(|pred| !removed_ids.contains(pred));
                for phi in &mut target.phis {
                    phi.args.retain(|arg| !removed_ids.contains(&arg.through));
                }
            }
            sub.body.retain(|block| !removed_ids.contains(&block.id));
            total += 1;
        }
        if total > 0 {
            // Drop blocks made unreachable by the merge (e.g. duplicate
            // trait-selector fallback targets), keeping predecessor/phi lists
            // consistent for any still-reachable successors.
            let by_id: HashMap<usize, &BasicBlock> =
                sub.body.iter().map(|block| (block.id, block)).collect();
            let mut reachable = HashSet::new();
            let mut stack = Vec::new();
            if let Some(entry) = sub.body.first() {
                stack.push(entry.id);
            }
            while let Some(id) = stack.pop() {
                if !reachable.insert(id) {
                    continue;
                }
                if let Some(block) = by_id.get(&id)
                    && let Some(term) = &block.terminator
                {
                    for succ in terminator_targets(term) {
                        if by_id.contains_key(&succ) && !reachable.contains(&succ) {
                            stack.push(succ);
                        }
                    }
                }
            }
            let unreachable: HashSet<usize> = sub
                .body
                .iter()
                .map(|block| block.id)
                .filter(|id| !reachable.contains(id))
                .collect();
            if !unreachable.is_empty() {
                for target in &mut sub.body {
                    if !reachable.contains(&target.id) {
                        continue;
                    }
                    target
                        .predecessors
                        .retain(|pred| !unreachable.contains(pred));
                    for phi in &mut target.phis {
                        phi.args.retain(|arg| !unreachable.contains(&arg.through));
                    }
                }
                sub.body.retain(|block| reachable.contains(&block.id));
            }
        }
        total
    }
    let mut total = process_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        total += process_subroutine(sub);
    }
    total
}

// ---------------------------------------------------------------------------
// Shared outer loops for monomorphized `dyn_body_validate_elem` validators
// ---------------------------------------------------------------------------

/// One external subroutine invocation inside a validator subroutine body, in
/// the same canonical block/operation traversal order used by `CanonEncoder`.
struct ValidatorInvokeSite {
    top_level: bool,
    block_id: usize,
    op_idx: usize,
    target_id: String,
    parameters_count: usize,
    args: Vec<IrNode>,
    source_location: Option<puya_common::SourceLocation>,
}

fn scan_external_invokes_in_node(
    node: &IrNode,
    self_id: &str,
    top_level: bool,
    block_id: usize,
    op_idx: usize,
    sites: &mut Vec<ValidatorInvokeSite>,
) {
    if let IrNodeKind::InvokeSubroutine {
        target_id,
        parameters_count,
        returns_count,
        args,
    } = &node.kind
        && target_id != self_id
    {
        // Only void-returning calls are eligible; mark others as non-top-level
        // so the caller skips the group.
        let returns_ok = node.value_types.is_empty() && *returns_count == 0;
        sites.push(ValidatorInvokeSite {
            top_level: top_level && returns_ok,
            block_id,
            op_idx,
            target_id: target_id.clone(),
            parameters_count: *parameters_count,
            args: args.clone(),
            source_location: node.source_location.clone(),
        });
        return;
    }
    for child in puya_ir::visitor::child_nodes(node) {
        scan_external_invokes_in_node(child, self_id, false, block_id, op_idx, sites);
    }
}

fn collect_external_invoke_sites(sub: &Subroutine) -> Vec<ValidatorInvokeSite> {
    let block_ids = canonical_block_order(sub);
    let mut sites = Vec::new();
    for block_id in block_ids {
        let Some(block) = sub.body.iter().find(|block| block.id == block_id) else {
            continue;
        };
        for (op_idx, op) in block.ops.iter().enumerate() {
            let top_level = matches!(&op.kind, IrNodeKind::InvokeSubroutine { .. });
            scan_external_invokes_in_node(op, &sub.id, top_level, block_id, op_idx, &mut sites);
        }
        if let Some(term) = &block.terminator {
            scan_external_invokes_in_node(term, &sub.id, false, block_id, 0, &mut sites);
        }
    }
    sites
}

fn collect_program_reachable_subroutines(program: &Program) -> HashSet<String> {
    let mut by_id: HashMap<&str, &Subroutine> = HashMap::new();
    for sub in &program.subroutines {
        by_id.insert(sub.id.as_str(), sub);
    }
    let collect_targets = |node: &IrNode, out: &mut Vec<String>| {
        fn visit(node: &IrNode, out: &mut Vec<String>) {
            if let IrNodeKind::InvokeSubroutine { target_id, .. } = &node.kind {
                out.push(target_id.clone());
            }
            for child in puya_ir::visitor::child_nodes(node) {
                visit(child, out);
            }
        }
        visit(node, out);
    };
    let mut pending: Vec<String> = Vec::new();
    for block in &program.main.body {
        for op in &block.ops {
            collect_targets(op, &mut pending);
        }
        if let Some(term) = &block.terminator {
            collect_targets(term, &mut pending);
        }
    }
    let mut reachable = HashSet::new();
    while let Some(id) = pending.pop() {
        if !reachable.insert(id.clone()) {
            continue;
        }
        let Some(sub) = by_id.get(id.as_str()) else {
            continue;
        };
        for block in &sub.body {
            for op in &block.ops {
                collect_targets(op, &mut pending);
            }
            if let Some(term) = &block.terminator {
                collect_targets(term, &mut pending);
            }
        }
    }
    reachable
}

fn validator_merge_eligible(sub: &Subroutine) -> bool {
    let is_validator = sub.id.starts_with("dyn_body_validate_elem")
        || sub.short_name.starts_with("dyn_body_validate_elem");
    if !is_validator {
        return false;
    }
    if !sub.explicit_returns.is_empty() || sub.parameters.iter().any(|param| param.implicit_return)
    {
        return false;
    }
    let sites = collect_external_invoke_sites(sub);
    sites.len() == 1
        && sites[0].top_level
        && sites[0].target_id != sub.id
        && !sites[0].args.is_empty()
}

struct ValidatorMergePlan {
    canonical_id: String,
    tag_register: Register,
    dispatcher: Subroutine,
    replace_block_id: usize,
    replace_op_idx: usize,
    old_args: Vec<IrNode>,
    old_source_location: Option<puya_common::SourceLocation>,
}

/// Merges `dyn_body_validate_elem` monomorphizations that have identical outer
/// head/tail validation loops and differ only in the per-element validator
/// subroutine they invoke. All callers call one shared outer loop (with a
/// constant variant tag added as its last argument) which dispatches to a
/// small per-element dispatcher subroutine.
///
/// Returns the number of duplicate outer loops eliminated.
#[allow(dead_code)]
pub fn share_validator_outer_loops(program: &mut Program) -> usize {
    let reachable = collect_program_reachable_subroutines(program);
    let sub_by_id: HashMap<String, &Subroutine> = program
        .subroutines
        .iter()
        .map(|sub| (sub.id.clone(), sub))
        .collect();

    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for (idx, sub) in program.subroutines.iter().enumerate() {
        if !reachable.contains(&sub.id) || !validator_merge_eligible(sub) {
            continue;
        }
        let key = canonical_subroutine_key_with_wildcard(sub, true);
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(idx);
    }

    struct PlannedGroup {
        canonical_idx: usize,
        member_indices: Vec<usize>,
        targets: Vec<String>,
        param_types: Vec<IrType>,
        canonical_site: ValidatorInvokeSite,
    }
    let mut planned: Vec<PlannedGroup> = Vec::new();
    for key in order {
        let Some(indices) = groups.get(&key) else {
            continue;
        };
        if indices.len() < 2 {
            continue;
        }
        // Verify every member invokes a void-returning subroutine with the same
        // parameter signature and that the target subroutine exists.
        let mut targets = Vec::new();
        let mut param_types: Option<Vec<IrType>> = None;
        let mut valid = true;
        for &idx in indices {
            let sub = &program.subroutines[idx];
            let site = collect_external_invoke_sites(sub).into_iter().next();
            let Some(site) = site else {
                valid = false;
                break;
            };
            let Some(target) = sub_by_id.get(&site.target_id) else {
                valid = false;
                break;
            };
            if !target.explicit_returns.is_empty()
                || target.parameters.iter().any(|param| param.implicit_return)
                || target.parameters.len() != site.parameters_count
                || target.parameters.len() != site.args.len()
            {
                valid = false;
                break;
            }
            let types: Vec<IrType> = target
                .parameters
                .iter()
                .map(|param| param.ir_type.clone())
                .collect();
            match &param_types {
                None => param_types = Some(types),
                Some(expected) if *expected == types => {}
                Some(_) => {
                    valid = false;
                    break;
                }
            }
            targets.push(site.target_id.clone());
        }
        let Some(param_types) = param_types else {
            continue;
        };
        if !valid || targets.windows(2).all(|pair| pair[0] == pair[1]) {
            continue;
        }
        // Restrict to one differing invoke site (the only external call for
        // `dyn_body_validate_elem`). `validator_merge_eligible` already ensures
        // exactly one site per member.
        let canonical_idx = indices[0];
        let canonical_sub = &program.subroutines[canonical_idx];
        let canonical_site = collect_external_invoke_sites(canonical_sub)
            .into_iter()
            .next()
            .expect("eligible validator has one invoke site");
        planned.push(PlannedGroup {
            canonical_idx,
            member_indices: indices.clone(),
            targets,
            param_types,
            canonical_site,
        });
    }

    if planned.is_empty() {
        return 0;
    }

    let mut existing_ids: HashSet<String> = program
        .subroutines
        .iter()
        .map(|sub| sub.id.clone())
        .collect();
    existing_ids.insert(program.main.id.clone());

    let mut member_redirects: HashMap<String, (String, u64)> = HashMap::new();
    let mut plans: Vec<ValidatorMergePlan> = Vec::new();
    let mut removed = vec![false; program.subroutines.len()];

    for (group_idx, group) in planned.into_iter().enumerate() {
        let canonical_sub = &program.subroutines[group.canonical_idx];
        let canonical_id = canonical_sub.id.clone();
        let canonical_loc = canonical_sub.source_location.clone();
        let tag_name = format!("__puya_shared_validator_tag_{group_idx}");
        let tag_register = Register::new(tag_name, 0, IrType::uint64(), canonical_loc.clone());
        let dispatcher_id = {
            let base = format!("__puya_shared_validator_dispatch_{group_idx}");
            let mut candidate = base.clone();
            let mut suffix = 1usize;
            while existing_ids.contains(&candidate) {
                candidate = format!("{base}_{suffix}");
                suffix += 1;
            }
            existing_ids.insert(candidate.clone());
            candidate
        };

        // Build dispatcher parameters: variant tag followed by forwarded
        // element-validation arguments.
        let mut dispatcher_params = vec![tag_register.clone()];
        for (idx, ir_type) in group.param_types.iter().enumerate() {
            dispatcher_params.push(Register::new(
                format!("__puya_validator_arg_{group_idx}_{idx}"),
                0,
                ir_type.clone(),
                canonical_loc.clone(),
            ));
        }
        let arg_params = dispatcher_params[1..].to_vec();
        let num_variants = group.member_indices.len();
        let check_blocks: Vec<usize> = (0..num_variants.saturating_sub(1)).collect();
        let call_start = check_blocks.len();
        let call_blocks: Vec<usize> = (0..num_variants).map(|i| call_start + i).collect();
        let exit_block = call_start + num_variants;
        let mut blocks: Vec<BasicBlock> = (0..=exit_block)
            .map(|id| BasicBlock::new(id, canonical_loc.clone()))
            .collect();

        let uint64_type = IrType::uint64();
        let bool_type = IrType::bool_();
        let tag_node = IrNode::new(
            canonical_loc.clone(),
            IrNodeKind::Register(tag_register.clone()),
        );
        for (i, &block_id) in check_blocks.iter().enumerate() {
            let cmp_reg = Register::new(
                format!("__puya_validator_cmp_{group_idx}_{i}"),
                0,
                bool_type.clone(),
                canonical_loc.clone(),
            );
            let case = IrNode::new(
                canonical_loc.clone(),
                IrNodeKind::UInt64Constant {
                    value: i as u64,
                    teal_alias: None,
                    ir_type: uint64_type.clone(),
                },
            );
            let eq = IrNode::intrinsic(
                canonical_loc.clone(),
                AVMOp::Eq,
                Vec::new(),
                vec![tag_node.clone(), case],
                None,
                Some(vec![bool_type.clone()]),
            );
            let assign = IrNode::new(
                canonical_loc.clone(),
                IrNodeKind::Assignment {
                    targets: vec![cmp_reg.clone()],
                    source: Box::new(eq),
                },
            );
            let zero_target = if i + 1 < check_blocks.len() {
                check_blocks[i + 1]
            } else {
                call_blocks[num_variants - 1]
            };
            let term = IrNode::new(
                canonical_loc.clone(),
                IrNodeKind::ConditionalBranch {
                    condition: Box::new(IrNode::new(
                        canonical_loc.clone(),
                        IrNodeKind::Register(cmp_reg),
                    )),
                    non_zero: call_blocks[i],
                    zero: zero_target,
                },
            );
            let block = &mut blocks[block_id];
            block.ops.push(assign);
            block.terminator = Some(term);
            if i + 1 < check_blocks.len() {
                blocks[check_blocks[i + 1]].predecessors.push(block_id);
            }
            blocks[call_blocks[i]].predecessors.push(block_id);
            if i + 1 == check_blocks.len() {
                blocks[call_blocks[num_variants - 1]]
                    .predecessors
                    .push(block_id);
            }
        }
        for (i, &block_id) in call_blocks.iter().enumerate() {
            let invoke = IrNode::new(
                canonical_loc.clone(),
                IrNodeKind::InvokeSubroutine {
                    target_id: group.targets[i].clone(),
                    parameters_count: arg_params.len(),
                    returns_count: 0,
                    args: arg_params
                        .iter()
                        .map(|param| {
                            IrNode::new(canonical_loc.clone(), IrNodeKind::Register(param.clone()))
                        })
                        .collect(),
                },
            );
            let goto = IrNode::new(
                canonical_loc.clone(),
                IrNodeKind::Goto { target: exit_block },
            );
            let block = &mut blocks[block_id];
            block.ops.push(invoke);
            block.terminator = Some(goto);
            blocks[exit_block].predecessors.push(block_id);
        }
        blocks[exit_block].terminator = Some(IrNode::new(
            canonical_loc.clone(),
            IrNodeKind::SubroutineReturn { result: Vec::new() },
        ));
        let dispatcher = Subroutine::new(
            dispatcher_id.clone(),
            dispatcher_id.clone(),
            canonical_loc.clone(),
            dispatcher_params,
            Vec::new(),
            blocks,
            None,
        );

        for (tag, &member_idx) in group.member_indices.iter().enumerate() {
            let member_id = program.subroutines[member_idx].id.clone();
            member_redirects.insert(member_id, (canonical_id.clone(), tag as u64));
            if member_idx != group.canonical_idx {
                removed[member_idx] = true;
            }
        }

        plans.push(ValidatorMergePlan {
            canonical_id,
            tag_register,
            dispatcher,
            replace_block_id: group.canonical_site.block_id,
            replace_op_idx: group.canonical_site.op_idx,
            old_args: group.canonical_site.args,
            old_source_location: group.canonical_site.source_location,
        });
    }

    let mut dispatchers = Vec::new();
    for plan in plans {
        let Some(idx) = program
            .subroutines
            .iter()
            .position(|sub| sub.id == plan.canonical_id)
        else {
            continue;
        };
        let canonical = &mut program.subroutines[idx];
        canonical.parameters.push(plan.tag_register.clone());
        canonical.inline = Some(false);
        let dispatcher_id = plan.dispatcher.id.clone();
        let dispatcher_arity = plan.dispatcher.parameters.len();
        if let Some(block) = canonical
            .body
            .iter_mut()
            .find(|block| block.id == plan.replace_block_id)
            && let Some(op) = block.ops.get_mut(plan.replace_op_idx)
        {
            let tag_node = IrNode::new(
                plan.old_source_location.clone(),
                IrNodeKind::Register(plan.tag_register.clone()),
            );
            let mut args = Vec::with_capacity(plan.old_args.len() + 1);
            args.push(tag_node);
            args.extend(plan.old_args);
            *op = IrNode::new(
                plan.old_source_location.clone(),
                IrNodeKind::InvokeSubroutine {
                    target_id: dispatcher_id,
                    parameters_count: dispatcher_arity,
                    returns_count: 0,
                    args,
                },
            );
        }
        dispatchers.push(plan.dispatcher);
    }

    let mut idx = 0usize;
    program.subroutines.retain(|_| {
        let keep = !removed.get(idx).copied().unwrap_or(false);
        idx += 1;
        keep
    });
    program.subroutines.extend(dispatchers);

    if !member_redirects.is_empty() {
        let rewrite = |node: &mut IrNode| {
            walk_node_mut(node, &mut |node| {
                if let IrNodeKind::InvokeSubroutine {
                    target_id,
                    parameters_count,
                    args,
                    ..
                } = &mut node.kind
                    && let Some((canonical_id, tag)) = member_redirects.get(target_id)
                {
                    *target_id = canonical_id.clone();
                    *parameters_count += 1;
                    args.push(IrNode::new(
                        node.source_location.clone(),
                        IrNodeKind::UInt64Constant {
                            value: *tag,
                            teal_alias: None,
                            ir_type: IrType::uint64(),
                        },
                    ));
                }
            });
        };
        for block in &mut program.main.body {
            for op in &mut block.ops {
                rewrite(op);
            }
            if let Some(term) = &mut block.terminator {
                rewrite(term);
            }
        }
        for sub in &mut program.subroutines {
            for block in &mut sub.body {
                for op in &mut block.ops {
                    rewrite(op);
                }
                if let Some(term) = &mut block.terminator {
                    rewrite(term);
                }
            }
        }
    }

    removed.iter().filter(|removed| **removed).count()
}

// ---------------------------------------------------------------------------
// Redundant box_len existence check followed by box_read on the same key
// ---------------------------------------------------------------------------

fn node_modifies_boxes(node: &IrNode) -> bool {
    let mut modifies = false;
    let mut visit = |node: &IrNode, modifies: &mut bool| match &node.kind {
        IrNodeKind::BoxWrite { .. } | IrNodeKind::InvokeSubroutine { .. } => {
            *modifies = true;
        }
        IrNodeKind::Intrinsic { op, .. } => {
            if matches!(
                op,
                AVMOp::BoxPut
                    | AVMOp::BoxDel
                    | AVMOp::BoxCreate
                    | AVMOp::BoxReplace
                    | AVMOp::BoxSplice
                    | AVMOp::BoxResize
                    | AVMOp::AppBoxPut
                    | AVMOp::AppBoxDel
                    | AVMOp::AppBoxCreate
                    | AVMOp::AppBoxReplace
                    | AVMOp::AppBoxSplice
                    | AVMOp::AppBoxResize
            ) {
                *modifies = true;
            }
        }
        _ => {}
    };
    // `IrNode` itself is immutable here; use a recursive walk over children.
    fn walk(node: &IrNode, visit: &mut impl FnMut(&IrNode, &mut bool), modifies: &mut bool) {
        visit(node, modifies);
        if *modifies {
            return;
        }
        for child in puya_ir::visitor::child_nodes(node) {
            walk(child, visit, modifies);
        }
    }
    walk(node, &mut visit, &mut modifies);
    modifies
}

fn node_contains_box_read_with_key(node: &IrNode, key: &puya_ir::models::FrozenNode) -> bool {
    match &node.kind {
        IrNodeKind::BoxRead { key: read_key, .. } => read_key.frozen_key() == *key,
        _ => puya_ir::visitor::child_nodes(node)
            .into_iter()
            .any(|child| node_contains_box_read_with_key(child, key)),
    }
}

fn replace_box_reads_with_register(
    node: &mut IrNode,
    key: &puya_ir::models::FrozenNode,
    value_reg: &Register,
) -> usize {
    let mut count = 0usize;
    walk_node_mut(node, &mut |node| {
        if let IrNodeKind::BoxRead { key: read_key, .. } = &node.kind
            && read_key.frozen_key() == *key
        {
            *node = IrNode::new_with_types(
                node.source_location.clone(),
                IrNodeKind::Register(value_reg.clone()),
                node.value_types.clone(),
            );
            count += 1;
        }
    });
    count
}

fn compute_block_dominators(sub: &Subroutine) -> HashMap<usize, HashSet<usize>> {
    let by_id: HashMap<usize, &BasicBlock> =
        sub.body.iter().map(|block| (block.id, block)).collect();
    let Some(entry) = sub.body.first().map(|block| block.id) else {
        return HashMap::new();
    };
    let mut reachable = HashSet::new();
    let mut stack = vec![entry];
    while let Some(id) = stack.pop() {
        if !reachable.insert(id) {
            continue;
        }
        if let Some(block) = by_id.get(&id)
            && let Some(term) = &block.terminator
        {
            for succ in terminator_targets(term) {
                if by_id.contains_key(&succ) && !reachable.contains(&succ) {
                    stack.push(succ);
                }
            }
        }
    }
    let mut dom: HashMap<usize, HashSet<usize>> = HashMap::new();
    for &id in &reachable {
        if id == entry {
            dom.insert(id, HashSet::from([id]));
        } else {
            dom.insert(id, reachable.clone());
        }
    }
    loop {
        let mut changed = false;
        for &id in &reachable {
            if id == entry {
                continue;
            }
            let preds: Vec<usize> = by_id
                .get(&id)
                .map(|block| {
                    block
                        .predecessors
                        .iter()
                        .copied()
                        .filter(|pred| reachable.contains(pred))
                        .collect()
                })
                .unwrap_or_default();
            let mut new_dom: Option<HashSet<usize>> = None;
            for pred in preds {
                if let Some(pred_dom) = dom.get(&pred) {
                    new_dom = Some(match new_dom {
                        None => pred_dom.clone(),
                        Some(current) => current.intersection(pred_dom).copied().collect(),
                    });
                }
            }
            if let Some(mut new_dom) = new_dom {
                new_dom.insert(id);
                if dom.get(&id) != Some(&new_dom) {
                    dom.insert(id, new_dom);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    dom
}

struct BoxLenReadCandidate {
    branch_block_id: usize,
    box_len_op_idx: usize,
    key: puya_ir::models::FrozenNode,
    read_ops: Vec<(usize, usize)>,
}

/// Replaces `if box_len(key).exists { ... box_read(key) ... }` shapes with a
/// single `box_get(key)` whose value is carried into the true branch. This
/// keeps the exact same `exists` condition/error path while removing the
/// redundant second box lookup and existence assertion.
#[allow(dead_code)]
pub fn fold_redundant_box_len_and_read(program: &mut Program) -> usize {
    let mut total = 0usize;
    fn process_subroutine(sub: &mut Subroutine) -> usize {
        let dom = compute_block_dominators(sub);
        let used = puya_ir::register_read_collector::collect_used_registers(&sub.body);
        let block_map: HashMap<usize, usize> = sub
            .body
            .iter()
            .enumerate()
            .map(|(idx, block)| (block.id, idx))
            .collect();
        let mut candidates: Vec<BoxLenReadCandidate> = Vec::new();
        for branch_block in &sub.body {
            let Some(IrNodeKind::ConditionalBranch {
                condition,
                non_zero,
                zero,
            }) = branch_block.terminator.as_ref().map(|term| &term.kind)
            else {
                continue;
            };
            let IrNodeKind::Register(exists_reg) = &condition.kind else {
                continue;
            };
            let _ = zero;
            for (op_idx, op) in branch_block.ops.iter().enumerate() {
                let IrNodeKind::Assignment { targets, source } = &op.kind else {
                    continue;
                };
                if targets.len() != 2 || targets[1] != *exists_reg {
                    continue;
                }
                let IrNodeKind::Intrinsic {
                    op: AVMOp::BoxLen,
                    args,
                    ..
                } = &source.kind
                else {
                    continue;
                };
                if args.len() != 1 {
                    continue;
                }
                let len_reg = &targets[0];
                if used.contains(len_reg) {
                    continue;
                }
                let branch_block_id = branch_block.id;
                let then_block_id = *non_zero;
                if then_block_id == *zero {
                    continue;
                }
                if branch_block
                    .ops
                    .iter()
                    .skip(op_idx + 1)
                    .any(node_modifies_boxes)
                {
                    continue;
                }
                let Some(then_dom) = dom.get(&then_block_id) else {
                    continue;
                };
                if !then_dom.contains(&branch_block_id) {
                    continue;
                }
                let key = args[0].frozen_key();
                // Collect the blocks dominated by the branch block that are
                // reachable through the true branch.
                let mut subgraph = HashSet::new();
                let mut queue = VecDeque::from([then_block_id]);
                while let Some(block_id) = queue.pop_front() {
                    if !subgraph.insert(block_id) || block_id == branch_block_id {
                        continue;
                    }
                    if !dom
                        .get(&block_id)
                        .is_some_and(|d| d.contains(&branch_block_id))
                    {
                        continue;
                    }
                    let Some(&block_idx) = block_map.get(&block_id) else {
                        continue;
                    };
                    if let Some(term) = &sub.body[block_idx].terminator {
                        for succ in terminator_targets(term) {
                            if block_map.contains_key(&succ)
                                && succ != branch_block_id
                                && !subgraph.contains(&succ)
                            {
                                queue.push_back(succ);
                            }
                        }
                    }
                }
                let block_mutates: HashMap<usize, bool> = subgraph
                    .iter()
                    .filter_map(|block_id| {
                        let block = &sub.body[*block_map.get(block_id)?];
                        Some((*block_id, block.ops.iter().any(node_modifies_boxes)))
                    })
                    .collect();
                // A block is tainted if some path from the true branch to it
                // passed through a box mutation (including a predecessor block's
                // mutation). Tainted blocks cannot reuse a pre-branch value.
                let mut tainted: HashSet<usize> = HashSet::new();
                loop {
                    let mut changed = false;
                    for &block_id in &subgraph {
                        if tainted.contains(&block_id) {
                            continue;
                        }
                        let Some(&block_idx) = block_map.get(&block_id) else {
                            continue;
                        };
                        let block = &sub.body[block_idx];
                        let incoming_tainted = block.predecessors.iter().any(|pred| {
                            if *pred == branch_block_id {
                                return false;
                            }
                            if !subgraph.contains(pred) {
                                return true;
                            }
                            tainted.contains(pred)
                                || block_mutates.get(pred).copied().unwrap_or(true)
                        });
                        if incoming_tainted {
                            tainted.insert(block_id);
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                let mut read_ops = Vec::new();
                for &block_id in &subgraph {
                    if tainted.contains(&block_id) {
                        continue;
                    }
                    let Some(&block_idx) = block_map.get(&block_id) else {
                        continue;
                    };
                    let block = &sub.body[block_idx];
                    for (idx, op) in block.ops.iter().enumerate() {
                        if node_modifies_boxes(op) {
                            break;
                        }
                        if node_contains_box_read_with_key(op, &key) {
                            read_ops.push((block_id, idx));
                        }
                    }
                }
                if read_ops.is_empty() {
                    continue;
                }
                candidates.push(BoxLenReadCandidate {
                    branch_block_id,
                    box_len_op_idx: op_idx,
                    key,
                    read_ops,
                });
                break;
            }
        }
        let mut modified = 0usize;
        let bytes_type = IrType::bytes();
        let bool_type = IrType::bool_();
        for candidate in candidates {
            let Some(&branch_idx) = block_map.get(&candidate.branch_block_id) else {
                continue;
            };
            let Some(branch_block) = sub.body.get(branch_idx) else {
                continue;
            };
            let Some(op) = branch_block.ops.get(candidate.box_len_op_idx) else {
                continue;
            };
            let IrNodeKind::Assignment { targets, source } = &op.kind else {
                continue;
            };
            let IrNodeKind::Intrinsic {
                op: AVMOp::BoxLen,
                args,
                ..
            } = &source.kind
            else {
                continue;
            };
            if targets.len() != 2 || args.len() != 1 {
                continue;
            }
            let exists_reg = targets[1].clone();
            let key_node = args[0].clone();
            let loc = op.source_location.clone();
            let value_reg = Register::new(
                format!(
                    "__puya_hoisted_box_value_{}_{}",
                    candidate.branch_block_id, candidate.box_len_op_idx
                ),
                0,
                bytes_type.clone(),
                loc.clone(),
            );
            // Replace the BoxLen source with BoxGet before mutating reads.
            let box_get = IrNode::intrinsic(
                loc.clone(),
                AVMOp::BoxGet,
                Vec::new(),
                vec![key_node],
                None,
                Some(vec![bytes_type.clone(), bool_type.clone()]),
            );
            let new_assign = IrNode::new(
                loc.clone(),
                IrNodeKind::Assignment {
                    targets: vec![value_reg.clone(), exists_reg],
                    source: Box::new(box_get),
                },
            );
            sub.body[branch_idx].ops[candidate.box_len_op_idx] = new_assign;
            let mut replaced = 0usize;
            for (block_id, op_idx) in candidate.read_ops {
                let Some(&block_idx) = block_map.get(&block_id) else {
                    continue;
                };
                let Some(op) = sub.body[block_idx].ops.get_mut(op_idx) else {
                    continue;
                };
                replaced += replace_box_reads_with_register(op, &candidate.key, &value_reg);
            }
            if replaced > 0 {
                modified += 1;
            }
        }
        modified
    }
    total += process_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        total += process_subroutine(sub);
    }
    total
}

// ---------------------------------------------------------------------------
// Crypto constant folding
// ---------------------------------------------------------------------------

/// Runs pure, sound constant folding over `program`: materialized hash
/// intrinsics, deterministic AVM byte/integer operations, constant numeric and
/// byte comparisons, and bounded bitwise-mask elimination for known-bounded
/// producers.
///
/// Standalone `Sha512` calls are intentionally left in place (a 64-byte
/// literal is usually larger than the opcode); comparisons whose operands
/// resolve to constant bytes (including `Sha512` digests) are folded directly
/// to boolean constants. `Itob`/`Bzero`/`Concat` nodes themselves are not
/// materialized as wide literals when an operand has a symbolic origin.
#[allow(dead_code)]
pub fn fold_constant_avm_ops(program: &mut Program) {
    fold_constant_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        fold_constant_subroutine(sub);
    }
}

/// Backwards-compatible name for the constant-folding prepass (historically
/// crypto-focused; now covers all pure constant AVM ops).
#[allow(dead_code)]
pub fn fold_crypto_intrinsics(program: &mut Program) {
    fold_constant_avm_ops(program);
}

/// Runs all puya-rs Puya IR gap prepasses (constant folding, zero-byte
/// `bzero` recovery, equality-chain match folding, ICF, then shared outer loops
/// for monomorphized element validators).
#[allow(dead_code)]
pub fn run_gap_passes(program: &mut Program) {
    fold_constant_avm_ops(program);
    rewrite_zero_constants_to_bzero(program);
    fold_eq_chains_to_match(program);
    fold_identical_subroutines(program);
    share_validator_outer_loops(program);
}

fn is_materialized_hash_op(op: AVMOp) -> bool {
    matches!(
        op,
        AVMOp::Sha256 | AVMOp::Sha512256 | AVMOp::Sha3256 | AVMOp::Keccak256
    )
}

fn is_hash_op(op: AVMOp) -> bool {
    is_materialized_hash_op(op) || matches!(op, AVMOp::Sha512)
}

fn hash_digest(op: AVMOp, data: &[u8]) -> Option<Vec<u8>> {
    if data.len() > MAX_FOLD_BYTES {
        return None;
    }
    let digest = match op {
        AVMOp::Sha256 => sha256(data).to_vec(),
        AVMOp::Sha512256 => sha512_256(data).to_vec(),
        AVMOp::Sha3256 => sha3_256(data).to_vec(),
        AVMOp::Keccak256 => keccak256(data).to_vec(),
        AVMOp::Sha512 => sha512(data).to_vec(),
        _ => return None,
    };
    Some(digest)
}

fn collect_unique_defs(sub: &Subroutine) -> HashMap<Register, IrNode> {
    // Only treat a register as a known constant when it has exactly one
    // assignment in the subroutine. Coalesced/non-SSA IR (e.g. after
    // destructuring) may assign the same register more than once.
    let mut defs: HashMap<Register, Option<IrNode>> = HashMap::new();
    for block in &sub.body {
        for op in &block.ops {
            if let IrNodeKind::Assignment { targets, source } = &op.kind
                && targets.len() == 1
            {
                match defs.entry(targets[0].clone()) {
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(Some((**source).clone()));
                    }
                    std::collections::hash_map::Entry::Occupied(mut slot) => {
                        slot.insert(None);
                    }
                }
            }
        }
    }
    defs.into_iter()
        .filter_map(|(reg, source)| source.map(|source| (reg, source)))
        .collect()
}

fn fold_constant_subroutine(sub: &mut Subroutine) {
    // Constant folding can expose further folds (for example a bounded mask
    // after an inner mask folds to its producer), so iterate to a fixed point.
    // Every replacement removes at least one intrinsic node, guaranteeing
    // termination.
    loop {
        let defs = collect_unique_defs(sub);
        let mut key_regs: HashSet<Register> = HashSet::new();
        {
            let mut collector = KeyRegCollector {
                defs: &defs,
                key_regs: &mut key_regs,
            };
            collector.visit_all_blocks(&sub.body);
        }
        let mut changed = false;
        for block in &mut sub.body {
            for op in &mut block.ops {
                changed |= fold_constant_node(op, &defs, &key_regs, false);
            }
            if let Some(terminator) = &mut block.terminator {
                changed |= fold_constant_node(terminator, &defs, &key_regs, false);
            }
        }
        if !changed {
            break;
        }
    }
}

fn fold_constant_node(
    node: &mut IrNode,
    defs: &HashMap<Register, IrNode>,
    key_regs: &HashSet<Register>,
    is_key_context: bool,
) -> bool {
    if is_key_context {
        return false;
    }
    let mut changed = fold_constant_children(node, defs, key_regs);

    let replacement = match &node.kind {
        IrNodeKind::Intrinsic { op, args, .. }
            if is_materialized_hash_op(*op) && args.len() == 1 =>
        {
            let mut evaluator = ConstEvaluator::new(defs);
            evaluator.eval_bytes(&args[0]).and_then(|data| {
                hash_digest(*op, &data)
                    .map(|digest| bytes_constant_node(digest, node.source_location.clone()))
            })
        }
        IrNodeKind::Intrinsic { op, args, .. } if args.len() == 2 && is_comparison_op(*op) => {
            try_fold_comparison(*op, args, node.source_location.clone(), defs)
        }
        IrNodeKind::Intrinsic { op, .. } if is_foldable_intrinsic_op(*op) => {
            let mut evaluator = ConstEvaluator::new(defs);
            match evaluator.eval(node) {
                Some(ConstVal::Bytes(ConstBytes {
                    value,
                    literal: true,
                })) => Some(bytes_constant_node(value, node.source_location.clone())),
                Some(ConstVal::Uint(value)) => {
                    Some(uint64_constant_node(value, node.source_location.clone()))
                }
                _ => None,
            }
        }
        _ => None,
    };

    let replacement =
        replacement.or_else(|| try_fold_bounded_mask(node, defs, node.source_location.as_ref()));

    if let Some(replacement) = replacement
        && replacement != *node
    {
        *node = replacement;
        changed = true;
    }
    changed
}

fn is_foldable_intrinsic_op(op: AVMOp) -> bool {
    matches!(
        op,
        AVMOp::Concat
            | AVMOp::Extract
            | AVMOp::Extract3
            | AVMOp::ExtractUint16
            | AVMOp::ExtractUint32
            | AVMOp::ExtractUint64
            | AVMOp::Getbit
            | AVMOp::Getbyte
            | AVMOp::Setbit
            | AVMOp::Setbyte
            | AVMOp::Len
            | AVMOp::Replace2
            | AVMOp::Replace3
            | AVMOp::Substring
            | AVMOp::Substring3
            | AVMOp::Btoi
            | AVMOp::Add
            | AVMOp::Sub
            | AVMOp::Mul
            | AVMOp::DivFloor
            | AVMOp::Mod
            | AVMOp::Exp
            | AVMOp::Shl
            | AVMOp::Shr
            | AVMOp::BitwiseAnd
            | AVMOp::BitwiseOr
            | AVMOp::BitwiseXor
            | AVMOp::BitwiseNot
            | AVMOp::Bitlen
    )
}

fn is_comparison_op(op: AVMOp) -> bool {
    matches!(
        op,
        AVMOp::Eq
            | AVMOp::Neq
            | AVMOp::EqBytes
            | AVMOp::NeqBytes
            | AVMOp::Lt
            | AVMOp::Lte
            | AVMOp::Gt
            | AVMOp::Gte
            | AVMOp::LtBytes
            | AVMOp::LteBytes
            | AVMOp::GtBytes
            | AVMOp::GteBytes
    )
}

fn trim_leading_zeros(bytes: &[u8]) -> &[u8] {
    let mut start = 0usize;
    while start < bytes.len() && bytes[start] == 0 {
        start += 1;
    }
    &bytes[start..]
}

fn bytes_numeric_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let a = trim_leading_zeros(a);
    let b = trim_leading_zeros(b);
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn try_fold_comparison(
    op: AVMOp,
    args: &[IrNode],
    location: Option<puya_common::SourceLocation>,
    defs: &HashMap<Register, IrNode>,
) -> Option<IrNode> {
    if args.len() != 2 {
        return None;
    }
    let mut evaluator = ConstEvaluator::new(defs);
    let lhs = evaluator.eval(&args[0])?;
    let rhs = evaluator.eval(&args[1])?;

    let result = match op {
        AVMOp::Eq | AVMOp::Neq => {
            let equal = match (lhs, rhs) {
                (ConstVal::Uint(a), ConstVal::Uint(b)) => a == b,
                (ConstVal::Bytes(a), ConstVal::Bytes(b)) => a.value == b.value,
                _ => return None,
            };
            if op == AVMOp::Eq { equal } else { !equal }
        }
        AVMOp::Lt | AVMOp::Lte | AVMOp::Gt | AVMOp::Gte => {
            let (ConstVal::Uint(a), ConstVal::Uint(b)) = (lhs, rhs) else {
                return None;
            };
            match op {
                AVMOp::Lt => a < b,
                AVMOp::Lte => a <= b,
                AVMOp::Gt => a > b,
                AVMOp::Gte => a >= b,
                _ => return None,
            }
        }
        AVMOp::EqBytes
        | AVMOp::NeqBytes
        | AVMOp::LtBytes
        | AVMOp::LteBytes
        | AVMOp::GtBytes
        | AVMOp::GteBytes => {
            let (ConstVal::Bytes(a), ConstVal::Bytes(b)) = (lhs, rhs) else {
                return None;
            };
            if a.value.len() > 64 || b.value.len() > 64 {
                return None;
            }
            let ordering = bytes_numeric_cmp(&a.value, &b.value);
            match op {
                AVMOp::EqBytes => ordering == Ordering::Equal,
                AVMOp::NeqBytes => ordering != Ordering::Equal,
                AVMOp::LtBytes => ordering == Ordering::Less,
                AVMOp::LteBytes => ordering != Ordering::Greater,
                AVMOp::GtBytes => ordering == Ordering::Greater,
                AVMOp::GteBytes => ordering != Ordering::Less,
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(bool_constant_node(result, location))
}

/// Returns a conservative upper bound for a non-trapping constant or bounded
/// producer node. Only uses unique definition sites for registers.
fn known_upper_bound(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    visiting: &mut HashSet<Register>,
) -> Option<u64> {
    let mut evaluator = ConstEvaluator::new(defs);
    if let Some(value) = evaluator.eval_uint(node) {
        return Some(value);
    }
    match &node.kind {
        IrNodeKind::Register(reg) => {
            if !visiting.insert(reg.clone()) {
                return None;
            }
            let result = match defs.get(reg) {
                Some(source) => known_upper_bound(source, defs, visiting),
                None => None,
            };
            visiting.remove(reg);
            result
        }
        IrNodeKind::Intrinsic { op, args, .. } => match op {
            AVMOp::ExtractUint16 if args.len() == 2 => Some(0xffff),
            AVMOp::ExtractUint32 if args.len() == 2 => Some(0xffff_ffff),
            AVMOp::ExtractUint64 if args.len() == 2 => Some(u64::MAX),
            AVMOp::Getbyte if args.len() == 2 => Some(0xff),
            AVMOp::Getbit if args.len() == 2 => Some(1),
            AVMOp::Eq
            | AVMOp::Neq
            | AVMOp::EqBytes
            | AVMOp::NeqBytes
            | AVMOp::Lt
            | AVMOp::Lte
            | AVMOp::Gt
            | AVMOp::Gte
            | AVMOp::LtBytes
            | AVMOp::LteBytes
            | AVMOp::GtBytes
            | AVMOp::GteBytes
            | AVMOp::And
            | AVMOp::Or
            | AVMOp::Not => Some(1),
            AVMOp::Len if args.len() == 1 => Some(MAX_FOLD_BYTES as u64),
            AVMOp::Bitlen if args.len() == 1 => Some(MAX_FOLD_BYTES as u64 * 8),
            AVMOp::BitwiseAnd if args.len() == 2 => {
                let lhs = known_upper_bound(&args[0], defs, visiting);
                let rhs = known_upper_bound(&args[1], defs, visiting);
                match (lhs, rhs) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (Some(bound), None) | (None, Some(bound)) => Some(bound),
                    (None, None) => None,
                }
            }
            AVMOp::Mod if args.len() == 2 => {
                let mut evaluator = ConstEvaluator::new(defs);
                match evaluator.eval_uint(&args[1]) {
                    Some(divisor) if divisor != 0 => Some(divisor - 1),
                    _ => None,
                }
            }
            AVMOp::Shr if args.len() == 2 => {
                let mut evaluator = ConstEvaluator::new(defs);
                match evaluator.eval_uint(&args[1]) {
                    Some(shift) if shift < 64 => Some(u64::MAX >> (shift as u32)),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn try_fold_bounded_mask(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    location: Option<&puya_common::SourceLocation>,
) -> Option<IrNode> {
    let IrNodeKind::Intrinsic {
        op: AVMOp::BitwiseAnd,
        args,
        ..
    } = &node.kind
    else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let mut evaluator = ConstEvaluator::new(defs);
    let (mask, value_arg) = if let Some(mask) = evaluator.eval_uint(&args[1]) {
        (mask, &args[0])
    } else {
        let mask = evaluator.eval_uint(&args[0])?;
        (mask, &args[1])
    };
    if value_arg.value_types != node.value_types {
        return None;
    }
    let mut visiting = HashSet::new();
    let bound = known_upper_bound(value_arg, defs, &mut visiting)?;
    // All possible values of `value_arg` are <= `bound`, so every bit up to
    // the highest bit of `bound` may be set. Only drop the mask when it covers
    // all of those bits.
    let required_bits = if bound == 0 {
        0
    } else if bound == u64::MAX {
        u64::MAX
    } else {
        (1u64 << (64 - bound.leading_zeros())) - 1
    };
    if required_bits & !mask != 0 {
        return None;
    }
    let mut replacement = value_arg.clone();
    replacement.source_location = location.cloned();
    Some(replacement)
}

fn bytes_constant_node(value: Vec<u8>, location: Option<puya_common::SourceLocation>) -> IrNode {
    let ir_type = IrType::bytes();
    IrNode::new(
        location,
        IrNodeKind::BytesConstant {
            value,
            encoding: AvmBytesEncoding::Base16,
            ir_type,
        },
    )
}

fn bool_constant_node(value: bool, location: Option<puya_common::SourceLocation>) -> IrNode {
    let ir_type = IrType::bool_();
    IrNode::new(
        location,
        IrNodeKind::UInt64Constant {
            value: u64::from(value),
            teal_alias: None,
            ir_type,
        },
    )
}

fn uint64_constant_node(value: u64, location: Option<puya_common::SourceLocation>) -> IrNode {
    IrNode::new(
        location,
        IrNodeKind::UInt64Constant {
            value,
            teal_alias: None,
            ir_type: IrType::uint64(),
        },
    )
}

fn fold_constant_children(
    node: &mut IrNode,
    defs: &HashMap<Register, IrNode>,
    key_regs: &HashSet<Register>,
) -> bool {
    match &mut node.kind {
        IrNodeKind::Assignment { targets, source } => {
            let target_is_key = targets.iter().any(|target| key_regs.contains(target));
            fold_constant_node(source, defs, key_regs, target_is_key)
        }
        IrNodeKind::CompiledContractReference {
            template_variables, ..
        }
        | IrNodeKind::CompiledLogicSigReference {
            template_variables, ..
        } => {
            let mut changed = false;
            for (_, value) in template_variables {
                changed |= fold_constant_node(value, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::InnerTransactionField {
            group_index,
            is_last_in_group,
            array_index,
            ..
        } => {
            let mut changed = false;
            changed |= fold_constant_node(group_index, defs, key_regs, false);
            changed |= fold_constant_node(is_last_in_group, defs, key_regs, false);
            if let Some(index) = array_index {
                changed |= fold_constant_node(index, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::ArrayLength { base, .. } => fold_constant_node(base, defs, key_regs, false),
        IrNodeKind::ArrayPop { base, .. } => fold_constant_node(base, defs, key_regs, false),
        IrNodeKind::ArrayConcat {
            base,
            items,
            num_items,
            ..
        } => {
            let mut changed = false;
            changed |= fold_constant_node(base, defs, key_regs, false);
            changed |= fold_constant_node(items, defs, key_regs, false);
            changed |= fold_constant_node(num_items, defs, key_regs, false);
            changed
        }
        IrNodeKind::ExtractValue { base, indexes, .. } => {
            let mut changed = fold_constant_node(base, defs, key_regs, false);
            for index in indexes {
                if let puya_ir::IndexValue::Value(value) = index {
                    changed |= fold_constant_node(value, defs, key_regs, false);
                }
            }
            changed
        }
        IrNodeKind::ReplaceValue {
            base,
            indexes,
            value,
            ..
        } => {
            let mut changed = fold_constant_node(base, defs, key_regs, false);
            for index in indexes {
                if let puya_ir::IndexValue::Value(index) = index {
                    changed |= fold_constant_node(index, defs, key_regs, false);
                }
            }
            changed |= fold_constant_node(value, defs, key_regs, false);
            changed
        }
        IrNodeKind::BoxRead { key, .. } => fold_constant_node(key, defs, key_regs, true),
        IrNodeKind::BoxWrite { key, value, .. } => {
            let mut changed = fold_constant_node(key, defs, key_regs, true);
            changed |= fold_constant_node(value, defs, key_regs, false);
            changed
        }
        IrNodeKind::BytesEncode { values, .. } => {
            let mut changed = false;
            for value in values {
                changed |= fold_constant_node(value, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::DecodeBytes { value, .. } => fold_constant_node(value, defs, key_regs, false),
        IrNodeKind::ReadSlot { slot } => fold_constant_node(slot, defs, key_regs, false),
        IrNodeKind::WriteSlot { slot, value } => {
            let mut changed = fold_constant_node(slot, defs, key_regs, false);
            changed |= fold_constant_node(value, defs, key_regs, false);
            changed
        }
        IrNodeKind::Assert { condition, .. } => {
            fold_constant_node(condition, defs, key_regs, false)
        }
        IrNodeKind::Intrinsic {
            op,
            immediates,
            args,
            ..
        } => {
            let expected = op
                .get_variant(immediates)
                .ok()
                .map(|variant| variant.signature.args);
            let mut changed = false;
            for (idx, arg) in args.iter_mut().enumerate() {
                let arg_is_key = expected
                    .as_ref()
                    .and_then(|expected| expected.get(idx))
                    .is_some_and(is_key_type);
                changed |= fold_constant_node(arg, defs, key_regs, arg_is_key);
            }
            changed
        }
        IrNodeKind::InvokeSubroutine { args, .. } => {
            let mut changed = false;
            for arg in args {
                changed |= fold_constant_node(arg, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::ValueTuple { values, .. } => {
            let mut changed = false;
            for value in values {
                changed |= fold_constant_node(value, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::ConditionalBranch { condition, .. } => {
            fold_constant_node(condition, defs, key_regs, false)
        }
        IrNodeKind::GotoNth { value, .. } => fold_constant_node(value, defs, key_regs, false),
        IrNodeKind::Switch { value, cases, .. } => {
            let mut changed = fold_constant_node(value, defs, key_regs, false);
            for (case, _) in cases {
                changed |= fold_constant_node(case, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::SubroutineReturn { result } => {
            let mut changed = false;
            for value in result {
                changed |= fold_constant_node(value, defs, key_regs, false);
            }
            changed
        }
        IrNodeKind::ProgramExit { result } => fold_constant_node(result, defs, key_regs, false),
        IrNodeKind::Register(_)
        | IrNodeKind::Undefined { .. }
        | IrNodeKind::UInt64Constant { .. }
        | IrNodeKind::BigUIntConstant { .. }
        | IrNodeKind::BytesConstant { .. }
        | IrNodeKind::AddressConstant { .. }
        | IrNodeKind::MethodConstant { .. }
        | IrNodeKind::TemplateVar { .. }
        | IrNodeKind::SlotConstant { .. }
        | IrNodeKind::ITxnConstant { .. }
        | IrNodeKind::NewSlot { .. }
        | IrNodeKind::Goto { .. }
        | IrNodeKind::Fail { .. }
        | IrNodeKind::Phi
        | IrNodeKind::PhiArgument
        | IrNodeKind::Unexpected => false,
    }
}

// ---------------------------------------------------------------------------
// Equality chain -> AVM `match` (`IrNodeKind::Switch`) folding
// ---------------------------------------------------------------------------

/// Folds single-predecessor chains of `scrutinee == const_i` comparisons into a
/// single `Switch` terminator (lowered by Puya to AVM `match`), mirroring the
/// former legacy pipeline's `fold_eq_chains_to_match` pass.
///
/// Handles the three-block-per-link IR shape emitted by MIR lowering:
/// `const block (Goto) -> cmp block (Goto) -> test block (ConditionalBranch)`,
/// as well as direct-literal compare blocks. Returns the number of cases folded.
#[allow(dead_code)]
pub fn fold_eq_chains_to_match(program: &mut Program) -> usize {
    let mut total = 0;
    total += fold_eq_chains_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        total += fold_eq_chains_subroutine(sub);
    }
    total
}

#[derive(Clone)]
struct DefSite {
    source: IrNode,
}

#[derive(Clone)]
struct EqChainLink {
    entry_block: usize,
    cmp_block: usize,
    test_block: usize,
    arm_target: usize,
    next_target: usize,
    scrutinee: Register,
    constant: IrNode,
    /// `EqBytes` is numeric biguint comparison (`b==`), not exact byte
    /// equality. Only fold it for 4-byte method-selector dispatch constants.
    numeric_bytes: bool,
}

fn collect_def_sites(sub: &Subroutine) -> HashMap<Register, DefSite> {
    let mut defs: HashMap<Register, Option<DefSite>> = HashMap::new();
    for block in &sub.body {
        for op in &block.ops {
            if let IrNodeKind::Assignment { targets, source } = &op.kind
                && targets.len() == 1
            {
                let site = DefSite {
                    source: (**source).clone(),
                };
                match defs.entry(targets[0].clone()) {
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(Some(site));
                    }
                    std::collections::hash_map::Entry::Occupied(mut slot) => {
                        slot.insert(None);
                    }
                }
            }
        }
    }
    defs.into_iter()
        .filter_map(|(reg, site)| site.map(|site| (reg, site)))
        .collect()
}

struct RegisterReadCounter {
    counts: HashMap<Register, usize>,
}

impl IrVisitor for RegisterReadCounter {
    fn visit_register(&mut self, reg: &Register) {
        *self.counts.entry(reg.clone()).or_default() += 1;
    }

    fn visit_assignment(&mut self, node: &IrNode) {
        if let IrNodeKind::Assignment { source, .. } = &node.kind {
            self.visit_node(source);
        }
    }
}

fn collect_register_reads(sub: &Subroutine) -> HashMap<Register, usize> {
    let mut counter = RegisterReadCounter {
        counts: HashMap::new(),
    };
    counter.visit_all_blocks(&sub.body);
    counter.counts
}

fn compute_predecessors(sub: &Subroutine) -> HashMap<usize, Vec<usize>> {
    let mut preds: HashMap<usize, Vec<usize>> = HashMap::new();
    for block in &sub.body {
        let Some(term) = &block.terminator else {
            continue;
        };
        let mut seen: HashSet<usize> = HashSet::new();
        for target in terminator_targets(term) {
            if seen.insert(target) {
                preds.entry(target).or_default().push(block.id);
            }
        }
    }
    preds
}

fn is_four_byte_constant(node: &IrNode) -> bool {
    matches!(&node.kind, IrNodeKind::BytesConstant { value, .. } if value.len() == 4)
}

fn is_literal_case_constant(node: &IrNode) -> bool {
    match &node.kind {
        IrNodeKind::BytesConstant { value, .. } => value.len() <= 64,
        IrNodeKind::UInt64Constant { .. }
        | IrNodeKind::AddressConstant { .. }
        | IrNodeKind::MethodConstant { .. } => true,
        _ => false,
    }
}

fn resolve_case_constant(
    node: &IrNode,
    defs: &HashMap<Register, IrNode>,
    def_sites: &HashMap<Register, DefSite>,
) -> Option<IrNode> {
    if is_literal_case_constant(node) {
        return Some(node.clone());
    }
    if let IrNodeKind::Register(reg) = &node.kind
        && let Some(site) = def_sites.get(reg)
        && is_literal_case_constant(&site.source)
    {
        return Some(site.source.clone());
    }
    let mut evaluator = ConstEvaluator::new(defs);
    match evaluator.eval(node)? {
        ConstVal::Bytes(bytes) if bytes.value.len() <= 64 => Some(bytes_constant_node(
            bytes.value,
            node.source_location.clone(),
        )),
        ConstVal::Uint(value) => Some(uint64_constant_node(value, node.source_location.clone())),
        _ => None,
    }
}

fn find_block(sub: &Subroutine, id: usize) -> Option<&BasicBlock> {
    sub.body.iter().find(|block| block.id == id)
}

struct ChainCtx<'a> {
    sub: &'a Subroutine,
    defs: &'a HashMap<Register, IrNode>,
    def_sites: &'a HashMap<Register, DefSite>,
    reads: &'a HashMap<Register, usize>,
    preds: &'a HashMap<usize, Vec<usize>>,
}

fn parse_cmp_block(
    ctx: &ChainCtx<'_>,
    cmp_id: usize,
    expected_const_reg: Option<&Register>,
    entry_id: Option<usize>,
) -> Option<(Register, usize, usize, usize, IrNode, bool)> {
    let ChainCtx {
        sub,
        defs,
        def_sites,
        reads,
        preds,
    } = ctx;
    let cmp_block = find_block(sub, cmp_id)?;
    if !cmp_block.phis.is_empty() || cmp_block.ops.len() != 1 {
        return None;
    }
    if let Some(entry_id) = entry_id
        && preds.get(&cmp_id).map(|v| v.as_slice()) != Some(&[entry_id][..])
    {
        return None;
    }
    let Some(IrNodeKind::Goto { target: test_id }) = cmp_block.terminator.as_ref().map(|t| &t.kind)
    else {
        return None;
    };
    let test_id = *test_id;
    let IrNodeKind::Assignment { targets, source } = &cmp_block.ops[0].kind else {
        return None;
    };
    if targets.len() != 1 {
        return None;
    }
    let cmp_reg = targets[0].clone();
    if reads.get(&cmp_reg).copied() != Some(1) {
        return None;
    }
    let IrNodeKind::Intrinsic { op, args, .. } = &source.kind else {
        return None;
    };
    if !matches!(op, AVMOp::Eq | AVMOp::EqBytes) || args.len() != 2 {
        return None;
    }
    let numeric_bytes = *op == AVMOp::EqBytes;
    let const_arg_matches = |arg: &IrNode| -> bool {
        match (arg, expected_const_reg) {
            (_, None) => true,
            (
                IrNode {
                    kind: IrNodeKind::Register(reg),
                    ..
                },
                Some(expected),
            ) => reg == expected,
            _ => false,
        }
    };
    let parse_pair = |args: &[IrNode],
                      defs: &HashMap<Register, IrNode>,
                      def_sites: &HashMap<Register, DefSite>|
     -> Option<(Register, IrNode)> {
        match (&args[0].kind, &args[1].kind) {
            (IrNodeKind::Register(scrutinee), _) if const_arg_matches(&args[1]) => {
                let constant = resolve_case_constant(&args[1], defs, def_sites)?;
                Some((scrutinee.clone(), constant))
            }
            (_, IrNodeKind::Register(scrutinee)) if const_arg_matches(&args[0]) => {
                let constant = resolve_case_constant(&args[0], defs, def_sites)?;
                Some((scrutinee.clone(), constant))
            }
            _ => None,
        }
    };
    let (scrutinee, constant) = parse_pair(args, defs, def_sites)?;

    let test_block = find_block(sub, test_id)?;
    if !test_block.phis.is_empty() || !test_block.ops.is_empty() {
        return None;
    }
    if preds.get(&test_id).map(|v| v.as_slice()) != Some(&[cmp_id][..]) {
        return None;
    }
    let Some(IrNodeKind::ConditionalBranch {
        condition,
        non_zero,
        zero,
    }) = test_block.terminator.as_ref().map(|t| &t.kind)
    else {
        return None;
    };
    match &condition.kind {
        IrNodeKind::Register(cond_reg) if *cond_reg == cmp_reg => {}
        _ => return None,
    }
    Some((
        scrutinee,
        test_id,
        *non_zero,
        *zero,
        constant,
        numeric_bytes,
    ))
}

fn parse_eq_chain_link(ctx: &ChainCtx<'_>, entry_id: usize) -> Option<EqChainLink> {
    let entry = find_block(ctx.sub, entry_id)?;
    if !entry.phis.is_empty() {
        return None;
    }
    let Some(IrNodeKind::Goto { target: cmp_id }) = entry.terminator.as_ref().map(|t| &t.kind)
    else {
        return None;
    };
    let cmp_id = *cmp_id;

    // Shape A: constant materialization block -> compare block -> test block.
    if entry.ops.len() == 1
        && let IrNodeKind::Assignment { targets, source } = &entry.ops[0].kind
        && targets.len() == 1
        && is_literal_case_constant(source)
        && ctx.reads.get(&targets[0]).copied() == Some(1)
        && let Some((scrutinee, test_id, arm_target, next_target, _, numeric_bytes)) =
            parse_cmp_block(ctx, cmp_id, Some(&targets[0]), Some(entry_id))
    {
        let constant = (**source).clone();
        if numeric_bytes && !is_four_byte_constant(&constant) {
            return None;
        }
        return Some(EqChainLink {
            entry_block: entry_id,
            cmp_block: cmp_id,
            test_block: test_id,
            arm_target,
            next_target,
            scrutinee,
            constant,
            numeric_bytes,
        });
    }

    // Shape B: compare block itself is the chain entry (inline literal constant).
    if let Some((scrutinee, test_id, arm_target, next_target, constant, numeric_bytes)) =
        parse_cmp_block(ctx, entry_id, None, None)
    {
        if numeric_bytes && !is_four_byte_constant(&constant) {
            return None;
        }
        return Some(EqChainLink {
            entry_block: entry_id,
            cmp_block: entry_id,
            test_block: test_id,
            arm_target,
            next_target,
            scrutinee,
            constant,
            numeric_bytes,
        });
    }
    None
}

fn collect_eq_chain(ctx: &ChainCtx<'_>, start_id: usize) -> Option<Vec<EqChainLink>> {
    let first = parse_eq_chain_link(ctx, start_id)?;
    let scrutinee = first.scrutinee.clone();
    let first_numeric_bytes = first.numeric_bytes;
    let mut visited: HashSet<usize> = HashSet::new();
    visited.insert(first.entry_block);
    visited.insert(first.cmp_block);
    visited.insert(first.test_block);
    let mut chain = vec![first];

    while chain.len() < 255 {
        let Some(last) = chain.last() else {
            break;
        };
        let next = last.next_target;
        if visited.contains(&next) || chain.iter().any(|link| link.arm_target == next) {
            break;
        }
        let Some(link) = parse_eq_chain_link(ctx, next) else {
            break;
        };
        if link.scrutinee != scrutinee {
            break;
        }
        if link.numeric_bytes != first_numeric_bytes {
            break;
        }
        if link.numeric_bytes && !is_four_byte_constant(&link.constant) {
            break;
        }
        if ctx.preds.get(&next).map(|v| v.as_slice()) != Some(&[last.test_block][..]) {
            break;
        }
        let key = format!("{:?}", link.constant.kind);
        if chain
            .iter()
            .any(|existing| format!("{:?}", existing.constant.kind) == key)
        {
            break;
        }
        visited.insert(link.entry_block);
        visited.insert(link.cmp_block);
        visited.insert(link.test_block);
        chain.push(link);
    }
    Some(chain)
}

fn apply_eq_chain(sub: &mut Subroutine, chain: &[EqChainLink]) -> bool {
    if chain.len() < 2 {
        return false;
    }
    let head_id = chain[0].entry_block;
    let scrutinee = chain[0].scrutinee.clone();
    let Some(default_target) = chain.last().map(|link| link.next_target) else {
        return false;
    };
    let mut removed: HashSet<usize> = HashSet::new();
    for (idx, link) in chain.iter().enumerate() {
        if idx > 0 {
            removed.insert(link.entry_block);
        }
        if link.cmp_block != head_id {
            removed.insert(link.cmp_block);
        }
        if link.test_block != head_id {
            removed.insert(link.test_block);
        }
    }
    // Never remove a block whose phi nodes depend on the folded predecessors.
    for block in &sub.body {
        if block.phis.is_empty() {
            continue;
        }
        if removed.contains(&block.id)
            || block
                .phis
                .iter()
                .flat_map(|phi| phi.args.iter())
                .any(|arg| removed.contains(&arg.through))
        {
            return false;
        }
    }
    for link in chain {
        if let Some(arm) = find_block(sub, link.arm_target)
            && !arm.phis.is_empty()
        {
            return false;
        }
    }
    // Any outside block still jumping into a removed block would make the fold unsound.
    for block in &sub.body {
        if block.id == head_id || removed.contains(&block.id) {
            continue;
        }
        if let Some(term) = &block.terminator
            && terminator_targets(term)
                .into_iter()
                .any(|target| removed.contains(&target))
        {
            return false;
        }
    }

    let Some(head) = sub.body.iter_mut().find(|block| block.id == head_id) else {
        return false;
    };
    let location = head
        .terminator
        .as_ref()
        .and_then(|t| t.source_location.clone());
    head.ops.clear();
    let cases = chain
        .iter()
        .map(|link| (link.constant.clone(), link.arm_target))
        .collect();
    head.terminator = Some(IrNode::new(
        location,
        IrNodeKind::Switch {
            value: Box::new(IrNode::new(
                chain[0].constant.source_location.clone(),
                IrNodeKind::Register(scrutinee),
            )),
            cases,
            default: default_target,
        },
    ));
    sub.body.retain(|block| !removed.contains(&block.id));
    let preds = compute_predecessors(sub);
    for block in &mut sub.body {
        block.predecessors = preds.get(&block.id).cloned().unwrap_or_default();
    }
    true
}

fn fold_eq_chains_subroutine(sub: &mut Subroutine) -> usize {
    let mut total = 0;
    loop {
        let defs = collect_unique_defs(sub);
        let def_sites = collect_def_sites(sub);
        let reads = collect_register_reads(sub);
        let preds = compute_predecessors(sub);
        let start_ids: Vec<usize> = sub.body.iter().map(|block| block.id).collect();
        let mut folded_this_round = false;
        for start_id in start_ids {
            if find_block(sub, start_id).is_none() {
                continue;
            }
            // Skip continuations of a larger chain: a conditional-branch
            // predecessor with this block as its zero target.
            let is_continuation = sub.body.iter().any(|block| {
                if let Some(term) = &block.terminator
                    && let IrNodeKind::ConditionalBranch { zero, .. } = &term.kind
                    && *zero == start_id
                {
                    true
                } else {
                    false
                }
            });
            if is_continuation {
                continue;
            }
            let ctx = ChainCtx {
                sub,
                defs: &defs,
                def_sites: &def_sites,
                reads: &reads,
                preds: &preds,
            };
            let Some(chain) = collect_eq_chain(&ctx, start_id) else {
                continue;
            };
            if apply_eq_chain(sub, &chain) {
                total += chain.len();
                folded_this_round = true;
                break;
            }
        }
        if !folded_this_round {
            break;
        }
    }
    total
}

// ---------------------------------------------------------------------------
// Zero-byte constant recovery (`bytes_constant([0; N])` -> `bzero(N)`)
// ---------------------------------------------------------------------------

/// Smallest all-zero byte constant rewritten to `bzero`. Two-byte zero buffers
/// already benefit (`pushint 2; bzero` = 3 B vs. `pushbytes 0x0000` = 4 B).
const MIN_BZERO_LEN: usize = 2;

/// Rewrites all-zero `BytesConstant` nodes into `bzero` intrinsics so Puya's
/// optimizer does not materialize large zero buffers as huge bytecodeliterals
/// (mirroring legacy SCCP's `BZero` origin preservation).
///
/// Constant bytes used as box/state keys are intentionally left untouched so
/// compile-time key-length validation can still inspect the literal value.
#[allow(dead_code)]
pub fn rewrite_zero_constants_to_bzero(program: &mut Program) {
    rewrite_zero_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        rewrite_zero_subroutine(sub);
    }
}

fn rewrite_zero_subroutine(sub: &mut Subroutine) {
    let defs = collect_unique_defs(sub);
    let mut key_regs: HashSet<Register> = HashSet::new();
    {
        let mut collector = KeyRegCollector {
            defs: &defs,
            key_regs: &mut key_regs,
        };
        collector.visit_all_blocks(&sub.body);
    }
    for block in &mut sub.body {
        for op in &mut block.ops {
            rewrite_zero_node(op, &key_regs, false);
        }
        if let Some(terminator) = &mut block.terminator {
            rewrite_zero_node(terminator, &key_regs, false);
        }
    }
}

fn is_key_type(ir_type: &IrType) -> bool {
    matches!(
        ir_type,
        IrType::Primitive(
            puya_ir::types_::PrimitiveIrType::BoxKey | puya_ir::types_::PrimitiveIrType::StateKey
        )
    )
}

fn should_rewrite_zero(bytes: &[u8]) -> bool {
    bytes.len() >= MIN_BZERO_LEN
        && bytes.len() <= MAX_FOLD_BYTES
        && bytes.iter().all(|&byte| byte == 0)
}

struct RegisterCollector<'a> {
    regs: &'a mut Vec<Register>,
}

impl IrVisitor for RegisterCollector<'_> {
    fn visit_register(&mut self, reg: &Register) {
        self.regs.push(reg.clone());
    }
}

struct KeyRegCollector<'a> {
    defs: &'a HashMap<Register, IrNode>,
    key_regs: &'a mut HashSet<Register>,
}

impl KeyRegCollector<'_> {
    fn mark_key_node(&mut self, node: &IrNode) {
        let mut regs = Vec::new();
        {
            let mut collector = RegisterCollector { regs: &mut regs };
            collector.visit_node(node);
        }
        let mut queue = regs;
        while let Some(reg) = queue.pop() {
            if !self.key_regs.insert(reg.clone()) {
                continue;
            }
            if let Some(source) = self.defs.get(&reg) {
                let mut collector = RegisterCollector { regs: &mut queue };
                collector.visit_node(source);
            }
        }
    }
}

impl IrVisitor for KeyRegCollector<'_> {
    fn visit_intrinsic_op(&mut self, node: &IrNode) {
        if let IrNodeKind::Intrinsic {
            op,
            immediates,
            args,
            ..
        } = &node.kind
        {
            let expected = op
                .get_variant(immediates)
                .ok()
                .map(|variant| variant.signature.args);
            for (idx, arg) in args.iter().enumerate() {
                if expected
                    .as_ref()
                    .and_then(|expected| expected.get(idx))
                    .is_some_and(is_key_type)
                {
                    self.mark_key_node(arg);
                } else {
                    self.visit_node(arg);
                }
            }
        }
    }

    fn visit_box_read(&mut self, node: &IrNode) {
        if let IrNodeKind::BoxRead { key, .. } = &node.kind {
            self.mark_key_node(key);
        }
    }

    fn visit_box_write(&mut self, node: &IrNode) {
        if let IrNodeKind::BoxWrite { key, value, .. } = &node.kind {
            self.mark_key_node(key);
            self.visit_node(value);
        }
    }
}

fn rewrite_zero_node(node: &mut IrNode, key_regs: &HashSet<Register>, is_key_context: bool) {
    if is_key_context {
        return;
    }
    if let IrNodeKind::BytesConstant { value, .. } = &node.kind
        && should_rewrite_zero(value)
    {
        let length = value.len() as u64;
        let location = node.source_location.clone();
        let length_node = uint64_constant_node(length, location.clone());
        *node = IrNode::intrinsic(
            location,
            AVMOp::Bzero,
            Vec::new(),
            vec![length_node],
            None,
            Some(vec![IrType::bytes()]),
        );
        return;
    }

    match &mut node.kind {
        IrNodeKind::Assignment { targets, source } => {
            let target_is_key = targets.iter().any(|target| key_regs.contains(target));
            rewrite_zero_node(source, key_regs, target_is_key);
        }
        IrNodeKind::CompiledContractReference {
            template_variables, ..
        }
        | IrNodeKind::CompiledLogicSigReference {
            template_variables, ..
        } => {
            for (_, value) in template_variables {
                rewrite_zero_node(value, key_regs, false);
            }
        }
        IrNodeKind::InnerTransactionField {
            group_index,
            is_last_in_group,
            array_index,
            ..
        } => {
            rewrite_zero_node(group_index, key_regs, false);
            rewrite_zero_node(is_last_in_group, key_regs, false);
            if let Some(index) = array_index {
                rewrite_zero_node(index, key_regs, false);
            }
        }
        IrNodeKind::ArrayLength { base, .. } => rewrite_zero_node(base, key_regs, false),
        IrNodeKind::ArrayPop { base, .. } => rewrite_zero_node(base, key_regs, false),
        IrNodeKind::ArrayConcat {
            base,
            items,
            num_items,
            ..
        } => {
            rewrite_zero_node(base, key_regs, false);
            rewrite_zero_node(items, key_regs, false);
            rewrite_zero_node(num_items, key_regs, false);
        }
        IrNodeKind::ExtractValue { base, indexes, .. } => {
            rewrite_zero_node(base, key_regs, false);
            for index in indexes {
                if let puya_ir::IndexValue::Value(value) = index {
                    rewrite_zero_node(value, key_regs, false);
                }
            }
        }
        IrNodeKind::ReplaceValue {
            base,
            indexes,
            value,
            ..
        } => {
            rewrite_zero_node(base, key_regs, false);
            for index in indexes {
                if let puya_ir::IndexValue::Value(index) = index {
                    rewrite_zero_node(index, key_regs, false);
                }
            }
            rewrite_zero_node(value, key_regs, false);
        }
        IrNodeKind::BoxRead { key, .. } => rewrite_zero_node(key, key_regs, true),
        IrNodeKind::BoxWrite { key, value, .. } => {
            rewrite_zero_node(key, key_regs, true);
            rewrite_zero_node(value, key_regs, false);
        }
        IrNodeKind::BytesEncode { values, .. } => {
            for value in values {
                rewrite_zero_node(value, key_regs, false);
            }
        }
        IrNodeKind::DecodeBytes { value, .. } => rewrite_zero_node(value, key_regs, false),
        IrNodeKind::ReadSlot { slot } => rewrite_zero_node(slot, key_regs, false),
        IrNodeKind::WriteSlot { slot, value } => {
            rewrite_zero_node(slot, key_regs, false);
            rewrite_zero_node(value, key_regs, false);
        }
        IrNodeKind::Assert { condition, .. } => rewrite_zero_node(condition, key_regs, false),
        IrNodeKind::Intrinsic {
            op,
            immediates,
            args,
            ..
        } => {
            let expected = op
                .get_variant(immediates)
                .ok()
                .map(|variant| variant.signature.args);
            for (idx, arg) in args.iter_mut().enumerate() {
                let arg_is_key = expected
                    .as_ref()
                    .and_then(|expected| expected.get(idx))
                    .is_some_and(is_key_type);
                rewrite_zero_node(arg, key_regs, arg_is_key);
            }
        }
        IrNodeKind::InvokeSubroutine { args, .. } => {
            for arg in args {
                rewrite_zero_node(arg, key_regs, false);
            }
        }
        IrNodeKind::ValueTuple { values, .. } => {
            for value in values {
                rewrite_zero_node(value, key_regs, false);
            }
        }
        IrNodeKind::ConditionalBranch { condition, .. } => {
            rewrite_zero_node(condition, key_regs, false);
        }
        IrNodeKind::GotoNth { value, .. } => rewrite_zero_node(value, key_regs, false),
        IrNodeKind::Switch { value, cases, .. } => {
            rewrite_zero_node(value, key_regs, false);
            for (case, _) in cases {
                rewrite_zero_node(case, key_regs, false);
            }
        }
        IrNodeKind::SubroutineReturn { result } => {
            for value in result {
                rewrite_zero_node(value, key_regs, false);
            }
        }
        IrNodeKind::ProgramExit { result } => rewrite_zero_node(result, key_regs, false),
        IrNodeKind::Register(_)
        | IrNodeKind::Undefined { .. }
        | IrNodeKind::UInt64Constant { .. }
        | IrNodeKind::BigUIntConstant { .. }
        | IrNodeKind::BytesConstant { .. }
        | IrNodeKind::AddressConstant { .. }
        | IrNodeKind::MethodConstant { .. }
        | IrNodeKind::TemplateVar { .. }
        | IrNodeKind::SlotConstant { .. }
        | IrNodeKind::ITxnConstant { .. }
        | IrNodeKind::NewSlot { .. }
        | IrNodeKind::Goto { .. }
        | IrNodeKind::Fail { .. }
        | IrNodeKind::Phi
        | IrNodeKind::PhiArgument
        | IrNodeKind::Unexpected => {}
    }
}

#[derive(Clone)]
struct ConstBytes {
    value: Vec<u8>,
    literal: bool,
}

enum ConstVal {
    Bytes(ConstBytes),
    Uint(u64),
}

struct ConstEvaluator<'a> {
    defs: &'a HashMap<Register, IrNode>,
    visiting: Vec<Register>,
    depth: usize,
}

impl<'a> ConstEvaluator<'a> {
    fn new(defs: &'a HashMap<Register, IrNode>) -> Self {
        Self {
            defs,
            visiting: Vec::new(),
            depth: 0,
        }
    }

    fn eval_bytes(&mut self, node: &IrNode) -> Option<Vec<u8>> {
        match self.eval(node)? {
            ConstVal::Bytes(bytes) => Some(bytes.value),
            ConstVal::Uint(_) => None,
        }
    }

    fn eval_const_bytes(&mut self, node: &IrNode) -> Option<ConstBytes> {
        match self.eval(node)? {
            ConstVal::Bytes(bytes) => Some(bytes),
            ConstVal::Uint(_) => None,
        }
    }

    fn eval_uint(&mut self, node: &IrNode) -> Option<u64> {
        match self.eval(node)? {
            ConstVal::Uint(value) => Some(value),
            ConstVal::Bytes(_) => None,
        }
    }

    fn eval(&mut self, node: &IrNode) -> Option<ConstVal> {
        if self.depth >= 64 {
            return None;
        }
        self.depth += 1;
        let result = self.eval_inner(node);
        self.depth -= 1;
        result
    }

    fn eval_inner(&mut self, node: &IrNode) -> Option<ConstVal> {
        match &node.kind {
            IrNodeKind::BytesConstant { value, .. } => Some(ConstVal::Bytes(ConstBytes {
                value: value.clone(),
                literal: true,
            })),
            IrNodeKind::UInt64Constant { value, .. } => Some(ConstVal::Uint(*value)),
            IrNodeKind::AddressConstant { value, .. } => Some(ConstVal::Bytes(ConstBytes {
                value: Address::parse(value).public_key,
                literal: false,
            })),
            IrNodeKind::MethodConstant { value, .. } => Some(ConstVal::Bytes(ConstBytes {
                value: puya_common::method_selector_hash(value).to_vec(),
                literal: false,
            })),
            IrNodeKind::Register(reg) => {
                if self.visiting.contains(reg) {
                    return None;
                }
                let source = self.defs.get(reg)?.clone();
                self.visiting.push(reg.clone());
                let result = self.eval(&source);
                self.visiting.pop();
                result
            }
            IrNodeKind::Intrinsic {
                op,
                immediates,
                args,
                ..
            } => self.eval_intrinsic(*op, immediates, args),
            _ => None,
        }
    }

    fn eval_intrinsic(
        &mut self,
        op: AVMOp,
        immediates: &[IntrinsicImmediate],
        args: &[IrNode],
    ) -> Option<ConstVal> {
        match op {
            AVMOp::Itob if args.len() == 1 => {
                let value = self.eval_uint(&args[0])?;
                Some(ConstVal::Bytes(ConstBytes {
                    value: value.to_be_bytes().to_vec(),
                    literal: false,
                }))
            }
            AVMOp::Bzero if args.len() == 1 => {
                let length = usize::try_from(self.eval_uint(&args[0])?).ok()?;
                if length > MAX_FOLD_BYTES {
                    return None;
                }
                Some(ConstVal::Bytes(ConstBytes {
                    value: vec![0u8; length],
                    literal: false,
                }))
            }
            AVMOp::Concat if args.len() == 2 => {
                let lhs = self.eval_const_bytes(&args[0])?;
                let rhs = self.eval_const_bytes(&args[1])?;
                if lhs.value.len().saturating_add(rhs.value.len()) > MAX_FOLD_BYTES {
                    return None;
                }
                let mut value = lhs.value;
                value.extend_from_slice(&rhs.value);
                Some(ConstVal::Bytes(ConstBytes {
                    value,
                    literal: lhs.literal && rhs.literal,
                }))
            }
            op if is_hash_op(op) && args.len() == 1 => {
                let data = self.eval_bytes(&args[0])?;
                Some(ConstVal::Bytes(ConstBytes {
                    value: hash_digest(op, &data)?,
                    literal: true,
                }))
            }
            AVMOp::Extract if args.len() == 1 => {
                let base = self.eval_const_bytes(&args[0])?;
                let start = immediate_usize(immediates, 0)?;
                let len = immediate_usize(immediates, 1)?;
                let slice = if len == 0 {
                    if start > base.value.len() {
                        return None;
                    }
                    base.value[start..].to_vec()
                } else {
                    let end = start.checked_add(len)?;
                    if end > base.value.len() {
                        return None;
                    }
                    base.value[start..end].to_vec()
                };
                Some(ConstVal::Bytes(ConstBytes {
                    value: slice,
                    literal: base.literal,
                }))
            }
            AVMOp::Extract3 if args.len() == 3 => {
                let base = self.eval_const_bytes(&args[0])?;
                let start = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let len = usize::try_from(self.eval_uint(&args[2])?).ok()?;
                let end = start.checked_add(len)?;
                if end > base.value.len() {
                    return None;
                }
                Some(ConstVal::Bytes(ConstBytes {
                    value: base.value[start..end].to_vec(),
                    literal: base.literal,
                }))
            }
            AVMOp::Substring if args.len() == 1 => {
                let base = self.eval_const_bytes(&args[0])?;
                let start = immediate_usize(immediates, 0)?;
                let end = immediate_usize(immediates, 1)?;
                if start > end || end > base.value.len() {
                    return None;
                }
                Some(ConstVal::Bytes(ConstBytes {
                    value: base.value[start..end].to_vec(),
                    literal: base.literal,
                }))
            }
            AVMOp::Substring3 if args.len() == 3 => {
                let base = self.eval_const_bytes(&args[0])?;
                let start = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let end = usize::try_from(self.eval_uint(&args[2])?).ok()?;
                if start > end || end > base.value.len() {
                    return None;
                }
                Some(ConstVal::Bytes(ConstBytes {
                    value: base.value[start..end].to_vec(),
                    literal: base.literal,
                }))
            }
            AVMOp::Replace2 if args.len() == 2 => {
                let base = self.eval_const_bytes(&args[0])?;
                let replacement = self.eval_const_bytes(&args[1])?;
                let start = immediate_usize(immediates, 0)?;
                let end = start.checked_add(replacement.value.len())?;
                if end > base.value.len() {
                    return None;
                }
                let mut value = base.value;
                value[start..end].copy_from_slice(&replacement.value);
                Some(ConstVal::Bytes(ConstBytes {
                    value,
                    literal: base.literal && replacement.literal,
                }))
            }
            AVMOp::Replace3 if args.len() == 3 => {
                let base = self.eval_const_bytes(&args[0])?;
                let start = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let replacement = self.eval_const_bytes(&args[2])?;
                let end = start.checked_add(replacement.value.len())?;
                if end > base.value.len() {
                    return None;
                }
                let mut value = base.value;
                value[start..end].copy_from_slice(&replacement.value);
                Some(ConstVal::Bytes(ConstBytes {
                    value,
                    literal: base.literal && replacement.literal,
                }))
            }
            AVMOp::Len if args.len() == 1 => {
                let base = self.eval_const_bytes(&args[0])?;
                Some(ConstVal::Uint(base.value.len() as u64))
            }
            AVMOp::Getbyte if args.len() == 2 => {
                let base = self.eval_const_bytes(&args[0])?;
                let index = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let byte = *base.value.get(index)?;
                Some(ConstVal::Uint(u64::from(byte)))
            }
            AVMOp::Getbit if args.len() == 2 => {
                let index = self.eval_uint(&args[1])?;
                match self.eval(&args[0])? {
                    ConstVal::Uint(value) => {
                        if index >= 64 {
                            return None;
                        }
                        Some(ConstVal::Uint((value >> index) & 1))
                    }
                    ConstVal::Bytes(base) => {
                        let index = usize::try_from(index).ok()?;
                        if index >= base.value.len().saturating_mul(8) {
                            return None;
                        }
                        let bit = (base.value[index / 8] >> (7 - (index % 8))) & 1;
                        Some(ConstVal::Uint(u64::from(bit)))
                    }
                }
            }
            AVMOp::ExtractUint16 | AVMOp::ExtractUint32 | AVMOp::ExtractUint64
                if args.len() == 2 =>
            {
                let base = self.eval_const_bytes(&args[0])?;
                let offset = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let width = match op {
                    AVMOp::ExtractUint16 => 2usize,
                    AVMOp::ExtractUint32 => 4usize,
                    AVMOp::ExtractUint64 => 8usize,
                    _ => return None,
                };
                let end = offset.checked_add(width)?;
                if end > base.value.len() {
                    return None;
                }
                let mut value = 0u64;
                for &byte in &base.value[offset..end] {
                    value = (value << 8) | u64::from(byte);
                }
                Some(ConstVal::Uint(value))
            }
            AVMOp::Btoi if args.len() == 1 => {
                let base = self.eval_const_bytes(&args[0])?;
                if base.value.len() > 8 {
                    return None;
                }
                let mut value = 0u64;
                for &byte in &base.value {
                    value = (value << 8) | u64::from(byte);
                }
                Some(ConstVal::Uint(value))
            }
            AVMOp::Setbyte if args.len() == 3 => {
                let base = self.eval_const_bytes(&args[0])?;
                let index = usize::try_from(self.eval_uint(&args[1])?).ok()?;
                let byte = self.eval_uint(&args[2])?;
                if byte > 255 || index >= base.value.len() {
                    return None;
                }
                let mut value = base.value;
                value[index] = byte as u8;
                Some(ConstVal::Bytes(ConstBytes {
                    value,
                    literal: base.literal,
                }))
            }
            AVMOp::Setbit if args.len() == 3 => {
                let index = self.eval_uint(&args[1])?;
                let bit = self.eval_uint(&args[2])?;
                if bit > 1 {
                    return None;
                }
                match self.eval(&args[0])? {
                    ConstVal::Uint(value) => {
                        if index >= 64 {
                            return None;
                        }
                        let mask = 1u64 << index;
                        let result = if bit == 0 {
                            value & !mask
                        } else {
                            value | mask
                        };
                        Some(ConstVal::Uint(result))
                    }
                    ConstVal::Bytes(base) => {
                        let index = usize::try_from(index).ok()?;
                        if index >= base.value.len().saturating_mul(8) {
                            return None;
                        }
                        let mut value = base.value;
                        let byte_index = index / 8;
                        let bit_index = 7 - (index % 8);
                        let mask = 1u8 << bit_index;
                        if bit == 0 {
                            value[byte_index] &= !mask;
                        } else {
                            value[byte_index] |= mask;
                        }
                        Some(ConstVal::Bytes(ConstBytes {
                            value,
                            literal: base.literal,
                        }))
                    }
                }
            }
            AVMOp::Add if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs.checked_add(rhs)?))
            }
            AVMOp::Sub if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs.checked_sub(rhs)?))
            }
            AVMOp::Mul if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs.checked_mul(rhs)?))
            }
            AVMOp::DivFloor if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                if rhs == 0 {
                    return None;
                }
                Some(ConstVal::Uint(lhs / rhs))
            }
            AVMOp::Mod if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                if rhs == 0 {
                    return None;
                }
                Some(ConstVal::Uint(lhs % rhs))
            }
            AVMOp::Exp if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                if lhs == 0 && rhs == 0 {
                    return None;
                }
                let exponent = u32::try_from(rhs).ok()?;
                Some(ConstVal::Uint(lhs.checked_pow(exponent)?))
            }
            AVMOp::Shl | AVMOp::Shr if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let shift = self.eval_uint(&args[1])?;
                if shift >= 64 {
                    return None;
                }
                let result = if op == AVMOp::Shl {
                    lhs.wrapping_shl(shift as u32)
                } else {
                    lhs >> (shift as u32)
                };
                Some(ConstVal::Uint(result))
            }
            AVMOp::BitwiseAnd if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs & rhs))
            }
            AVMOp::BitwiseOr if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs | rhs))
            }
            AVMOp::BitwiseXor if args.len() == 2 => {
                let lhs = self.eval_uint(&args[0])?;
                let rhs = self.eval_uint(&args[1])?;
                Some(ConstVal::Uint(lhs ^ rhs))
            }
            AVMOp::BitwiseNot if args.len() == 1 => {
                let value = self.eval_uint(&args[0])?;
                Some(ConstVal::Uint(!value))
            }
            AVMOp::Bitlen if args.len() == 1 => match self.eval(&args[0])? {
                ConstVal::Uint(value) => Some(ConstVal::Uint(if value == 0 {
                    0
                } else {
                    64 - u64::from(value.leading_zeros())
                })),
                ConstVal::Bytes(base) => {
                    let Some(first_nonzero) = base.value.iter().position(|&b| b != 0) else {
                        return Some(ConstVal::Uint(0));
                    };
                    let first = base.value[first_nonzero];
                    let bits_in_first = 8 - u64::from(first.leading_zeros());
                    let remaining = (base.value.len() - first_nonzero - 1) as u64;
                    Some(ConstVal::Uint(remaining * 8 + bits_in_first))
                }
            },
            _ => None,
        }
    }
}

fn immediate_usize(immediates: &[IntrinsicImmediate], idx: usize) -> Option<usize> {
    let value = immediates.get(idx)?.as_int()?;
    usize::try_from(value).ok()
}

// ---------------------------------------------------------------------------
// Zero-dependency cryptographic hashes (FIPS 180-4 / Keccak)
// ---------------------------------------------------------------------------

const SHA256_IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = SHA256_IV;
    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

const SHA512_IV: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

const SHA512_256_IV: [u64; 8] = [
    0x2231_2194_fc2b_f72c,
    0x9f55_5fa3_c84c_64c2,
    0x2393_b86b_6f53_b151,
    0x9638_7719_5940_eabd,
    0x9628_3ee2_a88e_ffe3,
    0xbe5e_1e25_5386_3992,
    0x2b01_99fc_2c85_b8aa,
    0x0eb7_2ddc_81c5_2ca2,
];

const SHA512_K: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

fn sha512_core(iv: [u64; 8], data: &[u8]) -> [u64; 8] {
    let mut h = iv;
    let bit_len = (data.len() as u128) * 8;
    let mut padded = Vec::with_capacity(data.len() + 144);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 128) != 112 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<128>().0 {
        let mut w = [0u64; 80];
        for (i, chunk) in block.as_chunks::<8>().0.iter().enumerate() {
            w[i] = u64::from_be_bytes(*chunk);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA512_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    h
}

fn sha512(data: &[u8]) -> [u8; 64] {
    let h = sha512_core(SHA512_IV, data);
    let mut out = [0u8; 64];
    for (i, word) in h.iter().enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn sha512_256(data: &[u8]) -> [u8; 32] {
    let h = sha512_core(SHA512_256_IV, data);
    let mut out = [0u8; 32];
    for (i, word) in h[..4].iter().enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

const KECCAK_RC: [u64; 24] = [
    0x0000_0000_0000_0001,
    0x0000_0000_0000_8082,
    0x8000_0000_0000_808a,
    0x8000_0000_8000_8000,
    0x0000_0000_0000_808b,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8009,
    0x0000_0000_0000_008a,
    0x0000_0000_0000_0088,
    0x0000_0000_8000_8009,
    0x0000_0000_8000_000a,
    0x0000_0000_8000_808b,
    0x8000_0000_0000_008b,
    0x8000_0000_0000_8089,
    0x8000_0000_0000_8003,
    0x8000_0000_0000_8002,
    0x8000_0000_0000_0080,
    0x0000_0000_0000_800a,
    0x8000_0000_8000_000a,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8080,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8008,
];

const KECCAK_RHO: [u32; 24] = [
    1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
];

const KECCAK_PI: [usize; 24] = [
    10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
];

fn keccak_f1600(state: &mut [u64; 25]) {
    for &rc in &KECCAK_RC {
        let mut c = [0u64; 5];
        for x in 0..5 {
            c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
        }
        for x in 0..5 {
            let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            for y in 0..5 {
                state[x + 5 * y] ^= d;
            }
        }

        let mut current = state[1];
        for i in 0..24 {
            let j = KECCAK_PI[i];
            let tmp = state[j];
            state[j] = current.rotate_left(KECCAK_RHO[i]);
            current = tmp;
        }

        for y in (0..25).step_by(5) {
            let t = [
                state[y],
                state[y + 1],
                state[y + 2],
                state[y + 3],
                state[y + 4],
            ];
            for x in 0..5 {
                state[y + x] = t[x] ^ ((!t[(x + 1) % 5]) & t[(x + 2) % 5]);
            }
        }

        state[0] ^= rc;
    }
}

fn keccak_sponge_256(data: &[u8], domain_sep: u8) -> [u8; 32] {
    const RATE: usize = 136;
    let mut state = [0u64; 25];
    let mut block = [0u8; RATE];

    let mut offset = 0;
    while data.len() - offset >= RATE {
        for (i, chunk) in data[offset..offset + RATE]
            .as_chunks::<8>()
            .0
            .iter()
            .enumerate()
        {
            state[i] ^= u64::from_le_bytes(*chunk);
        }
        keccak_f1600(&mut state);
        offset += RATE;
    }

    let rem = data.len() - offset;
    block[..rem].copy_from_slice(&data[offset..]);
    block[rem] = domain_sep;
    block[RATE - 1] |= 0x80;
    for (i, chunk) in block.as_chunks::<8>().0.iter().enumerate() {
        state[i] ^= u64::from_le_bytes(*chunk);
    }
    keccak_f1600(&mut state);

    let mut out = [0u8; 32];
    for (i, word) in state[..4].iter().enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&word.to_le_bytes());
    }
    out
}

fn sha3_256(data: &[u8]) -> [u8; 32] {
    keccak_sponge_256(data, 0x06)
}

fn keccak256(data: &[u8]) -> [u8; 32] {
    keccak_sponge_256(data, 0x01)
}

#[cfg(test)]
mod tests {
    use super::*;
    use puya_common::{ProgramKind, PuyaOptions, SourceAnnotations};
    use puya_ir::avm_ops::RunMode;
    use puya_ir::context::IrCompileContext;
    use puya_ir::validation::validate_program;
    use puya_ir::{SlotAllocation, SlotAllocationStrategy};

    fn reg_node(reg: &Register) -> IrNode {
        IrNode::new(None, IrNodeKind::Register(reg.clone()))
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

    fn intrinsic(op: AVMOp, args: Vec<IrNode>, returns: Option<Vec<IrType>>) -> IrNode {
        IrNode::intrinsic(None, op, Vec::new(), args, None, returns)
    }

    fn make_program(main: Subroutine, subroutines: Vec<Subroutine>) -> Program {
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines,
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
        let mut ctx = IrCompileContext::new(
            PuyaOptions {
                optimization_level: 2,
                ..Default::default()
            },
            SourceAnnotations::new(),
        );
        validate_program(&mut ctx, program, RunMode::App).expect("program should validate");
    }

    fn simple_arithmetic_sub(
        id: &str,
        short_name: &str,
        param_name: &str,
        inline: Option<bool>,
    ) -> Subroutine {
        let uint64 = IrType::uint64();
        let param = Register::new(param_name, 0, uint64.clone(), None);
        let tmp = Register::new(format!("{param_name}_plus_one"), 0, uint64.clone(), None);
        let block = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![assign(
                &tmp,
                intrinsic(
                    AVMOp::Add,
                    vec![reg_node(&param), uint_const(1, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            )],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![reg_node(&tmp)],
                },
            )),
        };
        Subroutine::new(
            id,
            short_name,
            None,
            vec![param],
            vec![uint64],
            vec![block],
            inline,
        )
    }

    fn main_calling(ids: &[&str]) -> Subroutine {
        let uint64 = IrType::uint64();
        let mut ops = Vec::new();
        let mut last: Option<Register> = None;
        for (idx, id) in ids.iter().enumerate() {
            let result = Register::new(format!("call_result_{idx}"), 0, uint64.clone(), None);
            ops.push(assign(
                &result,
                IrNode::invoke(
                    None,
                    *id,
                    1,
                    1,
                    vec![uint64.clone()],
                    vec![uint_const(idx as u64 + 10, uint64.clone())],
                ),
            ));
            last = Some(result);
        }
        let result = match last {
            Some(reg) => vec![reg_node(&reg)],
            None => vec![uint_const(0, uint64.clone())],
        };
        let block = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops,
            terminator: Some(IrNode::new(None, IrNodeKind::SubroutineReturn { result })),
        };
        Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            vec![block],
            Some(false),
        )
    }

    fn recursive_sub(id: &str, param_name: &str, base_id: usize, rec_id: usize) -> Subroutine {
        let uint64 = IrType::uint64();
        let bool_t = IrType::bool_();
        let param = Register::new(param_name, 0, uint64.clone(), None);
        let is_zero = Register::new(format!("{param_name}_is_zero"), 0, bool_t.clone(), None);
        let next = Register::new(format!("{param_name}_next"), 0, uint64.clone(), None);
        let call_result = Register::new(format!("{param_name}_call"), 0, uint64.clone(), None);

        let entry_id = 0usize;
        let entry = BasicBlock {
            id: entry_id,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![assign(
                &is_zero,
                intrinsic(
                    AVMOp::Eq,
                    vec![reg_node(&param), uint_const(0, uint64.clone())],
                    Some(vec![bool_t]),
                ),
            )],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::ConditionalBranch {
                    condition: Box::new(reg_node(&is_zero)),
                    non_zero: base_id,
                    zero: rec_id,
                },
            )),
        };
        let base = BasicBlock {
            id: base_id,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![entry_id],
            phis: vec![],
            ops: vec![],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![uint_const(1, uint64.clone())],
                },
            )),
        };
        let rec = BasicBlock {
            id: rec_id,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![entry_id],
            phis: vec![],
            ops: vec![
                assign(
                    &next,
                    intrinsic(
                        AVMOp::Sub,
                        vec![reg_node(&param), uint_const(1, uint64.clone())],
                        Some(vec![uint64.clone()]),
                    ),
                ),
                assign(
                    &call_result,
                    IrNode::invoke(None, id, 1, 1, vec![uint64.clone()], vec![reg_node(&next)]),
                ),
            ],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![reg_node(&call_result)],
                },
            )),
        };
        Subroutine::new(
            id,
            id,
            None,
            vec![param],
            vec![uint64],
            vec![entry, base, rec],
            Some(false),
        )
    }

    #[test]
    fn matches_known_hash_vectors() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(&sha256(b"Hello World")),
            "a591a6d40bf420404a011733cfb7b190d62c65bf0bcda32b57b277d9ad9f146e"
        );
        assert_eq!(
            hex(&sha3_256(b"Hello World")),
            "e167f68d6563d75bb25f3aa49c29ef612d41352dc00606de7cbd630bb2665f51"
        );
        assert_eq!(
            hex(&sha512_256(b"Hello World")),
            "ff20018851481c25bfc2e5d0c1e1fa57dac2a237a1a96192f99a10da47aa5442"
        );
        assert_eq!(
            hex(&keccak256(b"Hello World")),
            "592fa743889fc7f92ac2a37bb1f5ba1daf2a5c84741ca0e0061d243a2e6707ba"
        );
        assert_eq!(
            hex(&sha512(b"")),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
             47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
    }

    #[test]
    fn folds_identical_monomorph_like_subroutines() {
        let sub_a = simple_arithmetic_sub("mono_app", "helper_app", "app_value", None);
        let sub_b = simple_arithmetic_sub("mono_asset", "helper_asset", "asset_value", None);
        let mut program = make_program(
            main_calling(&["mono_app", "mono_asset"]),
            vec![sub_a, sub_b],
        );
        validate(&program);

        let folded = fold_identical_subroutines(&mut program);
        assert_eq!(folded, 1);
        assert_eq!(program.subroutines.len(), 1);
        assert_eq!(program.subroutines[0].id, "mono_app");
        assert_eq!(program.subroutines[0].inline, None);

        // Both invocations in main point at the canonical survivor.
        let invoke_targets: Vec<&str> = program.main.body[0]
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                IrNodeKind::Assignment { source, .. } => match &source.kind {
                    IrNodeKind::InvokeSubroutine { target_id, .. } => Some(target_id.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(invoke_targets, vec!["mono_app", "mono_app"]);
        validate(&program);

        // Subsequent runs are a no-op and deterministic.
        assert_eq!(fold_identical_subroutines(&mut program), 0);
        assert_eq!(program.subroutines[0].id, "mono_app");
    }

    #[test]
    fn icf_preserves_no_inline_semantics() {
        let no_inline_a = simple_arithmetic_sub("noinline_a", "noinline_a", "first", Some(false));
        let no_inline_b = simple_arithmetic_sub("noinline_b", "noinline_b", "second", Some(false));
        let inlineable = simple_arithmetic_sub("inlineable", "inlineable", "third", None);
        let mut program = make_program(
            main_calling(&["noinline_a", "noinline_b", "inlineable"]),
            vec![no_inline_a, no_inline_b, inlineable],
        );
        validate(&program);

        let folded = fold_identical_subroutines(&mut program);
        assert_eq!(folded, 1);
        assert_eq!(program.subroutines.len(), 2);
        let noinline = program
            .find_subroutine("noinline_a")
            .expect("noinline survivor must remain");
        assert_eq!(noinline.inline, Some(false));
        assert!(program.find_subroutine("inlineable").is_some());
        assert!(program.find_subroutine("noinline_b").is_none());
        validate(&program);
    }

    #[test]
    fn folds_identical_recursive_subroutines_with_distinct_block_ids() {
        let rec_a = recursive_sub("rec_a", "n_a", 1, 2);
        let rec_b = recursive_sub("rec_b", "n_b", 11, 12);
        let mut program = make_program(main_calling(&["rec_a", "rec_b"]), vec![rec_a, rec_b]);
        validate(&program);

        let folded = fold_identical_subroutines(&mut program);
        assert_eq!(folded, 1);
        assert_eq!(program.subroutines.len(), 1);
        assert_eq!(program.subroutines[0].id, "rec_a");
        // Self calls inside the survivor are untouched; main's call to rec_b was rewritten.
        let main_target = program.main.body[0]
            .ops
            .iter()
            .find_map(|op| match &op.kind {
                IrNodeKind::Assignment { source, .. } => match &source.kind {
                    IrNodeKind::InvokeSubroutine { target_id, .. }
                        if target_id.starts_with("rec") =>
                    {
                        Some(target_id.clone())
                    }
                    _ => None,
                },
                _ => None,
            });
        assert_eq!(main_target.as_deref(), Some("rec_a"));
        validate(&program);
    }

    #[test]
    fn does_not_fold_different_bodies() {
        let uint64 = IrType::uint64();
        let sub_a = simple_arithmetic_sub("a", "a", "a_param", None);
        let mut params = vec![Register::new("b_param", 0, uint64.clone(), None)];
        let tmp = Register::new("b_tmp", 0, uint64.clone(), None);
        let sub_b = Subroutine::new(
            "b",
            "b",
            None,
            vec![params.remove(0)],
            vec![uint64.clone()],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![assign(
                    &tmp,
                    intrinsic(
                        AVMOp::Sub,
                        vec![
                            reg_node(&Register::new("b_param", 0, uint64.clone(), None)),
                            uint_const(1, uint64.clone()),
                        ],
                        Some(vec![uint64.clone()]),
                    ),
                )],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&tmp)],
                    },
                )),
            }],
            Some(false),
        );
        let mut program = make_program(main_calling(&["a", "b"]), vec![sub_a, sub_b]);
        assert_eq!(fold_identical_subroutines(&mut program), 0);
        assert_eq!(program.subroutines.len(), 2);
    }

    fn crypto_program(ops: Vec<IrNode>, result: Vec<Register>) -> Program {
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![IrType::bytes()],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops,
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: result.iter().map(reg_node).collect(),
                    },
                )),
            }],
            Some(false),
        );
        make_program(main, vec![])
    }

    #[test]
    fn folds_all_materialized_hash_intrinsics_to_bytes_constants() {
        let hash_type = IrType::sized_bytes(32);
        let const_reg = Register::new("msg", 0, IrType::bytes(), None);
        let ops = vec![assign(&const_reg, bytes_const(b"Hello World"))];
        let mut ops = ops;
        let ops_to_test = [
            (AVMOp::Sha256, "sha256"),
            (AVMOp::Sha512256, "sha512_256"),
            (AVMOp::Sha3256, "sha3_256"),
            (AVMOp::Keccak256, "keccak256"),
        ];
        let mut results = Vec::new();
        for (idx, (op, name)) in ops_to_test.iter().enumerate() {
            let target = Register::new(format!("hash_{name}"), 0, hash_type.clone(), None);
            ops.push(assign(
                &target,
                intrinsic(
                    *op,
                    vec![reg_node(&const_reg)],
                    Some(vec![hash_type.clone()]),
                ),
            ));
            results.push((idx, target));
        }

        let final_reg = results.last().map(|(_, reg)| reg.clone()).unwrap();
        let mut program = crypto_program(ops, vec![final_reg]);
        validate(&program);
        fold_crypto_intrinsics(&mut program);

        let expected = [
            sha256(b"Hello World").to_vec(),
            sha512_256(b"Hello World").to_vec(),
            sha3_256(b"Hello World").to_vec(),
            keccak256(b"Hello World").to_vec(),
        ];
        for (idx, target) in results {
            let assignment = program.main.body[0]
                .ops
                .iter()
                .find_map(|op| match &op.kind {
                    IrNodeKind::Assignment { targets, source }
                        if targets == std::slice::from_ref(&target) =>
                    {
                        Some(source.as_ref())
                    }
                    _ => None,
                })
                .expect("hash assignment must exist");
            match &assignment.kind {
                IrNodeKind::BytesConstant { value, ir_type, .. } => {
                    assert_eq!(value, &expected[idx]);
                    assert_eq!(*ir_type, IrType::bytes());
                }
                other => panic!("expected BytesConstant, got {other:?}"),
            }
            assert_eq!(assignment.value_types, vec![IrType::bytes()]);
        }
        validate(&program);
    }

    #[test]
    fn folds_hash_of_itob_bzero_and_literal_concat_without_expanding_origins() {
        let uint64 = IrType::uint64();
        let hash_type = IrType::sized_bytes(32);
        let value_reg = Register::new("n", 0, uint64.clone(), None);
        let itob_reg = Register::new("itob_result", 0, IrType::sized_bytes(8), None);
        let bzero_len = Register::new("zero_len", 0, uint64.clone(), None);
        let bzero_reg = Register::new("bzero_result", 0, IrType::bytes(), None);
        let concat_reg = Register::new("concat_result", 0, IrType::bytes(), None);
        let hash_reg = Register::new("hash_result", 0, hash_type.clone(), None);

        let ops = vec![
            assign(
                &value_reg,
                uint_const(0x0102_0304_0506_0708, uint64.clone()),
            ),
            assign(
                &itob_reg,
                intrinsic(
                    AVMOp::Itob,
                    vec![reg_node(&value_reg)],
                    Some(vec![IrType::sized_bytes(8)]),
                ),
            ),
            assign(&bzero_len, uint_const(2, uint64.clone())),
            assign(
                &bzero_reg,
                intrinsic(
                    AVMOp::Bzero,
                    vec![reg_node(&bzero_len)],
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &concat_reg,
                intrinsic(
                    AVMOp::Concat,
                    vec![reg_node(&itob_reg), reg_node(&bzero_reg)],
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &hash_reg,
                intrinsic(
                    AVMOp::Sha256,
                    vec![reg_node(&concat_reg)],
                    Some(vec![hash_type]),
                ),
            ),
        ];
        let mut program = crypto_program(ops, vec![hash_reg.clone()]);
        validate(&program);
        fold_crypto_intrinsics(&mut program);

        let mut input = 0x0102_0304_0506_0708u64.to_be_bytes().to_vec();
        input.extend_from_slice(&[0u8; 2]);
        let expected = sha256(&input).to_vec();

        let hash_op = program.main.body[0]
            .ops
            .iter()
            .find_map(|op| match &op.kind {
                IrNodeKind::Assignment { targets, source }
                    if *targets == vec![hash_reg.clone()] =>
                {
                    Some(source.as_ref())
                }
                _ => None,
            })
            .expect("hash assignment");
        match &hash_op.kind {
            IrNodeKind::BytesConstant { value, .. } => assert_eq!(value, &expected),
            other => panic!("expected folded hash constant, got {other:?}"),
        }

        // Itob/BZero/Concat origins must remain unexpanded.
        for (target, expected_op) in [
            (&itob_reg, AVMOp::Itob),
            (&bzero_reg, AVMOp::Bzero),
            (&concat_reg, AVMOp::Concat),
        ] {
            let source = program.main.body[0]
                .ops
                .iter()
                .find_map(|op| match &op.kind {
                    IrNodeKind::Assignment { targets, source }
                        if *targets == vec![target.clone()] =>
                    {
                        Some(source.as_ref())
                    }
                    _ => None,
                })
                .expect("origin assignment");
            match &source.kind {
                IrNodeKind::Intrinsic { op, .. } => assert_eq!(*op, expected_op),
                other => panic!("origin was rewritten: {other:?}"),
            }
        }
    }

    #[test]
    fn leaves_standalone_sha512_but_folds_comparisons() {
        let msg = b"Hello World";
        let digest = sha512(msg).to_vec();
        let const_reg = Register::new("msg", 0, IrType::bytes(), None);
        let sha512_type = IrType::sized_bytes(64);
        let sha512_reg = Register::new("sha512_result", 0, sha512_type.clone(), None);
        let cmp_eq = Register::new("cmp_eq", 0, IrType::bool_(), None);
        let cmp_bad = Register::new("cmp_bad", 0, IrType::bool_(), None);

        let mut wrong_digest = digest.clone();
        wrong_digest[0] ^= 0xff;

        let ops = vec![
            assign(&const_reg, bytes_const(msg)),
            assign(
                &sha512_reg,
                intrinsic(
                    AVMOp::Sha512,
                    vec![reg_node(&const_reg)],
                    Some(vec![sha512_type]),
                ),
            ),
            assign(
                &cmp_eq,
                intrinsic(
                    AVMOp::EqBytes,
                    vec![reg_node(&sha512_reg), bytes_const(&digest)],
                    Some(vec![IrType::bool_()]),
                ),
            ),
            assign(
                &cmp_bad,
                intrinsic(
                    AVMOp::EqBytes,
                    vec![reg_node(&sha512_reg), bytes_const(&wrong_digest)],
                    Some(vec![IrType::bool_()]),
                ),
            ),
        ];
        let mut program = crypto_program(ops, vec![cmp_eq.clone()]);
        validate(&program);
        fold_crypto_intrinsics(&mut program);

        let source_of = |program: &Program, target: &Register| -> Option<IrNode> {
            program.main.body[0]
                .ops
                .iter()
                .find_map(|op| match &op.kind {
                    IrNodeKind::Assignment { targets, source }
                        if *targets == vec![target.clone()] =>
                    {
                        Some((**source).clone())
                    }
                    _ => None,
                })
        };

        let sha512_source = source_of(&program, &sha512_reg).expect("sha512 assignment");
        assert!(matches!(
            sha512_source.kind,
            IrNodeKind::Intrinsic {
                op: AVMOp::Sha512,
                ..
            }
        ));

        for (target, expected) in [(&cmp_eq, 1u64), (&cmp_bad, 0u64)] {
            let source = source_of(&program, target).expect("comparison assignment");
            match &source.kind {
                IrNodeKind::UInt64Constant {
                    value,
                    teal_alias: _,
                    ir_type,
                } => {
                    assert_eq!(*value, expected);
                    assert_eq!(*ir_type, IrType::bool_());
                }
                other => panic!("expected folded comparison, got {other:?}"),
            }
        }
        validate(&program);
    }

    #[test]
    fn run_gap_passes_combines_crypto_fold_and_icf() {
        let hash_type = IrType::sized_bytes(32);
        let make_hash_sub = |id: &str| -> Subroutine {
            let msg = Register::new(format!("{id}_msg"), 0, IrType::bytes(), None);
            let digest = Register::new(format!("{id}_digest"), 0, hash_type.clone(), None);
            Subroutine::new(
                id,
                id,
                None,
                vec![],
                vec![hash_type.clone()],
                vec![BasicBlock {
                    id: 0,
                    label: None,
                    comment: None,
                    source_location: None,
                    predecessors: vec![],
                    phis: vec![],
                    ops: vec![
                        assign(&msg, bytes_const(b"Hello World")),
                        assign(
                            &digest,
                            intrinsic(
                                AVMOp::Sha256,
                                vec![reg_node(&msg)],
                                Some(vec![hash_type.clone()]),
                            ),
                        ),
                    ],
                    terminator: Some(IrNode::new(
                        None,
                        IrNodeKind::SubroutineReturn {
                            result: vec![reg_node(&digest)],
                        },
                    )),
                }],
                None,
            )
        };
        let sub_a = make_hash_sub("hash_a");
        let sub_b = make_hash_sub("hash_b");
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![hash_type.clone()],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![assign(
                    &Register::new("res", 0, hash_type.clone(), None),
                    IrNode::invoke(None, "hash_b", 0, 1, vec![hash_type.clone()], vec![]),
                )],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&Register::new("res", 0, hash_type.clone(), None))],
                    },
                )),
            }],
            Some(false),
        );
        let mut program = make_program(main, vec![sub_a, sub_b]);
        run_gap_passes(&mut program);
        assert_eq!(program.subroutines.len(), 1);
        assert_eq!(program.subroutines[0].id, "hash_a");
        let digest_source = program.subroutines[0].body[0]
            .ops
            .iter()
            .rev()
            .find_map(|op| match &op.kind {
                IrNodeKind::Assignment { source, .. } => match &source.kind {
                    IrNodeKind::BytesConstant { value, .. } => Some(value.clone()),
                    _ => None,
                },
                _ => None,
            })
            .expect("hash result folded");
        assert_eq!(digest_source, sha256(b"Hello World").to_vec());
        validate(&program);
    }

    #[test]
    fn handles_malformed_ir_without_panicking() {
        let empty_sub = Subroutine::new("empty", "empty", None, vec![], vec![], vec![], None);
        let mut cyclic_blocks = vec![BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![assign(
                &Register::new("cycle", 0, IrType::bytes(), None),
                reg_node(&Register::new("cycle", 0, IrType::bytes(), None)),
            )],
            terminator: None,
        }];
        // Malformed unknown block target and missing definitions.
        let unknown_target = BasicBlock {
            id: 7,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![assign(
                &Register::new("h", 0, IrType::bytes(), None),
                intrinsic(
                    AVMOp::Sha256,
                    vec![reg_node(&Register::new(
                        "missing",
                        0,
                        IrType::bytes(),
                        None,
                    ))],
                    Some(vec![IrType::sized_bytes(32)]),
                ),
            )],
            terminator: Some(IrNode::new(None, IrNodeKind::Goto { target: 999 })),
        };
        cyclic_blocks.push(unknown_target);
        let cyclic_sub = Subroutine::new(
            "cyclic",
            "cyclic",
            None,
            vec![],
            vec![],
            cyclic_blocks,
            Some(false),
        );
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn { result: vec![] },
                )),
            }],
            Some(false),
        );
        let mut program = make_program(main, vec![empty_sub.clone(), cyclic_sub, empty_sub]);
        // Must not panic on empty bodies, cycles, missing definitions, or unknown targets.
        let _ = fold_identical_subroutines(&mut program);
        fold_crypto_intrinsics(&mut program);
        run_gap_passes(&mut program);
    }

    fn source_of<'a>(program: &'a Program, target: &Register) -> &'a IrNode {
        program.main.body[0]
            .ops
            .iter()
            .find_map(|op| match &op.kind {
                IrNodeKind::Assignment { targets, source } if *targets == vec![target.clone()] => {
                    Some(source.as_ref())
                }
                _ => None,
            })
            .expect("assignment exists")
    }

    #[test]
    fn rewrites_zero_byte_constants_to_bzero_and_preserves_key_constants() {
        let zero_large = Register::new("zero_large", 0, IrType::bytes(), None);
        let zero_small = Register::new("zero_small", 0, IrType::bytes(), None);
        let nonzero = Register::new("nonzero", 0, IrType::bytes(), None);
        let empty = Register::new("empty", 0, IrType::bytes(), None);
        let key = Register::new("key", 0, IrType::bytes(), None);
        let value = Register::new("value", 0, IrType::bytes(), None);
        let ops = vec![
            assign(&zero_large, bytes_const(&[0u8; 300])),
            assign(&zero_small, bytes_const(&[0, 0, 0, 0])),
            assign(&nonzero, bytes_const(&[0, 1, 0, 0])),
            assign(&empty, bytes_const(&[])),
            assign(&key, bytes_const(&[0u8; 8])),
            assign(&value, bytes_const(&[0u8; 128])),
            IrNode::new(
                None,
                IrNodeKind::BoxWrite {
                    key: Box::new(reg_node(&key)),
                    value: Box::new(reg_node(&value)),
                    delete_first: false,
                },
            ),
        ];
        let mut program = crypto_program(ops, vec![]);
        rewrite_zero_constants_to_bzero(&mut program);
        validate(&program);

        for (target, expected_len) in [(&zero_large, 300u64), (&zero_small, 4)] {
            let source = source_of(&program, target);
            match &source.kind {
                IrNodeKind::Intrinsic {
                    op: AVMOp::Bzero,
                    args,
                    ..
                } => {
                    assert_eq!(args.len(), 1);
                    match &args[0].kind {
                        IrNodeKind::UInt64Constant { value, .. } => {
                            assert_eq!(*value, expected_len)
                        }
                        other => panic!("expected uint constant length, got {other:?}"),
                    }
                }
                other => panic!("expected Bzero for zero bytes, got {other:?}"),
            }
        }
        for target in [&nonzero, &empty, &key] {
            let source = source_of(&program, target);
            assert!(
                matches!(source.kind, IrNodeKind::BytesConstant { .. }),
                "constant should not be rewritten: {source:?}"
            );
        }
        let value_source = source_of(&program, &value);
        assert!(matches!(
            value_source.kind,
            IrNodeKind::Intrinsic {
                op: AVMOp::Bzero,
                ..
            }
        ));
    }

    #[test]
    fn folds_constant_byte_slicing_replacement_and_comparisons() {
        let base = Register::new("base", 0, IrType::bytes(), None);
        let extracted = Register::new("extracted", 0, IrType::bytes(), None);
        let tail = Register::new("tail", 0, IrType::bytes(), None);
        let replaced = Register::new("replaced", 0, IrType::bytes(), None);
        let cmp = Register::new("cmp", 0, IrType::bool_(), None);
        let ops = vec![
            assign(&base, bytes_const(&[1, 2, 3, 4])),
            assign(
                &extracted,
                intrinsic(
                    AVMOp::Extract3,
                    vec![
                        reg_node(&base),
                        uint_const(1, IrType::uint64()),
                        uint_const(2, IrType::uint64()),
                    ],
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &tail,
                IrNode::intrinsic(
                    None,
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(1), IntrinsicImmediate::Int(0)],
                    vec![reg_node(&base)],
                    None,
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &replaced,
                intrinsic(
                    AVMOp::Replace3,
                    vec![
                        reg_node(&base),
                        uint_const(1, IrType::uint64()),
                        bytes_const(&[9, 8]),
                    ],
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &cmp,
                intrinsic(
                    AVMOp::Eq,
                    vec![reg_node(&extracted), bytes_const(&[2, 3])],
                    Some(vec![IrType::bool_()]),
                ),
            ),
        ];
        let mut program = crypto_program(ops, vec![cmp.clone()]);
        validate(&program);
        fold_crypto_intrinsics(&mut program);
        validate(&program);

        for (target, expected) in [
            (&extracted, vec![2, 3]),
            (&tail, vec![2, 3, 4]),
            (&replaced, vec![1, 9, 8, 4]),
        ] {
            match &source_of(&program, target).kind {
                IrNodeKind::BytesConstant { value, .. } => assert_eq!(value, &expected),
                other => panic!("expected folded BytesConstant, got {other:?}"),
            }
        }
        match &source_of(&program, &cmp).kind {
            IrNodeKind::UInt64Constant { value, .. } => assert_eq!(*value, 1),
            other => panic!("expected folded comparison, got {other:?}"),
        }
    }

    #[test]
    fn folds_uint_byte_ops_on_bzero_origins_without_materializing_bytes() {
        let uint64 = IrType::uint64();
        let len_reg = Register::new("len", 0, uint64.clone(), None);
        let bzero_reg = Register::new("bzero_result", 0, IrType::bytes(), None);
        let getbyte_reg = Register::new("getbyte_result", 0, uint64.clone(), None);
        let itob_reg = Register::new("itob_result", 0, IrType::sized_bytes(8), None);
        let extract_reg = Register::new("extract_result", 0, uint64.clone(), None);
        let concat_reg = Register::new("concat_result", 0, IrType::bytes(), None);
        let ops = vec![
            assign(&len_reg, uint_const(8, uint64.clone())),
            assign(
                &bzero_reg,
                intrinsic(
                    AVMOp::Bzero,
                    vec![reg_node(&len_reg)],
                    Some(vec![IrType::bytes()]),
                ),
            ),
            assign(
                &getbyte_reg,
                intrinsic(
                    AVMOp::Getbyte,
                    vec![reg_node(&bzero_reg), uint_const(3, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &itob_reg,
                intrinsic(
                    AVMOp::Itob,
                    vec![uint_const(0x0102_0304, uint64.clone())],
                    Some(vec![IrType::sized_bytes(8)]),
                ),
            ),
            assign(
                &extract_reg,
                intrinsic(
                    AVMOp::ExtractUint32,
                    vec![reg_node(&itob_reg), uint_const(4, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            // Non-literal origins must stay as a Concat node, not be expanded.
            assign(
                &concat_reg,
                intrinsic(
                    AVMOp::Concat,
                    vec![reg_node(&itob_reg), reg_node(&bzero_reg)],
                    Some(vec![IrType::bytes()]),
                ),
            ),
        ];
        let mut program = crypto_program(ops, vec![getbyte_reg.clone(), extract_reg.clone()]);
        validate(&program);
        fold_crypto_intrinsics(&mut program);
        validate(&program);

        for (target, expected) in [(&getbyte_reg, 0u64), (&extract_reg, 0x0102_0304u64)] {
            match &source_of(&program, target).kind {
                IrNodeKind::UInt64Constant { value, .. } => assert_eq!(*value, expected),
                other => panic!("expected folded uint constant, got {other:?}"),
            }
        }
        match &source_of(&program, &concat_reg).kind {
            IrNodeKind::Intrinsic {
                op: AVMOp::Concat, ..
            } => {}
            other => panic!("expected preserved Concat origin, got {other:?}"),
        }
    }

    #[test]
    fn does_not_fold_non_unique_register_definitions() {
        let reg = Register::new("reassigned", 0, IrType::bytes(), None);
        let hash_reg = Register::new("hash", 0, IrType::sized_bytes(32), None);
        let hash_type = IrType::sized_bytes(32);
        let ops = vec![
            assign(&reg, bytes_const(b"first")),
            assign(&reg, bytes_const(b"second")),
            assign(
                &hash_reg,
                intrinsic(
                    AVMOp::Sha256,
                    vec![reg_node(&reg)],
                    Some(vec![hash_type.clone()]),
                ),
            ),
        ];
        let mut program = crypto_program(ops, vec![hash_reg.clone()]);
        fold_crypto_intrinsics(&mut program);
        let hash_source = source_of(&program, &hash_reg);
        assert!(
            matches!(
                hash_source.kind,
                IrNodeKind::Intrinsic {
                    op: AVMOp::Sha256,
                    ..
                }
            ),
            "ambiguous register definitions must not be constant-folded"
        );
    }

    #[test]
    fn folds_equality_dispatch_chain_into_switch_match() {
        let bytes_t = IrType::bytes();
        let uint64 = IrType::uint64();
        let bool_t = IrType::bool_();
        let sel = Register::new("sel", 0, bytes_t.clone(), None);
        let c0 = Register::new("c0", 0, bytes_t.clone(), None);
        let c1 = Register::new("c1", 0, bytes_t.clone(), None);
        let cmp0 = Register::new("cmp0", 0, bool_t.clone(), None);
        let cmp1 = Register::new("cmp1", 0, bool_t.clone(), None);

        let block = |id: usize, preds: Vec<usize>, ops: Vec<IrNode>, term: IrNode| BasicBlock {
            id,
            label: None,
            comment: None,
            source_location: None,
            predecessors: preds,
            phis: vec![],
            ops,
            terminator: Some(term),
        };
        let dispatch = Subroutine::new(
            "dispatch",
            "dispatch",
            None,
            vec![sel.clone()],
            vec![uint64.clone()],
            vec![
                block(
                    0,
                    vec![],
                    vec![],
                    IrNode::new(None, IrNodeKind::Goto { target: 1 }),
                ),
                block(
                    1,
                    vec![0],
                    vec![assign(&c0, bytes_const(&[1, 2, 3, 4]))],
                    IrNode::new(None, IrNodeKind::Goto { target: 2 }),
                ),
                block(
                    2,
                    vec![1],
                    vec![assign(
                        &cmp0,
                        intrinsic(
                            AVMOp::EqBytes,
                            vec![reg_node(&sel), reg_node(&c0)],
                            Some(vec![bool_t.clone()]),
                        ),
                    )],
                    IrNode::new(None, IrNodeKind::Goto { target: 3 }),
                ),
                block(
                    3,
                    vec![2],
                    vec![],
                    IrNode::new(
                        None,
                        IrNodeKind::ConditionalBranch {
                            condition: Box::new(reg_node(&cmp0)),
                            non_zero: 4,
                            zero: 5,
                        },
                    ),
                ),
                block(
                    4,
                    vec![3],
                    vec![],
                    IrNode::new(
                        None,
                        IrNodeKind::SubroutineReturn {
                            result: vec![uint_const(1, uint64.clone())],
                        },
                    ),
                ),
                block(
                    5,
                    vec![3],
                    vec![assign(&c1, bytes_const(&[5, 6, 7, 8]))],
                    IrNode::new(None, IrNodeKind::Goto { target: 6 }),
                ),
                block(
                    6,
                    vec![5],
                    vec![assign(
                        &cmp1,
                        intrinsic(
                            AVMOp::EqBytes,
                            vec![reg_node(&sel), reg_node(&c1)],
                            Some(vec![bool_t.clone()]),
                        ),
                    )],
                    IrNode::new(None, IrNodeKind::Goto { target: 7 }),
                ),
                block(
                    7,
                    vec![6],
                    vec![],
                    IrNode::new(
                        None,
                        IrNodeKind::ConditionalBranch {
                            condition: Box::new(reg_node(&cmp1)),
                            non_zero: 8,
                            zero: 9,
                        },
                    ),
                ),
                block(
                    8,
                    vec![7],
                    vec![],
                    IrNode::new(
                        None,
                        IrNodeKind::SubroutineReturn {
                            result: vec![uint_const(2, uint64.clone())],
                        },
                    ),
                ),
                block(
                    9,
                    vec![7],
                    vec![],
                    IrNode::new(
                        None,
                        IrNodeKind::SubroutineReturn {
                            result: vec![uint_const(0, uint64.clone())],
                        },
                    ),
                ),
            ],
            Some(false),
        );
        let main_result = Register::new("main_result", 0, uint64.clone(), None);
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64.clone()],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![assign(
                    &main_result,
                    IrNode::invoke(
                        None,
                        "dispatch",
                        1,
                        1,
                        vec![uint64.clone()],
                        vec![bytes_const(&[1, 2, 3, 4])],
                    ),
                )],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn {
                        result: vec![reg_node(&main_result)],
                    },
                )),
            }],
            Some(false),
        );
        let mut program = make_program(main, vec![dispatch]);
        validate(&program);
        let folded = fold_eq_chains_to_match(&mut program);
        assert_eq!(folded, 2);
        validate(&program);

        let dispatch = program.find_subroutine("dispatch").expect("dispatch");
        let ids: Vec<usize> = dispatch.body.iter().map(|b| b.id).collect();
        assert_eq!(ids, vec![0, 1, 4, 8, 9]);
        let head = dispatch
            .body
            .iter()
            .find(|b| b.id == 1)
            .expect("head block");
        assert!(head.ops.is_empty());
        match &head.terminator.as_ref().expect("terminator").kind {
            IrNodeKind::Switch {
                value,
                cases,
                default,
            } => {
                assert!(matches!(
                    &value.kind,
                    IrNodeKind::Register(reg) if *reg == sel
                ));
                assert_eq!(cases.len(), 2);
                assert_eq!(cases[0].1, 4);
                assert_eq!(cases[1].1, 8);
                assert_eq!(*default, 9);
            }
            other => panic!("expected Switch terminator, got {other:?}"),
        }
        for (id, expected_pred) in [(4, 1), (8, 1), (9, 1)] {
            let block = dispatch
                .body
                .iter()
                .find(|b| b.id == id)
                .expect("target block");
            assert_eq!(block.predecessors, vec![expected_pred]);
        }
        // Running again is a no-op.
        assert_eq!(fold_eq_chains_to_match(&mut program), 0);
    }

    fn fold_ops(ops: Vec<IrNode>) -> Program {
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![IrType::bytes()],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops,
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn { result: vec![] },
                )),
            }],
            Some(false),
        );
        make_program(main, vec![])
    }

    fn assert_uint_source(program: &Program, target: &Register, expected: u64) {
        match &source_of(program, target).kind {
            IrNodeKind::UInt64Constant { value, .. } => assert_eq!(*value, expected),
            other => panic!("expected folded uint constant {expected}, got {other:?}"),
        }
    }

    fn assert_bytes_source(program: &Program, target: &Register, expected: &[u8]) {
        match &source_of(program, target).kind {
            IrNodeKind::BytesConstant { value, .. } => assert_eq!(value.as_slice(), expected),
            other => panic!("expected folded bytes constant {expected:?}, got {other:?}"),
        }
    }

    fn assert_stays_intrinsic(program: &Program, target: &Register, op: AVMOp) {
        match &source_of(program, target).kind {
            IrNodeKind::Intrinsic { op: actual, .. } => assert_eq!(*actual, op),
            other => panic!("expected preserved {op:?} intrinsic, got {other:?}"),
        }
    }

    #[test]
    fn folds_setbyte_and_setbit_within_bounds() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let bool_t = IrType::bool_();
        let setbyte = Register::new("setbyte", 0, bytes.clone(), None);
        let setbit_bytes = Register::new("setbit_bytes", 0, bytes.clone(), None);
        let setbit_uint = Register::new("setbit_uint", 0, uint64.clone(), None);
        let clear_bit = Register::new("clear_bit", 0, uint64.clone(), None);
        let top_bit = Register::new("top_bit", 0, uint64.clone(), None);
        let ops = vec![
            assign(
                &setbyte,
                intrinsic(
                    AVMOp::Setbyte,
                    vec![
                        bytes_const(&[0x12, 0x34, 0x56]),
                        uint_const(1, uint64.clone()),
                        uint_const(0xab, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &setbit_bytes,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        bytes_const(&[0x00, 0xff]),
                        uint_const(8, uint64.clone()),
                        uint_const(0, bool_t.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &setbit_uint,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        uint_const(0, uint64.clone()),
                        uint_const(3, uint64.clone()),
                        uint_const(1, bool_t.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &clear_bit,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        uint_const(u64::MAX, uint64.clone()),
                        uint_const(0, uint64.clone()),
                        uint_const(0, bool_t.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &top_bit,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        uint_const(0, uint64.clone()),
                        uint_const(63, uint64.clone()),
                        uint_const(1, bool_t),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
        ];
        let mut program = fold_ops(ops);
        validate(&program);
        fold_constant_avm_ops(&mut program);
        validate(&program);
        assert_bytes_source(&program, &setbyte, &[0x12, 0xab, 0x56]);
        assert_bytes_source(&program, &setbit_bytes, &[0x00, 0x7f]);
        assert_uint_source(&program, &setbit_uint, 1 << 3);
        assert_uint_source(&program, &clear_bit, u64::MAX ^ 1);
        assert_uint_source(&program, &top_bit, 1 << 63);
    }

    #[test]
    fn folds_extract_and_index_ops_but_not_out_of_bounds() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let bool_t = IrType::bool_();
        let base = Register::new("base", 0, bytes.clone(), None);
        let extract_end = Register::new("extract_end", 0, bytes.clone(), None);
        let extract_oob = Register::new("extract_oob", 0, bytes.clone(), None);
        let extract3_empty = Register::new("extract3_empty", 0, bytes.clone(), None);
        let extract3_oob = Register::new("extract3_oob", 0, bytes.clone(), None);
        let substring_bad = Register::new("substring_bad", 0, bytes.clone(), None);
        let substring_oob = Register::new("substring_oob", 0, bytes.clone(), None);
        let extract_u16 = Register::new("extract_u16", 0, uint64.clone(), None);
        let extract_u16_short = Register::new("extract_u16_short", 0, uint64.clone(), None);
        let extract_u64_short = Register::new("extract_u64_short", 0, uint64.clone(), None);
        let getbyte = Register::new("getbyte", 0, uint64.clone(), None);
        let getbyte_oob = Register::new("getbyte_oob", 0, uint64.clone(), None);
        let getbit = Register::new("getbit", 0, bool_t.clone(), None);
        let getbit_oob = Register::new("getbit_oob", 0, bool_t.clone(), None);
        let setbyte_bad_value = Register::new("setbyte_bad_value", 0, bytes.clone(), None);
        let setbyte_oob = Register::new("setbyte_oob", 0, bytes.clone(), None);
        let setbit_bad_value = Register::new("setbit_bad_value", 0, bytes.clone(), None);
        let setbit_oob = Register::new("setbit_oob", 0, bytes.clone(), None);
        let ops = vec![
            assign(&base, bytes_const(&[1, 2, 3, 4])),
            assign(
                &extract_end,
                IrNode::intrinsic(
                    None,
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(4), IntrinsicImmediate::Int(0)],
                    vec![reg_node(&base)],
                    None,
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &extract_oob,
                IrNode::intrinsic(
                    None,
                    AVMOp::Extract,
                    vec![IntrinsicImmediate::Int(5), IntrinsicImmediate::Int(0)],
                    vec![reg_node(&base)],
                    None,
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &extract3_empty,
                intrinsic(
                    AVMOp::Extract3,
                    vec![
                        reg_node(&base),
                        uint_const(2, uint64.clone()),
                        uint_const(0, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &extract3_oob,
                intrinsic(
                    AVMOp::Extract3,
                    vec![
                        reg_node(&base),
                        uint_const(5, uint64.clone()),
                        uint_const(0, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &substring_bad,
                intrinsic(
                    AVMOp::Substring3,
                    vec![
                        reg_node(&base),
                        uint_const(2, uint64.clone()),
                        uint_const(1, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &substring_oob,
                intrinsic(
                    AVMOp::Substring3,
                    vec![
                        reg_node(&base),
                        uint_const(1, uint64.clone()),
                        uint_const(5, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &extract_u16,
                intrinsic(
                    AVMOp::ExtractUint16,
                    vec![reg_node(&base), uint_const(2, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &extract_u16_short,
                intrinsic(
                    AVMOp::ExtractUint16,
                    vec![reg_node(&base), uint_const(3, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &extract_u64_short,
                intrinsic(
                    AVMOp::ExtractUint64,
                    vec![reg_node(&base), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &getbyte,
                intrinsic(
                    AVMOp::Getbyte,
                    vec![reg_node(&base), uint_const(3, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &getbyte_oob,
                intrinsic(
                    AVMOp::Getbyte,
                    vec![reg_node(&base), uint_const(4, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &getbit,
                intrinsic(
                    AVMOp::Getbit,
                    vec![bytes_const(&[0x80]), uint_const(0, uint64.clone())],
                    Some(vec![bool_t.clone()]),
                ),
            ),
            assign(
                &getbit_oob,
                intrinsic(
                    AVMOp::Getbit,
                    vec![bytes_const(&[0x80]), uint_const(8, uint64.clone())],
                    Some(vec![bool_t]),
                ),
            ),
            assign(
                &setbyte_bad_value,
                intrinsic(
                    AVMOp::Setbyte,
                    vec![
                        reg_node(&base),
                        uint_const(0, uint64.clone()),
                        uint_const(256, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &setbyte_oob,
                intrinsic(
                    AVMOp::Setbyte,
                    vec![
                        reg_node(&base),
                        uint_const(4, uint64.clone()),
                        uint_const(1, uint64.clone()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &setbit_bad_value,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        reg_node(&base),
                        uint_const(0, uint64.clone()),
                        uint_const(2, IrType::bool_()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &setbit_oob,
                intrinsic(
                    AVMOp::Setbit,
                    vec![
                        reg_node(&base),
                        uint_const(32, uint64.clone()),
                        uint_const(1, IrType::bool_()),
                    ],
                    Some(vec![bytes.clone()]),
                ),
            ),
        ];
        let mut program = fold_ops(ops);
        fold_constant_avm_ops(&mut program);
        assert_bytes_source(&program, &extract_end, &[]);
        assert_bytes_source(&program, &extract3_empty, &[]);
        assert_uint_source(&program, &extract_u16, 0x0304);
        assert_uint_source(&program, &getbyte, 4);
        assert_uint_source(&program, &getbit, 1);
        for (target, op) in [
            (&extract_oob, AVMOp::Extract),
            (&extract3_oob, AVMOp::Extract3),
            (&substring_bad, AVMOp::Substring3),
            (&substring_oob, AVMOp::Substring3),
            (&extract_u16_short, AVMOp::ExtractUint16),
            (&extract_u64_short, AVMOp::ExtractUint64),
            (&getbyte_oob, AVMOp::Getbyte),
            (&getbit_oob, AVMOp::Getbit),
            (&setbyte_bad_value, AVMOp::Setbyte),
            (&setbyte_oob, AVMOp::Setbyte),
            (&setbit_bad_value, AVMOp::Setbit),
            (&setbit_oob, AVMOp::Setbit),
        ] {
            assert_stays_intrinsic(&program, target, op);
        }
    }

    #[test]
    fn folds_constant_comparisons_and_rejects_oversized_biguint() {
        let uint64 = IrType::uint64();
        let bool_t = IrType::bool_();
        let mk_cmp = |name: &str, op: AVMOp, args: Vec<IrNode>| -> (Register, IrNode) {
            let reg = Register::new(name, 0, bool_t.clone(), None);
            let node = assign(&reg, intrinsic(op, args, Some(vec![bool_t.clone()])));
            (reg, node)
        };
        let (eq_u, n_eq_u) = mk_cmp(
            "eq_u",
            AVMOp::Eq,
            vec![uint_const(5, uint64.clone()), uint_const(5, uint64.clone())],
        );
        let (neq_u, n_neq_u) = mk_cmp(
            "neq_u",
            AVMOp::Neq,
            vec![uint_const(5, uint64.clone()), uint_const(5, uint64.clone())],
        );
        let (lt_u, n_lt_u) = mk_cmp(
            "lt_u",
            AVMOp::Lt,
            vec![uint_const(4, uint64.clone()), uint_const(5, uint64.clone())],
        );
        let (lte_u, n_lte_u) = mk_cmp(
            "lte_u",
            AVMOp::Lte,
            vec![uint_const(5, uint64.clone()), uint_const(5, uint64.clone())],
        );
        let (gt_u, n_gt_u) = mk_cmp(
            "gt_u",
            AVMOp::Gt,
            vec![uint_const(5, uint64.clone()), uint_const(4, uint64.clone())],
        );
        let (gte_u, n_gte_u) = mk_cmp(
            "gte_u",
            AVMOp::Gte,
            vec![uint_const(4, uint64.clone()), uint_const(5, uint64.clone())],
        );
        let (eq_bytes, n_eq_bytes) = mk_cmp(
            "eq_bytes",
            AVMOp::Eq,
            vec![bytes_const(&[0, 1]), bytes_const(&[0, 1])],
        );
        let (neq_bytes, n_neq_bytes) = mk_cmp(
            "neq_bytes",
            AVMOp::Neq,
            vec![bytes_const(&[0, 1]), bytes_const(&[1])],
        );
        let (eq_numeric, n_eq_numeric) = mk_cmp(
            "eq_numeric",
            AVMOp::EqBytes,
            vec![bytes_const(&[0, 1]), bytes_const(&[1])],
        );
        let (lt_numeric, n_lt_numeric) = mk_cmp(
            "lt_numeric",
            AVMOp::LtBytes,
            vec![bytes_const(&[1]), bytes_const(&[2])],
        );
        let huge = vec![0x7fu8; 65];
        let (huge_eq, n_huge_eq) = mk_cmp(
            "huge_eq",
            AVMOp::EqBytes,
            vec![bytes_const(&huge), bytes_const(&huge)],
        );
        let (huge_lt, n_huge_lt) = mk_cmp(
            "huge_lt",
            AVMOp::LtBytes,
            vec![bytes_const(&huge), bytes_const(&huge)],
        );
        let ops = vec![
            n_eq_u,
            n_neq_u,
            n_lt_u,
            n_lte_u,
            n_gt_u,
            n_gte_u,
            n_eq_bytes,
            n_neq_bytes,
            n_eq_numeric,
            n_lt_numeric,
            n_huge_eq,
            n_huge_lt,
        ];
        let mut program = fold_ops(ops);
        fold_constant_avm_ops(&mut program);
        for (reg, expected) in [
            (&eq_u, 1),
            (&neq_u, 0),
            (&lt_u, 1),
            (&lte_u, 1),
            (&gt_u, 1),
            (&gte_u, 0),
            (&eq_bytes, 1),
            (&neq_bytes, 1),
            (&eq_numeric, 1),
            (&lt_numeric, 1),
        ] {
            assert_uint_source(&program, reg, expected);
        }
        assert_stays_intrinsic(&program, &huge_eq, AVMOp::EqBytes);
        assert_stays_intrinsic(&program, &huge_lt, AVMOp::LtBytes);
    }

    #[test]
    fn folds_btoi_and_rejects_trapping_or_oversized_arithmetic() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let btoi = Register::new("btoi", 0, uint64.clone(), None);
        let btoi_empty = Register::new("btoi_empty", 0, uint64.clone(), None);
        let btoi_long = Register::new("btoi_long", 0, uint64.clone(), None);
        let add_ok = Register::new("add_ok", 0, uint64.clone(), None);
        let add_overflow = Register::new("add_overflow", 0, uint64.clone(), None);
        let sub_underflow = Register::new("sub_underflow", 0, uint64.clone(), None);
        let mul_overflow = Register::new("mul_overflow", 0, uint64.clone(), None);
        let div_zero = Register::new("div_zero", 0, uint64.clone(), None);
        let mod_zero = Register::new("mod_zero", 0, uint64.clone(), None);
        let shl_ok = Register::new("shl_ok", 0, uint64.clone(), None);
        let shr_ok = Register::new("shr_ok", 0, uint64.clone(), None);
        let shl_bad = Register::new("shl_bad", 0, uint64.clone(), None);
        let shr_bad = Register::new("shr_bad", 0, uint64.clone(), None);
        let exp_undefined = Register::new("exp_undefined", 0, uint64.clone(), None);
        let exp_ok = Register::new("exp_ok", 0, uint64.clone(), None);
        let bitlen_uint = Register::new("bitlen_uint", 0, uint64.clone(), None);
        let bitlen_bytes = Register::new("bitlen_bytes", 0, uint64.clone(), None);
        let bitnot = Register::new("bitnot", 0, uint64.clone(), None);
        let ops = vec![
            assign(
                &btoi,
                intrinsic(
                    AVMOp::Btoi,
                    vec![bytes_const(&[1, 2, 3, 4])],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &btoi_empty,
                intrinsic(
                    AVMOp::Btoi,
                    vec![bytes_const(&[])],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &btoi_long,
                intrinsic(
                    AVMOp::Btoi,
                    vec![bytes_const(&[0; 9])],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &add_ok,
                intrinsic(
                    AVMOp::Add,
                    vec![uint_const(2, uint64.clone()), uint_const(3, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &add_overflow,
                intrinsic(
                    AVMOp::Add,
                    vec![
                        uint_const(u64::MAX, uint64.clone()),
                        uint_const(1, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &sub_underflow,
                intrinsic(
                    AVMOp::Sub,
                    vec![uint_const(0, uint64.clone()), uint_const(1, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &mul_overflow,
                intrinsic(
                    AVMOp::Mul,
                    vec![
                        uint_const(u64::MAX, uint64.clone()),
                        uint_const(2, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &div_zero,
                intrinsic(
                    AVMOp::DivFloor,
                    vec![uint_const(5, uint64.clone()), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &mod_zero,
                intrinsic(
                    AVMOp::Mod,
                    vec![uint_const(5, uint64.clone()), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &shl_ok,
                intrinsic(
                    AVMOp::Shl,
                    vec![
                        uint_const(1, uint64.clone()),
                        uint_const(63, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &shr_ok,
                intrinsic(
                    AVMOp::Shr,
                    vec![
                        uint_const(0xff, uint64.clone()),
                        uint_const(4, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &shl_bad,
                intrinsic(
                    AVMOp::Shl,
                    vec![
                        uint_const(1, uint64.clone()),
                        uint_const(64, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &shr_bad,
                intrinsic(
                    AVMOp::Shr,
                    vec![
                        uint_const(1, uint64.clone()),
                        uint_const(64, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &exp_undefined,
                intrinsic(
                    AVMOp::Exp,
                    vec![uint_const(0, uint64.clone()), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &exp_ok,
                intrinsic(
                    AVMOp::Exp,
                    vec![
                        uint_const(2, uint64.clone()),
                        uint_const(10, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &bitlen_uint,
                intrinsic(
                    AVMOp::Bitlen,
                    vec![uint_const(8, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &bitlen_bytes,
                intrinsic(
                    AVMOp::Bitlen,
                    vec![bytes_const(&[0, 0, 1, 0])],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &bitnot,
                intrinsic(
                    AVMOp::BitwiseNot,
                    vec![uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &Register::new("ignored", 0, bytes.clone(), None),
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[9]), bytes_const(&[8])],
                    Some(vec![bytes.clone()]),
                ),
            ),
        ];
        let mut program = fold_ops(ops);
        fold_constant_avm_ops(&mut program);
        for (reg, expected) in [
            (&btoi, 0x0102_0304),
            (&btoi_empty, 0),
            (&add_ok, 5),
            (&shl_ok, 1 << 63),
            (&shr_ok, 0x0f),
            (&exp_ok, 1024),
            (&bitlen_uint, 4),
            (&bitlen_bytes, 9),
            (&bitnot, u64::MAX),
        ] {
            assert_uint_source(&program, reg, expected);
        }
        for (target, op) in [
            (&btoi_long, AVMOp::Btoi),
            (&add_overflow, AVMOp::Add),
            (&sub_underflow, AVMOp::Sub),
            (&mul_overflow, AVMOp::Mul),
            (&div_zero, AVMOp::DivFloor),
            (&mod_zero, AVMOp::Mod),
            (&shl_bad, AVMOp::Shl),
            (&shr_bad, AVMOp::Shr),
            (&exp_undefined, AVMOp::Exp),
        ] {
            assert_stays_intrinsic(&program, target, op);
        }
    }

    #[test]
    fn folds_literal_concat_only_up_to_cap_and_not_through_origins() {
        let bytes = IrType::bytes();
        let uint64 = IrType::uint64();
        let small = Register::new("small", 0, bytes.clone(), None);
        let exact_cap = Register::new("exact_cap", 0, bytes.clone(), None);
        let over_cap = Register::new("over_cap", 0, bytes.clone(), None);
        let origin_concat = Register::new("origin_concat", 0, bytes.clone(), None);
        let bzero_len = Register::new("bzero_len", 0, uint64.clone(), None);
        let bzero_huge = Register::new("bzero_huge", 0, bytes.clone(), None);
        let bzero_getbyte = Register::new("bzero_getbyte", 0, uint64.clone(), None);
        let ops = vec![
            assign(
                &small,
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[1]), bytes_const(&[2, 3])],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &exact_cap,
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[1; 2048]), bytes_const(&[2; 2048])],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &over_cap,
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[1; 2048]), bytes_const(&[2; 2049])],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(&bzero_len, uint_const(4, uint64.clone())),
            assign(
                &bzero_huge,
                intrinsic(
                    AVMOp::Bzero,
                    vec![uint_const(5000, uint64.clone())],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &bzero_getbyte,
                intrinsic(
                    AVMOp::Getbyte,
                    vec![reg_node(&bzero_huge), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &origin_concat,
                intrinsic(
                    AVMOp::Concat,
                    vec![reg_node(&bzero_huge), bytes_const(&[1])],
                    Some(vec![bytes.clone()]),
                ),
            ),
        ];
        // bzero_huge is out of AVM bounds, so do not validate this malformed test IR.
        let mut program = fold_ops(ops);
        fold_constant_avm_ops(&mut program);
        assert_bytes_source(&program, &small, &[1, 2, 3]);
        match &source_of(&program, &exact_cap).kind {
            IrNodeKind::BytesConstant { value, .. } => {
                assert_eq!(value.len(), 4096);
            }
            other => panic!("expected folded 4096-byte concat, got {other:?}"),
        }
        assert_stays_intrinsic(&program, &over_cap, AVMOp::Concat);
        assert_stays_intrinsic(&program, &bzero_huge, AVMOp::Bzero);
        assert_stays_intrinsic(&program, &bzero_getbyte, AVMOp::Getbyte);
        assert_stays_intrinsic(&program, &origin_concat, AVMOp::Concat);
    }

    #[test]
    fn folds_bounded_masks_and_skips_unbounded_or_non_unique_sources() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let param_x = Register::new("x", 0, uint64.clone(), None);
        let param_b = Register::new("b", 0, bytes.clone(), None);
        let extracted = Register::new("extracted", 0, uint64.clone(), None);
        let masked16 = Register::new("masked16", 0, uint64.clone(), None);
        let masked32 = Register::new("masked32", 0, uint64.clone(), None);
        let masked_narrow = Register::new("masked_narrow", 0, uint64.clone(), None);
        let getbyte = Register::new("getbyte", 0, uint64.clone(), None);
        let masked_getbyte = Register::new("masked_getbyte", 0, uint64.clone(), None);
        let masked_getbyte_narrow = Register::new("masked_getbyte_narrow", 0, uint64.clone(), None);
        let bounded_by_mask = Register::new("bounded_by_mask", 0, uint64.clone(), None);
        let masked_nested = Register::new("masked_nested", 0, uint64.clone(), None);
        let unbounded_nested = Register::new("unbounded_nested", 0, uint64.clone(), None);
        let ambiguous = Register::new("ambiguous", 0, uint64.clone(), None);
        let masked_ambiguous = Register::new("masked_ambiguous", 0, uint64.clone(), None);
        let ops = vec![
            assign(
                &extracted,
                intrinsic(
                    AVMOp::ExtractUint16,
                    vec![reg_node(&param_x), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked16,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&extracted), uint_const(0xffff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked32,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![
                        reg_node(&extracted),
                        uint_const(0xffff_ffff, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked_narrow,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&extracted), uint_const(0x00ff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &getbyte,
                intrinsic(
                    AVMOp::Getbyte,
                    vec![reg_node(&param_b), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked_getbyte,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&getbyte), uint_const(0xffff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked_getbyte_narrow,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&getbyte), uint_const(0x0f, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &bounded_by_mask,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&param_x), uint_const(0xff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked_nested,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![
                        reg_node(&bounded_by_mask),
                        uint_const(0xffff, uint64.clone()),
                    ],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &unbounded_nested,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&param_x), uint_const(0xffff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            // Non-unique definition: must not be treated as a bounded producer.
            assign(
                &ambiguous,
                intrinsic(
                    AVMOp::ExtractUint16,
                    vec![reg_node(&param_x), uint_const(0, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &ambiguous,
                intrinsic(
                    AVMOp::BitwiseOr,
                    vec![reg_node(&param_x), uint_const(1, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
            assign(
                &masked_ambiguous,
                intrinsic(
                    AVMOp::BitwiseAnd,
                    vec![reg_node(&ambiguous), uint_const(0xffff, uint64.clone())],
                    Some(vec![uint64.clone()]),
                ),
            ),
        ];
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![param_x, param_b],
            vec![uint64],
            vec![BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops,
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn { result: vec![] },
                )),
            }],
            Some(false),
        );
        let mut program = make_program(main, vec![]);
        fold_constant_avm_ops(&mut program);
        assert!(
            matches!(&source_of(&program, &masked16).kind, IrNodeKind::Register(r) if *r == extracted)
        );
        assert!(
            matches!(&source_of(&program, &masked32).kind, IrNodeKind::Register(r) if *r == extracted)
        );
        assert_stays_intrinsic(&program, &masked_narrow, AVMOp::BitwiseAnd);
        assert!(
            matches!(&source_of(&program, &masked_getbyte).kind, IrNodeKind::Register(r) if *r == getbyte)
        );
        assert_stays_intrinsic(&program, &masked_getbyte_narrow, AVMOp::BitwiseAnd);
        assert!(
            matches!(&source_of(&program, &masked_nested).kind, IrNodeKind::Register(r) if *r == bounded_by_mask)
        );
        assert_stays_intrinsic(&program, &bounded_by_mask, AVMOp::BitwiseAnd);
        assert_stays_intrinsic(&program, &unbounded_nested, AVMOp::BitwiseAnd);
        assert_stays_intrinsic(&program, &masked_ambiguous, AVMOp::BitwiseAnd);
    }

    #[test]
    fn skips_constant_folding_in_key_positions_and_key_definitions() {
        let bytes = IrType::bytes();
        let key = Register::new("key", 0, bytes.clone(), None);
        let value = Register::new("value", 0, bytes.clone(), None);
        let ops = vec![
            assign(
                &key,
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[0x01]), bytes_const(&[0x02])],
                    Some(vec![bytes.clone()]),
                ),
            ),
            assign(
                &value,
                intrinsic(
                    AVMOp::Concat,
                    vec![bytes_const(&[0x03]), bytes_const(&[0x04])],
                    Some(vec![bytes.clone()]),
                ),
            ),
            IrNode::new(
                None,
                IrNodeKind::BoxWrite {
                    key: Box::new(reg_node(&key)),
                    value: Box::new(reg_node(&value)),
                    delete_first: false,
                },
            ),
            IrNode::new(
                None,
                IrNodeKind::BoxRead {
                    key: Box::new(intrinsic(
                        AVMOp::Concat,
                        vec![bytes_const(&[0x05]), bytes_const(&[0x06])],
                        Some(vec![bytes.clone()]),
                    )),
                    value_type: bytes,
                    exists_assertion_message: String::new(),
                    declared_num_bytes: None,
                },
            ),
        ];
        let mut program = fold_ops(ops);
        fold_constant_avm_ops(&mut program);
        assert_stays_intrinsic(&program, &key, AVMOp::Concat);
        assert_bytes_source(&program, &value, &[0x03, 0x04]);
        let box_read = program.main.body[0]
            .ops
            .iter()
            .find_map(|op| match &op.kind {
                IrNodeKind::BoxRead { key, .. } => Some(key.as_ref()),
                _ => None,
            })
            .expect("box read");
        assert!(matches!(
            box_read.kind,
            IrNodeKind::Intrinsic {
                op: AVMOp::Concat,
                ..
            }
        ));
    }

    #[test]
    fn shares_validator_outer_loops_differing_only_in_element_validator() {
        let bytes = IrType::bytes();
        let make_target = |id: &str| {
            let param = Register::new("value", 0, bytes.clone(), None);
            let block = BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn { result: vec![] },
                )),
            };
            Subroutine::new(id, id, None, vec![param], vec![], vec![block], None)
        };
        let make_validator = |id: &str, target: &str| {
            let param = Register::new("body", 0, bytes.clone(), None);
            let block = BasicBlock {
                id: 0,
                label: None,
                comment: None,
                source_location: None,
                predecessors: vec![],
                phis: vec![],
                ops: vec![IrNode::invoke(
                    None,
                    target,
                    1,
                    0,
                    vec![],
                    vec![reg_node(&param)],
                )],
                terminator: Some(IrNode::new(
                    None,
                    IrNodeKind::SubroutineReturn { result: vec![] },
                )),
            };
            Subroutine::new(id, id, None, vec![param], vec![], vec![block], None)
        };
        let uint64 = IrType::uint64();
        let block = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![
                IrNode::invoke(
                    None,
                    "dyn_body_validate_elem_a",
                    1,
                    0,
                    vec![],
                    vec![bytes_const(&[1, 2])],
                ),
                IrNode::invoke(
                    None,
                    "dyn_body_validate_elem_b",
                    1,
                    0,
                    vec![],
                    vec![bytes_const(&[3, 4])],
                ),
            ],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![uint_const(1, uint64.clone())],
                },
            )),
        };
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            vec![block],
            Some(false),
        );
        let mut program = make_program(
            main,
            vec![
                make_validator("dyn_body_validate_elem_a", "arc4_validate_a"),
                make_validator("dyn_body_validate_elem_b", "arc4_validate_b"),
                make_target("arc4_validate_a"),
                make_target("arc4_validate_b"),
            ],
        );
        let merged = share_validator_outer_loops(&mut program);
        assert_eq!(merged, 1);
        let dyn_validate: Vec<&Subroutine> = program
            .subroutines
            .iter()
            .filter(|sub| sub.id.starts_with("dyn_body_validate_elem"))
            .collect();
        assert_eq!(dyn_validate.len(), 1);
        assert_eq!(dyn_validate[0].parameters.len(), 2);
        let dispatch = program
            .subroutines
            .iter()
            .find(|sub| sub.id.starts_with("__puya_shared_validator_dispatch"))
            .expect("dispatcher exists");
        assert!(dispatch.validate_with_ssa().is_ok());
        let canonical_id = dyn_validate[0].id.clone();
        let main_invokes: Vec<(&str, Vec<u64>)> = program.main.body[0]
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                IrNodeKind::InvokeSubroutine {
                    target_id, args, ..
                } => {
                    let tags = args
                        .iter()
                        .filter_map(|arg| match &arg.kind {
                            IrNodeKind::UInt64Constant { value, .. } => Some(*value),
                            _ => None,
                        })
                        .collect();
                    Some((target_id.as_str(), tags))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            main_invokes,
            vec![
                (canonical_id.as_str(), vec![0]),
                (canonical_id.as_str(), vec![1]),
            ]
        );
        validate(&program);
    }

    #[test]
    fn folds_box_len_existence_check_followed_by_box_read() {
        let bytes = IrType::bytes();
        let bool_type = IrType::bool_();
        let uint64 = IrType::uint64();
        let key = Register::new("box_key", 0, bytes.clone(), None);
        let len_reg = Register::new("box_len", 0, uint64.clone(), None);
        let exists = Register::new("box_exists", 0, bool_type.clone(), None);
        let raw = Register::new("box_value", 0, bytes.clone(), None);
        let then_block = BasicBlock {
            id: 1,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![0],
            phis: vec![],
            ops: vec![assign(
                &raw,
                IrNode::new(
                    None,
                    IrNodeKind::BoxRead {
                        key: Box::new(reg_node(&key)),
                        value_type: bytes.clone(),
                        exists_assertion_message: String::new(),
                        declared_num_bytes: None,
                    },
                ),
            )],
            terminator: Some(IrNode::new(None, IrNodeKind::Goto { target: 2 })),
        };
        let exit_block = BasicBlock {
            id: 2,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![0, 1],
            phis: vec![],
            ops: vec![],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![uint_const(1, uint64.clone())],
                },
            )),
        };
        let entry_block = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![
                assign(&key, bytes_const(&[0xaa])),
                IrNode::new(
                    None,
                    IrNodeKind::Assignment {
                        targets: vec![len_reg.clone(), exists.clone()],
                        source: Box::new(IrNode::intrinsic(
                            None,
                            AVMOp::BoxLen,
                            Vec::new(),
                            vec![reg_node(&key)],
                            None,
                            Some(vec![uint64.clone(), bool_type.clone()]),
                        )),
                    },
                ),
            ],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::ConditionalBranch {
                    condition: Box::new(reg_node(&exists)),
                    non_zero: 1,
                    zero: 2,
                },
            )),
        };
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            vec![entry_block, then_block, exit_block],
            Some(false),
        );
        let mut program = make_program(main, vec![]);
        let folded = fold_redundant_box_len_and_read(&mut program);
        assert_eq!(folded, 1);
        let mut saw_box_get = false;
        let mut saw_box_read = false;
        let mut saw_box_len = false;
        for block in &mut program.main.body {
            for op in &mut block.ops {
                walk_node_mut(op, &mut |node| match &node.kind {
                    IrNodeKind::Intrinsic { op, .. } => match *op {
                        AVMOp::BoxGet => saw_box_get = true,
                        AVMOp::BoxLen => saw_box_len = true,
                        _ => {}
                    },
                    IrNodeKind::BoxRead { .. } => saw_box_read = true,
                    _ => {}
                });
            }
        }
        assert!(saw_box_get);
        assert!(!saw_box_len);
        assert!(!saw_box_read);
        program.main.validate_with_ssa().expect("valid SSA");
    }

    #[test]
    fn merges_chained_selector_switches_and_drops_duplicate_trait_cases() {
        let bytes = IrType::bytes();
        let uint64 = IrType::uint64();
        let make_txna = || {
            IrNode::intrinsic(
                None,
                AVMOp::Txna,
                vec![
                    IntrinsicImmediate::Str("ApplicationArgs".to_string()),
                    IntrinsicImmediate::Int(0),
                ],
                vec![],
                None,
                Some(vec![bytes.clone()]),
            )
        };
        let sel1 = Register::new("sel1", 0, bytes.clone(), None);
        let sel2 = Register::new("sel2", 0, bytes.clone(), None);
        let case = |value: &[u8]| bytes_const(value);
        let ret_block = |id: usize, preds: Vec<usize>| BasicBlock {
            id,
            label: None,
            comment: None,
            source_location: None,
            predecessors: preds,
            phis: vec![],
            ops: vec![],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![uint_const(1, uint64.clone())],
                },
            )),
        };
        let block0 = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![assign(&sel1, make_txna())],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::Switch {
                    value: Box::new(reg_node(&sel1)),
                    cases: vec![(case(&[0xaa]), 2), (case(&[0xdd]), 3)],
                    default: 1,
                },
            )),
        };
        let block1 = BasicBlock {
            id: 1,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![0],
            phis: vec![],
            ops: vec![assign(&sel2, make_txna())],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::Switch {
                    value: Box::new(reg_node(&sel2)),
                    cases: vec![(case(&[0xdd]), 4), (case(&[0xbb]), 5)],
                    default: 6,
                },
            )),
        };
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64.clone()],
            vec![
                block0,
                block1,
                ret_block(2, vec![0]),
                ret_block(3, vec![0]),
                ret_block(4, vec![1]),
                ret_block(5, vec![1]),
                ret_block(6, vec![1]),
            ],
            Some(false),
        );
        let mut program = make_program(main, vec![]);
        let merged = merge_chained_selector_switches(&mut program);
        assert_eq!(merged, 1);
        let block_ids: Vec<usize> = program.main.body.iter().map(|b| b.id).collect();
        assert!(!block_ids.contains(&1));
        assert!(!block_ids.contains(&4));
        let block0 = program.main.body.iter().find(|b| b.id == 0).unwrap();
        match block0.terminator.as_ref().unwrap().kind.clone() {
            IrNodeKind::Switch { cases, default, .. } => {
                let selectors: Vec<u64> = cases
                    .iter()
                    .filter_map(|(case, _)| match &case.kind {
                        IrNodeKind::BytesConstant { value, .. } if value.len() == 1 => {
                            Some(u64::from(value[0]))
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(selectors, vec![0xaa, 0xdd, 0xbb]);
                assert_eq!(cases.len(), 3);
                assert_eq!(default, 6);
            }
            other => panic!("expected merged Switch terminator, got {other:?}"),
        }
        for target in [2usize, 3, 5, 6] {
            let block = program.main.body.iter().find(|b| b.id == target).unwrap();
            assert_eq!(block.predecessors, vec![0]);
        }
        program.main.validate_with_ssa().expect("valid SSA");
    }

    #[test]
    fn sinks_guarded_extract_into_its_single_use_block() {
        let bytes = IrType::bytes();
        let uint64 = IrType::uint64();
        let bool_type = IrType::bool_();
        let base = Register::new("base", 0, bytes.clone(), None);
        let len_reg = Register::new("len", 0, uint64.clone(), None);
        let cmp = Register::new("cmp", 0, bool_type.clone(), None);
        let extracted = Register::new("extracted", 0, bytes.clone(), None);
        let value = Register::new("value", 0, uint64.clone(), None);
        let block0 = BasicBlock {
            id: 0,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![],
            phis: vec![],
            ops: vec![
                assign(&base, bytes_const(&[1, 2, 3, 4, 5, 6, 7, 8])),
                assign(
                    &len_reg,
                    intrinsic(
                        AVMOp::Len,
                        vec![reg_node(&base)],
                        Some(vec![uint64.clone()]),
                    ),
                ),
                assign(
                    &cmp,
                    intrinsic(
                        AVMOp::Eq,
                        vec![reg_node(&len_reg), uint_const(8, uint64.clone())],
                        Some(vec![bool_type.clone()]),
                    ),
                ),
                IrNode::new(
                    None,
                    IrNodeKind::Assert {
                        condition: Box::new(reg_node(&cmp)),
                        message: None,
                        explicit: true,
                    },
                ),
                assign(
                    &extracted,
                    IrNode::intrinsic(
                        None,
                        AVMOp::Extract,
                        vec![IntrinsicImmediate::Int(0), IntrinsicImmediate::Int(8)],
                        vec![reg_node(&base)],
                        None,
                        Some(vec![bytes.clone()]),
                    ),
                ),
            ],
            terminator: Some(IrNode::new(None, IrNodeKind::Goto { target: 1 })),
        };
        let block1 = BasicBlock {
            id: 1,
            label: None,
            comment: None,
            source_location: None,
            predecessors: vec![0],
            phis: vec![],
            ops: vec![assign(
                &value,
                intrinsic(
                    AVMOp::Btoi,
                    vec![reg_node(&extracted)],
                    Some(vec![uint64.clone()]),
                ),
            )],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn {
                    result: vec![reg_node(&value)],
                },
            )),
        };
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            vec![block0, block1],
            Some(false),
        );
        let mut program = make_program(main, vec![]);
        let sunk = sink_guarded_byte_extracts(&mut program);
        assert_eq!(sunk, 1);
        let block0 = program.main.body.iter().find(|b| b.id == 0).unwrap();
        assert!(!block0.ops.iter().any(|op| matches!(
            &op.kind,
            IrNodeKind::Assignment { targets, source }
                if targets.len() == 1
                    && targets[0] == extracted
                    && matches!(
                        &source.kind,
                        IrNodeKind::Intrinsic { op: AVMOp::Extract, .. }
                    )
        )));
        let block1 = program.main.body.iter().find(|b| b.id == 1).unwrap();
        assert!(matches!(
            block1.ops.first().map(|op| &op.kind),
            Some(IrNodeKind::Assignment {
                targets,
                source,
            }) if targets.len() == 1
                && targets[0].name.starts_with("__puya_sunk_extract_")
                && matches!(
                    &source.kind,
                    IrNodeKind::Intrinsic { op: AVMOp::Extract, .. }
                )
        ));
        program.main.validate_with_ssa().expect("valid SSA");
    }
}
