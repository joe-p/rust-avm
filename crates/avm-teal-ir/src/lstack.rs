//! Cross-block evaluation-stack allocation (L-Stack) for `avm-teal-ir`.
//!
//! Lowers cross-block physical frame slots (`FrameDig(s >= 0)` / `FrameBury(s >= 0)`) onto
//! the AVM evaluation stack using two complementary strategies and selects whichever yields
//! the smallest exact assembled bytecode size (including constant pooling, bytecode packing,
//! entry trampoline elimination, and local zero-init elimination):
//!
//! 1. **CFG L-Stack (`try_cfg_lstack`)**: maintains a per-block live-variable evaluation stack
//!    layout (`in_layout[b]`), keeps hot loop-carried variables near stack top (`dup`/`swap`),
//!    creates newly live slots at 0-byte cost, consumes dead-after-read slots directly via
//!    `0 B` / `swap` / `uncover`, and inserts minimal byte-optimal edge shuffles (using
//!    trampoline blocks only on critical edges).
//! 2. **Flat Base-Slot Lowering (`try_base_slot_lstack`)**: places fixed `L` base slots at
//!    the bottom of the evaluation stack (hottest `h == 0` slot on top for 1-byte `dup`),
//!    working even when expression values cross block boundaries or when CFG L-Stack requires
//!    excessive edge shuffles.
//!
//! Every candidate passes an internal static stack-height verifier before being accepted,
//! and only replaces the frame-allocated version when exact assembled bytecode strictly
//! improves (fewer bytes, or equal bytes with fewer executable ops).

use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};

use crate::cfg;
use crate::ir::{
    StackEffect, TealBlock, TealFn, TealInst, TealOp, TealProgram, estimate_bytecode_size,
};
use crate::opt::{
    build_callee_sigs, compute_frame_liveness, eliminate_dead_pure_pushes,
    eval_block_liveness_backwards, pack_bytecode, peephole_fn_ops,
};

/// Attempts to lower cross-block local frame slots to the AVM evaluation stack for every
/// function in `program` where doing so strictly improves final assembled bytecode size
/// (or ties in bytes with strictly fewer ops).
pub fn lower_program_to_lstack(program: &mut TealProgram) {
    let callee_sigs = build_callee_sigs(program);

    // Process entry last (or any order) — each function is evaluated with exact whole-program
    // post-pooling + post-packing bytecode size so entry trampoline elimination and constant
    // pool effects are measured to the exact byte.
    for fn_idx in 0..program.functions.len() {
        if program.functions[fn_idx].locals == 0 || program.functions[fn_idx].blocks.is_empty() {
            continue;
        }
        // Skip if any unlowered virtual locals exist.
        if has_virtual_locals(&program.functions[fn_idx]) {
            continue;
        }
        // Never strip `proto` from a recursively called entry point? Actually, even if entry
        // is recursively called, `uses_entry_trampoline()` stays true and `locals = 0` still
        // saves local zero-inits & frame ops, so we can still test it!

        let (base_bytes, base_ops) = measure_final_program(program);
        let mut best_fn: Option<TealFn> = None;
        let mut best_metric = (base_bytes, base_ops);

        // Candidate 1: Per-block CFG L-Stack allocation.
        if let Some(mut cand) = try_cfg_lstack(&program.functions[fn_idx], &callee_sigs) {
            post_lstack_cleanup(&mut cand, &callee_sigs);
            if verify_lstack_fn(&cand, &callee_sigs) {
                let mut probe = program.clone();
                probe.functions[fn_idx] = cand.clone();
                let metric = measure_final_program(&probe);
                if metric < best_metric {
                    best_metric = metric;
                    best_fn = Some(cand);
                }
            }
        }

        // Candidate 2: Flat base-slot evaluation-stack lowering.
        if let Some(mut cand) = try_base_slot_lstack(&program.functions[fn_idx], &callee_sigs) {
            post_lstack_cleanup(&mut cand, &callee_sigs);
            if verify_lstack_fn(&cand, &callee_sigs) {
                let mut probe = program.clone();
                probe.functions[fn_idx] = cand.clone();
                let metric = measure_final_program(&probe);
                if metric < best_metric {
                    best_fn = Some(cand);
                }
            }
        }

        if let Some(chosen) = best_fn {
            program.functions[fn_idx] = chosen;
        }
    }
}

fn has_virtual_locals(func: &TealFn) -> bool {
    func.blocks.iter().any(|b| {
        b.insts
            .iter()
            .any(|i| matches!(i.op, TealOp::LocalGet(_) | TealOp::LocalSet(_)))
    })
}

/// Measures the exact final `(assembled_bytes, executable_ops)` of `program` after constant
/// pooling and bytecode packing.
fn measure_final_program(program: &TealProgram) -> (usize, usize) {
    let mut clone = program.clone();
    crate::constpool::pool_constants(&mut clone);
    pack_bytecode(&mut clone);
    let bytes = estimate_bytecode_size(&clone);
    let ops = count_program_ops(&clone);
    (bytes, ops)
}

