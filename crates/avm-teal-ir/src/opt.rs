//! Peephole and size optimization passes for `avm-teal-ir`.
//!
//! Includes:
//! - Pre-allocation CFG cleanup & local peepholes (so MIR-inlined blocks collapse before
//!   stackification)
//! - Post-allocation fixed-point peephole loop:
//!   1. Store-load forwarding (`frame_bury N; frame_dig N` -> `dup; frame_bury N` or elide)
//!   2. Dead store elimination (`frame_bury N` when dead -> `pop`) + pure-push `pop` cleanup
//!   3. Intra-block copy & single-use constant propagation across frame slots
//!   4. Safe constant folding & identity elimination (`+ 0`, `* 1`, `dup; pop`, `== 0` -> `!`)
//!   5. Branch inversion (`!; bz L` -> `bnz L`, negated comparisons, branch-over-branch)
//!   6. CFG block reordering, jump threading, tail-folding, and fallthrough elimination
//!   7. Local frame slot compaction after dead-slot removal

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::cfg;
use crate::ir::{TealBlock, TealFn, TealInst, TealOp, TealProgram};

const MAX_OPT_ITERS: usize = 128;

/// Runs pre-allocation CFG cleanup and local peepholes across `program` so MIR-inlined
/// straight-line chains are exposed to `stackify_program` before frame allocation.
pub fn optimize_pre_alloc(program: &mut TealProgram) {
    for func in &mut program.functions {
        for _ in 0..MAX_OPT_ITERS {
            let mut changed = false;
            changed |= cfg::truncate_after_terminator(func);
            changed |= cfg::prune_unreachable_blocks(func);
            changed |= cfg::thread_jumps(func);
            changed |= peephole_fn_ops(func);
            changed |= cfg::reorder_and_clean_blocks(func);
            if !changed {
                break;
            }
        }
    }
}

/// Runs the full post-allocation optimization pipeline on `program`:
/// 1. Fixed-point peephole + liveness frame optimization + CFG cleanup per function
/// 2. Pure 1-arg identity call elimination (`proto 1 1; frame_dig -1; retsub`) + re-opt
/// 3. Local frame slot compaction
/// 4. Dead subroutine pruning (unreachable from `program.entry`)
/// 5. Identical Code Folding (ICF)
/// 6. Frequency-sorted `intcblock` / `bytecblock` constant pooling
pub fn optimize_program(program: &mut TealProgram) {
    for func in &mut program.functions {
        optimize_fn(func);
    }

    if eliminate_identity_calls(program) {
        for func in &mut program.functions {
            optimize_fn(func);
        }
    }

    prune_unreachable_functions(program);
    crate::icf::fold_identical_functions(program);
    crate::constpool::pool_constants(program);
    pack_bytecode(program);
}

/// Post-constant-pooling bytecode packing pass: combines 3+ consecutive `PushInt` into
/// `PushInts`, 3+ consecutive `PushBytes` into `PushBytess`, and 3+ consecutive `Dup`
/// into `DupN`.
fn pack_bytecode(program: &mut TealProgram) {
    for func in &mut program.functions {
        for block in &mut func.blocks {
            pack_block(block);
        }
    }
}

fn pack_block(block: &mut TealBlock) {
    let mut i = 0;
    while i < block.insts.len() {
        // Pack 3+ consecutive `PushInt` -> `PushInts` (saves N - 2 bytes).
        if matches!(block.insts[i].op, TealOp::PushInt(_)) {
            let mut j = i;
            let mut vals = Vec::new();
            while j < block.insts.len() && vals.len() < 255 {
                if let TealOp::PushInt(v) = block.insts[j].op {
                    vals.push(v);
                    j += 1;
                } else {
                    break;
                }
            }
            if vals.len() >= 3 {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    i..j,
                    std::iter::once(TealInst {
                        op: TealOp::PushInts(vals),
                        span,
                        comment: None,
                    }),
                );
                i += 1;
                continue;
            }
        }

        // Pack 3+ consecutive `PushBytes` -> `PushBytess` (saves N - 2 bytes).
        if matches!(block.insts[i].op, TealOp::PushBytes(_)) {
            let mut j = i;
            let mut vals = Vec::new();
            while j < block.insts.len() && vals.len() < 255 {
                if let TealOp::PushBytes(ref b) = block.insts[j].op {
                    vals.push(b.clone());
                    j += 1;
                } else {
                    break;
                }
            }
            if vals.len() >= 3 {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    i..j,
                    std::iter::once(TealInst {
                        op: TealOp::PushBytess(vals),
                        span,
                        comment: None,
                    }),
                );
                i += 1;
                continue;
            }
        }

        // Pack 3+ consecutive `Dup` -> `DupN` (saves N - 2 bytes).
        if matches!(block.insts[i].op, TealOp::Dup) {
            let mut j = i;
            while j < block.insts.len()
                && j - i < 255
                && matches!(block.insts[j].op, TealOp::Dup)
            {
                j += 1;
            }
            let count = j - i;
            if count >= 3 {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    i..j,
                    std::iter::once(TealInst {
                        op: TealOp::DupN(count as u8),
                        span,
                        comment: None,
                    }),
                );
                i += 1;
                continue;
            }
        }

        i += 1;
    }
}

