//! Single-use intra-block stackification pass for `avm-teal-ir`.
//!
//! Identifies virtual locals (`LocalSet(v)` / `LocalGet(v)`) that are defined once and
//! consumed once within the same basic block, where the intervening instructions maintain
//! LIFO stack discipline without control-flow transfers, and keeps them directly on the
//! AVM evaluation stack instead of allocating frame slots.
//!
//! Also turns dead stores to write-only virtual locals into `Pop`.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ir::{StackEffect, TealBlock, TealFn, TealOp, TealProgram};

/// Runs single-use stackification across every function in `program`.
pub fn stackify_program(program: &mut TealProgram) {
    let callee_sigs: HashMap<String, (u8, u8)> = program
        .functions
        .iter()
        .map(|f| (f.name.clone(), (f.args, f.returns)))
        .collect();

    for func in &mut program.functions {
        stackify_fn(func, &callee_sigs);
    }
}

/// Merges consecutive blocks `(blocks[i], blocks[i + 1])` whenever `blocks[i]` falls
/// through to `blocks[i + 1]` and no branch or switch targets `blocks[i + 1].label`.
///
/// This exposes straight-line code split by MIR `Call` or fused `Assert` terminators
/// to intra-block single-use stackification without changing control flow.
pub fn merge_linear_blocks(func: &mut TealFn) {
    if func.blocks.len() < 2 {
        return;
    }

    let mut targeted: HashSet<String> = HashSet::new();
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l) => {
                    targeted.insert(l.clone());
                }
                TealOp::Switch(ls) | TealOp::Match(ls) => {
                    for l in ls {
                        targeted.insert(l.clone());
                    }
                }
                _ => {}
            }
        }
    }

    let mut i = 0;
    while i + 1 < func.blocks.len() {
        let last_real_op = func.blocks[i]
            .insts
            .iter()
            .rev()
            .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
            .map(|inst| &inst.op);
        let falls_through = !matches!(
            last_real_op,
            Some(TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err)
        );
        let next_untargeted = !targeted.contains(&func.blocks[i + 1].label);

        if falls_through && next_untargeted {
            let next_block = func.blocks.remove(i + 1);
            func.blocks[i].insts.extend(next_block.insts);
        } else {
            i += 1;
        }
    }
}