fn count_program_ops(program: &TealProgram) -> usize {
    let mut ops = 0usize;
    if !program.intc_block.is_empty() {
        ops += 1;
    }
    if !program.bytec_block.is_empty() {
        ops += 1;
    }
    let use_tramp = program.uses_entry_trampoline();
    let entry_returns = program
        .functions
        .iter()
        .find(|f| f.name == program.entry)
        .map(|f| f.returns)
        .unwrap_or(1);
    if use_tramp {
        ops += 2 + usize::from(entry_returns == 0);
    }
    let zero_fast = program.fast_intc_index(0).is_some();
    for func in &program.functions {
        let is_top = !use_tramp && func.name == program.entry;
        if !is_top {
            ops += 1; // proto
            if func.locals > 0 {
                let use_dupn = if zero_fast {
                    func.locals >= 4
                } else {
                    func.locals >= 3
                };
                ops += if use_dupn { 2 } else { usize::from(func.locals) };
            }
        }
        for block in &func.blocks {
            for inst in &block.insts {
                if matches!(inst.op, TealOp::Comment(_)) {
                    continue;
                }
                if is_top && matches!(inst.op, TealOp::RetSub) && func.returns == 0 {
                    ops += 2; // pushint 1 / intc + return
                } else {
                    ops += 1;
                }
            }
        }
    }
    ops
}

/// Lightweight post-L-Stack cleanup: peepholes, DPE, and CFG cleanup (merges/threads
/// trampoline blocks and folds `swap`/`dup`/`bury`/`pop` patterns exposed by L-Stack).
fn post_lstack_cleanup(func: &mut TealFn, callee_sigs: &HashMap<String, (u8, u8)>) {
    for _ in 0..32 {
        let mut changed = false;
        changed |= cfg::truncate_after_terminator(func);
        changed |= cfg::prune_unreachable_blocks(func);
        changed |= cfg::thread_jumps(func);
        changed |= peephole_fn_ops(func);
        changed |= eliminate_dead_pure_pushes(func, callee_sigs);
        changed |= cfg::reorder_and_clean_blocks(func);
        if !changed {
            break;
        }
    }
}

/// Verifies static expression-stack heights across every reachable basic block of `func`.
/// Returns `Some((entry_heights, label_to_idx))` if every reachable block has a unique,
/// consistent entry stack height and no instruction underflows; returns `None` otherwise.
fn compute_static_stack_heights(
    func: &TealFn,
    callee_sigs: &HashMap<String, (u8, u8)>,
    require_zero_at_branches: bool,
) -> Option<Vec<Option<usize>>> {
    let n = func.blocks.len();
    if n == 0 {
        return Some(Vec::new());
    }
    let label_to_idx: HashMap<&str, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let mut entry_h: Vec<Option<usize>> = vec![None; n];
    let mut queue = VecDeque::new();
    entry_h[0] = Some(0);
    queue.push_back(0);

    while let Some(b) = queue.pop_front() {
        let mut h = entry_h[b].unwrap();
        let mut falls_through = true;

        for inst in &func.blocks[b].insts {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            match &inst.op {
                TealOp::Branch(lbl) => {
                    if require_zero_at_branches && h != 0 {
                        return None;
                    }
                    let &t = label_to_idx.get(lbl.as_str())?;
                    if !propagate_height(t, h, &mut entry_h, &mut queue) {
                        return None;
                    }
                    falls_through = false;
                    break;
                }
                TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    if h < 1 {
                        return None;
                    }
                    h -= 1;
                    if require_zero_at_branches && h != 0 {
                        return None;
                    }
                    let &t = label_to_idx.get(lbl.as_str())?;
                    if !propagate_height(t, h, &mut entry_h, &mut queue) {
                        return None;
                    }
                }
                TealOp::Switch(lbls) => {
                    if h < 1 {
                        return None;
                    }
                    h -= 1;
                    if require_zero_at_branches && h != 0 {
                        return None;
                    }
                    for lbl in lbls {
                        let &t = label_to_idx.get(lbl.as_str())?;
                        if !propagate_height(t, h, &mut entry_h, &mut queue) {
                            return None;
                        }
                    }
                }
                TealOp::Match(lbls) => {
                    let need = lbls.len() + 1;
                    if h < need {
                        return None;
                    }
                    h -= need;
                    if require_zero_at_branches && h != 0 {
                        return None;
                    }
                    for lbl in lbls {
                        let &t = label_to_idx.get(lbl.as_str())?;
                        if !propagate_height(t, h, &mut entry_h, &mut queue) {
                            return None;
                        }
                    }
                }
                TealOp::RetSub => {
                    if h < usize::from(func.returns) {
                        return None;
                    }
                    falls_through = false;
                    break;
                }
                TealOp::Return => {
                    if h < 1 {
                        return None;
                    }
                    falls_through = false;
                    break;
                }
                TealOp::Err => {
                    falls_through = false;
                    break;
                }
                other => match other.stack_effect(|name| callee_sigs.get(name).copied()) {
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
                },
            }
        }

        if falls_through && b + 1 < n {
            if require_zero_at_branches && h != 0 {
                return None;
            }
            if !propagate_height(b + 1, h, &mut entry_h, &mut queue) {
                return None;
            }
        }
    }

    Some(entry_h)
}

fn propagate_height(
    target: usize,
    h: usize,
    entry_h: &mut [Option<usize>],
    queue: &mut VecDeque<usize>,
) -> bool {
    match entry_h[target] {
        Some(prev) => prev == h,
        None => {
            entry_h[target] = Some(h);
            queue.push_back(target);
            true
        }
    }
}

/// Internal static soundness verifier for an L-Stack-lowered function:
/// - `func.locals == 0` and no non-negative `FrameDig`/`FrameBury` remain
/// - Consistent static stack height across every reachable block and edge
/// - Zero stack underflows and valid return heights.
fn verify_lstack_fn(func: &TealFn, callee_sigs: &HashMap<String, (u8, u8)>) -> bool {
    if func.locals != 0 {
        return false;
    }
    for block in &func.blocks {
        for inst in &block.insts {
            if matches!(inst.op, TealOp::FrameDig(s) | TealOp::FrameBury(s) if s >= 0) {
                return false;
            }
        }
    }
    compute_static_stack_heights(func, callee_sigs, false).is_some()
}