/// Removes `callsub f` whenever `f` (not the entry point) is a pure 1-arg identity
/// subroutine (`proto 1 1`, 0 locals, single block `[FrameDig(-1), RetSub]`), such as
/// monomorphized transparent-newtype `Packable::to_bytes` / `Arc4Codec::arc4_encode` stubs.
pub fn eliminate_identity_calls(program: &mut TealProgram) -> bool {
    let identity_fns: HashSet<String> = program
        .functions
        .iter()
        .filter(|f| {
            f.name != program.entry
                && f.args == 1
                && f.returns == 1
                && f.locals == 0
                && f.blocks.len() == 1
                && {
                    let real: Vec<&TealOp> = f.blocks[0]
                        .insts
                        .iter()
                        .filter(|inst| !matches!(inst.op, TealOp::Comment(_)))
                        .map(|inst| &inst.op)
                        .collect();
                    matches!(real.as_slice(), [TealOp::FrameDig(-1), TealOp::RetSub])
                }
        })
        .map(|f| f.name.clone())
        .collect();

    if identity_fns.is_empty() {
        return false;
    }

    let mut changed = false;
    for func in &mut program.functions {
        for block in &mut func.blocks {
            let before = block.insts.len();
            block.insts.retain(|inst| {
                !matches!(&inst.op, TealOp::CallSub(target) if identity_fns.contains(target))
            });
            if block.insts.len() != before {
                changed = true;
            }
        }
    }

    changed
}

/// Runs the fixed-point peephole, liveness frame optimization, CFG cleanup, and local
/// slot compaction loop on a single post-allocation [`TealFn`].
pub fn optimize_fn(func: &mut TealFn) {
    for _ in 0..4 {
        for _ in 0..MAX_OPT_ITERS {
            let mut changed = false;
            changed |= cfg::truncate_after_terminator(func);
            changed |= cfg::prune_unreachable_blocks(func);
            changed |= cfg::thread_jumps(func);
            changed |= peephole_fn_ops(func);
            changed |= liveness_frame_opt(func);
            changed |= crate::sccp::sccp_fn(func);
            changed |= peephole_fn_ops(func);
            changed |= cfg::fold_diamonds_to_select(func);
            changed |= cfg::reorder_and_clean_blocks(func);
            if !changed {
                break;
            }
        }
        if !cfg::fold_eq_chains_to_match(func) {
            break;
        }
    }

    compact_local_slots(func);
}

/// Prunes functions that are no longer reachable from `program.entry` via `CallSub`
/// (e.g., after constant folding eliminates a dead branch).
pub fn prune_unreachable_functions(program: &mut TealProgram) {
    let name_to_idx: HashMap<&str, usize> = program
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.as_str(), i))
        .collect();

    let Some(&entry_idx) = name_to_idx.get(program.entry.as_str()) else {
        return;
    };

    let mut reachable = vec![false; program.functions.len()];
    let mut queue = VecDeque::new();
    reachable[entry_idx] = true;
    queue.push_back(entry_idx);

    while let Some(idx) = queue.pop_front() {
        for block in &program.functions[idx].blocks {
            for inst in &block.insts {
                if let TealOp::CallSub(target) = &inst.op
                    && let Some(&t_idx) = name_to_idx.get(target.as_str())
                    && !reachable[t_idx]
                {
                    reachable[t_idx] = true;
                    queue.push_back(t_idx);
                }
            }
        }
    }

    if reachable.iter().all(|&r| r) {
        return;
    }

    let mut idx = 0;
    program.functions.retain(|_| {
        let keep = reachable[idx];
        idx += 1;
        keep
    });
}

fn peephole_fn_ops(func: &mut TealFn) -> bool {
    let mut changed = false;
    for block in &mut func.blocks {
        while peephole_block(block) {
            changed = true;
        }
    }
    changed
}

