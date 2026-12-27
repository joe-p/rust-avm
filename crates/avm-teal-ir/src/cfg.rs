//! Control-flow graph (CFG) utilities and structural cleanup passes for `avm-teal-ir`.
//!
//! Includes:
//! - CFG successor construction and unreachable block pruning
//! - Dead instruction truncation after unconditional terminators
//! - Jump threading across trampoline and empty fallthrough blocks
//! - Tail-folding jumps to single-op terminal blocks (`err` / `retsub`)
//! - Greedy trace block reordering, fallthrough elimination, branch-over-branch
//!   inversion, and linear block merging

use std::collections::{HashMap, HashSet, VecDeque};

use crate::ir::{TealFn, TealInst, TealOp};

/// Builds the CFG successor list for every block in `func`.
pub fn build_cfg_succs(func: &TealFn) -> Vec<Vec<usize>> {
    let label_to_idx: HashMap<&str, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let n = func.blocks.len();
    let mut succs = vec![Vec::new(); n];

    for (b_idx, block) in func.blocks.iter().enumerate() {
        let mut falls_through = true;
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(lbl) => {
                    if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                        succs[b_idx].push(t);
                    }
                    falls_through = false;
                    break;
                }
                TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                        succs[b_idx].push(t);
                    }
                }
                TealOp::Switch(lbls) => {
                    for lbl in lbls {
                        if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                            succs[b_idx].push(t);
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
        if falls_through && b_idx + 1 < n {
            succs[b_idx].push(b_idx + 1);
        }
    }

    succs
}

/// Removes any instructions appearing after an unconditional terminator (`b`, `retsub`,
/// `return`, `err`) inside a basic block.
pub fn truncate_after_terminator(func: &mut TealFn) -> bool {
    let mut changed = false;
    for block in &mut func.blocks {
        if let Some(pos) = block
            .insts
            .iter()
            .position(|inst| inst.op.is_unconditional_terminator())
            && pos + 1 < block.insts.len()
        {
            block.insts.truncate(pos + 1);
            changed = true;
        }
    }
    changed
}

/// Removes basic blocks unreachable from block 0.
pub fn prune_unreachable_blocks(func: &mut TealFn) -> bool {
    if func.blocks.is_empty() {
        return false;
    }

    let succs = build_cfg_succs(func);
    let n = func.blocks.len();
    let mut reachable = vec![false; n];
    let mut queue = VecDeque::new();
    reachable[0] = true;
    queue.push_back(0);

    while let Some(b) = queue.pop_front() {
        for &s in &succs[b] {
            if !reachable[s] {
                reachable[s] = true;
                queue.push_back(s);
            }
        }
    }

    if reachable.iter().all(|&r| r) {
        return false;
    }

    let mut idx = 0;
    func.blocks.retain(|_| {
        let keep = reachable[idx];
        idx += 1;
        keep
    });
    true
}