// ============================================================================
// Strategy 1: Per-Block CFG L-Stack Allocation
// ============================================================================

fn try_cfg_lstack(orig: &TealFn, callee_sigs: &HashMap<String, (u8, u8)>) -> Option<TealFn> {
    let mut func = orig.clone();
    cfg::truncate_after_terminator(&mut func);
    cfg::prune_unreachable_blocks(&mut func);

    let n = func.blocks.len();
    if n == 0 {
        return None;
    }

    // Require expression stack height == 0 at all block boundaries & branches.
    let entry_h = compute_static_stack_heights(&func, callee_sigs, true)?;
    if entry_h.iter().any(|h| *h != Some(0)) {
        return None;
    }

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

    // Compute exact liveness for non-negative local slots (`s >= 0`).
    let raw_live_in = compute_frame_liveness(&func);
    let live_in: Vec<BTreeSet<i8>> = raw_live_in
        .iter()
        .map(|set| set.iter().copied().filter(|&s| s >= 0).collect())
        .collect();

    let mut live_after_per_block: Vec<Vec<BTreeSet<i8>>> = Vec::with_capacity(n);
    for b in 0..n {
        let mut raw_after = Vec::new();
        eval_block_liveness_backwards(&func, b, &label_refs, &raw_live_in, Some(&mut raw_after));
        let filtered: Vec<BTreeSet<i8>> = raw_after
            .into_iter()
            .map(|set| set.into_iter().filter(|&s| s >= 0).collect())
            .collect();
        live_after_per_block.push(filtered);
    }

    // Count incoming CFG edges per block (block 0 has implicit entry edge).
    let mut preds_count: Vec<usize> = vec![0; n];
    preds_count[0] = 1;
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (b, block) in func.blocks.iter().enumerate() {
        let mut falls_through = true;
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(lbl) => {
                    if let Some(&t) = label_refs.get(lbl.as_str()) {
                        preds_count[t] += 1;
                        succs[b].push(t);
                    }
                    falls_through = false;
                    break;
                }
                TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    if let Some(&t) = label_refs.get(lbl.as_str()) {
                        preds_count[t] += 1;
                        succs[b].push(t);
                    }
                }
                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
                    for lbl in lbls {
                        if let Some(&t) = label_refs.get(lbl.as_str()) {
                            preds_count[t] += 1;
                            succs[b].push(t);
                        }
                    }
                }
                TealOp::RetSub | TealOp::Return | TealOp::Err => {
                    falls_through = false;
                    break;
                }
                _ => {}
            }
        }
        if falls_through && b + 1 < n {
            preds_count[b + 1] += 1;
            succs[b].push(b + 1);
        }
    }

    // Compute Reverse Post-Order (RPO) so every single-predecessor block is visited strictly
    // after its unique predecessor.
    let rpo = compute_rpo(n, &succs);
    if rpo.len() != n {
        return None;
    }

    // Pre-assign `in_layout[b]` for block 0 and every join block (`preds_count[b] >= 2`).
    // Single-predecessor blocks inherit their predecessor's natural stack layout when visited.
    let mut in_layout: Vec<Option<Vec<i8>>> = vec![None; n];
    for b in 0..n {
        if b == 0 || preds_count[b] >= 2 {
            in_layout[b] = Some(choose_join_layout(&func.blocks[b], &live_in[b]));
        }
    }

    let mut new_blocks: Vec<Option<TealBlock>> = vec![None; n];
    let mut trampoline_blocks: Vec<TealBlock> = Vec::new();
    // Deduplicate identical edge trampolines `(from_lstack, target_idx) -> tramp_label`.
    let mut tramp_cache: HashMap<(Vec<i8>, usize), String> = HashMap::new();
    let mut tramp_counter: usize = 0;

    for &b in &rpo {
        let start_layout = in_layout[b].clone()?;
        let orig_block = &func.blocks[b];
        let live_after = &live_after_per_block[b];

        let mut out_block = TealBlock::new(orig_block.label.clone());
        let mut lstack: Vec<i8> = start_layout.clone();
        let mut expr_h: usize = 0;

        // If block 0 has live-in local slots (used before defined on some path), initialize
        // them to `0` at entry (matching AVM `proto` zero-init semantics).
        if b == 0 && !start_layout.is_empty() {
            for _ in 0..start_layout.len() {
                out_block.push(TealOp::PushInt(0));
            }
        }

        let pure_exit = is_pure_exit_block(orig_block);
        let mut falls_through = true;

        for (i, inst) in orig_block.insts.iter().enumerate() {
            if matches!(inst.op, TealOp::Comment(_)) {
                out_block.insts.push(inst.clone());
                continue;
            }

            // Eager dead-slot cleanup from stack top when `expr_h == 0`, unless we're in a
            // pure exit block with no further local reads (AVM `return`/`retsub` discards
            // deeper values automatically).
            if expr_h == 0 {
                let live_before = if i == 0 {
                    &live_in[b]
                } else {
                    &live_after[i - 1]
                };
                let allow_eager_pop = !pure_exit || has_remaining_local_reads(orig_block, i);
                if allow_eager_pop {
                    while let Some(&top_s) = lstack.last() {
                        if !live_before.contains(&top_s) {
                            lstack.pop();
                            out_block.insts.push(TealInst {
                                op: TealOp::Pop,
                                span: inst.span.clone(),
                                comment: None,
                            });
                        } else {
                            break;
                        }
                    }
                }
            }

            match &inst.op {
                TealOp::FrameDig(s) if *s >= 0 => {
                    let s = *s;
                    let pos = lstack.iter().position(|&x| x == s)?;
                    let d = expr_h + (lstack.len() - 1 - pos);
                    if d > 255 {
                        return None;
                    }
                    let dead_after = !live_after[i].contains(&s);
                    if dead_after {
                        // Consume `s` from `lstack` directly onto the expression stack!
                        lstack.remove(pos);
                        match d {
                            0 => {}
                            1 => out_block.insts.push(TealInst {
                                op: TealOp::Swap,
                                span: inst.span.clone(),
                                comment: None,
                            }),
                            _ => out_block.insts.push(TealInst {
                                op: TealOp::Uncover(d as u8),
                                span: inst.span.clone(),
                                comment: None,
                            }),
                        }
                    } else {
                        // Duplicate `s` while keeping it on `lstack`.
                        let op = if d == 0 {
                            TealOp::Dup
                        } else {
                            TealOp::Dig(d as u8)
                        };
                        out_block.insts.push(TealInst {
                            op,
                            span: inst.span.clone(),
                            comment: None,
                        });
                    }
                    expr_h += 1;
                }

                TealOp::FrameBury(s) if *s >= 0 => {
                    let s = *s;
                    if expr_h < 1 {
                        return None;
                    }
                    let dead_after = !live_after[i].contains(&s);
                    if dead_after {
                        out_block.insts.push(TealInst {
                            op: TealOp::Pop,
                            span: inst.span.clone(),
                            comment: None,
                        });
                        expr_h -= 1;
                    } else if let Some(pos) = lstack.iter().position(|&x| x == s) {
                        // Overwrite existing `s` slot in-place via `Bury(d)`.
                        let d = (expr_h - 1) + (lstack.len() - pos);
                        if d == 0 || d > 255 {
                            return None;
                        }
                        out_block.insts.push(TealInst {
                            op: TealOp::Bury(d as u8),
                            span: inst.span.clone(),
                            comment: None,
                        });
                        expr_h -= 1;
                    } else {
                        // Newly live slot `s`: push onto `lstack`!
                        let k = expr_h - 1;
                        if k == 0 {
                            // 0-byte, 0-op creation directly on top of `lstack`!
                            lstack.push(s);
                            expr_h = 0;
                        } else if k == 1 {
                            // 1-byte `swap` tucks `s` beneath 1 expression value.
                            out_block.insts.push(TealInst {
                                op: TealOp::Swap,
                                span: inst.span.clone(),
                                comment: None,
                            });
                            lstack.push(s);
                            expr_h -= 1;
                        } else if let Some(dead_pos) =
                            lstack.iter().rposition(|x| !live_after[i].contains(x))
                        {
                            // Reuse a dead L-stack slot via 2-byte `Bury(d)` instead of
                            // `Cover(k)` + popping the dead slot later.
                            let d = k + (lstack.len() - dead_pos);
                            if d > 255 {
                                return None;
                            }
                            out_block.insts.push(TealInst {
                                op: TealOp::Bury(d as u8),
                                span: inst.span.clone(),
                                comment: None,
                            });
                            lstack[dead_pos] = s;
                            expr_h -= 1;
                        } else {
                            if k > 255 {
                                return None;
                            }
                            out_block.insts.push(TealInst {
                                op: TealOp::Cover(k as u8),
                                span: inst.span.clone(),
                                comment: None,
                            });
                            lstack.push(s);
                            expr_h -= 1;
                        }
                    }
                }

                TealOp::Branch(lbl) => {
                    if expr_h != 0 {
                        return None;
                    }
                    let &t = label_refs.get(lbl.as_str())?;
                    let target_layout = resolve_uncond_target_layout(
                        t,
                        &lstack,
                        &live_in[t],
                        preds_count[t],
                        is_pure_exit_block(&func.blocks[t]),
                        &mut in_layout,
                    )?;
                    let shuffle = emit_shuffle(&lstack, &target_layout)?;
                    for op in shuffle {
                        out_block.insts.push(TealInst {
                            op,
                            span: inst.span.clone(),
                            comment: None,
                        });
                    }
                    out_block.insts.push(inst.clone());
                    falls_through = false;
                    break;
                }

                TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    if expr_h != 1 {
                        return None;
                    }
                    expr_h = 0;
                    let &t = label_refs.get(lbl.as_str())?;
                    let new_lbl = resolve_cond_edge(
                        &func.name,
                        t,
                        lbl,
                        &lstack,
                        preds_count[t],
                        &mut in_layout,
                        &mut trampoline_blocks,
                        &mut tramp_cache,
                        &mut tramp_counter,
                        &inst.span,
                    )?;
                    let new_op = match &inst.op {
                        TealOp::BranchZero(_) => TealOp::BranchZero(new_lbl),
                        TealOp::BranchNonZero(_) => TealOp::BranchNonZero(new_lbl),
                        _ => unreachable!(),
                    };
                    out_block.insts.push(TealInst {
                        op: new_op,
                        span: inst.span.clone(),
                        comment: inst.comment.clone(),
                    });
                }

                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
                    let consumed = match &inst.op {
                        TealOp::Switch(_) => 1,
                        TealOp::Match(_) => lbls.len() + 1,
                        _ => unreachable!(),
                    };
                    if expr_h != consumed {
                        return None;
                    }
                    expr_h = 0;
                    let mut new_lbls = Vec::with_capacity(lbls.len());
                    for lbl in lbls {
                        let &t = label_refs.get(lbl.as_str())?;
                        let new_lbl = resolve_cond_edge(
                            &func.name,
                            t,
                            lbl,
                            &lstack,
                            preds_count[t],
                            &mut in_layout,
                            &mut trampoline_blocks,
                            &mut tramp_cache,
                            &mut tramp_counter,
                            &inst.span,
                        )?;
                        new_lbls.push(new_lbl);
                    }
                    let new_op = match &inst.op {
                        TealOp::Switch(_) => TealOp::Switch(new_lbls),
                        TealOp::Match(_) => TealOp::Match(new_lbls),
                        _ => unreachable!(),
                    };
                    out_block.insts.push(TealInst {
                        op: new_op,
                        span: inst.span.clone(),
                        comment: inst.comment.clone(),
                    });
                }

                TealOp::RetSub | TealOp::Return | TealOp::Err => {
                    out_block.insts.push(inst.clone());
                    falls_through = false;
                    break;
                }

                other => match other.stack_effect(|name| callee_sigs.get(name).copied()) {
                    StackEffect::Normal {
                        min_depth,
                        pops,
                        pushes,
                    } => {
                        if expr_h < min_depth {
                            return None;
                        }
                        expr_h = expr_h - pops + pushes;
                        out_block.insts.push(inst.clone());
                    }
                    StackEffect::ControlFlow => return None,
                },
            }
        }

        if falls_through && b + 1 < n {
            if expr_h != 0 {
                return None;
            }
            let t = b + 1;
            let target_layout = resolve_uncond_target_layout(
                t,
                &lstack,
                &live_in[t],
                preds_count[t],
                is_pure_exit_block(&func.blocks[t]),
                &mut in_layout,
            )?;
            let shuffle = emit_shuffle(&lstack, &target_layout)?;
            for op in shuffle {
                out_block.push(op);
            }
        }

        new_blocks[b] = Some(out_block);
    }

    let mut final_blocks: Vec<TealBlock> = new_blocks.into_iter().collect::<Option<Vec<_>>>()?;
    final_blocks.extend(trampoline_blocks);

    Some(TealFn {
        name: func.name,
        args: func.args,
        returns: func.returns,
        locals: 0,
        blocks: final_blocks,
    })
}