/// Single sweep of local peephole rewrites over a basic block.
/// Returns `true` if any rewrite fired.
fn peephole_block(block: &mut TealBlock) -> bool {
    // Work over indices of real (non-comment) instructions so comments never block peepholes.
    let real: Vec<usize> = block
        .insts
        .iter()
        .enumerate()
        .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
        .map(|(i, _)| i)
        .collect();

    // 4-instruction pattern: `uncover 2; pop; pop; pop` / `cover 2; pop; pop; pop` -> `pop; pop; pop`.
    for w in real.windows(4) {
        let (i0, i1, i2, i3) = (w[0], w[1], w[2], w[3]);
        if matches!(
            (
                &block.insts[i0].op,
                &block.insts[i1].op,
                &block.insts[i2].op,
                &block.insts[i3].op
            ),
            (
                TealOp::Uncover(2) | TealOp::Cover(2),
                TealOp::Pop,
                TealOp::Pop,
                TealOp::Pop
            )
        ) {
            block.insts.remove(i0);
            return true;
        }
    }

    // 3-instruction patterns first.
    for w in real.windows(3) {
        let (i0, i1, i2) = (w[0], w[1], w[2]);
        let op0 = &block.insts[i0].op;
        let op1 = &block.insts[i1].op;
        let op2 = &block.insts[i2].op;

        // 1. Constant binary uint64 folding (only when non-trapping on AVM).
        if let (TealOp::PushInt(a), TealOp::PushInt(b)) = (op0, op1)
            && let Some(res) = fold_const_uint_binop(*a, *b, op2)
        {
            let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
            block.insts[i0] = TealInst {
                op: TealOp::PushInt(res),
                span,
                comment: None,
            };
            block.insts.remove(i2);
            block.insts.remove(i1);
            return true;
        }

        // 2. Constant byte concatenation / equality folding.
        if let (TealOp::PushBytes(a), TealOp::PushBytes(b)) = (op0, op1) {
            match op2 {
                TealOp::Concat if a.len() + b.len() <= 4096 => {
                    let mut combined = Vec::with_capacity(a.len() + b.len());
                    combined.extend_from_slice(a);
                    combined.extend_from_slice(b);
                    let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                    block.insts[i0] = TealInst {
                        op: TealOp::PushBytes(combined),
                        span,
                        comment: None,
                    };
                    block.insts.remove(i2);
                    block.insts.remove(i1);
                    return true;
                }
                TealOp::Eq | TealOp::Ne => {
                    let eq = a == b;
                    let val = u64::from(if matches!(op2, TealOp::Eq) { eq } else { !eq });
                    let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                    block.insts[i0] = TealInst {
                        op: TealOp::PushInt(val),
                        span,
                        comment: None,
                    };
                    block.insts.remove(i2);
                    block.insts.remove(i1);
                    return true;
                }
                _ => {}
            }
        }

        // 3. `pushint x; itob; extract start len` -> `pushbytes slice` when len in 1..=4
        //    (strictly smaller or equal, and enables subsequent `concat` folding).
        if let (TealOp::PushInt(x), TealOp::Itob, TealOp::Extract(start, len)) = (op0, op1, op2) {
            let s = usize::from(*start);
            let l = usize::from(*len);
            if l > 0 && l <= 4 && s + l <= 8 {
                let be = x.to_be_bytes();
                let slice = be[s..s + l].to_vec();
                let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                block.insts[i0] = TealInst {
                    op: TealOp::PushBytes(slice),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                block.insts.remove(i1);
                return true;
            }
        }

        // 4. `pushint 0; !=; bz/bnz/assert` -> `bz/bnz/assert` (e.g., bool byte checks).
        if matches!(
            (op0, op1, op2),
            (
                TealOp::PushInt(0),
                TealOp::Ne,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Assert
            )
        ) {
            block.insts.remove(i1);
            block.insts.remove(i0);
            return true;
        }

        // 5. `!; !; bz/bnz/assert` -> `bz/bnz/assert`.
        if matches!(
            (op0, op1, op2),
            (
                TealOp::LogicalNot,
                TealOp::LogicalNot,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Assert
            )
        ) {
            block.insts.remove(i1);
            block.insts.remove(i0);
            return true;
        }

        // 5b. `dup; (frame_bury S | log | assert); pop` -> `(frame_bury S | log | assert)`.
        if matches!(
            (op0, op1, op2),
            (
                TealOp::Dup,
                TealOp::FrameBury(_) | TealOp::Log | TealOp::Assert,
                TealOp::Pop
            )
        ) {
            block.insts.remove(i2);
            block.insts.remove(i0);
            return true;
        }

        // 5c. `swap; pop; pop` -> `pop; pop` (swapping two values right before discarding both).
        if matches!(
            (op0, op1, op2),
            (TealOp::Swap, TealOp::Pop, TealOp::Pop)
        ) {
            block.insts.remove(i0);
            return true;
        }

        // 6. Immediate byte-slice / replace selection when operands are small constants:
        //    - `pushint S; pushint L; extract3` -> `extract S L` (only when L > 0 because
        //      immediate `extract S 0` extracts to the end, whereas `extract3` with 0 returns `""`).
        //    - `pushint S; pushint E; substring3` -> `substring S E` (when S, E <= 255).
        //    - `pushint S; <pure_push>; replace3` -> `<pure_push>; replace2 S` (when S <= 255).
        match (op0, op1, op2) {
            (TealOp::PushInt(s), TealOp::PushInt(l), TealOp::Extract3)
                if *s <= 255 && *l > 0 && *l <= 255 =>
            {
                let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                block.insts[i0] = TealInst {
                    op: TealOp::Extract(*s as u8, *l as u8),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushInt(s), TealOp::PushInt(e), TealOp::Substring3)
                if *s <= 255 && *e <= 255 =>
            {
                let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                block.insts[i0] = TealInst {
                    op: TealOp::Substring(*s as u8, *e as u8),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushInt(s), TealOp::Uncover(2), TealOp::Replace3) if *s <= 255 => {
                let start = *s as u8;
                let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                block.insts[i0] = TealInst {
                    op: TealOp::Swap,
                    span: span.clone(),
                    comment: None,
                };
                block.insts[i1] = TealInst {
                    op: TealOp::Replace2(start),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                return true;
            }
            (TealOp::PushInt(s), val_op, TealOp::Replace3)
                if *s <= 255 && val_op.is_pure_push() =>
            {
                let start = *s as u8;
                let val_inst = block.insts[i1].clone();
                let span = block.insts[i2].span.clone().or_else(|| block.insts[i0].span.clone());
                block.insts[i0] = val_inst;
                block.insts[i1] = TealInst {
                    op: TealOp::Replace2(start),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                return true;
            }
            _ => {}
        }

        // 7. Redundant narrowing masks after ops whose output range is already bounded:
        //    `getbyte` (0..=255), `extract_uint16` (0..=65535), `extract_uint32` (0..=u32::MAX),
        //    and boolean-producing ops (0..=1).
        let redundant_mask = matches!(
            (op0, op1, op2),
            (TealOp::GetByte, TealOp::PushInt(m), TealOp::BitwiseAnd) if (*m & 0xff) == 0xff
        ) || matches!(
            (op0, op1, op2),
            (TealOp::ExtractUint16, TealOp::PushInt(m), TealOp::BitwiseAnd) if (*m & 0xffff) == 0xffff
        ) || matches!(
            (op0, op1, op2),
            (TealOp::ExtractUint32, TealOp::PushInt(m), TealOp::BitwiseAnd)
                if (*m & 0xffff_ffff) == 0xffff_ffff
        ) || matches!(
            (op0, op1, op2),
            (
                TealOp::GetBit
                    | TealOp::Eq
                    | TealOp::Ne
                    | TealOp::Lt
                    | TealOp::Le
                    | TealOp::Gt
                    | TealOp::Ge
                    | TealOp::BEq
                    | TealOp::BNe
                    | TealOp::BLt
                    | TealOp::BLe
                    | TealOp::BGt
                    | TealOp::BGe
                    | TealOp::LogicalNot
                    | TealOp::LogicalAnd
                    | TealOp::LogicalOr,
                TealOp::PushInt(m),
                TealOp::BitwiseAnd
            ) if (*m & 1) == 1
        );
        if redundant_mask {
            block.insts.remove(i2);
            block.insts.remove(i1);
            return true;
        }
    }

    // 2-instruction patterns.
    for w in real.windows(2) {
        let (i0, i1) = (w[0], w[1]);
        let op0 = &block.insts[i0].op;
        let op1 = &block.insts[i1].op;

        // 1. Constant unary folding.
        match (op0, op1) {
            (TealOp::PushInt(a), TealOp::LogicalNot) => {
                block.insts[i0].op = TealOp::PushInt(u64::from(*a == 0));
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushInt(a), TealOp::BitwiseNot) => {
                block.insts[i0].op = TealOp::PushInt(!*a);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushBytes(b), TealOp::Len) => {
                block.insts[i0].op = TealOp::PushInt(b.len() as u64);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushBytes(b), TealOp::Btoi) if b.len() <= 8 => {
                let mut val: u64 = 0;
                for &byte in b {
                    val = (val << 8) | u64::from(byte);
                }
                block.insts[i0].op = TealOp::PushInt(val);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushBytes(b), TealOp::Extract(start, len)) => {
                let s = usize::from(*start);
                let l = usize::from(*len);
                let slice = if l == 0 && s <= b.len() {
                    Some(b[s..].to_vec())
                } else if l > 0 && s + l <= b.len() {
                    Some(b[s..s + l].to_vec())
                } else {
                    None
                };
                if let Some(slice) = slice {
                    block.insts[i0].op = TealOp::PushBytes(slice);
                    block.insts.remove(i1);
                    return true;
                }
            }
            _ => {}
        }

        // 2. Algebraic identities & stack no-ops.
        let remove_both = matches!(
            (op0, op1),
            (TealOp::PushInt(0), TealOp::Add)
                | (TealOp::PushInt(0), TealOp::Sub)
                | (TealOp::PushInt(1), TealOp::Mul)
                | (TealOp::PushInt(1), TealOp::Div)
                | (TealOp::PushInt(0), TealOp::BitwiseOr)
                | (TealOp::PushInt(0), TealOp::BitwiseXor)
                | (TealOp::PushInt(0), TealOp::Shl)
                | (TealOp::PushInt(0), TealOp::Shr)
                | (TealOp::Dup, TealOp::Pop)
                | (TealOp::Swap, TealOp::Swap)
        ) || matches!(
            (op0, op1),
            (TealOp::PushBytes(b), TealOp::Concat) if b.is_empty()
        ) || matches!(
            (op0, op1),
            (TealOp::FrameDig(s1), TealOp::FrameBury(s2)) if s1 == s2
        ) || (op0.is_pure_push() && matches!(op1, TealOp::Pop));

        if remove_both {
            block.insts.remove(i1);
            block.insts.remove(i0);
            return true;
        }

        // 3. `pushint 0; ==` -> `!` (saves 2 bytes and enables `!; bz L` -> `bnz L`).
        if matches!((op0, op1), (TealOp::PushInt(0), TealOp::Eq)) {
            block.insts[i1].op = TealOp::LogicalNot;
            block.insts.remove(i0);
            return true;
        }

        // 4. Branch inversion (`!; bz L` -> `bnz L`, `!; bnz L` -> `bz L`) and negated comparisons.
        let combined: Option<TealOp> = match (op0, op1) {
            (TealOp::LogicalNot, TealOp::BranchZero(lbl)) => {
                Some(TealOp::BranchNonZero(lbl.clone()))
            }
            (TealOp::LogicalNot, TealOp::BranchNonZero(lbl)) => {
                Some(TealOp::BranchZero(lbl.clone()))
            }
            (TealOp::Eq, TealOp::LogicalNot) => Some(TealOp::Ne),
            (TealOp::Ne, TealOp::LogicalNot) => Some(TealOp::Eq),
            (TealOp::Lt, TealOp::LogicalNot) => Some(TealOp::Ge),
            (TealOp::Le, TealOp::LogicalNot) => Some(TealOp::Gt),
            (TealOp::Gt, TealOp::LogicalNot) => Some(TealOp::Le),
            (TealOp::Ge, TealOp::LogicalNot) => Some(TealOp::Lt),
            (TealOp::BEq, TealOp::LogicalNot) => Some(TealOp::BNe),
            (TealOp::BNe, TealOp::LogicalNot) => Some(TealOp::BEq),
            (TealOp::BLt, TealOp::LogicalNot) => Some(TealOp::BGe),
            (TealOp::BLe, TealOp::LogicalNot) => Some(TealOp::BGt),
            (TealOp::BGt, TealOp::LogicalNot) => Some(TealOp::BLe),
            (TealOp::BGe, TealOp::LogicalNot) => Some(TealOp::BLt),
            _ => None,
        };
        if let Some(new_op) = combined {
            block.insts[i1].op = new_op;
            block.insts.remove(i0);
            return true;
        }

        // 5. Constant `assert` / `bz` / `bnz` folding.
        match (op0, op1) {
            (TealOp::PushInt(n), TealOp::Assert) => {
                if *n != 0 {
                    block.insts.remove(i1);
                    block.insts.remove(i0);
                } else {
                    block.insts[i1].op = TealOp::Err;
                    block.insts.remove(i0);
                }
                return true;
            }
            (TealOp::PushInt(n), TealOp::BranchZero(lbl)) => {
                if *n == 0 {
                    let lbl = lbl.clone();
                    block.insts[i1].op = TealOp::Branch(lbl);
                    block.insts.remove(i0);
                } else {
                    block.insts.remove(i1);
                    block.insts.remove(i0);
                }
                return true;
            }
            (TealOp::PushInt(n), TealOp::BranchNonZero(lbl)) => {
                if *n != 0 {
                    let lbl = lbl.clone();
                    block.insts[i1].op = TealOp::Branch(lbl);
                    block.insts.remove(i0);
                } else {
                    block.insts.remove(i1);
                    block.insts.remove(i0);
                }
                return true;
            }
            // `swap` followed by a commutative op is a no-op; `swap` followed by an ordered
            // comparison flips the direction (saves 1 byte and 1 op).
            (
                TealOp::Swap,
                TealOp::Add
                | TealOp::Mul
                | TealOp::BitwiseAnd
                | TealOp::BitwiseOr
                | TealOp::BitwiseXor
                | TealOp::Eq
                | TealOp::Ne
                | TealOp::LogicalAnd
                | TealOp::LogicalOr
                | TealOp::BAdd
                | TealOp::BMul
                | TealOp::BAnd
                | TealOp::BOr
                | TealOp::BXor
                | TealOp::BEq
                | TealOp::BNe,
            ) => {
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::Lt) => {
                block.insts[i1].op = TealOp::Gt;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::Le) => {
                block.insts[i1].op = TealOp::Ge;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::Gt) => {
                block.insts[i1].op = TealOp::Lt;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::Ge) => {
                block.insts[i1].op = TealOp::Le;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::BLt) => {
                block.insts[i1].op = TealOp::BGt;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::BLe) => {
                block.insts[i1].op = TealOp::BGe;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::BGt) => {
                block.insts[i1].op = TealOp::BLt;
                block.insts.remove(i0);
                return true;
            }
            (TealOp::Swap, TealOp::BGe) => {
                block.insts[i1].op = TealOp::BLe;
                block.insts.remove(i0);
                return true;
            }
            // `dig 1; dig 1` -> `dup2` (4 B -> 1 B!).
            (TealOp::Dig(1), TealOp::Dig(1)) => {
                block.insts[i0].op = TealOp::Dup2;
                block.insts.remove(i1);
                return true;
            }
            // Overwriting the same slot immediately: first store is dead (`pop; frame_bury s`).
            (TealOp::FrameBury(s1), TealOp::FrameBury(s2)) if s1 == s2 => {
                block.insts[i0].op = TealOp::Pop;
                return true;
            }
            // Immediate txn/gtxn selection when index is a constant <= 255.
            (TealOp::PushInt(k), TealOp::Txnas(field)) if *k <= 255 => {
                let field = field.clone();
                block.insts[i0].op = TealOp::Txna(field, *k as u8);
                block.insts.remove(i1);
                return true;
            }
            (TealOp::PushInt(k), TealOp::Gtxns(field)) if *k <= 255 => {
                let field = field.clone();
                block.insts[i0].op = TealOp::Gtxn(*k as u8, field);
                block.insts.remove(i1);
                return true;
            }
            _ => {}
        }
    }

    false
}

fn fold_const_uint_binop(a: u64, b: u64, op: &TealOp) -> Option<u64> {
    match op {
        TealOp::Add => a.checked_add(b),
        TealOp::Sub => a.checked_sub(b),
        TealOp::Mul => a.checked_mul(b),
        TealOp::Div => a.checked_div(b),
        TealOp::Mod => a.checked_rem(b),
        TealOp::Exp => {
            // AVM traps on 0^0 ("0^0 is undefined") and on uint64 overflow (e.g. 2^64).
            if a == 0 && b == 0 {
                None
            } else {
                u32::try_from(b).ok().and_then(|p| a.checked_pow(p))
            }
        }
        TealOp::BitwiseAnd => Some(a & b),
        TealOp::BitwiseOr => Some(a | b),
        TealOp::BitwiseXor => Some(a ^ b),
        TealOp::Shl => (b <= 63).then(|| a.wrapping_shl(b as u32)),
        TealOp::Shr => (b <= 63).then(|| a >> b),
        TealOp::Eq => Some(u64::from(a == b)),
        TealOp::Ne => Some(u64::from(a != b)),
        TealOp::Lt => Some(u64::from(a < b)),
        TealOp::Le => Some(u64::from(a <= b)),
        TealOp::Gt => Some(u64::from(a > b)),
        TealOp::Ge => Some(u64::from(a >= b)),
        TealOp::LogicalAnd => Some(u64::from(a != 0 && b != 0)),
        TealOp::LogicalOr => Some(u64::from(a != 0 || b != 0)),
        _ => None,
    }
}

/// Computes exact per-block `live_in` sets for physical frame slots (`i8`) using exact
/// reverse-instruction transfer (handling mid-block conditional branches accurately).
fn compute_frame_liveness(func: &TealFn) -> Vec<BTreeSet<i8>> {
    let n = func.blocks.len();
    let label_to_idx: HashMap<&str, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let mut live_in: Vec<BTreeSet<i8>> = vec![BTreeSet::new(); n];

    loop {
        let mut changed = false;
        for b in (0..n).rev() {
            let live = eval_block_liveness_backwards(func, b, &label_to_idx, &live_in, None);
            if live != live_in[b] {
                live_in[b] = live;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    live_in
}

/// Evaluates backward liveness across `func.blocks[b]`, optionally recording `live_after[i]`
/// (the set of physical slots live strictly AFTER `insts[i]`) for every instruction.
fn eval_block_liveness_backwards(
    func: &TealFn,
    b: usize,
    label_to_idx: &HashMap<&str, usize>,
    live_in: &[BTreeSet<i8>],
    mut live_after_out: Option<&mut Vec<BTreeSet<i8>>>,
) -> BTreeSet<i8> {
    let block = &func.blocks[b];
    let last_real = block
        .insts
        .iter()
        .rev()
        .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
        .map(|inst| &inst.op);
    let falls_through = !matches!(last_real, Some(op) if op.is_unconditional_terminator());

    let mut live: BTreeSet<i8> = if falls_through && b + 1 < func.blocks.len() {
        live_in[b + 1].clone()
    } else {
        BTreeSet::new()
    };

    if let Some(ref mut out) = live_after_out {
        out.clear();
        out.resize(block.insts.len(), BTreeSet::new());
    }

    for i in (0..block.insts.len()).rev() {
        if let Some(ref mut out) = live_after_out {
            out[i] = live.clone();
        }
        match &block.insts[i].op {
            TealOp::Branch(lbl) => {
                live = label_to_idx
                    .get(lbl.as_str())
                    .map(|&t| live_in[t].clone())
                    .unwrap_or_default();
            }
            TealOp::RetSub | TealOp::Return | TealOp::Err => {
                live.clear();
            }
            TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                    live.extend(live_in[t].iter().copied());
                }
            }
            TealOp::Switch(lbls) | TealOp::Match(lbls) => {
                for lbl in lbls {
                    if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                        live.extend(live_in[t].iter().copied());
                    }
                }
            }
            TealOp::FrameBury(s) => {
                live.remove(s);
            }
            TealOp::FrameDig(s) => {
                live.insert(*s);
            }
            _ => {}
        }
    }

    live
}

/// Runs liveness-aware frame optimizations on `func`:
/// 1. Dead store elimination (`frame_bury S` when `S` is dead -> `pop`)
/// 2. Store-load forwarding (`frame_bury S; frame_dig S` -> elide if dead, else `dup; frame_bury S`)
/// 3. Intra-block copy propagation (`frame_dig A; frame_bury B` -> replace reads of `B` with `A`)
/// 4. Intra-block single-use constant propagation (`pushint/pushbytes; frame_bury B` -> inline constant)
fn liveness_frame_opt(func: &mut TealFn) -> bool {
    if func.blocks.is_empty() {
        return false;
    }

    let live_in = compute_frame_liveness(func);
    let label_to_idx: HashMap<String, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.clone(), i))
        .collect();
    let label_refs: HashMap<&str, usize> = label_to_idx
        .iter()
        .map(|(k, &v)| (k.as_str(), v))
        .collect();

    let n = func.blocks.len();
    let mut live_after_per_block: Vec<Vec<BTreeSet<i8>>> = Vec::with_capacity(n);
    for b in 0..n {
        let mut live_after = Vec::new();
        eval_block_liveness_backwards(func, b, &label_refs, &live_in, Some(&mut live_after));
        live_after_per_block.push(live_after);
    }

    let mut changed = false;

    for (b_idx, block) in func.blocks.iter_mut().enumerate() {
        let live_after = &live_after_per_block[b_idx];

        // 1. Dead store elimination: `frame_bury s` where `s` is not live after it -> `pop`.
        for (i, inst) in block.insts.iter_mut().enumerate() {
            if let TealOp::FrameBury(s) = inst.op
                && !live_after[i].contains(&s)
            {
                inst.op = TealOp::Pop;
                changed = true;
            }
        }
        if changed {
            return true;
        }

        // 2. Intra-block copy propagation (`frame_dig src; frame_bury dst` -> forward reads of `dst`)
        //    and single-use constant propagation BEFORE store-load forwarding so copies like
        //    `frame_dig -4; frame_bury 0; frame_dig 0` eliminate slot 0 completely rather than
        //    turning into `dup; frame_bury 0`.
        if propagate_block_frame_copies_and_consts(block, live_after) {
            return true;
        }

        // 3. Store-load forwarding: adjacent `frame_bury s; frame_dig s` (ignoring comments).
        let real: Vec<usize> = block
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        for w in real.windows(2) {
            let (i0, i1) = (w[0], w[1]);
            if let (TealOp::FrameBury(s0), TealOp::FrameDig(s1)) =
                (&block.insts[i0].op, &block.insts[i1].op)
                && s0 == s1
            {
                let slot = *s0;
                if !live_after[i1].contains(&slot) {
                    // Slot is dead after this read: elide both `frame_bury` and `frame_dig`!
                    block.insts.remove(i1);
                    block.insts.remove(i0);
                } else {
                    // Slot is still needed later: `dup; frame_bury slot` saves 1 byte.
                    let span = block.insts[i0].span.clone();
                    block.insts[i0] = TealInst {
                        op: TealOp::Dup,
                        span,
                        comment: None,
                    };
                    block.insts[i1].op = TealOp::FrameBury(slot);
                }
                return true;
            }
        }
    }

    false
}

fn propagate_block_frame_copies_and_consts(
    block: &mut TealBlock,
    live_after: &[BTreeSet<i8>],
) -> bool {
    let real: Vec<usize> = block
        .insts
        .iter()
        .enumerate()
        .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
        .map(|(i, _)| i)
        .collect();

    // A) Intra-block copy propagation: `frame_dig src; frame_bury dst`.
    for pos in 0..real.len().saturating_sub(1) {
        let i0 = real[pos];
        let i1 = real[pos + 1];
        if let (TealOp::FrameDig(src), TealOp::FrameBury(dst)) =
            (&block.insts[i0].op, &block.insts[i1].op)
            && src != dst
        {
            let src = *src;
            let dst = *dst;
            let mut replaced = false;
            for &j in &real[(pos + 2)..] {
                match block.insts[j].op {
                    TealOp::FrameDig(s) if s == dst => {
                        block.insts[j].op = TealOp::FrameDig(src);
                        replaced = true;
                    }
                    TealOp::FrameBury(s) if s == src || s == dst => break,
                    _ => {}
                }
            }
            if replaced {
                return true;
            }
        }
    }

    // B) Intra-block single-use constant propagation (and small-int propagation when dead out):
    //    `pushint K / pushbytes B; frame_bury dst` followed by read(s) of `dst` with no
    //    intervening branch or overwrite of `dst`, and `dst` dead after the last read.
    for pos in 0..real.len().saturating_sub(1) {
        let i0 = real[pos];
        let i1 = real[pos + 1];
        let tracked = match (&block.insts[i0].op, &block.insts[i1].op) {
            (op @ (TealOp::PushInt(_) | TealOp::PushBytes(_)), TealOp::FrameBury(dst)) => {
                Some((op.clone(), *dst))
            }
            _ => None,
        };

        let Some((const_op, dst)) = tracked else {
            continue;
        };

        let mut read_indices: Vec<usize> = Vec::new();
        let mut hit_branch_or_overwrite = false;
        let mut overwritten = false;

        for &j in &real[(pos + 2)..] {
            match &block.insts[j].op {
                TealOp::FrameDig(s) if *s == dst => {
                    read_indices.push(j);
                }
                TealOp::FrameBury(s) if *s == dst => {
                    overwritten = true;
                    break;
                }
                TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::RetSub
                | TealOp::Return
                | TealOp::Err => {
                    hit_branch_or_overwrite = true;
                    break;
                }
                _ => {}
            }
        }

        if read_indices.is_empty() {
            continue;
        }

        let last_read = *read_indices.last().unwrap();
        let dead_after_last_read = !live_after[last_read].contains(&dst);

        // Always safe & size-optimal when there is 1 read and `dst` is dead afterward
        // (avoids duplicating large byte/int literals!).
        // For tiny uint64 constants (< 128, 2 bytes == `frame_dig`), also profitable for
        // multiple reads when `dst` is dead after the last read (no branch escaped with `dst`).
        let is_small_int = matches!(const_op, TealOp::PushInt(v) if v < 128);
        let can_inline = dead_after_last_read
            && (!hit_branch_or_overwrite || overwritten || !live_after[last_read].contains(&dst))
            && (read_indices.len() == 1 || is_small_int);

        if can_inline {
            // Double-check no branch appeared between `i1` and `last_read` where `dst` was live.
            // (Our loop breaks on the first branch, so `read_indices` are guaranteed before any branch.)
            for idx in read_indices {
                block.insts[idx].op = const_op.clone();
            }
            return true;
        }
    }

    false
}

/// Compacts used non-negative local frame slots (`>= 0`) into `0..new_locals` and updates
/// `func.locals` so dead slots no longer emit zero-initializers.
pub fn compact_local_slots(func: &mut TealFn) {
    let mut used_order: Vec<i8> = Vec::new();
    let mut seen: HashSet<i8> = HashSet::new();

    for block in &func.blocks {
        for inst in &block.insts {
            match inst.op {
                TealOp::FrameDig(s) | TealOp::FrameBury(s) if s >= 0 => {
                    if seen.insert(s) {
                        used_order.push(s);
                    }
                }
                _ => {}
            }
        }
    }

    let remap: BTreeMap<i8, i8> = used_order
        .iter()
        .enumerate()
        .map(|(new_slot, &old_slot)| (old_slot, new_slot as i8))
        .collect();

    for block in &mut func.blocks {
        for inst in &mut block.insts {
            match &mut inst.op {
                TealOp::FrameDig(s) | TealOp::FrameBury(s) if *s >= 0 => {
                    *s = remap[s];
                }
                _ => {}
            }
        }
    }

    func.locals = used_order.len() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    #[test]
    fn folds_safe_constants_and_preserves_trapping_overflow_or_div_zero() {
        let mut bb0 = TealBlock::new("f_bb0");
        // (10 + 32) * 2 -> 84
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::PushInt(32));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Mul);
        // u64::MAX + 1 must NOT be folded (traps at runtime on AVM)
        bb0.push(TealOp::PushInt(u64::MAX));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::Pop);
        // 5 / 0 must NOT be folded (traps at runtime on AVM)
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Div);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::PushInt(84),
                TealOp::PushInt(u64::MAX),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::Pop,
                TealOp::PushInt(5),
                TealOp::PushInt(0),
                TealOp::Div,
                TealOp::Pop,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn eliminates_algebraic_identities_and_inverts_branches() {
        let mut bb0 = TealBlock::new("f_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Mul);
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Eq); // -> !
        bb0.push(TealOp::BranchZero("f_bb1".to_string())); // !; bz -> bnz
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::RetSub);

        let mut bb1 = TealBlock::new("f_bb1");
        bb1.push(TealOp::PushInt(20));
        bb1.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::PushInt(10),
                TealOp::PushInt(20),
                TealOp::FrameDig(-1),
                TealOp::Select,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn forwards_store_load_both_dead_and_live_and_compacts_slots() {
        // Slot 0: stored and read once, dead after -> elided completely!
        // Slot 1: stored, read immediately, used in `(x + 2) * x` -> `dup; frame_bury 0` (after compaction).
        let mut bb0 = TealBlock::new("f_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::Mul);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 1,
            returns: 1,
            locals: 2,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        // Slot 0 was elided; slot 1 compacted to slot 0 with `dup; frame_bury 0`!
        assert_eq!(func.locals, 1);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::PushInt(5),
                TealOp::Add,
                TealOp::Dup,
                TealOp::FrameBury(0),
                TealOp::PushInt(2),
                TealOp::Add,
                TealOp::FrameDig(0),
                TealOp::Mul,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn cascades_store_load_forwarding_to_eliminate_square_local_slot() {
        // x = a + 5; return x * x -> `frame_dig -1; pushint 5; +; dup; *; retsub` (0 locals!)
        let mut bb0 = TealBlock::new("sq_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::Mul);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "sq".to_string(),
            args: 1,
            returns: 1,
            locals: 1,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        assert_eq!(func.locals, 0);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::PushInt(5),
                TealOp::Add,
                TealOp::Dup,
                TealOp::Mul,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn dse_preserves_store_live_across_mid_block_branch() {
        // Regression test: slot 0 is written with an unknown value BEFORE a mid-block
        // `bz L_exit` where `L_exit` reads slot 0 (with a side-effecting `log` so `select`
        // cannot collapse the branch), and then slot 0 is overwritten AFTER `bz L_exit`.
        // Exact reverse-instruction liveness must NOT mark the first store dead!
        let mut bb0 = TealBlock::new("f_bb0");
        bb0.push(TealOp::Txn("Fee".to_string()));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::BranchZero("f_exit".to_string()));
        bb0.push(TealOp::PushInt(99));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::RetSub);

        let mut exit = TealBlock::new("f_exit");
        exit.push(TealOp::FrameDig(0));
        exit.push(TealOp::Itob);
        exit.push(TealOp::Log);
        exit.push(TealOp::PushInt(1));
        exit.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 1,
            returns: 1,
            locals: 1,
            blocks: vec![bb0, exit],
        };

        optimize_fn(&mut func);

        // First `frame_bury 0` must remain (`txn Fee` is needed if `bz f_exit` is taken),
        // while the second `frame_bury 0; frame_dig 0` before `retsub` is elided.
        assert_eq!(func.locals, 1);
        let ops0: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert!(
            ops0.contains(&TealOp::FrameBury(0)),
            "first store to slot 0 must stay live across mid-block bz: {ops0:?}"
        );
        assert!(ops0.contains(&TealOp::PushInt(99)));
    }

    #[test]
    fn reorders_out_of_order_chain_threads_trampolines_and_folds_err_branches() {
        let mut bb0 = TealBlock::new("f_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::BranchZero("f_err".to_string()));
        bb0.push(TealOp::Branch("f_tramp".to_string()));

        let mut bb_end = TealBlock::new("f_end");
        bb_end.push(TealOp::RetSub);

        let mut bb_tramp = TealBlock::new("f_tramp");
        bb_tramp.push(TealOp::Branch("f_body".to_string()));

        let mut bb_err = TealBlock::new("f_err");
        bb_err.push(TealOp::Err);

        let mut bb_body = TealBlock::new("f_body");
        bb_body.push(TealOp::FrameDig(-1));
        bb_body.push(TealOp::PushInt(1));
        bb_body.push(TealOp::Add);
        bb_body.push(TealOp::Branch("f_end".to_string()));

        let mut func = TealFn {
            name: "f".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb_end, bb_tramp, bb_err, bb_body],
        };

        optimize_fn(&mut func);

        assert_eq!(func.blocks.len(), 1);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::Assert,
                TealOp::FrameDig(-1),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn preserves_trapping_exp_shift_concat_extract_getbit_setbit_and_btoi_overflows() {
        // Every one of these traps on AVM; the optimizer must NEVER fold them into a value.
        let mut bb0 = TealBlock::new("f_bb0");
        // 2^64 overflow & 0^0 undefined
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::PushInt(64));
        bb0.push(TealOp::Exp);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Exp);
        bb0.push(TealOp::Pop);
        // shift >= 64
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::PushInt(64));
        bb0.push(TealOp::Shl);
        bb0.push(TealOp::Pop);
        // concat > 4096 bytes
        bb0.push(TealOp::PushBytes(vec![0u8; 3000]));
        bb0.push(TealOp::PushBytes(vec![0u8; 2000]));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Pop);
        // extract OOB
        bb0.push(TealOp::PushBytes(vec![0xab]));
        bb0.push(TealOp::Extract(0, 5));
        bb0.push(TealOp::Pop);
        // getbit / setbit OOB
        bb0.push(TealOp::PushBytes(vec![0xff]));
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::GetBit);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(42));
        bb0.push(TealOp::PushInt(64));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::SetBit);
        bb0.push(TealOp::Pop);
        // btoi on 9 bytes
        bb0.push(TealOp::PushBytes(vec![1, 0, 0, 0, 0, 0, 0, 0, 0]));
        bb0.push(TealOp::Btoi);
        bb0.push(TealOp::Pop);
        // x / x and x b^ x must not be identity-folded
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::Div);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(ops.iter().filter(|o| matches!(o, TealOp::Exp)).count(), 2);
        assert!(ops.contains(&TealOp::Shl));
        assert!(ops.contains(&TealOp::Concat));
        assert!(ops.contains(&TealOp::Extract(0, 5)));
        assert!(ops.contains(&TealOp::GetBit));
        assert!(ops.contains(&TealOp::SetBit));
        assert!(ops.contains(&TealOp::Btoi));
        assert!(ops.contains(&TealOp::Div));
    }
}
