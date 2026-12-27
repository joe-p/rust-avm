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
                TealOp::Switch(ls) => {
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

/// Runs single-use stackification on a single [`TealFn`].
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

        // 2. Collect isolated intra-block `(LocalSet(v), LocalGet(v))` def-use candidates,
        //    including reused MIR locals where `v` is guaranteed dead immediately after `use_i`
        //    (no other use in the function, or killed by an unconditional `LocalSet(v)` / exit
        //    in the same block before any branch or read).
        let mut candidates: Vec<(usize, usize, usize, u32)> = Vec::new();
        for (&v, def_locs) in &defs {
            let Some(use_locs) = uses.get(&v) else {
                continue;
            };
            let single_global_use = use_locs.len() == 1 && def_locs.len() == 1;

            for &(b_idx, def_i) in def_locs {
                let block = &func.blocks[b_idx];
                // Find the first `LocalGet(v)` or `LocalSet(v)` or control flow after `def_i`.
                let mut found_use: Option<usize> = None;
                for (j, inst) in block.insts.iter().enumerate().skip(def_i + 1) {
                    match inst.op {
                        TealOp::LocalGet(u) if u == v => {
                            found_use = Some(j);
                            break;
                        }
                        TealOp::LocalSet(u) if u == v => {
                            break;
                        }
                        TealOp::Branch(_)
                        | TealOp::BranchZero(_)
                        | TealOp::BranchNonZero(_)
                        | TealOp::Switch(_)
                        | TealOp::RetSub
                        | TealOp::Return
                        | TealOp::Err => break,
                        _ => {}
                    }
                }

                let Some(use_i) = found_use else {
                    continue;
                };

                // Verify `v` is dead immediately after `use_i`.
                let dead_after_use = if single_global_use {
                    true
                } else {
                    // Check if `v` is unconditionally overwritten or the function exits
                    // in this same block before any other read of `v` or branch.
                    let mut killed_locally = false;
                    for inst in &block.insts[(use_i + 1)..] {
                        match inst.op {
                            TealOp::LocalGet(u) if u == v => {
                                killed_locally = false;
                                break;
                            }
                            TealOp::LocalSet(u) if u == v => {
                                killed_locally = true;
                                break;
                            }
                            TealOp::RetSub | TealOp::Return | TealOp::Err => {
                                killed_locally = true;
                                break;
                            }
                            TealOp::Branch(_)
                            | TealOp::BranchZero(_)
                            | TealOp::BranchNonZero(_)
                            | TealOp::Switch(_) => {
                                killed_locally = false;
                                break;
                            }
                            _ => {}
                        }
                    }
                    // Also safe if `use_i` is the ONLY use of `v` anywhere in the function
                    // (even if `v` has multiple defs on dead/other paths).
                    killed_locally
                        || (use_locs.len() == 1 && use_locs[0] == (b_idx, use_i))
                };

                if dead_after_use {
                    candidates.push((use_i - def_i, b_idx, def_i, v));
                }
            }
        }

        // Sort by (span, block_idx, def_idx, var_id) for full determinism.
        candidates.sort_unstable();

        let mut stackified_one = false;
        for (span, b_idx, def_i, _v) in candidates {
            let use_i = def_i + span;
            let block = &func.blocks[b_idx];

            // Verify that keeping `v` on the stack from `def_i` to `use_i` preserves
            // exact LIFO stack semantics: no control-flow transfer occurs in between,
            // no intervening instruction reaches down to `v`, and net stack height
            // returns to 0 right before `use_i`.
            let mut h: usize = 0;
            let mut ok = true;
            for inst in &block.insts[(def_i + 1)..use_i] {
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

            if ok && h == 0 {
                // Remove `use_i` first so `def_i` stays valid.
                let block_mut = &mut func.blocks[b_idx];
                block_mut.insts.remove(use_i);
                block_mut.insts.remove(def_i);
                stackified_one = true;
                break;
            }
        }

        if !stackified_one {
            break;
        }
    }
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
        // v2 can stay on the stack, but v1 MUST remain in a local because v2 is consumed before v1.
        assert_eq!(
            ops,
            vec![
                TealOp::FrameDig(-2),
                TealOp::PushInt(1),
                TealOp::Add,
                TealOp::LocalSet(1),
                TealOp::FrameDig(-1),
                TealOp::PushInt(2),
                TealOp::Add,
                TealOp::LocalGet(1),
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