fn resolve_uncond_target_layout(
    t: usize,
    cur_lstack: &[i8],
    live_in_t: &BTreeSet<i8>,
    preds_t: usize,
    t_is_pure_exit: bool,
    in_layout: &mut [Option<Vec<i8>>],
) -> Option<Vec<i8>> {
    if let Some(existing) = &in_layout[t] {
        return Some(existing.clone());
    }
    if preds_t != 1 {
        return None;
    }
    // Single-predecessor target: inherit `cur_lstack` order. If `t` is a pure exit block
    // we don't even need to pop dead slots before jumping!
    let chosen = if t_is_pure_exit {
        cur_lstack.to_vec()
    } else {
        cur_lstack
            .iter()
            .copied()
            .filter(|s| live_in_t.contains(s))
            .collect()
    };
    in_layout[t] = Some(chosen.clone());
    Some(chosen)
}

#[allow(clippy::too_many_arguments)]
fn resolve_cond_edge(
    fn_name: &str,
    t: usize,
    target_lbl: &str,
    cur_lstack: &[i8],
    preds_t: usize,
    in_layout: &mut [Option<Vec<i8>>],
    trampoline_blocks: &mut Vec<TealBlock>,
    tramp_cache: &mut HashMap<(Vec<i8>, usize), String>,
    tramp_counter: &mut usize,
    span: &Option<crate::ir::SourceSpan>,
) -> Option<String> {
    if in_layout[t].is_none() {
        if preds_t != 1 {
            return None;
        }
        // Single-predecessor conditional target: accept `cur_lstack` directly with 0 edge
        // overhead; dead slots will be cleaned up lazily inside `t` (or ignored on exit).
        in_layout[t] = Some(cur_lstack.to_vec());
        return Some(target_lbl.to_string());
    }

    let target_layout = in_layout[t].as_ref().unwrap();
    if cur_lstack == target_layout.as_slice() {
        return Some(target_lbl.to_string());
    }

    let key = (cur_lstack.to_vec(), t);
    if let Some(existing_lbl) = tramp_cache.get(&key) {
        return Some(existing_lbl.clone());
    }

    let shuffle = emit_shuffle(cur_lstack, target_layout)?;
    let tramp_lbl = format!("{fn_name}_ls{tramp_counter}");
    *tramp_counter += 1;

    let mut tramp = TealBlock::new(tramp_lbl.clone());
    for op in shuffle {
        tramp.insts.push(TealInst {
            op,
            span: span.clone(),
            comment: None,
        });
    }
    tramp.insts.push(TealInst {
        op: TealOp::Branch(target_lbl.to_string()),
        span: span.clone(),
        comment: None,
    });
    trampoline_blocks.push(tramp);
    tramp_cache.insert(key, tramp_lbl.clone());
    Some(tramp_lbl)
}

