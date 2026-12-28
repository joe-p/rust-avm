//! rust-avm gap passes on Puya IR (ICF, crypto constant folding, ...).
//!
//! These passes are pure functions over `puya_ir::Program` so they can run as a
//! prepass before Puya's own optimizer without requiring a compiler context.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use puya_common::{Address, AvmBytesEncoding};
use puya_ir::visitor::{IrVisitor, walk_node_mut};
use puya_ir::{
    terminator_targets, AVMOp, BasicBlock, IntrinsicImmediate, IrNode, IrNodeKind, IrType,
    Program, Register, Subroutine,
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
}

impl CanonEncoder {
    fn new() -> Self {
        Self {
            out: String::new(),
            regs: HashMap::new(),
            next_reg: 0,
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
                let _ = write!(
                    self.out,
                    "UInt64({value},{teal_alias:?},{ir_type:?})"
                );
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

    fn emit_block(
        &mut self,
        block: &BasicBlock,
        block_map: &HashMap<usize, usize>,
        self_id: &str,
    ) {
        let _ = write!(self.out, "Block{{phis={}", block.phis.len());
        for phi in &block.phis {
            let reg_idx = self.reg_idx(&phi.register);
            let _ = write!(
                self.out,
                "(phi=R{reg_idx}:{:?}",
                phi.register.ir_type
            );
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
    let block_ids = canonical_block_order(sub);
    let mut block_map: HashMap<usize, usize> = HashMap::new();
    for (idx, id) in block_ids.iter().enumerate() {
        block_map.insert(*id, idx);
    }

    let mut enc = CanonEncoder::new();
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
// Crypto constant folding
// ---------------------------------------------------------------------------

/// Constant-folds `Sha256`, `Sha512_256`, `Sha3_256` and `Keccak256`
/// intrinsics whose argument resolves to constant bytes (including `Itob`,
/// `BZero`, literal `Concat` chains and SSA register aliases).
///
/// Standalone `Sha512` calls are intentionally left in place (a 64-byte
/// literal is usually larger than the opcode); comparisons whose operands
/// resolve to constant bytes (including `Sha512` digests) are folded directly
/// to boolean constants. `Itob`/`BZero`/`Concat` nodes themselves are not
/// materialized as wide literals.
#[allow(dead_code)]
pub fn fold_crypto_intrinsics(program: &mut Program) {
    fold_crypto_subroutine(&mut program.main);
    for sub in &mut program.subroutines {
        fold_crypto_subroutine(sub);
    }
}

/// Runs all rust-avm Puya IR gap prepasses (constant folding, zero-byte
/// `bzero` recovery, equality-chain match folding, then ICF).
#[allow(dead_code)]
pub fn run_gap_passes(program: &mut Program) {
    fold_crypto_intrinsics(program);
    rewrite_zero_constants_to_bzero(program);
    fold_eq_chains_to_match(program);
    fold_identical_subroutines(program);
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

fn fold_crypto_subroutine(sub: &mut Subroutine) {
    let defs = collect_unique_defs(sub);

    for block in &mut sub.body {
        for op in &mut block.ops {
            fold_crypto_node(op, &defs);
        }
        if let Some(terminator) = &mut block.terminator {
            fold_crypto_node(terminator, &defs);
        }
    }
}

fn fold_crypto_node(node: &mut IrNode, defs: &HashMap<Register, IrNode>) {
    fold_crypto_children(node, defs);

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
        IrNodeKind::Intrinsic { op, .. } if is_foldable_byte_or_int_op(*op) => {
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

    if let Some(replacement) = replacement {
        *node = replacement;
    }
}

fn is_foldable_byte_or_int_op(op: AVMOp) -> bool {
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
            | AVMOp::Len
            | AVMOp::Replace2
            | AVMOp::Replace3
            | AVMOp::Substring
            | AVMOp::Substring3
            | AVMOp::Btoi
    )
}

fn is_comparison_op(op: AVMOp) -> bool {
    matches!(
        op,
        AVMOp::Eq
            | AVMOp::Neq
            | AVMOp::EqBytes
            | AVMOp::NeqBytes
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
    let lhs = evaluator.eval_bytes(&args[0])?;
    let rhs = evaluator.eval_bytes(&args[1])?;

    let bigint_comparison = matches!(
        op,
        AVMOp::EqBytes
            | AVMOp::NeqBytes
            | AVMOp::LtBytes
            | AVMOp::LteBytes
            | AVMOp::GtBytes
            | AVMOp::GteBytes
    );
    if bigint_comparison && (lhs.len() > 64 || rhs.len() > 64) {
        return None;
    }

    let result = match op {
        AVMOp::Eq => lhs == rhs,
        AVMOp::Neq => lhs != rhs,
        AVMOp::EqBytes => bytes_numeric_cmp(&lhs, &rhs) == Ordering::Equal,
        AVMOp::NeqBytes => bytes_numeric_cmp(&lhs, &rhs) != Ordering::Equal,
        AVMOp::LtBytes => bytes_numeric_cmp(&lhs, &rhs) == Ordering::Less,
        AVMOp::LteBytes => bytes_numeric_cmp(&lhs, &rhs) != Ordering::Greater,
        AVMOp::GtBytes => bytes_numeric_cmp(&lhs, &rhs) == Ordering::Greater,
        AVMOp::GteBytes => bytes_numeric_cmp(&lhs, &rhs) != Ordering::Less,
        _ => return None,
    };
    Some(bool_constant_node(result, location))
}

fn bytes_constant_node(
    value: Vec<u8>,
    location: Option<puya_common::SourceLocation>,
) -> IrNode {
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

fn fold_crypto_children(node: &mut IrNode, defs: &HashMap<Register, IrNode>) {
    match &mut node.kind {
        IrNodeKind::Assignment { source, .. } => fold_crypto_node(source, defs),
        IrNodeKind::CompiledContractReference {
            template_variables, ..
        }
        | IrNodeKind::CompiledLogicSigReference {
            template_variables, ..
        } => {
            for (_, value) in template_variables {
                fold_crypto_node(value, defs);
            }
        }
        IrNodeKind::InnerTransactionField {
            group_index,
            is_last_in_group,
            array_index,
            ..
        } => {
            fold_crypto_node(group_index, defs);
            fold_crypto_node(is_last_in_group, defs);
            if let Some(index) = array_index {
                fold_crypto_node(index, defs);
            }
        }
        IrNodeKind::ArrayLength { base, .. } => fold_crypto_node(base, defs),
        IrNodeKind::ArrayPop { base, .. } => fold_crypto_node(base, defs),
        IrNodeKind::ArrayConcat {
            base,
            items,
            num_items,
            ..
        } => {
            fold_crypto_node(base, defs);
            fold_crypto_node(items, defs);
            fold_crypto_node(num_items, defs);
        }
        IrNodeKind::ExtractValue { base, indexes, .. } => {
            fold_crypto_node(base, defs);
            for index in indexes {
                if let puya_ir::IndexValue::Value(value) = index {
                    fold_crypto_node(value, defs);
                }
            }
        }
        IrNodeKind::ReplaceValue {
            base,
            indexes,
            value,
            ..
        } => {
            fold_crypto_node(base, defs);
            for index in indexes {
                if let puya_ir::IndexValue::Value(index) = index {
                    fold_crypto_node(index, defs);
                }
            }
            fold_crypto_node(value, defs);
        }
        IrNodeKind::BoxRead { key, .. } => fold_crypto_node(key, defs),
        IrNodeKind::BoxWrite { key, value, .. } => {
            fold_crypto_node(key, defs);
            fold_crypto_node(value, defs);
        }
        IrNodeKind::BytesEncode { values, .. } => {
            for value in values {
                fold_crypto_node(value, defs);
            }
        }
        IrNodeKind::DecodeBytes { value, .. } => fold_crypto_node(value, defs),
        IrNodeKind::ReadSlot { slot } => fold_crypto_node(slot, defs),
        IrNodeKind::WriteSlot { slot, value } => {
            fold_crypto_node(slot, defs);
            fold_crypto_node(value, defs);
        }
        IrNodeKind::Assert { condition, .. } => fold_crypto_node(condition, defs),
        IrNodeKind::Intrinsic { args, .. } | IrNodeKind::InvokeSubroutine { args, .. } => {
            for arg in args {
                fold_crypto_node(arg, defs);
            }
        }
        IrNodeKind::ValueTuple { values, .. } => {
            for value in values {
                fold_crypto_node(value, defs);
            }
        }
        IrNodeKind::ConditionalBranch { condition, .. } => fold_crypto_node(condition, defs),
        IrNodeKind::GotoNth { value, .. } => fold_crypto_node(value, defs),
        IrNodeKind::Switch { value, cases, .. } => {
            fold_crypto_node(value, defs);
            for (case, _) in cases {
                fold_crypto_node(case, defs);
            }
        }
        IrNodeKind::SubroutineReturn { result } => {
            for value in result {
                fold_crypto_node(value, defs);
            }
        }
        IrNodeKind::ProgramExit { result } => fold_crypto_node(result, defs),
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
    Some((scrutinee, test_id, *non_zero, *zero, constant, numeric_bytes))
}

fn parse_eq_chain_link(ctx: &ChainCtx<'_>, entry_id: usize) -> Option<EqChainLink> {
    let entry = find_block(ctx.sub, entry_id)?;
    if !entry.phis.is_empty() {
        return None;
    }
    let Some(IrNodeKind::Goto { target: cmp_id }) =
        entry.terminator.as_ref().map(|t| &t.kind)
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
        && let Some((
            scrutinee,
            test_id,
            arm_target,
            next_target,
            _,
            numeric_bytes,
        )) = parse_cmp_block(ctx, cmp_id, Some(&targets[0]), Some(entry_id))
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
    if let Some((
        scrutinee,
        test_id,
        arm_target,
        next_target,
        constant,
        numeric_bytes,
    )) = parse_cmp_block(ctx, entry_id, None, None)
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
    let location = head.terminator.as_ref().and_then(|t| t.source_location.clone());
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
            puya_ir::types_::PrimitiveIrType::BoxKey
                | puya_ir::types_::PrimitiveIrType::StateKey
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
    0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
    0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5,
    0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
    0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3,
    0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
    0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc,
    0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
    0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
    0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13,
    0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
    0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3,
    0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
    0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5,
    0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208,
    0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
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
    0x428a_2f98_d728_ae22, 0x7137_4491_23ef_65cd, 0xb5c0_fbcf_ec4d_3b2f, 0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538, 0x59f1_11f1_b605_d019, 0x923f_82a4_af19_4f9b, 0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242, 0x1283_5b01_4570_6fbe, 0x2431_85be_4ee4_b28c, 0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f, 0x80de_b1fe_3b16_96b1, 0x9bdc_06a7_25c7_1235, 0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2, 0xefbe_4786_384f_25e3, 0x0fc1_9dc6_8b8c_d5b5, 0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275, 0x4a74_84aa_6ea6_e483, 0x5cb0_a9dc_bd41_fbd4, 0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab, 0xa831_c66d_2db4_3210, 0xb003_27c8_98fb_213f, 0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2, 0xd5a7_9147_930a_a725, 0x06ca_6351_e003_826f, 0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc, 0x2e1b_2138_5c26_c926, 0x4d2c_6dfc_5ac4_2aed, 0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de, 0x766a_0abb_3c77_b2a8, 0x81c2_c92e_47ed_aee6, 0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364, 0xa81a_664b_bc42_3001, 0xc24b_8b70_d0f8_9791, 0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218, 0xd699_0624_5565_a910, 0xf40e_3585_5771_202a, 0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8, 0x1e37_6c08_5141_ab53, 0x2748_774c_df8e_eb99, 0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63, 0x4ed8_aa4a_e341_8acb, 0x5b9c_ca4f_7763_e373, 0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc, 0x78a5_636f_4317_2f60, 0x84c8_7814_a1f0_ab72, 0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28, 0xa450_6ceb_de82_bde9, 0xbef9_a3f7_b2c6_7915, 0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c, 0xd186_b8c7_21c0_c207, 0xeada_7dd6_cde0_eb1e, 0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba, 0x0a63_7dc5_a2c8_98a6, 0x113f_9804_bef9_0dae, 0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84, 0x32ca_ab7b_40c7_2493, 0x3c9e_be0a_15c9_bebc, 0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6, 0x597f_299c_fc65_7e2a, 0x5fcb_6fab_3ad6_faec, 0x6c44_198c_4a47_5817,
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
    0x0000_0000_0000_0001, 0x0000_0000_0000_8082, 0x8000_0000_0000_808a, 0x8000_0000_8000_8000,
    0x0000_0000_0000_808b, 0x0000_0000_8000_0001, 0x8000_0000_8000_8081, 0x8000_0000_0000_8009,
    0x0000_0000_0000_008a, 0x0000_0000_0000_0088, 0x0000_0000_8000_8009, 0x0000_0000_8000_000a,
    0x0000_0000_8000_808b, 0x8000_0000_0000_008b, 0x8000_0000_0000_8089, 0x8000_0000_0000_8003,
    0x8000_0000_0000_8002, 0x8000_0000_0000_0080, 0x0000_0000_0000_800a, 0x8000_0000_8000_000a,
    0x8000_0000_8000_8081, 0x8000_0000_0000_8080, 0x0000_0000_8000_0001, 0x8000_0000_8000_8008,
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
            let t = [state[y], state[y + 1], state[y + 2], state[y + 3], state[y + 4]];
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
        for (i, chunk) in data[offset..offset + RATE].as_chunks::<8>().0.iter().enumerate() {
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
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::SubroutineReturn { result },
            )),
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
                    IrNode::invoke(
                        None,
                        id,
                        1,
                        1,
                        vec![uint64.clone()],
                        vec![reg_node(&next)],
                    ),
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
        let hex = |bytes: &[u8]| {
            bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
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
        let no_inline_a =
            simple_arithmetic_sub("noinline_a", "noinline_a", "first", Some(false));
        let no_inline_b =
            simple_arithmetic_sub("noinline_b", "noinline_b", "second", Some(false));
        let inlineable =
            simple_arithmetic_sub("inlineable", "inlineable", "third", None);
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
        let main_target = program.main.body[0].ops.iter().find_map(|op| match &op.kind {
            IrNodeKind::Assignment { source, .. } => match &source.kind {
                IrNodeKind::InvokeSubroutine { target_id, .. } if target_id.starts_with("rec") => {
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
                intrinsic(*op, vec![reg_node(&const_reg)], Some(vec![hash_type.clone()])),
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
                IrNodeKind::BytesConstant {
                    value, ir_type, ..
                } => {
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
            assign(&value_reg, uint_const(0x0102_0304_0506_0708, uint64.clone())),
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
                IrNodeKind::Assignment { targets, source } if *targets == vec![hash_reg.clone()] => {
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
                    IrNodeKind::Assignment { targets, source } if *targets == vec![target.clone()] => {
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
            program.main.body[0].ops.iter().find_map(|op| match &op.kind {
                IrNodeKind::Assignment { targets, source } if *targets == vec![target.clone()] => {
                    Some((**source).clone())
                }
                _ => None,
            })
        };

        let sha512_source = source_of(&program, &sha512_reg).expect("sha512 assignment");
        assert!(matches!(
            sha512_source.kind,
            IrNodeKind::Intrinsic { op: AVMOp::Sha512, .. }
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
                    IrNode::invoke(
                        None,
                        "hash_b",
                        0,
                        1,
                        vec![hash_type.clone()],
                        vec![],
                    ),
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
        let empty_sub = Subroutine::new(
            "empty",
            "empty",
            None,
            vec![],
            vec![],
            vec![],
            None,
        );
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
                    vec![reg_node(&Register::new("missing", 0, IrType::bytes(), None))],
                    Some(vec![IrType::sized_bytes(32)]),
                ),
            )],
            terminator: Some(IrNode::new(
                None,
                IrNodeKind::Goto { target: 999 },
            )),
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
            IrNodeKind::Intrinsic { op: AVMOp::Bzero, .. }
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
                intrinsic(AVMOp::Bzero, vec![reg_node(&len_reg)], Some(vec![IrType::bytes()])),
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
            IrNodeKind::Intrinsic { op: AVMOp::Concat, .. } => {}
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
                terminator: Some(
                    IrNode::new(
                        None,
                        IrNodeKind::SubroutineReturn {
                            result: vec![reg_node(&main_result)],
                        },
                    ),
                ),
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
}