/// Runs single-use and shallow multi-use stackification on a single [`TealFn`].
pub fn stackify_fn(func: &mut TealFn, callee_sigs: &HashMap<String, (u8, u8)>) {
    merge_linear_blocks(func);

    loop {
        let mut defs: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
        let mut uses: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();

        for (b_idx, block) in func.blocks.iter().enumerate() {
            for (i_idx, inst) in block.insts.iter().enumerate() {
                match inst.op {
                    TealOp::LocalSet(v) => defs.entry(v).or_default().push((b_idx, i_idx)),
                    TealOp::LocalGet(v) => uses.entry(v).or_default().push((b_idx, i_idx)),
                    _ => {}
                }
            }
        }

        // 1. Turn dead stores to write-only virtual locals into `Pop`.
        let mut changed = false;
        for (v, def_locs) in &defs {
            if !uses.contains_key(v) {
                for &(b_idx, i_idx) in def_locs {
                    func.blocks[b_idx].insts[i_idx].op = TealOp::Pop;
                }
                changed = true;
            }
        }
        if changed {
            continue;
        }

        // 2. Sink single-use pure 0-in 1-out definitions (`PushInt`, `PushBytes`, `Txn`,
        //    `Global`, unmodified `FrameDig`, and `Txna` across pure ops) straight to their
        //    use site in the same block — avoids both frame slots AND `swap`!
        if sink_pure_single_use_defs(func, &defs, &uses) {
            continue;
        }

        // 3. Collect isolated intra-block `(LocalSet(v), [LocalGet(v)...])` def-use chains
        //    where `v` is guaranteed dead immediately after its last use in the chain.
        let mut candidates: Vec<(usize, usize, usize, Vec<usize>, u32)> = Vec::new();
        for (&v, def_locs) in &defs {
            let Some(use_locs) = uses.get(&v) else {
                continue;
            };
            let single_global_def = def_locs.len() == 1;

            for &(b_idx, def_i) in def_locs {
                let block = &func.blocks[b_idx];
                let mut chain_uses: Vec<usize> = Vec::new();
                let mut hit_control_flow = false;
                let mut killed_by_set = false;
                let mut killed_by_exit = false;

                for (j, inst) in block.insts.iter().enumerate().skip(def_i + 1) {
                    match inst.op {
                        TealOp::LocalGet(u) if u == v => {
                            chain_uses.push(j);
                        }
                        TealOp::LocalSet(u) if u == v => {
                            killed_by_set = true;
                            break;
                        }
                        TealOp::RetSub | TealOp::Return | TealOp::Err => {
                            killed_by_exit = true;
                            break;
                        }
                        TealOp::Branch(_)
                        | TealOp::BranchZero(_)
                        | TealOp::BranchNonZero(_)
                        | TealOp::Switch(_)
                        | TealOp::Match(_) => {
                            hit_control_flow = true;
                            break;
                        }
                        _ => {}
                    }
                }

                if chain_uses.is_empty() {
                    continue;
                }

                // Cap multi-use stackification to <= 12 intra-block uses and let exact byte cost
                // decide profitability.
                if chain_uses.len() > 12 {
                    continue;
                }

                // Verify `v` is dead immediately after `last_use`.
                let all_uses_in_chain = use_locs.len() == chain_uses.len()
                    && chain_uses
                        .iter()
                        .all(|&u_i| use_locs.contains(&(b_idx, u_i)));
                let dead_after_last = (single_global_def && all_uses_in_chain)
                    || all_uses_in_chain
                    || (!hit_control_flow && (killed_by_set || killed_by_exit));

                if dead_after_last {
                    let span = *chain_uses.last().unwrap() - def_i;
                    candidates.push((chain_uses.len(), span, b_idx, chain_uses, v));
                }
            }
        }

        // Prefer 1-use LIFO/shallow chains first, then shortest span, for determinism and
        // minimal stack depth.
        candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.4.cmp(&b.4))
        });

        // Precompute guaranteed minimum stack depths per block for `Cover(d)` synthesis.
        let avail_per_block: Vec<Vec<usize>> = func
            .blocks
            .iter()
            .map(|blk| compute_min_avail_depths(blk, callee_sigs))
            .collect();

        let mut stackified_one = false;
        'tier: for tier in 0..3u8 {
            for &(_n_uses, span, b_idx, ref chain_uses, v) in &candidates {
                let last_use = *chain_uses.last().unwrap();
                let def_i = last_use - span;
                let block = &func.blocks[b_idx];
                let avail_below = avail_per_block[b_idx][def_i].saturating_sub(1);
                let eliminates_all = defs.get(&v).is_some_and(|d| d.len() == 1);

                if let Some(plan) = try_plan_stackify_chain(
                    block,
                    def_i,
                    chain_uses,
                    avail_below,
                    tier,
                    eliminates_all,
                    false,
                    callee_sigs,
                ) {
                    apply_stackify_plan(&mut func.blocks[b_idx], def_i, plan);
                    stackified_one = true;
                    break 'tier;
                }
            }
        }

        if !stackified_one {
            break;
        }
    }
}