/// Orders `live_in` slots for a join/loop-header block from bottom (`0`) to top (`len - 1`),
/// placing the earliest-read and most-frequently-read slots closest to stack top (`dup`/`swap`).
fn choose_join_layout(block: &TealBlock, live_in: &BTreeSet<i8>) -> Vec<i8> {
    let mut first_use: HashMap<i8, usize> = HashMap::new();
    let mut read_count: HashMap<i8, usize> = HashMap::new();

    for (i, inst) in block.insts.iter().enumerate() {
        if let TealOp::FrameDig(s) = inst.op
            && live_in.contains(&s)
        {
            first_use.entry(s).or_insert(i);
            *read_count.entry(s).or_insert(0) += 1;
        }
    }

    let mut slots: Vec<i8> = live_in.iter().copied().collect();
    // Bottom-to-top order: slots with NO reads or LATEST first read go at bottom (index 0);
    // slot with EARLIEST first read (and highest read count) goes at top (last element).
    slots.sort_by(|a, b| {
        let fa = first_use.get(a).copied().unwrap_or(usize::MAX);
        let fb = first_use.get(b).copied().unwrap_or(usize::MAX);
        let ca = read_count.get(a).copied().unwrap_or(0);
        let cb = read_count.get(b).copied().unwrap_or(0);
        fb.cmp(&fa).then_with(|| ca.cmp(&cb)).then_with(|| a.cmp(b))
    });
    slots
}