/// Threads jumps across empty fallthrough blocks and single-`b` trampoline blocks,
/// folds guaranteed-false assert arms to `err`, deduplicates `err`-only blocks, and
/// tail-folds unconditional `b L` jumps to small terminal blocks (`encoded_len <= 3`
/// ending in `err` or `retsub`, such as `err`, `retsub`, or `frame_dig S; retsub`).
pub fn thread_jumps(func: &mut TealFn) -> bool {
    if func.blocks.is_empty() {
        return false;
    }

    let mut changed = false;

    // 0. Fold guaranteed-trap assert arms: a block whose sole real ops are
    //    `[PushInt(0), FrameBury(s), Branch(T)]` (or `LocalSet(v)`) where `T` begins with
    //    `[FrameDig(s), Assert]` (or `LocalGet(v)`) unconditionally traps -> `[Err]`.
    let block_starts_with_slot_assert: HashMap<String, (Option<i8>, Option<u32>)> = func
        .blocks
        .iter()
        .filter_map(|b| {
            let mut real = b
                .insts
                .iter()
                .filter(|inst| !matches!(inst.op, TealOp::Comment(_)));
            let first = &real.next()?.op;
            let second = &real.next()?.op;
            if !matches!(second, TealOp::Assert) {
                return None;
            }
            match first {
                TealOp::FrameDig(s) => Some((b.label.clone(), (Some(*s), None))),
                TealOp::LocalGet(v) => Some((b.label.clone(), (None, Some(*v)))),
                _ => None,
            }
        })
        .collect();

    for block in &mut func.blocks {
        let real_ops: Vec<&TealOp> = block
            .insts
            .iter()
            .filter(|inst| !matches!(inst.op, TealOp::Comment(_)))
            .map(|inst| &inst.op)
            .collect();

        let traps = match real_ops.as_slice() {
            [TealOp::PushInt(0), TealOp::FrameBury(s), TealOp::Branch(target)] => {
                matches!(
                    block_starts_with_slot_assert.get(target.as_str()),
                    Some((Some(ts), _)) if ts == s
                )
            }
            [TealOp::PushInt(0), TealOp::LocalSet(v), TealOp::Branch(target)] => {
                matches!(
                    block_starts_with_slot_assert.get(target.as_str()),
                    Some((_, Some(tv))) if tv == v
                )
            }
            _ => false,
        };

        if traps {
            let span = block.insts.iter().find_map(|i| i.span.clone());
            block.insts.clear();
            block.insts.push(TealInst {
                op: TealOp::Err,
                span,
                comment: None,
            });
            changed = true;
        }
    }

    let n = func.blocks.len();
    let mut redirect: HashMap<String, String> = HashMap::new();
    let mut terminal_seq: HashMap<String, Vec<TealInst>> = HashMap::new();
    let mut canonical_err_label: Option<String> = None;

    for (i, block) in func.blocks.iter().enumerate() {
        let real_insts: Vec<&TealInst> = block
            .insts
            .iter()
            .filter(|inst| !matches!(inst.op, TealOp::Comment(_)))
            .collect();
        let real_ops: Vec<&TealOp> = real_insts.iter().map(|inst| &inst.op).collect();

        match real_ops.as_slice() {
            [] if i + 1 < n => {
                redirect.insert(block.label.clone(), func.blocks[i + 1].label.clone());
            }
            [TealOp::Branch(target)] if *target != block.label => {
                redirect.insert(block.label.clone(), target.clone());
            }
            [TealOp::Err] => {
                terminal_seq.insert(block.label.clone(), vec![real_insts[0].clone()]);
                if let Some(canon) = &canonical_err_label {
                    if *canon != block.label {
                        redirect.insert(block.label.clone(), canon.clone());
                    }
                } else {
                    canonical_err_label = Some(block.label.clone());
                }
            }
            [TealOp::RetSub] => {
                terminal_seq.insert(block.label.clone(), vec![real_insts[0].clone()]);
            }
            [op0, TealOp::RetSub]
                if op0.is_pure_push() && op0.encoded_len() + TealOp::RetSub.encoded_len() <= 3 =>
            {
                terminal_seq.insert(
                    block.label.clone(),
                    vec![real_insts[0].clone(), real_insts[1].clone()],
                );
            }
            _ => {}
        }
    }

    let resolve = |start: &str| -> String {
        let mut cur = start;
        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(cur);
        while let Some(next) = redirect.get(cur) {
            if !visited.insert(next.as_str()) {
                break;
            }
            cur = next.as_str();
        }
        cur.to_string()
    };

    for block in &mut func.blocks {
        let mut i = 0;
        while i < block.insts.len() {
            match &mut block.insts[i].op {
                TealOp::Branch(lbl) => {
                    let target = resolve(lbl);
                    if let Some(seq) = terminal_seq.get(&target) {
                        let branch_span = block.insts[i].span.clone();
                        let mut replacement: Vec<TealInst> = seq.clone();
                        for inst in &mut replacement {
                            if inst.span.is_none() {
                                inst.span = branch_span.clone();
                            }
                        }
                        block.insts.splice(i..=i, replacement);
                        changed = true;
                        break;
                    } else if target != *lbl {
                        *lbl = target;
                        changed = true;
                    }
                }
                TealOp::BranchZero(lbl) => {
                    let target = resolve(lbl);
                    if matches!(terminal_seq.get(&target).map(Vec::as_slice), Some([inst]) if inst.op == TealOp::Err)
                    {
                        block.insts[i].op = TealOp::Assert;
                        changed = true;
                    } else if target != *lbl {
                        *lbl = target;
                        changed = true;
                    }
                }
                TealOp::BranchNonZero(lbl) => {
                    let target = resolve(lbl);
                    if matches!(terminal_seq.get(&target).map(Vec::as_slice), Some([inst]) if inst.op == TealOp::Err)
                    {
                        let span = block.insts[i].span.clone();
                        block.insts.splice(
                            i..=i,
                            [
                                TealInst {
                                    op: TealOp::LogicalNot,
                                    span: span.clone(),
                                    comment: None,
                                },
                                TealInst {
                                    op: TealOp::Assert,
                                    span,
                                    comment: None,
                                },
                            ],
                        );
                        changed = true;
                        i += 1;
                    } else if target != *lbl {
                        *lbl = target;
                        changed = true;
                    }
                }
                TealOp::Switch(lbls) => {
                    for lbl in lbls {
                        let target = resolve(lbl);
                        if target != *lbl {
                            *lbl = target;
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    changed
}

/// Reorders blocks via greedy trace layout (keeping entry block 0 first), eliminates
/// redundant fallthrough `b next_block` jumps, inverts branch-over-branch pairs when the
/// conditional target is placed next, and merges untargeted linear fallthrough blocks.
pub fn reorder_and_clean_blocks(func: &mut TealFn) -> bool {
    if func.blocks.is_empty() {
        return false;
    }

    let original = func.blocks.clone();

    if func.blocks.len() >= 2 {
        // 1. Materialize all implicit fallthrough edges as explicit `Branch`es before reordering.
        let n = func.blocks.len();
        for i in 0..(n - 1) {
            let next_label = func.blocks[i + 1].label.clone();
            let last_real = func.blocks[i]
                .insts
                .iter()
                .rev()
                .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
                .map(|inst| &inst.op);
            let falls_through = !matches!(last_real, Some(op) if op.is_unconditional_terminator());
            if falls_through {
                func.blocks[i].insts.push(TealInst::new(TealOp::Branch(next_label)));
            }
        }

        // 2. Greedy trace layout starting from block 0.
        let label_to_idx: HashMap<String, usize> = func
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.label.clone(), i))
            .collect();

        // Compute incoming edge counts so single-predecessor linear chains are prioritized
        // while multi-predecessor join blocks wait until sibling branches are laid out.
        let mut in_degree = vec![0usize; n];
        for block in &func.blocks {
            for inst in &block.insts {
                match &inst.op {
                    TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l) => {
                        if let Some(&t) = label_to_idx.get(l) {
                            in_degree[t] += 1;
                        }
                    }
                    TealOp::Switch(ls) => {
                        for l in ls {
                            if let Some(&t) = label_to_idx.get(l) {
                                in_degree[t] += 1;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut placed = vec![false; n];
        let mut order = Vec::with_capacity(n);
        let mut worklist: VecDeque<usize> = VecDeque::new();

        let mut cur = 0usize;
        loop {
            placed[cur] = true;
            order.push(cur);

            // Push all outgoing targets into the BFS worklist for fallback selection.
            for inst in &func.blocks[cur].insts {
                match &inst.op {
                    TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l) => {
                        if let Some(&t) = label_to_idx.get(l)
                            && !placed[t]
                        {
                            worklist.push_back(t);
                        }
                    }
                    TealOp::Switch(ls) => {
                        for l in ls {
                            if let Some(&t) = label_to_idx.get(l)
                                && !placed[t]
                            {
                                worklist.push_back(t);
                            }
                        }
                    }
                    _ => {}
                }
            }

            // Pick the preferred trace successor of `cur`:
            // 1) Unconditional trailing `b target` if `target` is unplaced and has in_degree <= 1
            //    (linear MIR-inlined chains), or if `cur` has a conditional branch preceding `b`.
            // 2) Conditional branch target right before trailing `b other` if unplaced
            //    (enables inverting `bz next; b other` -> `bnz other`).
            let real_ops: Vec<&TealOp> = func.blocks[cur]
                .insts
                .iter()
                .filter(|inst| !matches!(inst.op, TealOp::Comment(_)))
                .map(|inst| &inst.op)
                .collect();

            let mut next_block: Option<usize> = None;
            let mut deferred_join: Option<usize> = None;
            if let Some(TealOp::Branch(uncond)) = real_ops.last() {
                let has_prior_cond = real_ops.len() >= 2
                    && matches!(
                        real_ops[real_ops.len() - 2],
                        TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Switch(_)
                    );
                if let Some(&t) = label_to_idx.get(uncond)
                    && !placed[t]
                {
                    if in_degree[t] <= 1 || has_prior_cond {
                        next_block = Some(t);
                    } else {
                        deferred_join = Some(t);
                    }
                } else if real_ops.len() >= 2
                    && let TealOp::BranchZero(cond) | TealOp::BranchNonZero(cond) =
                        real_ops[real_ops.len() - 2]
                    && let Some(&t) = label_to_idx.get(cond)
                    && !placed[t]
                {
                    next_block = Some(t);
                }
            }

            if next_block.is_none() {
                while let Some(cand) = worklist.pop_front() {
                    if !placed[cand] && Some(cand) != deferred_join {
                        next_block = Some(cand);
                        break;
                    }
                }
            }

            if next_block.is_none()
                && let Some(j) = deferred_join
                && !placed[j]
            {
                next_block = Some(j);
            }

            if next_block.is_none() {
                next_block = (0..n).find(|&idx| !placed[idx]);
            }

            match next_block {
                Some(nxt) => cur = nxt,
                None => break,
            }
        }

        // Apply trace order.
        let mut old_blocks: Vec<Option<_>> = func.blocks.drain(..).map(Some).collect();
        for idx in order {
            func.blocks.push(old_blocks[idx].take().unwrap());
        }

        // 3. Fallthrough elimination & conditional branch inversion over unconditional jump.
        for i in 0..(func.blocks.len() - 1) {
            let next_label = func.blocks[i + 1].label.clone();
            let real_indices: Vec<usize> = func.blocks[i]
                .insts
                .iter()
                .enumerate()
                .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
                .map(|(idx, _)| idx)
                .collect();

            if let Some(&last_idx) = real_indices.last() {
                let is_fallthrough_branch = matches!(
                    &func.blocks[i].insts[last_idx].op,
                    TealOp::Branch(lbl) if *lbl == next_label
                );

                if is_fallthrough_branch {
                    func.blocks[i].insts.remove(last_idx);
                } else if real_indices.len() >= 2 {
                    let prev_idx = real_indices[real_indices.len() - 2];
                    let inverted = match (
                        &func.blocks[i].insts[prev_idx].op,
                        &func.blocks[i].insts[last_idx].op,
                    ) {
                        (TealOp::BranchZero(cond_lbl), TealOp::Branch(other_lbl))
                            if *cond_lbl == next_label =>
                        {
                            Some(TealOp::BranchNonZero(other_lbl.clone()))
                        }
                        (TealOp::BranchNonZero(cond_lbl), TealOp::Branch(other_lbl))
                            if *cond_lbl == next_label =>
                        {
                            Some(TealOp::BranchZero(other_lbl.clone()))
                        }
                        _ => None,
                    };

                    if let Some(new_op) = inverted {
                        func.blocks[i].insts[prev_idx].op = new_op;
                        func.blocks[i].insts.remove(last_idx);
                    }
                }
            }
        }
    }

    // 4. Merge untargeted linear fallthrough blocks.
    merge_linear_blocks(func);

    func.blocks != original
}

/// Merges consecutive blocks `(blocks[i], blocks[i + 1])` whenever `blocks[i]` falls
/// through to `blocks[i + 1]` and no branch or switch targets `blocks[i + 1].label`.
pub fn merge_linear_blocks(func: &mut TealFn) -> bool {
    if func.blocks.len() < 2 {
        return false;
    }

    let mut targeted: HashSet<String> = HashSet::new();
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l) => {
                    targeted.insert(l.clone());
                }
                TealOp::Switch(ls) => {
                    for l in ls {
                        targeted.insert(l.clone());
                    }
                }
                _ => {}
            }
        }
    }

    let mut changed = false;
    let mut i = 0;
    while i + 1 < func.blocks.len() {
        let last_real_op = func.blocks[i]
            .insts
            .iter()
            .rev()
            .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
            .map(|inst| &inst.op);
        let falls_through = !matches!(last_real_op, Some(op) if op.is_unconditional_terminator());
        let next_untargeted = !targeted.contains(&func.blocks[i + 1].label);

        if falls_through && next_untargeted {
            let next_block = func.blocks.remove(i + 1);
            func.blocks[i].insts.extend(next_block.insts);
            changed = true;
        } else {
            i += 1;
        }
    }

    changed
}