/// Post-allocation intra-block physical frame-slot demotion.
///
/// After post-allocation inlining, SCCP, `fold_diamonds_to_select`, and block merging,
/// many previously cross-block physical frame slots (`FrameBury(s)` .. `FrameDig(s)`,
/// `s >= 0`) become strictly intra-block with `s` provably dead after its last read.
/// This pass promotes those def-use chains back onto the AVM evaluation stack using the
/// same 3-tier cost-driven stackification planner (including `Swap`/`Cover` synthesis).
pub(crate) fn demote_intra_block_frame_slots(
    func: &mut TealFn,
    callee_sigs: &HashMap<String, (u8, u8)>,
    live_after_per_block: &[Vec<BTreeSet<i8>>],
) -> bool {
    if func.blocks.is_empty() || func.locals == 0 {
        return false;
    }

    // Count total `FrameBury(s)` occurrences per slot to detect when demoting a chain
    // frees the slot completely.
    let mut bury_counts: HashMap<i8, usize> = HashMap::new();
    for block in &func.blocks {
        for inst in &block.insts {
            if let TealOp::FrameBury(s) = inst.op
                && s >= 0
            {
                *bury_counts.entry(s).or_insert(0) += 1;
            }
        }
    }

    let mut candidates: Vec<(usize, usize, usize, Vec<usize>, i8)> = Vec::new();
    for (b_idx, block) in func.blocks.iter().enumerate() {
        let live_after = &live_after_per_block[b_idx];
        for (def_i, inst) in block.insts.iter().enumerate() {
            let TealOp::FrameBury(s) = inst.op else {
                continue;
            };
            if s < 0 {
                continue;
            }

            let mut chain_uses: Vec<usize> = Vec::new();
            for (j, j_inst) in block.insts.iter().enumerate().skip(def_i + 1) {
                match j_inst.op {
                    TealOp::FrameDig(u) if u == s => {
                        chain_uses.push(j);
                    }
                    TealOp::FrameBury(u) if u == s => {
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
                        break;
                    }
                    _ => {}
                }
            }

            if chain_uses.is_empty() || chain_uses.len() > 12 {
                continue;
            }

            let last_use = *chain_uses.last().unwrap();
            if !live_after[last_use].contains(&s) {
                let span = last_use - def_i;
                candidates.push((chain_uses.len(), span, b_idx, chain_uses, s));
            }
        }
    }

    if candidates.is_empty() {
        return false;
    }

    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.4.cmp(&b.4))
    });

    let avail_per_block: Vec<Vec<usize>> = func
        .blocks
        .iter()
        .map(|blk| compute_min_avail_depths(blk, callee_sigs))
        .collect();

    for tier in 0..3u8 {
        for &(_n_uses, span, b_idx, ref chain_uses, s) in &candidates {
            let last_use = *chain_uses.last().unwrap();
            let def_i = last_use - span;
            let block = &func.blocks[b_idx];
            let avail_below = avail_per_block[b_idx][def_i].saturating_sub(1);
            let eliminates_all = bury_counts.get(&s).copied().unwrap_or(0) == 1;

            if let Some(plan) = try_plan_stackify_chain(
                block,
                def_i,
                chain_uses,
                avail_below,
                tier,
                eliminates_all,
                true,
                callee_sigs,
            ) {
                apply_stackify_plan(&mut func.blocks[b_idx], def_i, plan);
                return true;
            }
        }
    }

    false
}

/// Computes a provably sound lower bound on the number of values on the evaluation stack
/// immediately before each instruction in `block`.
fn compute_min_avail_depths(
    block: &TealBlock,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> Vec<usize> {
    let mut out = Vec::with_capacity(block.insts.len());
    let mut avail: usize = 0;
    for inst in &block.insts {
        out.push(avail);
        match inst.op.stack_effect(|name| callee_sigs.get(name).copied()) {
            StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } => {
                if avail < min_depth {
                    avail = pushes;
                } else {
                    avail = avail - pops + pushes;
                }
            }
            StackEffect::ControlFlow => {
                avail = 0;
            }
        }
    }
    out
}

struct StackifyPlan {
    def_repl: Option<TealOp>,
    use_repls: Vec<(usize, Option<TealOp>)>,
}