fn is_pure_exit_block(block: &TealBlock) -> bool {
    let mut last_real = None;
    for inst in &block.insts {
        match &inst.op {
            TealOp::Comment(_) => continue,
            TealOp::Branch(_)
            | TealOp::BranchZero(_)
            | TealOp::BranchNonZero(_)
            | TealOp::Switch(_)
            | TealOp::Match(_) => return false,
            other => last_real = Some(other),
        }
    }
    matches!(
        last_real,
        Some(TealOp::RetSub | TealOp::Return | TealOp::Err)
    )
}

fn has_remaining_local_reads(block: &TealBlock, from_idx: usize) -> bool {
    block.insts[from_idx..]
        .iter()
        .any(|inst| matches!(inst.op, TealOp::FrameDig(s) if s >= 0))
}

fn compute_rpo(n: usize, succs: &[Vec<usize>]) -> Vec<usize> {
    let mut visited = vec![false; n];
    let mut postorder = Vec::with_capacity(n);

    fn dfs(u: usize, succs: &[Vec<usize>], visited: &mut [bool], postorder: &mut Vec<usize>) {
        visited[u] = true;
        for &v in &succs[u] {
            if !visited[v] {
                dfs(v, succs, visited, postorder);
            }
        }
        postorder.push(u);
    }

    if n > 0 {
        dfs(0, succs, &mut visited, &mut postorder);
    }
    postorder.reverse();
    postorder
}

/// Emits a minimal sequence of AVM stack ops (`Pop`, `Swap`, `Bury(1)`, `Cover`, `Uncover`)
/// transforming stack `cur` (bottom..top, unique) into `target` (bottom..top, unique subset).
fn emit_shuffle(cur: &[i8], target: &[i8]) -> Option<Vec<TealOp>> {
    if cur == target {
        return Some(Vec::new());
    }

    let target_set: HashSet<i8> = target.iter().copied().collect();
    let mut sim: Vec<i8> = cur.to_vec();
    let mut ops: Vec<TealOp> = Vec::new();

    // 1. Drop any elements in `sim` that are not in `target`.
    loop {
        while sim.last().is_some_and(|s| !target_set.contains(s)) {
            sim.pop();
            ops.push(TealOp::Pop);
        }
        let Some(dead_pos) = sim.iter().rposition(|s| !target_set.contains(s)) else {
            break;
        };
        let d = sim.len() - 1 - dead_pos;
        if d > 255 {
            return None;
        }
        if d == 1 {
            // `[..., dead, live]` -> `bury 1` -> `[..., live]` (2 B, 1 op).
            sim.remove(dead_pos);
            ops.push(TealOp::Bury(1));
        } else {
            sim.remove(dead_pos);
            ops.push(TealOp::Uncover(d as u8));
            ops.push(TealOp::Pop);
        }
    }

    if sim.len() != target.len() {
        return None;
    }
    if sim == target {
        return Some(ops);
    }

    // 2. Permute `sim` into `target`.
    //    For small stacks (`n <= 6`), run a bounded byte-cost Dijkstra search (max 96 states)
    //    to guarantee the exact minimum-byte permutation.
    let perm_ops = if sim.len() <= 6 {
        dijkstra_permute(&sim, target).or_else(|| greedy_permute(&sim, target))?
    } else {
        greedy_permute(&sim, target)?
    };
    ops.extend(perm_ops);

    Some(ops)
}

