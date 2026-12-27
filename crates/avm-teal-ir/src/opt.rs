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
use crate::ir::{StackEffect, TealBlock, TealFn, TealInst, TealOp, TealProgram};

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
/// 1. Fixed-point interprocedural loop:
///    - Per-function peephole + DPE + liveness frame opt + SCCP/IPCE + select + CFG + slot compaction
///    - Pure 1-arg identity call elimination (`proto 1 1; frame_dig -1; retsub`)
///    - Dead subroutine pruning (unreachable from `program.entry`)
///    - Identical Code Folding (ICF)
///    - Interprocedural Constant Argument Propagation (IPCP) & Dead Argument Elimination (DAE)
/// 2. Frequency-sorted `intcblock` / `bytecblock` constant pooling (with repeated `itob+concat` folding)
/// 3. Bytecode packing (`pushints`, `pushbytess`, `dupn`, `popn`)
pub fn optimize_program(program: &mut TealProgram) {
    const MAX_INTERPROC_ROUNDS: usize = 16;

    for _ in 0..MAX_INTERPROC_ROUNDS {
        let mut round_changed = false;

        // Optimize each function with a snapshot of the program for IPCE and call signatures.
        let mut fn_changed = true;
        let mut fn_passes = 0;
        while fn_changed && fn_passes < 8 {
            fn_changed = false;
            fn_passes += 1;
            let snapshot = program.clone();
            let ipce = crate::sccp::IpceContext::from_program(&snapshot);
            let callee_sigs = build_callee_sigs(&snapshot);
            for func in &mut program.functions {
                if optimize_fn_inner(func, &callee_sigs, Some(&ipce)) {
                    fn_changed = true;
                    round_changed = true;
                }
            }
        }

        if eliminate_identity_calls(program) {
            round_changed = true;
        }

        let before_fns = program.functions.len();
        prune_unreachable_functions(program);
        if program.functions.len() != before_fns {
            round_changed = true;
        }

        if crate::icf::fold_identical_functions(program) > 0 {
            round_changed = true;
        }

        if crate::ipa::run_ipa(program) {
            round_changed = true;
        }

        if crate::inline::inline_post_alloc(program) > 0 {
            round_changed = true;
        }

        if !round_changed {
            break;
        }
    }

    crate::lstack::lower_program_to_lstack(program);
    crate::constpool::pool_constants(program);
    pack_bytecode(program);
}

pub(crate) fn build_callee_sigs(program: &TealProgram) -> HashMap<String, (u8, u8)> {
    program
        .functions
        .iter()
        .map(|f| (f.name.clone(), (f.args, f.returns)))
        .collect()
}

/// Post-constant-pooling bytecode packing pass: combines 3+ consecutive `PushInt` into
/// `PushInts`, 3+ consecutive `PushBytes` into `PushBytess`, and 3+ consecutive `Dup`
/// into `DupN`.
pub(crate) fn pack_bytecode(program: &mut TealProgram) {
    for func in &mut program.functions {
        for block in &mut func.blocks {
            pack_block(block);
        }
    }
}