/// Plans stackification for a single intra-block def-use chain `(def_i, chain_uses)` at
/// priority `tier`:
/// - `tier == 0`: exact 0-byte LIFO (`d == 0`, 1 use, `h == 0`)
/// - `tier == 1`: shallow 1-byte ops (`d <= 1` post-alloc, `h <= 1` on last use, `h == 0` on intermediate)
/// - `tier == 2`: general cost-driven (`d <= 2` post-alloc / `d == 0` pre-alloc, `h <= 6` post-alloc / `h <= 3` pre-alloc)
///
/// Pre-allocation (`allow_cover == false`) intentionally avoids `Cover` and deep `Dig`/`Uncover`
/// so `alloc.rs` copy coalescing and `sccp` constant folding are not obscured by deep stack shuffles.
#[allow(clippy::too_many_arguments)]
fn try_plan_stackify_chain(
    block: &TealBlock,
    def_i: usize,
    chain_uses: &[usize],
    avail_below: usize,
    tier: u8,
    eliminates_all: bool,
    allow_cover: bool,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> Option<StackifyPlan> {
    let last_use = *chain_uses.last()?;

    // Pass 1: find the exact minimum tuck depth `d` needed so no intervening instruction
    // ever reaches down to or below the preserved value.
    let mut h_signed: isize = 0;
    let mut max_deficit: isize = 0;
    let mut use_cursor = 0usize;

    for (j, inst) in block
        .insts
        .iter()
        .enumerate()
        .take(last_use + 1)
        .skip(def_i + 1)
    {
        if use_cursor < chain_uses.len() && j == chain_uses[use_cursor] {
            let is_last = use_cursor + 1 == chain_uses.len();
            if !is_last {
                h_signed += 1;
            }
            use_cursor += 1;
            continue;
        }
        match inst.op.stack_effect(|name| callee_sigs.get(name).copied()) {
            StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } => {
                let deficit = (min_depth as isize) - h_signed;
                if deficit > max_deficit {
                    max_deficit = deficit;
                }
                h_signed = h_signed - (pops as isize) + (pushes as isize);
            }
            StackEffect::ControlFlow => return None,
        }
    }

    let d = max_deficit.max(0) as usize;
    let max_d = if allow_cover {
        match tier {
            0 => 0,
            1 => 1,
            _ => 2,
        }
    } else {
        0
    };
    if d > max_d || d > avail_below {
        return None;
    }

    let def_repl = match d {
        0 => None,
        1 => Some(TealOp::Swap),
        2 => Some(TealOp::Cover(2)),
        _ => return None,
    };

    let max_h = if allow_cover { 6 } else { 3 };

    // Pass 2: simulate with initial depth `h = d` and build per-use replacement ops.
    let mut h: usize = d;
    let mut replacements: Vec<(usize, Option<TealOp>)> = Vec::with_capacity(chain_uses.len());
    let mut use_cursor = 0usize;

    for (j, inst) in block
        .insts
        .iter()
        .enumerate()
        .take(last_use + 1)
        .skip(def_i + 1)
    {
        if use_cursor < chain_uses.len() && j == chain_uses[use_cursor] {
            let is_last = use_cursor + 1 == chain_uses.len();
            if is_last {
                match (tier, h) {
                    (_, 0) => replacements.push((j, None)),
                    (1 | 2, 1) => replacements.push((j, Some(TealOp::Swap))),
                    (2, 2..=6) if h <= max_h => {
                        replacements.push((j, Some(TealOp::Uncover(h as u8))))
                    }
                    _ => return None,
                }
            } else {
                match (tier, h) {
                    (1 | 2, 0) => {
                        replacements.push((j, Some(TealOp::Dup)));
                        h += 1;
                    }
                    (2, 1..=6) if h <= max_h => {
                        replacements.push((j, Some(TealOp::Dig(h as u8))));
                        h += 1;
                    }
                    _ => return None,
                }
            }
            use_cursor += 1;
            continue;
        }

        match inst.op.stack_effect(|name| callee_sigs.get(name).copied()) {
            StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } => {
                if h < min_depth {
                    return None;
                }
                h = h - pops + pushes;
            }
            StackEffect::ControlFlow => return None,
        }
    }

    let def_bytes = def_repl.as_ref().map_or(0, TealOp::encoded_len);
    let repl_bytes: usize = replacements
        .iter()
        .filter_map(|(_, op)| op.as_ref().map(TealOp::encoded_len))
        .sum();
    let total_bytes = def_bytes + repl_bytes;
    let frame_bytes = (chain_uses.len() + 1) * 2;

    if total_bytes < frame_bytes || (eliminates_all && total_bytes == frame_bytes) {
        Some(StackifyPlan {
            def_repl,
            use_repls: replacements,
        })
    } else {
        None
    }
}

fn apply_stackify_plan(block: &mut TealBlock, def_i: usize, plan: StackifyPlan) {
    // Apply replacements from back to front so earlier indices stay valid.
    for (idx, maybe_op) in plan.use_repls.into_iter().rev() {
        match maybe_op {
            Some(new_op) => block.insts[idx].op = new_op,
            None => {
                block.insts.remove(idx);
            }
        }
    }
    match plan.def_repl {
        Some(new_op) => block.insts[def_i].op = new_op,
        None => {
            block.insts.remove(def_i);
        }
    }
}

