//! Single-use intra-block stackification pass for `avm-teal-ir`.
//!
//! Identifies virtual locals (`LocalSet(v)` / `LocalGet(v)`) that are defined once and
//! consumed once within the same basic block, where the intervening instructions maintain
//! LIFO stack discipline without control-flow transfers, and keeps them directly on the
//! AVM evaluation stack instead of allocating frame slots.
//!
//! Also turns dead stores to write-only virtual locals into `Pop`.

use std::collections::{HashMap, HashSet};

use crate::ir::{StackEffect, TealFn, TealOp, TealProgram};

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

                // Cap multi-use stackification to <= 3 intra-block uses so we never bloat stack
                // depth or emit excessive `dig` instructions.
                if chain_uses.len() > 3 {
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

        let mut stackified_one = false;
        'tier: for allow_non_lifo in [false, true] {
            for &(_n_uses, span, b_idx, ref chain_uses, _v) in &candidates {
                let last_use = *chain_uses.last().unwrap();
                let def_i = last_use - span;
                let block = &func.blocks[b_idx];

                // Walk from `def_i + 1` through `last_use` tracking stack height `h` above `v`.
                let mut h: usize = 0;
                let mut ok = true;
                let mut replacements: Vec<(usize, Option<TealOp>)> =
                    Vec::with_capacity(chain_uses.len());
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
                            match h {
                                0 => replacements.push((j, None)),
                                1 if allow_non_lifo => replacements.push((j, Some(TealOp::Swap))),
                                2 if allow_non_lifo => {
                                    replacements.push((j, Some(TealOp::Uncover(2))))
                                }
                                _ => {
                                    ok = false;
                                    break;
                                }
                            }
                        } else {
                            // Intermediate use: duplicate `v` from depth `h` without popping `v`.
                            match h {
                                0 if allow_non_lifo => {
                                    replacements.push((j, Some(TealOp::Dup)));
                                    h += 1;
                                }
                                1..=3 if allow_non_lifo => {
                                    replacements.push((j, Some(TealOp::Dig(h as u8))));
                                    h += 1;
                                }
                                _ => {
                                    ok = false;
                                    break;
                                }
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
                                ok = false;
                                break;
                            }
                            h = h - pops + pushes;
                        }
                        StackEffect::ControlFlow => {
                            ok = false;
                            break;
                        }
                    }
                }

                if !ok {
                    continue;
                }

                // Ensure byte cost of replacement ops strictly improves on `LocalSet + k * LocalGet`.
                let replacement_bytes: usize = replacements
                    .iter()
                    .filter_map(|(_, op)| op.as_ref().map(TealOp::encoded_len))
                    .sum();
                let frame_bytes = (chain_uses.len() + 1) * 2;
                if replacement_bytes >= frame_bytes {
                    continue;
                }

                // Apply replacements from back to front so earlier indices stay valid.
                let block_mut = &mut func.blocks[b_idx];
                for (idx, maybe_op) in replacements.into_iter().rev() {
                    match maybe_op {
                        Some(new_op) => block_mut.insts[idx].op = new_op,
                        None => {
                            block_mut.insts.remove(idx);
                        }
                    }
                }
                block_mut.insts.remove(def_i);
                stackified_one = true;
                break 'tier;
            }
        }

        if !stackified_one {
            break;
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
