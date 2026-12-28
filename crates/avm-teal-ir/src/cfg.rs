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
                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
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

    let n_blocks = func.blocks.len();
    for i in 0..n_blocks {
        let next_label = (i + 1 < n_blocks).then(|| func.blocks[i + 1].label.clone());
        let block = &mut func.blocks[i];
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
            [TealOp::PushInt(0), TealOp::FrameBury(s)] => next_label.as_deref().is_some_and(
                |target| {
                    matches!(
                        block_starts_with_slot_assert.get(target),
                        Some((Some(ts), _)) if ts == s
                    )
                },
            ),
            [TealOp::PushInt(0), TealOp::LocalSet(v), TealOp::Branch(target)] => {
                matches!(
                    block_starts_with_slot_assert.get(target.as_str()),
                    Some((_, Some(tv))) if tv == v
                )
            }
            [TealOp::PushInt(0), TealOp::LocalSet(v)] => next_label.as_deref().is_some_and(
                |target| {
                    matches!(
                        block_starts_with_slot_assert.get(target),
                        Some((_, Some(tv))) if tv == v
                    )
                },
            ),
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
    let mut canonical_ret_blocks: HashMap<Vec<TealOp>, String> = HashMap::new();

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

        // Deduplicate identical terminal blocks (ending in `RetSub`/`Return`/`Err`) so
        // identical switch/match/branch arms share one target block.
        if i > 0
            && matches!(
                real_ops.last(),
                Some(TealOp::RetSub | TealOp::Return | TealOp::Err)
            )
            && !redirect.contains_key(&block.label)
        {
            let key: Vec<TealOp> = real_ops.iter().map(|op| (*op).clone()).collect();
            if let Some(canon) = canonical_ret_blocks.get(&key) {
                if *canon != block.label {
                    redirect.insert(block.label.clone(), canon.clone());
                }
            } else {
                canonical_ret_blocks.insert(key, block.label.clone());
            }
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
                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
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
                    TealOp::Switch(ls) | TealOp::Match(ls) => {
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
                    TealOp::Switch(ls) | TealOp::Match(ls) => {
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
                        TealOp::BranchZero(_)
                            | TealOp::BranchNonZero(_)
                            | TealOp::Switch(_)
                            | TealOp::Match(_)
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
            } else if matches!(real_ops.last(), Some(TealOp::Err))
                && real_ops.len() >= 2
                && let TealOp::BranchZero(cond) | TealOp::BranchNonZero(cond) =
                    real_ops[real_ops.len() - 2]
                && let Some(&t) = label_to_idx.get(cond)
                && !placed[t]
            {
                // Prefer placing `cond` immediately after `bnz/bz cond; err` so step 3
                // collapses it into `assert` / `!; assert`.
                next_block = Some(t);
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
            } else if matches!(real_ops.last(), Some(TealOp::Err))
                && real_ops.len() >= 2
                && let TealOp::BranchZero(cond) | TealOp::BranchNonZero(cond) =
                    real_ops[real_ops.len() - 2]
                && let Some(&t) = label_to_idx.get(cond)
                && !placed[t]
            {
                // Prefer placing `cond` immediately after `bnz/bz cond; err` so step 3
                // collapses it into `assert` / `!; assert`.
                next_block = Some(t);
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
                    match (
                        &func.blocks[i].insts[prev_idx].op,
                        &func.blocks[i].insts[last_idx].op,
                    ) {
                        (TealOp::BranchZero(cond_lbl), TealOp::Branch(other_lbl))
                            if *cond_lbl == next_label =>
                        {
                            func.blocks[i].insts[prev_idx].op =
                                TealOp::BranchNonZero(other_lbl.clone());
                            func.blocks[i].insts.remove(last_idx);
                        }
                        (TealOp::BranchNonZero(cond_lbl), TealOp::Branch(other_lbl))
                            if *cond_lbl == next_label =>
                        {
                            func.blocks[i].insts[prev_idx].op =
                                TealOp::BranchZero(other_lbl.clone());
                            func.blocks[i].insts.remove(last_idx);
                        }
                        // `bnz next_block; err; next_block:` -> `assert; next_block:` (4 B -> 1 B)
                        (TealOp::BranchNonZero(cond_lbl), TealOp::Err)
                            if *cond_lbl == next_label =>
                        {
                            func.blocks[i].insts[prev_idx].op = TealOp::Assert;
                            func.blocks[i].insts.remove(last_idx);
                        }
                        // `bz next_block; err; next_block:` -> `!; assert; next_block:` (4 B -> 2 B)
                        (TealOp::BranchZero(cond_lbl), TealOp::Err)
                            if *cond_lbl == next_label =>
                        {
                            func.blocks[i].insts[prev_idx].op = TealOp::LogicalNot;
                            func.blocks[i].insts[last_idx].op = TealOp::Assert;
                        }
                        _ => {}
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
                TealOp::Switch(ls) | TealOp::Match(ls) => {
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

#[derive(Clone, PartialEq, Eq, Hash)]
enum MatchConst {
    Bytes(Vec<u8>),
    Int(u64),
}

fn is_match_scrutinee_op(op: &TealOp) -> bool {
    matches!(
        op,
        TealOp::Txn(_)
            | TealOp::Txna(_, _)
            | TealOp::Arg(_)
            | TealOp::Gtxn(_, _)
            | TealOp::Global(_)
            | TealOp::FrameDig(_)
            | TealOp::Itxn(_)
            | TealOp::Itxna(_, _)
    )
}

/// Rewrites multi-arm equality dispatch chains (`if x == C0 { ... } else if x == C1 { ... }`)
/// into AVM `pushbytess`/`pushints` + `match` tables.
///
/// Requires `>= 2` arms with distinct constants of the same kind (`PushBytes` or `PushInt`).
/// For 1-arm checks, `==; assert` is already 3 bytes smaller than `match; err`.
pub fn fold_eq_chains_to_match(func: &mut TealFn) -> bool {
    if func.blocks.len() < 2 {
        return false;
    }

    let succs = build_cfg_succs(func);
    let n = func.blocks.len();
    let mut in_degree = vec![0usize; n];
    for s_list in &succs {
        for &t in s_list {
            in_degree[t] += 1;
        }
    }

    let label_to_idx: HashMap<String, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.clone(), i))
        .collect();

    for head_idx in 0..n {
        let real: Vec<usize> = func.blocks[head_idx]
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        // Scan for a `BranchZero(next_lbl)` preceded by `<scrutinee> <const> ==`.
        for rpos in 3..real.len() {
            let bz_i = real[rpos];
            let TealOp::BranchZero(first_next_lbl) = &func.blocks[head_idx].insts[bz_i].op else {
                continue;
            };
            if func.blocks[head_idx].insts[real[rpos - 1]].op != TealOp::Eq {
                continue;
            }
            let c0 = match &func.blocks[head_idx].insts[real[rpos - 2]].op {
                TealOp::PushBytes(b) => MatchConst::Bytes(b.clone()),
                TealOp::PushInt(v) => MatchConst::Int(*v),
                _ => continue,
            };

            // Determine scrutinee form right before `c0`:
            // Form 1: `<scrutinee_op>; Dup; FrameBury(s)` (stores into `s` for chain reuse)
            // Form 2: `FrameDig(s)` (already stored in `s`)
            let (prefix_start_inst, scrutinee_op, slot, emit_dup_bury) = if rpos >= 5
                && matches!(func.blocks[head_idx].insts[real[rpos - 4]].op, TealOp::Dup)
                && let TealOp::FrameBury(s) = func.blocks[head_idx].insts[real[rpos - 3]].op
                && is_match_scrutinee_op(&func.blocks[head_idx].insts[real[rpos - 5]].op)
            {
                (
                    real[rpos - 5],
                    func.blocks[head_idx].insts[real[rpos - 5]].op.clone(),
                    s,
                    true,
                )
            } else if let TealOp::FrameDig(s) = func.blocks[head_idx].insts[real[rpos - 3]].op {
                (real[rpos - 3], TealOp::FrameDig(s), s, false)
            } else {
                continue;
            };

            // Follow single-predecessor chain blocks starting at `first_next_lbl`.
            let mut consts: Vec<MatchConst> = vec![c0.clone()];
            let mut seen_consts: HashSet<MatchConst> = HashSet::new();
            seen_consts.insert(c0);
            let mut visited_blocks: HashSet<usize> = HashSet::new();
            visited_blocks.insert(head_idx);

            // Each link: (block_idx, strip_end_inst_exclusive)
            let mut chain_links: Vec<(usize, usize)> = Vec::new();
            let mut default_is_err = false;
            let mut cur_lbl = first_next_lbl.clone();

            while consts.len() < 255 {
                let Some(&bi) = label_to_idx.get(&cur_lbl) else {
                    break;
                };
                if in_degree[bi] != 1 || !visited_blocks.insert(bi) {
                    break;
                }

                let breal: Vec<usize> = func.blocks[bi]
                    .insts
                    .iter()
                    .enumerate()
                    .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
                    .map(|(i, _)| i)
                    .collect();

                if breal.len() < 4 {
                    break;
                }

                let matches_slot = matches!(
                    func.blocks[bi].insts[breal[0]].op,
                    TealOp::FrameDig(s) if s == slot
                );
                let ci = match (&consts[0], &func.blocks[bi].insts[breal[1]].op) {
                    (MatchConst::Bytes(_), TealOp::PushBytes(b)) => Some(MatchConst::Bytes(b.clone())),
                    (MatchConst::Int(_), TealOp::PushInt(v)) => Some(MatchConst::Int(*v)),
                    _ => None,
                };
                let is_eq = func.blocks[bi].insts[breal[2]].op == TealOp::Eq;

                if !matches_slot || !is_eq {
                    break;
                }
                let Some(ci) = ci else {
                    break;
                };
                if !seen_consts.insert(ci.clone()) {
                    break;
                }

                match &func.blocks[bi].insts[breal[3]].op {
                    TealOp::BranchZero(next_lbl) => {
                        consts.push(ci);
                        chain_links.push((bi, breal[3] + 1));
                        cur_lbl = next_lbl.clone();
                    }
                    TealOp::Assert => {
                        consts.push(ci);
                        chain_links.push((bi, breal[3] + 1));
                        default_is_err = true;
                        break;
                    }
                    _ => {
                        break;
                    }
                }
            }

            if chain_links.is_empty() {
                continue;
            }
            let default_op = if default_is_err {
                TealOp::Err
            } else {
                TealOp::Branch(cur_lbl)
            };

            // Generate a unique label for arm 0 (the fallthrough remainder of `head_idx`).
            let existing_labels: HashSet<&str> =
                func.blocks.iter().map(|b| b.label.as_str()).collect();
            let mut suffix = 0usize;
            let arm0_label = loop {
                let cand = format!("{}_m{suffix}", func.blocks[head_idx].label);
                if !existing_labels.contains(cand.as_str()) {
                    break cand;
                }
                suffix += 1;
            };

            let mut arm_labels: Vec<String> = Vec::with_capacity(consts.len());
            arm_labels.push(arm0_label.clone());
            for &(bi, _) in &chain_links {
                arm_labels.push(func.blocks[bi].label.clone());
            }

            // Strip the 4-op dispatch prefix from each chained block `bi`.
            for &(bi, strip_end) in &chain_links {
                func.blocks[bi].insts.drain(0..strip_end);
            }

            // Split arm 0 body out of `head_idx`.
            let arm0_insts = func.blocks[head_idx].insts.split_off(bz_i + 1);
            let span = func.blocks[head_idx].insts[prefix_start_inst].span.clone();
            func.blocks[head_idx].insts.truncate(prefix_start_inst);

            let push_op = match &consts[0] {
                MatchConst::Bytes(_) => TealOp::PushBytess(
                    consts
                        .into_iter()
                        .map(|c| match c {
                            MatchConst::Bytes(b) => b,
                            MatchConst::Int(_) => unreachable!(),
                        })
                        .collect(),
                ),
                MatchConst::Int(_) => TealOp::PushInts(
                    consts
                        .into_iter()
                        .map(|c| match c {
                            MatchConst::Int(v) => v,
                            MatchConst::Bytes(_) => unreachable!(),
                        })
                        .collect(),
                ),
            };

            func.blocks[head_idx].insts.push(TealInst {
                op: push_op,
                span: span.clone(),
                comment: None,
            });
            func.blocks[head_idx].insts.push(TealInst {
                op: scrutinee_op,
                span: span.clone(),
                comment: None,
            });
            if emit_dup_bury {
                func.blocks[head_idx].insts.push(TealInst {
                    op: TealOp::Dup,
                    span: span.clone(),
                    comment: None,
                });
                func.blocks[head_idx].insts.push(TealInst {
                    op: TealOp::FrameBury(slot),
                    span: span.clone(),
                    comment: None,
                });
            }
            func.blocks[head_idx].insts.push(TealInst {
                op: TealOp::Match(arm_labels),
                span: span.clone(),
                comment: None,
            });
            func.blocks[head_idx].insts.push(TealInst {
                op: default_op,
                span,
                comment: None,
            });

            func.blocks.insert(
                head_idx + 1,
                crate::ir::TealBlock {
                    label: arm0_label,
                    insts: arm0_insts,
                },
            );

            return true;
        }
    }

    false
}

/// Checks if `ops` is a short (1-2 real instructions), pure, non-trapping 0-in 1-out value
/// expression suitable for eager evaluation inside `select`.
fn is_pure_select_value(ops: &[&TealOp]) -> bool {
    match ops {
        [op] => matches!(
            op,
            TealOp::PushInt(_)
                | TealOp::PushBytes(_)
                | TealOp::IntC(_)
                | TealOp::ByteC(_)
                | TealOp::FrameDig(_)
                | TealOp::Txn(_)
                | TealOp::Global(_)
        ),
        [TealOp::PushInt(_), TealOp::Itob] => true,
        [TealOp::PushInt(n), TealOp::BZero] if *n <= 4096 => true,
        _ => false,
    }
}

/// Checks if `op` is a pure 0-in 1-out condition push that can safely be hoisted after
/// pure select arm values (eliminating `uncover 2`).
fn is_movable_cond_op(op: &TealOp) -> bool {
    matches!(
        op,
        TealOp::Txn(_) | TealOp::Global(_) | TealOp::FrameDig(_)
    )
}

/// Rewrites pure 2-arm `if/else` diamonds into branchless AVM `select` instructions:
/// ```text
///   <cond>; bz L_false; <true_val>; frame_bury S; b L_join
///   L_false: <false_val>; frame_bury S; b L_join
/// ```
/// -> `<false_val>; <true_val>; <cond>/uncover 2; select; frame_bury S; b L_join`.
///
/// Only fires when BOTH arms are short, pure, non-trapping expressions so side-effect
/// ordering and trap semantics are strictly preserved.
pub fn fold_diamonds_to_select(func: &mut TealFn) -> bool {
    if func.blocks.len() < 2 {
        return false;
    }

    let succs = build_cfg_succs(func);
    let n = func.blocks.len();
    let mut in_degree = vec![0usize; n];
    for s_list in &succs {
        for &t in s_list {
            in_degree[t] += 1;
        }
    }

    let label_to_idx: HashMap<String, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.clone(), i))
        .collect();

    for head_idx in 0..n {
        let real: Vec<usize> = func.blocks[head_idx]
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        // Find the LAST conditional branch in `head_idx` (the diamond header).
        let Some(br_rpos) = real.iter().rposition(|&i| {
            matches!(
                func.blocks[head_idx].insts[i].op,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_)
            )
        }) else {
            continue;
        };

        let br_idx = real[br_rpos];
        let (is_bz, target_lbl) = match &func.blocks[head_idx].insts[br_idx].op {
            TealOp::BranchZero(l) => (true, l.clone()),
            TealOp::BranchNonZero(l) => (false, l.clone()),
            _ => continue,
        };

        let Some(&alt_idx) = label_to_idx.get(&target_lbl) else {
            continue;
        };
        if alt_idx == head_idx || in_degree[alt_idx] != 1 {
            continue;
        }

        // Extract fallthrough arm (remaining real instructions in `head_idx` after `br_idx`).
        let fall_real: Vec<usize> = real[(br_rpos + 1)..].to_vec();
        let alt_real: Vec<usize> = func.blocks[alt_idx]
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        // Parse each arm as either:
        //   (val_insts, Some(slot), join_target_label)  OR
        //   (val_insts, None, RetSub)
        let head_fallthrough_lbl = (head_idx + 1 < n).then(|| func.blocks[head_idx + 1].label.clone());
        let alt_fallthrough_lbl = (alt_idx + 1 < n).then(|| func.blocks[alt_idx + 1].label.clone());

        let parse_arm = |block: &crate::ir::TealBlock,
                         idxs: &[usize],
                         fall_lbl: Option<String>|
         -> Option<(Vec<TealInst>, Option<i8>, Option<String>)> {
            if idxs.is_empty() {
                return None;
            }
            let last_op = &block.insts[*idxs.last().unwrap()].op;
            match last_op {
                TealOp::RetSub => {
                    let val_idxs = &idxs[..idxs.len() - 1];
                    let val_ops: Vec<&TealOp> =
                        val_idxs.iter().map(|&i| &block.insts[i].op).collect();
                    if !is_pure_select_value(&val_ops) {
                        return None;
                    }
                    let val_insts: Vec<TealInst> =
                        val_idxs.iter().map(|&i| block.insts[i].clone()).collect();
                    Some((val_insts, None, None))
                }
                TealOp::Branch(join_lbl) => {
                    if idxs.len() < 2 {
                        return None;
                    }
                    let TealOp::FrameBury(slot) = block.insts[idxs[idxs.len() - 2]].op else {
                        return None;
                    };
                    let val_idxs = &idxs[..idxs.len() - 2];
                    let val_ops: Vec<&TealOp> =
                        val_idxs.iter().map(|&i| &block.insts[i].op).collect();
                    if !is_pure_select_value(&val_ops) {
                        return None;
                    }
                    let val_insts: Vec<TealInst> =
                        val_idxs.iter().map(|&i| block.insts[i].clone()).collect();
                    Some((val_insts, Some(slot), Some(join_lbl.clone())))
                }
                TealOp::FrameBury(slot) => {
                    let join_lbl = fall_lbl?;
                    let val_idxs = &idxs[..idxs.len() - 1];
                    let val_ops: Vec<&TealOp> =
                        val_idxs.iter().map(|&i| &block.insts[i].op).collect();
                    if !is_pure_select_value(&val_ops) {
                        return None;
                    }
                    let val_insts: Vec<TealInst> =
                        val_idxs.iter().map(|&i| block.insts[i].clone()).collect();
                    Some((val_insts, Some(*slot), Some(join_lbl)))
                }
                _ => None,
            }
        };

        let Some((fall_vals, fall_slot, fall_join)) =
            parse_arm(&func.blocks[head_idx], &fall_real, head_fallthrough_lbl)
        else {
            continue;
        };
        let Some((alt_vals, alt_slot, alt_join)) =
            parse_arm(&func.blocks[alt_idx], &alt_real, alt_fallthrough_lbl)
        else {
            continue;
        };

        if fall_slot != alt_slot || fall_join != alt_join {
            continue;
        }

        // Determine (false_vals, true_vals) for AVM `select` (`A=false, B=true, C=cond`).
        // - If `bz alt`: fallthrough is TRUE, alt is FALSE.
        // - If `bnz alt`: fallthrough is FALSE, alt is TRUE.
        let (false_vals, true_vals) = if is_bz {
            (alt_vals, fall_vals)
        } else {
            (fall_vals, alt_vals)
        };

        // Check if the instruction immediately before `br_idx` is a movable 0-in 1-out cond op.
        let movable_cond = if br_rpos >= 1
            && is_movable_cond_op(&func.blocks[head_idx].insts[real[br_rpos - 1]].op)
        {
            Some(real[br_rpos - 1])
        } else {
            None
        };

        let span = func.blocks[head_idx].insts[br_idx].span.clone();
        let cond_inst = movable_cond.map(|ci| func.blocks[head_idx].insts[ci].clone());

        if let Some(ci) = movable_cond {
            func.blocks[head_idx].insts.truncate(ci);
        } else {
            func.blocks[head_idx].insts.truncate(br_idx);
        }

        func.blocks[head_idx].insts.extend(false_vals);
        func.blocks[head_idx].insts.extend(true_vals);
        if let Some(c_inst) = cond_inst {
            func.blocks[head_idx].insts.push(c_inst);
        } else {
            func.blocks[head_idx].insts.push(TealInst {
                op: TealOp::Uncover(2),
                span: span.clone(),
                comment: None,
            });
        }
        func.blocks[head_idx].insts.push(TealInst {
            op: TealOp::Select,
            span: span.clone(),
            comment: None,
        });
        if let Some(slot) = fall_slot {
            func.blocks[head_idx].insts.push(TealInst {
                op: TealOp::FrameBury(slot),
                span: span.clone(),
                comment: None,
            });
            if let Some(join_lbl) = fall_join {
                func.blocks[head_idx].insts.push(TealInst {
                    op: TealOp::Branch(join_lbl),
                    span,
                    comment: None,
                });
            }
        } else {
            func.blocks[head_idx].insts.push(TealInst {
                op: TealOp::RetSub,
                span,
                comment: None,
            });
        }

        return true;
    }

    false
}