fn is_pure_non_trapping_between(op: &TealOp) -> bool {
    matches!(
        op,
        TealOp::PushInt(_)
            | TealOp::PushBytes(_)
            | TealOp::PushInts(_)
            | TealOp::PushBytess(_)
            | TealOp::IntC(_)
            | TealOp::ByteC(_)
            | TealOp::LocalGet(_)
            | TealOp::FrameDig(_)
            | TealOp::Txn(_)
            | TealOp::Global(_)
            | TealOp::Dup
            | TealOp::Dup2
            | TealOp::DupN(_)
            | TealOp::Swap
            | TealOp::Dig(_)
            | TealOp::Bury(_)
            | TealOp::Cover(_)
            | TealOp::Uncover(_)
            | TealOp::Len
            | TealOp::BitLen
            | TealOp::Itob
            | TealOp::LogicalNot
            | TealOp::BitwiseNot
            | TealOp::Comment(_)
    )
}

fn sink_pure_single_use_defs(
    func: &mut TealFn,
    defs: &HashMap<u32, Vec<(usize, usize)>>,
    uses: &HashMap<u32, Vec<(usize, usize)>>,
) -> bool {
    for (&v, def_locs) in defs {
        if def_locs.len() != 1 {
            continue;
        }
        let Some(use_locs) = uses.get(&v) else {
            continue;
        };
        if use_locs.len() != 1 {
            continue;
        }
        let (def_b, def_i) = def_locs[0];
        let (use_b, use_i) = use_locs[0];
        if def_b != use_b || use_i <= def_i || def_i == 0 {
            continue;
        }

        let block = &func.blocks[def_b];
        // Find the previous non-comment instruction right before `LocalSet(v)`.
        let Some(prod_i) = block.insts[..def_i]
            .iter()
            .rposition(|inst| !matches!(inst.op, TealOp::Comment(_)))
        else {
            continue;
        };

        let prod_op = &block.insts[prod_i].op;
        let is_always_pure = matches!(
            prod_op,
            TealOp::PushInt(_) | TealOp::PushBytes(_) | TealOp::Txn(_) | TealOp::Global(_)
        );
        let is_arg_dig = matches!(prod_op, TealOp::FrameDig(s) if *s < 0);
        let is_txna = matches!(prod_op, TealOp::Txna(_, _));

        if !is_always_pure && !is_arg_dig && !is_txna {
            continue;
        }

        // Verify no control-flow transfer (or conflicting arg write / side-effect for `Txna`)
        // occurs between `def_i` and `use_i`.
        let mut safe = true;
        for inst in &block.insts[(def_i + 1)..use_i] {
            match &inst.op {
                TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::RetSub
                | TealOp::Return
                | TealOp::Err => {
                    safe = false;
                    break;
                }
                TealOp::FrameBury(s) if is_arg_dig && matches!(prod_op, TealOp::FrameDig(a) if a == s) =>
                {
                    safe = false;
                    break;
                }
                other if is_txna && !is_pure_non_trapping_between(other) => {
                    safe = false;
                    break;
                }
                _ => {}
            }
        }

        if safe {
            let prod_inst = func.blocks[def_b].insts[prod_i].clone();
            func.blocks[def_b].insts[use_i] = prod_inst;
            func.blocks[def_b].insts.remove(def_i);
            func.blocks[def_b].insts.remove(prod_i);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    #[test]
    fn stackifies_chained_single_use_temporaries() {
        // (a + b) * 2 - 42
        let mut bb0 = TealBlock::new("compute_bb0");
        bb0.push(TealOp::FrameDig(-2));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(2));
        bb0.push(TealOp::LocalGet(2));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Mul);
        bb0.push(TealOp::LocalSet(1));
        bb0.push(TealOp::LocalGet(1));
        bb0.push(TealOp::PushInt(42));
        bb0.push(TealOp::Sub);
        bb0.push(TealOp::LocalSet(0));
        bb0.push(TealOp::LocalGet(0));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "compute".to_string(),
            args: 2,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        stackify_fn(&mut func, &HashMap::new());

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-2),
                TealOp::FrameDig(-1),
                TealOp::Add,
                TealOp::PushInt(2),
                TealOp::Mul,
                TealOp::PushInt(42),
                TealOp::Sub,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn stackifies_nested_binary_operands_in_lifo_order() {
        // (a + 1) * (b + 2)
        let mut bb0 = TealBlock::new("calc_bb0");
        bb0.push(TealOp::FrameDig(-2));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(3));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(4));
        bb0.push(TealOp::LocalGet(3));
        bb0.push(TealOp::LocalGet(4));
        bb0.push(TealOp::Mul);
        bb0.push(TealOp::LocalSet(0));
        bb0.push(TealOp::LocalGet(0));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "calc".to_string(),
            args: 2,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        stackify_fn(&mut func, &HashMap::new());

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-2),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::FrameDig(-1),
                TealOp::PushInt(2),
                TealOp::Add,
                TealOp::Mul,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn preserves_non_lifo_operands_safely() {
        // v1 = a + 1; v2 = b + 2; return v2 - v1 (reversed order)
        let mut bb0 = TealBlock::new("rev_bb0");
        bb0.push(TealOp::FrameDig(-2));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(1));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(2));
        bb0.push(TealOp::LocalGet(2));
        bb0.push(TealOp::LocalGet(1));
        bb0.push(TealOp::Sub);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "rev".to_string(),
            args: 2,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        stackify_fn(&mut func, &HashMap::new());

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        // v2 stays on top via LIFO, and v1 is kept below and brought to top via `swap`,
        // eliminating both local slots while preserving exact `v2 - v1` operand order.
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-2),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::FrameDig(-1),
                TealOp::PushInt(2),
                TealOp::Add,
                TealOp::Swap,
                TealOp::Sub,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn does_not_stackify_across_branches() {
        let mut bb0 = TealBlock::new("br_bb0");
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::LocalSet(1));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::BranchZero("br_bb1".to_string()));
        bb0.push(TealOp::LocalGet(1));
        bb0.push(TealOp::RetSub);

        let mut bb1 = TealBlock::new("br_bb1");
        bb1.push(TealOp::PushInt(0));
        bb1.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "br".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1],
        };

        stackify_fn(&mut func, &HashMap::new());

        // Local 1 must NOT be stackified across `bz br_bb1`.
        assert!(func.blocks[0].insts.iter().any(|i| i.op == TealOp::LocalSet(1)));
        assert!(func.blocks[0].insts.iter().any(|i| i.op == TealOp::LocalGet(1)));
    }

    #[test]
    fn converts_dead_write_only_local_to_pop() {
        let mut bb0 = TealBlock::new("dead_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(99));
        bb0.push(TealOp::PushInt(42));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "dead".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        stackify_fn(&mut func, &HashMap::new());

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::Pop,
                TealOp::PushInt(42),
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn stackifies_across_callsub_with_known_signature() {
        // foo(a + 1, bar())
        let mut bb0 = TealBlock::new("caller_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(1));
        bb0.push(TealOp::CallSub("bar".to_string()));
        bb0.push(TealOp::LocalSet(2));
        bb0.push(TealOp::LocalGet(1));
        bb0.push(TealOp::LocalGet(2));
        bb0.push(TealOp::CallSub("foo".to_string()));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "caller".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        let mut sigs = HashMap::new();
        sigs.insert("bar".to_string(), (0, 1));
        sigs.insert("foo".to_string(), (2, 1));

        stackify_fn(&mut func, &sigs);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-1),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::CallSub("bar".to_string()),
                TealOp::CallSub("foo".to_string()),
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn merges_untargeted_fallthrough_blocks_for_call_return_stackification() {
        // Mirrors MIR for `fn approval() -> u64 { compute(10, 32) }`:
        // bb0: pushint 10; pushint 32; callsub compute; local_set 0 (falls through to bb1)
        // bb1: local_get 0; retsub
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::PushInt(32));
        bb0.push(TealOp::CallSub("compute".to_string()));
        bb0.push(TealOp::LocalSet(0));

        let mut bb1 = TealBlock::new("approval_bb1");
        bb1.push(TealOp::LocalGet(0));
        bb1.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1],
        };

        let mut sigs = HashMap::new();
        sigs.insert("compute".to_string(), (2, 1));

        stackify_fn(&mut func, &sigs);

        assert_eq!(func.blocks.len(), 1);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::PushInt(10),
                TealOp::PushInt(32),
                TealOp::CallSub("compute".to_string()),
                TealOp::RetSub,
            ]
        );
    }
}