fn dijkstra_permute(start: &[i8], goal: &[i8]) -> Option<Vec<TealOp>> {
    use std::cmp::Reverse;

    let n = start.len();
    if start == goal {
        return Some(Vec::new());
    }

    let mut best_cost: BTreeMap<Vec<i8>, usize> = BTreeMap::new();
    let mut parent: HashMap<Vec<i8>, (Vec<i8>, TealOp)> = HashMap::new();
    let mut heap: BinaryHeap<(Reverse<usize>, Vec<i8>)> = BinaryHeap::new();

    best_cost.insert(start.to_vec(), 0);
    heap.push((Reverse(0), start.to_vec()));

    let mut expanded = 0usize;
    while let Some((Reverse(cost), state)) = heap.pop() {
        if state.as_slice() == goal {
            let mut path = Vec::new();
            let mut cur = state;
            while cur.as_slice() != start {
                let (prev, op) = parent.get(&cur)?.clone();
                path.push(op);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }
        if best_cost.get(&state).copied().unwrap_or(usize::MAX) < cost {
            continue;
        }
        expanded += 1;
        if expanded > 96 {
            return None;
        }

        // Try `Swap` (1 B)
        if n >= 2 {
            let mut next = state.clone();
            next.swap(n - 2, n - 1);
            let nc = cost + 1;
            if nc < best_cost.get(&next).copied().unwrap_or(usize::MAX) {
                best_cost.insert(next.clone(), nc);
                parent.insert(next.clone(), (state.clone(), TealOp::Swap));
                heap.push((Reverse(nc), next));
            }
        }

        // Try `Cover(k)` and `Uncover(k)` for `k in 2..n` (2 B each).
        for k in 2..n {
            // Cover(k): move top down `k` positions.
            let mut next_cov = state.clone();
            let top = next_cov.pop().unwrap();
            let insert_at = next_cov.len() - k;
            next_cov.insert(insert_at, top);
            let nc = cost + 2;
            if nc < best_cost.get(&next_cov).copied().unwrap_or(usize::MAX) {
                best_cost.insert(next_cov.clone(), nc);
                parent.insert(next_cov.clone(), (state.clone(), TealOp::Cover(k as u8)));
                heap.push((Reverse(nc), next_cov));
            }

            // Uncover(k): pull element at depth `k` to top.
            let mut next_unc = state.clone();
            let pull_at = next_unc.len() - 1 - k;
            let elem = next_unc.remove(pull_at);
            next_unc.push(elem);
            if nc < best_cost.get(&next_unc).copied().unwrap_or(usize::MAX) {
                best_cost.insert(next_unc.clone(), nc);
                parent.insert(next_unc.clone(), (state.clone(), TealOp::Uncover(k as u8)));
                heap.push((Reverse(nc), next_unc));
            }
        }
    }

    None
}

fn greedy_permute(start: &[i8], goal: &[i8]) -> Option<Vec<TealOp>> {
    let n = start.len();
    if n > 255 {
        return None;
    }
    let mut sim = start.to_vec();
    let mut ops = Vec::new();

    // First fix matching prefix via `Cover` whenever top element belongs at the prefix frontier.
    while sim != goal {
        let p = sim
            .iter()
            .zip(goal.iter())
            .take_while(|(a, b)| a == b)
            .count();
        if p == n {
            break;
        }
        if sim.last() == Some(&goal[p]) {
            let k = n - 1 - p;
            let top = sim.pop().unwrap();
            sim.insert(p, top);
            ops.push(if k == 1 {
                TealOp::Swap
            } else {
                TealOp::Cover(k as u8)
            });
            continue;
        }
        // Otherwise bring `goal[p..n]` to top in order (skipping `goal[p]` if already top).
        for &want in &goal[p..] {
            let pos = sim.iter().position(|&x| x == want)?;
            let d = n - 1 - pos;
            if d == 0 {
                continue;
            }
            let elem = sim.remove(pos);
            sim.push(elem);
            ops.push(if d == 1 {
                TealOp::Swap
            } else {
                TealOp::Uncover(d as u8)
            });
        }
        break;
    }

    if sim == goal { Some(ops) } else { None }
}

// ============================================================================
// Strategy 2: Flat Base-Slot Evaluation-Stack Lowering
// ============================================================================

fn try_base_slot_lstack(
    orig: &TealFn,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> Option<TealFn> {
    let mut func = orig.clone();
    cfg::truncate_after_terminator(&mut func);
    cfg::prune_unreachable_blocks(&mut func);

    let l = usize::from(func.locals);
    if l == 0 || l > 255 || func.blocks.is_empty() {
        return None;
    }

    let entry_h = compute_static_stack_heights(&func, callee_sigs, false)?;
    if entry_h.iter().any(Option::is_none) {
        return None;
    }

    // Count `FrameDig(s)` at `h == 0` per slot so the hottest slot sits at index `l - 1`
    // (topmost base slot, where `h == 0` reads emit 1-byte `dup`!).
    let mut h0_reads: Vec<usize> = vec![0; l];
    let mut total_reads: Vec<usize> = vec![0; l];
    let mut max_depth_needed: usize = 0;

    for (b, block) in func.blocks.iter().enumerate() {
        let mut h = entry_h[b].unwrap();
        for inst in &block.insts {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            match &inst.op {
                TealOp::FrameDig(s) if *s >= 0 => {
                    let s_idx = *s as usize;
                    if s_idx >= l {
                        return None;
                    }
                    if h == 0 {
                        h0_reads[s_idx] += 1;
                    }
                    total_reads[s_idx] += 1;
                    max_depth_needed = max_depth_needed.max(h + l);
                    h += 1;
                }
                TealOp::FrameBury(s) if *s >= 0 => {
                    let s_idx = *s as usize;
                    if s_idx >= l || h < 1 {
                        return None;
                    }
                    max_depth_needed = max_depth_needed.max(h + l);
                    h -= 1;
                }
                TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err => break,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Switch(_) => {
                    h = h.checked_sub(1)?;
                }
                TealOp::Match(lbls) => {
                    h = h.checked_sub(lbls.len() + 1)?;
                }
                other => match other.stack_effect(|name| callee_sigs.get(name).copied()) {
                    StackEffect::Normal { pops, pushes, .. } => {
                        h = h.checked_sub(pops)? + pushes;
                    }
                    StackEffect::ControlFlow => return None,
                },
            }
        }
    }

    if max_depth_needed > 255 {
        return None;
    }

    // Order slots from bottom (0) to top (l - 1): highest `h0_reads` at `l - 1`.
    let mut order: Vec<usize> = (0..l).collect();
    order.sort_by(|&a, &b| {
        h0_reads[a]
            .cmp(&h0_reads[b])
            .then_with(|| total_reads[a].cmp(&total_reads[b]))
            .then_with(|| a.cmp(&b))
    });
    let mut slot_to_pos: Vec<usize> = vec![0; l];
    for (pos, &slot) in order.iter().enumerate() {
        slot_to_pos[slot] = pos;
    }

    // Rewrite instructions in-place.
    for (b, block) in func.blocks.iter_mut().enumerate() {
        let mut h = entry_h[b].unwrap();
        for inst in &mut block.insts {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            match &inst.op {
                TealOp::FrameDig(s) if *s >= 0 => {
                    let pos = slot_to_pos[*s as usize];
                    let d = h + (l - 1 - pos);
                    inst.op = if d == 0 {
                        TealOp::Dup
                    } else {
                        TealOp::Dig(d as u8)
                    };
                    h += 1;
                }
                TealOp::FrameBury(s) if *s >= 0 => {
                    let pos = slot_to_pos[*s as usize];
                    let d = (h - 1) + (l - pos);
                    if d == 0 || d > 255 {
                        return None;
                    }
                    inst.op = TealOp::Bury(d as u8);
                    h -= 1;
                }
                TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err => break,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Switch(_) => {
                    h -= 1;
                }
                TealOp::Match(lbls) => {
                    h -= lbls.len() + 1;
                }
                other => match other.stack_effect(|name| callee_sigs.get(name).copied()) {
                    StackEffect::Normal { pops, pushes, .. } => {
                        h = h - pops + pushes;
                    }
                    StackEffect::ControlFlow => return None,
                },
            }
        }
    }

    // Prepend `l` zero initializers at the start of block 0 (constant pooling + bytecode
    // packing compacts these into `intc_0; dupn (l - 1)` automatically!).
    let init_insts = (0..l).map(|_| TealInst::new(TealOp::PushInt(0)));
    func.blocks[0].insts.splice(0..0, init_insts);
    func.locals = 0;

    Some(func)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::emit_teal;
    use crate::opt::optimize_program;

    #[test]
    fn cfg_lstack_eliminates_entry_trampoline_and_loop_frame_ops() {
        // sum = 0 (slot 0); i = 0 (slot 1);
        // loop: if i >= 10 goto exit; sum += i * i; i += 1; goto loop;
        // exit: return sum;
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::Branch("approval_loop".to_string()));

        let mut bb_loop = TealBlock::new("approval_loop");
        bb_loop.push(TealOp::FrameDig(1));
        bb_loop.push(TealOp::Txn("NumAppArgs".to_string()));
        bb_loop.push(TealOp::Lt);
        bb_loop.push(TealOp::BranchZero("approval_exit".to_string()));
        bb_loop.push(TealOp::FrameDig(1));
        bb_loop.push(TealOp::FrameDig(1));
        bb_loop.push(TealOp::Mul);
        bb_loop.push(TealOp::FrameDig(0));
        bb_loop.push(TealOp::Add);
        bb_loop.push(TealOp::FrameBury(0));
        bb_loop.push(TealOp::FrameDig(1));
        bb_loop.push(TealOp::PushInt(1));
        bb_loop.push(TealOp::Add);
        bb_loop.push(TealOp::FrameBury(1));
        bb_loop.push(TealOp::Branch("approval_loop".to_string()));

        let mut bb_exit = TealBlock::new("approval_exit");
        bb_exit.push(TealOp::FrameDig(0));
        bb_exit.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 2,
                blocks: vec![bb0, bb_loop, bb_exit],
            }],
        );

        let before = estimate_bytecode_size(&prog);
        optimize_program(&mut prog);
        let after = estimate_bytecode_size(&prog);

        assert!(
            !prog.uses_entry_trampoline(),
            "entry trampoline should be eliminated:\n{}",
            emit_teal(&prog)
        );
        assert_eq!(prog.functions[0].locals, 0);
        assert!(
            after < before,
            "expected bytecode shrink ({before} -> {after}):\n{}",
            emit_teal(&prog)
        );
        let teal = emit_teal(&prog);
        assert!(!teal.contains("frame_dig"), "unexpected frame_dig:\n{teal}");
        assert!(!teal.contains("frame_bury"), "unexpected frame_bury:\n{teal}");
    }

    #[test]
    fn cfg_lstack_handles_critical_edge_diamonds_soundly() {
        // Two branches assign slot 0 differently and merge into a join block that reads slot 0
        // and slot 1 (with different arrival stack orders).
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::Txn("Fee".to_string()));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::Txn("NumAppArgs".to_string()));
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::Txn("GroupIndex".to_string()));
        bb0.push(TealOp::BranchZero("approval_join".to_string()));
        // Modify both slots on fallthrough path
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::Branch("approval_join".to_string()));

        let mut bb_join = TealBlock::new("approval_join");
        bb_join.push(TealOp::FrameDig(0));
        bb_join.push(TealOp::FrameDig(1));
        bb_join.push(TealOp::Sub);
        bb_join.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 2,
                blocks: vec![bb0, bb_join],
            }],
        );

        optimize_program(&mut prog);
        assert!(verify_lstack_fn(&prog.functions[0], &HashMap::new()));
        assert!(!prog.uses_entry_trampoline());
    }

    #[test]
    fn emit_shuffle_matches_exact_permutations_and_drops() {
        let cur = vec![3, 1, 4, 2, 0];
        let target = vec![2, 0, 1];
        let ops = emit_shuffle(&cur, &target).expect("shuffle succeeds");

        // Simulate emitted ops on `cur` and verify exact equality with `target`.
        let mut st = cur;
        for op in ops {
            match op {
                TealOp::Pop => {
                    st.pop().unwrap();
                }
                TealOp::Swap => {
                    let n = st.len();
                    st.swap(n - 2, n - 1);
                }
                TealOp::Bury(1) => {
                    let top = st.pop().unwrap();
                    let last = st.len() - 1;
                    st[last] = top;
                }
                TealOp::Cover(k) => {
                    let top = st.pop().unwrap();
                    let idx = st.len() - usize::from(k);
                    st.insert(idx, top);
                }
                TealOp::Uncover(k) => {
                    let idx = st.len() - 1 - usize::from(k);
                    let elem = st.remove(idx);
                    st.push(elem);
                }
                other => panic!("unexpected shuffle op: {other:?}"),
            }
        }
        assert_eq!(st, target);
    }
}