fn pack_block(block: &mut TealBlock) {
    let mut i = 0;
    while i < block.insts.len() {
        // Pack `Swap; Pop` -> `Bury(1)` (same 2 bytes, 1 fewer op).
        if i + 1 < block.insts.len()
            && matches!(
                (&block.insts[i].op, &block.insts[i + 1].op),
                (TealOp::Swap, TealOp::Pop)
            )
        {
            block.insts[i].op = TealOp::Bury(1);
            block.insts.remove(i + 1);
            i += 1;
            continue;
        }

        // Pack repeated identical `IntC(idx)` -> `IntC(idx); DupN(k - 1)` when smaller:
        // - `idx <= 3` (1 B each): profitable for `k >= 4` (`1 + 2 = 3 B < 4 B`).
        // - `idx >= 4` (2 B each): profitable for `k >= 3` (`2 + 2 = 4 B < 6 B`).
        if let TealOp::IntC(idx) = block.insts[i].op {
            let mut j = i + 1;
            while j < block.insts.len()
                && j - i < 256
                && block.insts[j].op == TealOp::IntC(idx)
            {
                j += 1;
            }
            let count = j - i;
            let threshold = if idx <= 3 { 4 } else { 3 };
            if count >= threshold {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    (i + 1)..j,
                    std::iter::once(TealInst {
                        op: TealOp::DupN((count - 1) as u8),
                        span,
                        comment: None,
                    }),
                );
                i += 2;
                continue;
            }
        }

        // Pack repeated identical `ByteC(idx)` -> `ByteC(idx); DupN(k - 1)` when smaller.
        if let TealOp::ByteC(idx) = block.insts[i].op {
            let mut j = i + 1;
            while j < block.insts.len()
                && j - i < 256
                && block.insts[j].op == TealOp::ByteC(idx)
            {
                j += 1;
            }
            let count = j - i;
            let threshold = if idx <= 3 { 4 } else { 3 };
            if count >= threshold {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    (i + 1)..j,
                    std::iter::once(TealInst {
                        op: TealOp::DupN((count - 1) as u8),
                        span,
                        comment: None,
                    }),
                );
                i += 2;
                continue;
            }
        }

        // Pack 3+ consecutive `PushInt`:
        // - If all identical: `PushInt(v); DupN(k - 1)` (`1 + vlen + 2` B, strictly beats
        //   `PushInts([v; k])` = `2 + k * vlen` whenever `k >= 3`).
        // - Otherwise: `PushInts(vals)` (saves N - 2 bytes).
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
                let first = vals[0];
                let all_same = vals.iter().all(|&v| v == first);
                let span = block.insts[i].span.clone();
                if all_same {
                    block.insts.splice(
                        (i + 1)..j,
                        std::iter::once(TealInst {
                            op: TealOp::DupN((vals.len() - 1) as u8),
                            span,
                            comment: None,
                        }),
                    );
                    i += 2;
                } else {
                    block.insts.splice(
                        i..j,
                        std::iter::once(TealInst {
                            op: TealOp::PushInts(vals),
                            span,
                            comment: None,
                        }),
                    );
                    i += 1;
                }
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

        // Pack 3+ consecutive `Pop` -> `PopN` (saves N - 2 bytes).
        if matches!(block.insts[i].op, TealOp::Pop) {
            let mut j = i;
            while j < block.insts.len()
                && j - i < 255
                && matches!(block.insts[j].op, TealOp::Pop)
            {
                j += 1;
            }
            let count = j - i;
            if count >= 3 {
                let span = block.insts[i].span.clone();
                block.insts.splice(
                    i..j,
                    std::iter::once(TealInst {
                        op: TealOp::PopN(count as u8),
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
    let _ = optimize_fn_inner(func, &HashMap::new(), None);
}

/// Same as [`optimize_fn`], but supplies known subroutine `(args, returns)` signatures and
/// optional [`crate::sccp::IpceContext`] for IPCE and cross-call DPE.
/// Returns `true` if `func` was modified.
pub(crate) fn optimize_fn_inner(
    func: &mut TealFn,
    callee_sigs: &HashMap<String, (u8, u8)>,
    ipce: Option<&crate::sccp::IpceContext<'_>>,
) -> bool {
    let mut any_changed = false;
    for _ in 0..4 {
        for _ in 0..MAX_OPT_ITERS {
            let mut changed = false;
            changed |= cfg::truncate_after_terminator(func);
            changed |= cfg::prune_unreachable_blocks(func);
            changed |= cfg::thread_jumps(func);
            changed |= peephole_fn_ops(func);
            changed |= eliminate_dead_pure_pushes(func, callee_sigs);
            changed |= liveness_frame_opt(func, callee_sigs);
            changed |= crate::sccp::sccp_fn_with_ipce(func, ipce);
            changed |= peephole_fn_ops(func);
            changed |= eliminate_dead_pure_pushes(func, callee_sigs);
            changed |= cfg::fold_diamonds_to_select(func);
            changed |= cfg::reorder_and_clean_blocks(func);
            if !changed {
                break;
            }
            any_changed = true;
        }
        if !cfg::fold_eq_chains_to_match(func) {
            break;
        }
        any_changed = true;
    }

    let before_locals = func.locals;
    compact_local_slots(func);
    if func.locals != before_locals {
        any_changed = true;
    }
    any_changed
}

/// Intra-block stack-level Dead Pure-Push Elimination (DPE).
///
/// Tracks pure 0-in 1-out pushes (`PushInt`, `PushBytes`, `IntC`, `ByteC`, `FrameDig`,
/// `Txn`, `Global`), `Dig(n)`, and `Dup` (lower copy) by relative stack slot. Whenever a
/// `Pop` discards a slot that was never read, written, swapped, or indexed across since
/// its creation, both the producer and the `Pop` are deleted.
pub(crate) fn eliminate_dead_pure_pushes(
    func: &mut TealFn,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> bool {
    let mut changed = false;
    for block in &mut func.blocks {
        while eliminate_dead_pure_pushes_block(block, callee_sigs)
            || eliminate_dead_pure_regions_block(block)
        {
            changed = true;
        }
    }
    changed
}

/// Deletes any contiguous slice `[start..=end]` inside `block` consisting exclusively of
/// pure, non-trapping, type-independent stack/constant ops that starts at relative height 0,
/// never reads or modifies any slot below height 0, and returns to relative height 0.
fn eliminate_dead_pure_regions_block(block: &mut TealBlock) -> bool {
    let n = block.insts.len();
    for start in 0..n {
        if !block.insts[start].op.is_pure_push()
            && !matches!(
                block.insts[start].op,
                TealOp::PushInts(_) | TealOp::PushBytess(_)
            )
        {
            continue;
        }
        let mut h: usize = 0;
        let mut end_match: Option<usize> = None;
        for (j, inst) in block.insts.iter().enumerate().skip(start) {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            let is_pure_stack_op = inst.op.is_pure_push()
                || matches!(
                    inst.op,
                    TealOp::PushInts(_)
                        | TealOp::PushBytess(_)
                        | TealOp::Pop
                        | TealOp::PopN(_)
                        | TealOp::Dup
                        | TealOp::Dup2
                        | TealOp::DupN(_)
                        | TealOp::Swap
                        | TealOp::Dig(_)
                        | TealOp::Bury(1..)
                        | TealOp::Cover(_)
                        | TealOp::Uncover(_)
                );
            if !is_pure_stack_op {
                break;
            }
            let StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } = inst.op.stack_effect(|_| None)
            else {
                break;
            };
            if h < min_depth {
                break;
            }
            h = h - pops + pushes;
            if h == 0 {
                end_match = Some(j);
                break;
            }
        }
        if let Some(end) = end_match {
            block.insts.drain(start..=end);
            return true;
        }
    }
    false
}

fn eliminate_dead_pure_pushes_block(
    block: &mut TealBlock,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> bool {
    #[derive(Clone, Copy)]
    struct Candidate {
        inst_idx: usize,
        slot: isize,
    }

    let mut height: isize = 0;
    let mut candidates: Vec<Candidate> = Vec::new();

    for (i, inst) in block.insts.iter().enumerate() {
        if matches!(inst.op, TealOp::Comment(_)) {
            continue;
        }

        if matches!(inst.op, TealOp::Pop) {
            let popped_slot = height - 1;
            if let Some(cand) = candidates.iter().rev().find(|c| c.slot == popped_slot) {
                let prod_idx = cand.inst_idx;
                block.insts.remove(i);
                block.insts.remove(prod_idx);
                return true;
            }
            candidates.retain(|c| c.slot < popped_slot);
            height -= 1;
            continue;
        }

        // `bury 1` (and `swap; pop`) discard slot `height - 2` without reading it, moving
        // TOS into its place. If slot `height - 2` is an untouched pure-push candidate,
        // deleting both the producer and the `bury 1` / `swap; pop` is an exact no-op.
        if matches!(inst.op, TealOp::Bury(1)) {
            let discarded_slot = height - 2;
            if let Some(cand) = candidates.iter().rev().find(|c| c.slot == discarded_slot) {
                let prod_idx = cand.inst_idx;
                block.insts.remove(i);
                block.insts.remove(prod_idx);
                return true;
            }
        } else if matches!(inst.op, TealOp::Swap)
            && let Some(next_i) = ((i + 1)..block.insts.len())
                .find(|&j| !matches!(block.insts[j].op, TealOp::Comment(_)))
            && matches!(block.insts[next_i].op, TealOp::Pop)
        {
            let discarded_slot = height - 2;
            if let Some(cand) = candidates.iter().rev().find(|c| c.slot == discarded_slot) {
                let prod_idx = cand.inst_idx;
                block.insts.remove(next_i);
                block.insts.remove(i);
                block.insts.remove(prod_idx);
                return true;
            }
        }

        match inst.op.stack_effect(|lbl| callee_sigs.get(lbl).copied()) {
            StackEffect::ControlFlow => {
                candidates.clear();
                height = 0;
            }
            StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } => {
                let lowest_touched = height - (min_depth as isize);
                candidates.retain(|c| c.slot < lowest_touched);

                if inst.op.is_pure_push() || matches!(inst.op, TealOp::Dig(_)) {
                    candidates.push(Candidate {
                        inst_idx: i,
                        slot: height,
                    });
                } else if matches!(inst.op, TealOp::Dup) {
                    // Lower copy sits at `height - 1` untouched while upper copy is used.
                    candidates.push(Candidate {
                        inst_idx: i,
                        slot: height - 1,
                    });
                }

                height = height - (pops as isize) + (pushes as isize);
            }
        }
    }

    false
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

pub(crate) fn peephole_fn_ops(func: &mut TealFn) -> bool {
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

    // 1-instruction stack-op canonicalizations (1-byte equivalents or no-ops).
    for &i0 in &real {
        match block.insts[i0].op {
            TealOp::Cover(0) | TealOp::Uncover(0) => {
                block.insts.remove(i0);
                return true;
            }
            TealOp::Cover(1) | TealOp::Uncover(1) => {
                block.insts[i0].op = TealOp::Swap;
                return true;
            }
            TealOp::Dig(0) => {
                block.insts[i0].op = TealOp::Dup;
                return true;
            }
            TealOp::Bury(0) => {
                block.insts[i0].op = TealOp::Pop;
                return true;
            }
            _ => {}
        }
    }

    // Variable-length dead-permutation cleanup:
    // - `cover k` / `uncover k` followed by `k + 1` consecutive `Pop`s -> remove the cover/uncover.
    // - `cover k` (`k >= 2`) followed by `k` consecutive `Pop`s -> `bury k` + `(k - 1)` `Pop`s (-1 B, -1 op).
    // - `bury k` followed by `k` consecutive `Pop`s -> replace `bury k` with `Pop` (k + 1 pops).
    for pos in 0..real.len() {
        let i0 = real[pos];
        match block.insts[i0].op {
            TealOp::Cover(k) | TealOp::Uncover(k) if k >= 1 => {
                let need = usize::from(k) + 1;
                if pos + need < real.len()
                    && (1..=need).all(|off| matches!(block.insts[real[pos + off]].op, TealOp::Pop))
                {
                    block.insts.remove(i0);
                    return true;
                }
                if let TealOp::Cover(ck) = block.insts[i0].op
                    && ck >= 2
                {
                    let k_pops = usize::from(ck);
                    if pos + k_pops < real.len()
                        && (1..=k_pops)
                            .all(|off| matches!(block.insts[real[pos + off]].op, TealOp::Pop))
                    {
                        block.insts[i0].op = TealOp::Bury(ck);
                        block.insts.remove(real[pos + k_pops]);
                        return true;
                    }
                }
            }
            TealOp::Bury(k) if k >= 1 => {
                let need = usize::from(k);
                if pos + need < real.len()
                    && (1..=need).all(|off| matches!(block.insts[real[pos + off]].op, TealOp::Pop))
                {
                    block.insts[i0].op = TealOp::Pop;
                    return true;
                }
            }
            _ => {}
        }
    }

    // 7-instruction pattern: `itob; pushint P; bzero; swap; concat; pushint P; extract_uint64`
    // (when `P <= 4088`, so `bzero(P)` and `concat` can never trap) -> no-op!
    for w in real.windows(7) {
        if let (
            TealOp::Itob,
            TealOp::PushInt(p1),
            TealOp::BZero,
            TealOp::Swap,
            TealOp::Concat,
            TealOp::PushInt(p2),
            TealOp::ExtractUint64,
        ) = (
            &block.insts[w[0]].op,
            &block.insts[w[1]].op,
            &block.insts[w[2]].op,
            &block.insts[w[3]].op,
            &block.insts[w[4]].op,
            &block.insts[w[5]].op,
            &block.insts[w[6]].op,
        ) && p1 == p2
            && *p1 <= 4088
        {
            for &idx in w.iter().rev() {
                block.insts.remove(idx);
            }
            return true;
        }
    }

    // 6-instruction pattern: associative left-prefix constant concat:
    // `pushbytes C2; swap; concat; pushbytes C1; swap; concat` -> `pushbytes (C1 || C2); swap; concat`.
    for w in real.windows(6) {
        if let (
            TealOp::PushBytes(c2),
            TealOp::Swap,
            TealOp::Concat,
            TealOp::PushBytes(c1),
            TealOp::Swap,
            TealOp::Concat,
        ) = (
            &block.insts[w[0]].op,
            &block.insts[w[1]].op,
            &block.insts[w[2]].op,
            &block.insts[w[3]].op,
            &block.insts[w[4]].op,
            &block.insts[w[5]].op,
        ) && c1.len() + c2.len() <= 4096
        {
            let mut combined = Vec::with_capacity(c1.len() + c2.len());
            combined.extend_from_slice(c1);
            combined.extend_from_slice(c2);
            block.insts[w[0]].op = TealOp::PushBytes(combined);
            block.insts.remove(w[5]);
            block.insts.remove(w[4]);
            block.insts.remove(w[3]);
            return true;
        }
    }

    // 4-instruction patterns:
    for w in real.windows(4) {
        let (i0, i1, i2, i3) = (w[0], w[1], w[2], w[3]);
        // `uncover 2; pop; pop; pop` / `cover 2; pop; pop; pop` -> `pop; pop; pop`.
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

        // `dup; uncover 2; pop; pop` -> `bury 1` (5 B -> 2 B: `[a, b]` -> `[b, b, a]` -> `[b]`).
        if matches!(
            (
                &block.insts[i0].op,
                &block.insts[i1].op,
                &block.insts[i2].op,
                &block.insts[i3].op
            ),
            (TealOp::Dup, TealOp::Uncover(2), TealOp::Pop, TealOp::Pop)
        ) {
            block.insts[i0].op = TealOp::Bury(1);
            block.insts.remove(i3);
            block.insts.remove(i2);
            block.insts.remove(i1);
            return true;
        }

        // Associative right-suffix constant concat:
        // `pushbytes C1; concat; pushbytes C2; concat` -> `pushbytes (C1 || C2); concat`.
        if let (
            TealOp::PushBytes(c1),
            TealOp::Concat,
            TealOp::PushBytes(c2),
            TealOp::Concat,
        ) = (
            &block.insts[i0].op,
            &block.insts[i1].op,
            &block.insts[i2].op,
            &block.insts[i3].op,
        ) && c1.len() + c2.len() <= 4096
        {
            let mut combined = Vec::with_capacity(c1.len() + c2.len());
            combined.extend_from_slice(c1);
            combined.extend_from_slice(c2);
            block.insts[i0].op = TealOp::PushBytes(combined);
            block.insts.remove(i3);
            block.insts.remove(i2);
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

        // 5b. `dup2; pop; pop` -> no-op (3 B -> 0 B).
        if matches!(
            (op0, op1, op2),
            (TealOp::Dup2, TealOp::Pop, TealOp::Pop)
        ) {
            block.insts.remove(i2);
            block.insts.remove(i1);
            block.insts.remove(i0);
            return true;
        }

        // 5b0. `dup; bury 2; pop` -> `bury 1` (4 B -> 2 B: `[a, b]` -> `[a, b, b]` -> `[b, b]` -> `[b]`).
        if matches!(
            (op0, op1, op2),
            (TealOp::Dup, TealOp::Bury(2), TealOp::Pop)
        ) {
            block.insts[i0].op = TealOp::Bury(1);
            block.insts.remove(i2);
            block.insts.remove(i1);
            return true;
        }

        // 5b'. `dup; (frame_bury S | log | assert); pop` -> `(frame_bury S | log | assert)`.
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

        // 5d. `<pure_push>; swap; pop` -> `pop; <pure_push>` (saves 1 B and exposes `pop` to DPE).
        if op0.is_pure_push() && matches!((op1, op2), (TealOp::Swap, TealOp::Pop)) {
            let push_inst = block.insts[i0].clone();
            let pop_inst = block.insts[i2].clone();
            block.insts[i0] = pop_inst;
            block.insts[i1] = push_inst;
            block.insts.remove(i2);
            return true;
        }

        // 5e. `<pure_push>; uncover d; pop` (d >= 2) -> `uncover (d-1); pop; <pure_push>`
        //     (shrinks `d`, turns `d == 2` into `swap; pop`, and floats `pop` toward DPE).
        if op0.is_pure_push()
            && let (TealOp::Uncover(d), TealOp::Pop) = (op1, op2)
            && *d >= 2
        {
            let push_inst = block.insts[i0].clone();
            let pop_inst = block.insts[i2].clone();
            let span = block.insts[i1].span.clone();
            let new_uncover = if *d == 2 {
                TealOp::Swap
            } else {
                TealOp::Uncover(*d - 1)
            };
            block.insts[i0] = TealInst {
                op: new_uncover,
                span,
                comment: None,
            };
            block.insts[i1] = pop_inst;
            block.insts[i2] = push_inst;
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
                | (TealOp::Dup, TealOp::Bury(1))
                | (TealOp::Dig(_), TealOp::Pop)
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
            // `dup; swap` -> `dup` (2 B -> 1 B).
            (TealOp::Dup, TealOp::Swap) => {
                block.insts.remove(i1);
                return true;
            }
            // `swap; bury 1` -> `pop` (3 B -> 1 B).
            (TealOp::Swap, TealOp::Bury(1)) => {
                block.insts[i0].op = TealOp::Pop;
                block.insts.remove(i1);
                return true;
            }
            // `bury 1; pop` -> `pop; pop` (3 B -> 2 B, exposes pops to DPE).
            (TealOp::Bury(1), TealOp::Pop) => {
                block.insts[i0].op = TealOp::Pop;
                return true;
            }
            // `<pure_push>; bury 1` -> `pop; <pure_push>` (saves 1 B and exposes pop to DPE).
            (op0_push, TealOp::Bury(1)) if op0_push.is_pure_push() => {
                let push_inst = block.insts[i0].clone();
                let span = block.insts[i1].span.clone();
                block.insts[i0] = TealInst {
                    op: TealOp::Pop,
                    span,
                    comment: None,
                };
                block.insts[i1] = push_inst;
                return true;
            }
            // `frame_dig S; frame_dig S` -> `frame_dig S; dup` (4 B -> 3 B).
            (TealOp::FrameDig(s1), TealOp::FrameDig(s2)) if s1 == s2 => {
                block.insts[i1].op = TealOp::Dup;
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
pub(crate) fn compute_frame_liveness(func: &TealFn) -> Vec<BTreeSet<i8>> {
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
pub(crate) fn eval_block_liveness_backwards(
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
fn liveness_frame_opt(func: &mut TealFn, callee_sigs: &HashMap<String, (u8, u8)>) -> bool {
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

    // 0. Eliminate redundant entry zero-initializations (`pushint 0; frame_bury s` on a
    //    slot `s >= 0` that has not yet been written in `blocks[0]`, provided no branch
    //    jumps back to `blocks[0]`), since AVM `proto` (and `lstack`) zero-init all
    //    locals on function entry.
    if func.locals > 0 && !block_zero_is_targeted(func) {
        let block0 = &mut func.blocks[0];
        let real0: Vec<usize> = block0
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();
        let mut written: HashSet<i8> = HashSet::new();
        for pos in 0..real0.len() {
            let idx = real0[pos];
            match &block0.insts[idx].op {
                TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::RetSub
                | TealOp::Return
                | TealOp::Err => break,
                TealOp::PushInt(0) if pos + 1 < real0.len() => {
                    let next_idx = real0[pos + 1];
                    if let TealOp::FrameBury(s) = block0.insts[next_idx].op
                        && s >= 0
                        && !written.contains(&s)
                    {
                        block0.insts.remove(next_idx);
                        block0.insts.remove(idx);
                        return true;
                    }
                }
                TealOp::FrameBury(s) if *s >= 0 => {
                    written.insert(*s);
                }
                _ => {}
            }
        }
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

        // 3. Store-load forwarding:
        //    - `frame_bury s; pop; frame_dig s` (dead after) -> `bury 1` (5 B / 3 ops -> 2 B / 1 op)
        //    - adjacent `frame_bury s; frame_dig s` (ignoring comments).
        let real: Vec<usize> = block
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        for w in real.windows(3) {
            let (i0, i1, i2) = (w[0], w[1], w[2]);
            if let (TealOp::FrameBury(s0), TealOp::Pop, TealOp::FrameDig(s2)) = (
                &block.insts[i0].op,
                &block.insts[i1].op,
                &block.insts[i2].op,
            ) && s0 == s2
                && !live_after[i2].contains(s0)
            {
                let span = block.insts[i0].span.clone();
                block.insts[i0] = TealInst {
                    op: TealOp::Bury(1),
                    span,
                    comment: None,
                };
                block.insts.remove(i2);
                block.insts.remove(i1);
                return true;
            }
        }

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

    // 4. Post-allocation intra-block frame slot demotion (catches chains exposed by
    //    `inline_post_alloc`, `sccp`, `fold_diamonds_to_select`, and block merging).
    crate::stackify::demote_intra_block_frame_slots(func, callee_sigs, &live_after_per_block)
}

fn block_zero_is_targeted(func: &TealFn) -> bool {
    let Some(lbl0) = func.blocks.first().map(|b| b.label.as_str()) else {
        return false;
    };
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l)
                    if l == lbl0 =>
                {
                    return true;
                }
                TealOp::Switch(ls) | TealOp::Match(ls) if ls.iter().any(|l| l == lbl0) => {
                    return true;
                }
                _ => {}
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
            (
                op @ (TealOp::PushInt(_)
                | TealOp::PushBytes(_)
                | TealOp::Txn(_)
                | TealOp::Global(_)),
                TealOp::FrameBury(dst),
            ) => Some((op.clone(), *dst)),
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
        let is_cheap_multi = matches!(const_op, TealOp::PushInt(v) if v < 128)
            || matches!(const_op, TealOp::PushBytes(ref b) if b.is_empty() || (b.len() == 1 && read_indices.len() <= 6))
            || matches!(const_op, TealOp::Txn(_) | TealOp::Global(_));
        let can_inline = dead_after_last_read
            && (!hit_branch_or_overwrite || overwritten || !live_after[last_read].contains(&dst))
            && (read_indices.len() == 1 || is_cheap_multi);

        if can_inline {
            // Double-check no branch appeared between `i1` and `last_read` where `dst` was live.
            // (Our loop breaks on the first branch, so `read_indices` are guaranteed before any branch.)
            for idx in read_indices {
                block.insts[idx].op = const_op.clone();
            }
            return true;
        }
    }

    // C) Intra-block single-use `pushint N; bzero; frame_bury dst` forwarding (N <= 4096):
    //    Replaces the single `frame_dig dst` with `pushint N; bzero` when `dst` is dead
    //    afterward, letting DSE eliminate `frame_bury dst` and the original `bzero` (saves 4 B
    //    and exposes `bzero(P) || itob(x)` to peepholes).
    for pos in 0..real.len().saturating_sub(2) {
        let i0 = real[pos];
        let i1 = real[pos + 1];
        let i2 = real[pos + 2];
        let (TealOp::PushInt(n), TealOp::BZero, TealOp::FrameBury(dst)) = (
            &block.insts[i0].op,
            &block.insts[i1].op,
            &block.insts[i2].op,
        ) else {
            continue;
        };
        if *n > 4096 {
            continue;
        }
        let n = *n;
        let dst = *dst;

        let mut read_indices: Vec<usize> = Vec::new();
        for &j in &real[(pos + 3)..] {
            match &block.insts[j].op {
                TealOp::FrameDig(s) if *s == dst => {
                    read_indices.push(j);
                    if read_indices.len() > 1 {
                        break;
                    }
                }
                TealOp::FrameBury(s) if *s == dst => break,
                TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::RetSub
                | TealOp::Return
                | TealOp::Err => break,
                _ => {}
            }
        }

        if read_indices.len() == 1 {
            let read_idx = read_indices[0];
            if !live_after[read_idx].contains(&dst) {
                let span = block.insts[read_idx].span.clone();
                block.insts.splice(
                    read_idx..=read_idx,
                    [
                        TealInst {
                            op: TealOp::PushInt(n),
                            span: span.clone(),
                            comment: None,
                        },
                        TealInst {
                            op: TealOp::BZero,
                            span,
                            comment: None,
                        },
                    ],
                );
                return true;
            }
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

        // Both slot 0 and slot 1 are purely intra-block: slot 0 elides and slot 1 is
        // demoted to the evaluation stack (`dup; pushint 2; +; *`, 0 locals!).
        assert_eq!(func.locals, 0);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::PushInt(5),
                TealOp::Add,
                TealOp::Dup,
                TealOp::PushInt(2),
                TealOp::Add,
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

    #[test]
    fn dpe_eliminates_unused_keys_and_dup_but_preserves_dug_slots() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Unused key_a and key_b pushed, key_c dup'd and used in app_global_put, then all 3 popped!
        bb0.push(TealOp::PushBytes(b"key_a".to_vec()));
        bb0.push(TealOp::PushBytes(b"key_b".to_vec()));
        bb0.push(TealOp::PushBytes(b"key_c".to_vec()));
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::PushInt(42));
        bb0.push(TealOp::AppGlobalPut);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::Pop);
        // Push a value that IS read by `dig 1` before being popped -> must stay!
        bb0.push(TealOp::PushInt(7));
        bb0.push(TealOp::PushInt(9));
        bb0.push(TealOp::Dig(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        // key_a, key_b, dup, and all three pops are gone; 7 + 9 folds cleanly to 16!
        assert_eq!(
            ops,
            vec![
                TealOp::PushBytes(b"key_c".to_vec()),
                TealOp::PushInt(42),
                TealOp::AppGlobalPut,
                TealOp::PushInt(16),
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn folds_bnz_err_to_assert_associative_concat_and_packs_popn() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::Txn("NumAppArgs".to_string()));
        bb0.push(TealOp::BranchNonZero("approval_bb1".to_string()));
        bb0.push(TealOp::Err);

        let mut bb1 = TealBlock::new("approval_bb1");
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 0));
        bb1.push(TealOp::PushBytes(vec![0xaa, 0xbb]));
        bb1.push(TealOp::Concat);
        bb1.push(TealOp::PushBytes(vec![0xcc, 0xdd]));
        bb1.push(TealOp::Concat);
        bb1.push(TealOp::Log);
        // 3 non-pure values popped -> packs into `popn 3`
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 3));
        bb1.push(TealOp::Pop);
        bb1.push(TealOp::Pop);
        bb1.push(TealOp::Pop);
        bb1.push(TealOp::PushInt(1));
        bb1.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0, bb1],
            }],
        );

        optimize_program(&mut prog);

        assert_eq!(prog.functions[0].blocks.len(), 1);
        let ops: Vec<TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| i.op.clone())
            .collect();
        assert!(ops.contains(&TealOp::Assert));
        assert!(!ops.contains(&TealOp::Err));
        assert!(ops.contains(&TealOp::PushBytes(vec![0xaa, 0xbb, 0xcc, 0xdd])));
        assert!(ops.contains(&TealOp::PopN(3)));
    }

    #[test]
    fn dpe_eliminates_dead_pure_push_overwritten_by_bury1_or_swap_pop() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Dead `pushbytes ""` overwritten by `bury 1` (classic `head = Bytes::empty(); head = enc`)
        bb0.push(TealOp::PushBytes(vec![]));
        bb0.push(TealOp::Txn("NumAppArgs".to_string()));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::Bury(1));
        bb0.push(TealOp::Log);
        // Dead `pushbytes ""` discarded by `swap; pop`
        bb0.push(TealOp::PushBytes(vec![]));
        bb0.push(TealOp::Txn("Fee".to_string()));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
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
                TealOp::Txn("NumAppArgs".to_string()),
                TealOp::Itob,
                TealOp::Log,
                TealOp::Txn("Fee".to_string()),
                TealOp::Itob,
                TealOp::Log,
                TealOp::PushInt(1),
                TealOp::RetSub,
            ]
        );
    }
}
