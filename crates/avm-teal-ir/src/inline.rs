//! Pre-allocation TEAL subroutine inliner for `avm-teal-ir`.
//!
//! Operates on virtual-local IR (after `optimize_pre_alloc` and before `stackify_program`)
//! so inlined arguments become fresh virtual locals (`LocalSet`/`LocalGet`) that
//! `stackify_program` immediately folds back onto the evaluation stack.
//!
//! Honors `program.no_inline_fns` (`#[inline(never)]`) and never inlines recursive
//! subroutines or `program.entry`.

use std::collections::{HashMap, HashSet};

use crate::ir::{TealBlock, TealFn, TealInst, TealOp, TealProgram};

const MAX_INLINE_ROUNDS: usize = 8;
const MAX_CALLER_INSTS: usize = 2500;

/// Inlines profitable non-recursive, non-`no_inline` subroutines across `program`.
/// Returns the total number of callsites inlined.
pub fn inline_program(program: &mut TealProgram) -> usize {
    let mut total_inlined = 0usize;
    let mut inline_seq = 0usize;

    for _ in 0..MAX_INLINE_ROUNDS {
        let round_inlined = inline_round(program, &mut inline_seq);
        if round_inlined == 0 {
            break;
        }
        total_inlined += round_inlined;
        crate::opt::optimize_pre_alloc(program);
        crate::opt::prune_unreachable_functions(program);
    }

    total_inlined
}

fn inline_round(program: &mut TealProgram, inline_seq: &mut usize) -> usize {
    let name_to_idx: HashMap<String, usize> = program
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), i))
        .collect();

    // Count callsites and build direct call graph to detect recursion (cycles).
    let mut call_counts: HashMap<String, usize> = HashMap::new();
    let mut call_graph: HashMap<String, HashSet<String>> = HashMap::new();

    for func in &program.functions {
        let edges = call_graph.entry(func.name.clone()).or_default();
        for block in &func.blocks {
            for inst in &block.insts {
                if let TealOp::CallSub(target) = &inst.op {
                    *call_counts.entry(target.clone()).or_insert(0) += 1;
                    edges.insert(target.clone());
                }
            }
        }
    }

    let recursive_fns = find_recursive_fns(&call_graph);

    // Snapshot candidate callees so callers can be mutated freely in this round.
    let mut snapshots: HashMap<String, (TealFn, CalleeInfo)> = HashMap::new();
    for func in &program.functions {
        if func.name == program.entry
            || program.no_inline_fns.contains(&func.name)
            || recursive_fns.contains(&func.name)
        {
            continue;
        }
        if !can_safely_inline(func) {
            continue;
        }
        let info = classify_callee(func);
        snapshots.insert(func.name.clone(), (func.clone(), info));
    }

    if snapshots.is_empty() {
        return 0;
    }

    let mut inlined = 0usize;

    for caller_idx in 0..program.functions.len() {
        let caller_name = program.functions[caller_idx].name.clone();
        // Don't inline into functions that are themselves dead.
        if caller_name != program.entry && call_counts.get(&caller_name).copied().unwrap_or(0) == 0
        {
            continue;
        }

        let mut b_idx = 0;
        while b_idx < program.functions[caller_idx].blocks.len() {
            let caller_inst_count: usize = program.functions[caller_idx]
                .blocks
                .iter()
                .map(|b| b.insts.len())
                .sum();
            if caller_inst_count > MAX_CALLER_INSTS {
                break;
            }

            let mut i_idx = 0;
            while i_idx < program.functions[caller_idx].blocks[b_idx].insts.len() {
                let target = match &program.functions[caller_idx].blocks[b_idx].insts[i_idx].op {
                    TealOp::CallSub(t) => t.clone(),
                    _ => {
                        i_idx += 1;
                        continue;
                    }
                };

                // Never self-inline.
                if target == caller_name {
                    i_idx += 1;
                    continue;
                }

                let Some((callee, info)) = snapshots.get(&target) else {
                    i_idx += 1;
                    continue;
                };

                // Ensure the target still exists in the program.
                if !name_to_idx.contains_key(&target) {
                    i_idx += 1;
                    continue;
                }

                let calls = call_counts.get(&target).copied().unwrap_or(0);
                let const_args = callee.args > 0
                    && preceding_args_are_const(
                        &program.functions[caller_idx].blocks[b_idx],
                        i_idx,
                        callee.args,
                    );

                let should_inline = info.is_empty_void
                    || info.is_identity
                    || info.is_const_only
                    || calls == 1
                    || info.body_bytes <= 10
                    || (calls == 2 && info.body_bytes <= 32)
                    || (calls <= 6 && info.body_bytes <= 18)
                    || (const_args && info.body_bytes <= 48);

                if !should_inline {
                    i_idx += 1;
                    continue;
                }

                // Fast paths for empty void stubs and 1-arg identities.
                if info.is_empty_void || info.is_identity {
                    program.functions[caller_idx].blocks[b_idx]
                        .insts
                        .remove(i_idx);
                    inlined += 1;
                    continue;
                }

                *inline_seq += 1;
                let seq = *inline_seq;
                let split_block = splice_callee(
                    &mut program.functions[caller_idx],
                    b_idx,
                    i_idx,
                    callee,
                    seq,
                );
                inlined += 1;

                if split_block {
                    // Block `b_idx` was split; advance past it (remaining caller ops moved to
                    // the newly inserted continuation block which we'll visit next).
                    break;
                }
                // Single-block splice stays in `b_idx`; continue scanning from `i_idx`.
            }

            b_idx += 1;
        }
    }

    inlined
}

struct CalleeInfo {
    is_empty_void: bool,
    is_identity: bool,
    is_const_only: bool,
    body_bytes: usize,
}

fn classify_callee(func: &TealFn) -> CalleeInfo {
    let mut body_bytes = 0usize;
    let mut real_ops: Vec<&TealOp> = Vec::new();

    for block in &func.blocks {
        for inst in &block.insts {
            if !matches!(inst.op, TealOp::Comment(_)) {
                body_bytes += inst.op.encoded_len();
                real_ops.push(&inst.op);
            }
        }
    }

    let is_empty_void = func.args == 0
        && func.returns == 0
        && func.blocks.len() == 1
        && matches!(real_ops.as_slice(), [TealOp::RetSub]);

    let is_identity = func.args == 1
        && func.returns == 1
        && func.blocks.len() == 1
        && matches!(real_ops.as_slice(), [TealOp::FrameDig(-1), TealOp::RetSub]);

    let is_const_only = func.args == 0
        && func.blocks.len() == 1
        && real_ops.len() >= 2
        && real_ops.last() == Some(&&TealOp::RetSub)
        && real_ops[..real_ops.len() - 1].iter().all(|op| {
            matches!(
                op,
                TealOp::PushInt(_)
                    | TealOp::PushBytes(_)
                    | TealOp::BZero
                    | TealOp::LocalSet(_)
                    | TealOp::LocalGet(_)
            )
        });

    CalleeInfo {
        is_empty_void,
        is_identity,
        is_const_only,
        body_bytes,
    }
}

fn can_safely_inline(func: &TealFn) -> bool {
    if func.blocks.is_empty() || func.locals > 0 {
        return false;
    }
    let min_arg_slot = -(func.args as i8);
    for block in &func.blocks {
        for inst in &block.insts {
            match inst.op {
                TealOp::Return | TealOp::Proto(_, _) => return false,
                TealOp::FrameDig(s) | TealOp::FrameBury(s) if s >= 0 || s < min_arg_slot => {
                    return false;
                }
                _ => {}
            }
        }
    }
    true
}

fn find_recursive_fns(graph: &HashMap<String, HashSet<String>>) -> HashSet<String> {
    let mut recursive = HashSet::new();
    for start in graph.keys() {
        let mut visited: HashSet<&str> = HashSet::new();
        let mut stack: Vec<&str> = Vec::new();
        if let Some(neighbors) = graph.get(start) {
            for nb in neighbors {
                stack.push(nb.as_str());
            }
        }
        while let Some(cur) = stack.pop() {
            if cur == start.as_str() {
                recursive.insert(start.clone());
                break;
            }
            if !visited.insert(cur) {
                continue;
            }
            if let Some(neighbors) = graph.get(cur) {
                for nb in neighbors {
                    stack.push(nb.as_str());
                }
            }
        }
    }
    recursive
}

fn preceding_args_are_const(block: &TealBlock, call_idx: usize, args: u8) -> bool {
    let mut found = 0u8;
    for inst in block.insts[..call_idx].iter().rev() {
        if matches!(inst.op, TealOp::Comment(_)) {
            continue;
        }
        if matches!(inst.op, TealOp::PushInt(_) | TealOp::PushBytes(_)) {
            found += 1;
            if found == args {
                return true;
            }
        } else {
            return false;
        }
    }
    false
}

fn max_vreg_in_fn(func: &TealFn) -> u32 {
    let mut max_v = 0u32;
    let mut any = false;
    for block in &func.blocks {
        for inst in &block.insts {
            match inst.op {
                TealOp::LocalGet(v) | TealOp::LocalSet(v) if !any || v > max_v => {
                    max_v = v;
                    any = true;
                }
                _ => {}
            }
        }
    }
    if any { max_v + 1 } else { 0 }
}

/// Splices `callee` into `caller` at `(b_idx, call_idx)`.
/// Returns `true` if `caller.blocks[b_idx]` was split into multiple blocks.
fn splice_callee(
    caller: &mut TealFn,
    b_idx: usize,
    call_idx: usize,
    callee: &TealFn,
    seq: usize,
) -> bool {
    let call_span = caller.blocks[b_idx].insts[call_idx].span.clone();
    let base_vreg = max_vreg_in_fn(caller);
    let num_args = u32::from(callee.args);
    let local_offset = base_vreg + num_args;

    // Pop stack arguments in reverse order (top of stack is arg `A-1`, deepest is arg `0`).
    let mut arg_pops: Vec<TealInst> = Vec::with_capacity(num_args as usize);
    for arg_i in (0..num_args).rev() {
        arg_pops.push(TealInst {
            op: TealOp::LocalSet(base_vreg + arg_i),
            span: call_span.clone(),
            comment: None,
        });
    }

    // Build label remap for all blocks of `callee`.
    let label_remap: HashMap<String, String> = callee
        .blocks
        .iter()
        .map(|b| {
            (
                b.label.clone(),
                format!("{}_i{seq}_{}", caller.name, b.label),
            )
        })
        .collect();

    let remap_op = |op: &TealOp| -> TealOp {
        match op {
            TealOp::LocalGet(v) => TealOp::LocalGet(v + local_offset),
            TealOp::LocalSet(v) => TealOp::LocalSet(v + local_offset),
            TealOp::FrameDig(s) if *s < 0 => {
                let idx = (callee.args as i8 + *s) as u32;
                TealOp::LocalGet(base_vreg + idx)
            }
            TealOp::FrameBury(s) if *s < 0 => {
                let idx = (callee.args as i8 + *s) as u32;
                TealOp::LocalSet(base_vreg + idx)
            }
            TealOp::Branch(l) => {
                TealOp::Branch(label_remap.get(l).cloned().unwrap_or_else(|| l.clone()))
            }
            TealOp::BranchZero(l) => {
                TealOp::BranchZero(label_remap.get(l).cloned().unwrap_or_else(|| l.clone()))
            }
            TealOp::BranchNonZero(l) => {
                TealOp::BranchNonZero(label_remap.get(l).cloned().unwrap_or_else(|| l.clone()))
            }
            TealOp::Switch(ls) => TealOp::Switch(
                ls.iter()
                    .map(|l| label_remap.get(l).cloned().unwrap_or_else(|| l.clone()))
                    .collect(),
            ),
            TealOp::Match(ls) => TealOp::Match(
                ls.iter()
                    .map(|l| label_remap.get(l).cloned().unwrap_or_else(|| l.clone()))
                    .collect(),
            ),
            other => other.clone(),
        }
    };

    // Fast path: single-block callee with no internal branches targeting itself and at most
    // one trailing `RetSub` (or trailing `Err`).
    if callee.blocks.len() == 1 {
        let cb = &callee.blocks[0];
        let has_internal_branch = cb.insts.iter().any(|inst| {
            matches!(
                &inst.op,
                TealOp::Branch(_)
                    | TealOp::BranchZero(_)
                    | TealOp::BranchNonZero(_)
                    | TealOp::Switch(_)
                    | TealOp::Match(_)
            )
        });
        let retsub_count = cb
            .insts
            .iter()
            .filter(|inst| matches!(inst.op, TealOp::RetSub))
            .count();
        let last_real_idx = cb
            .insts
            .iter()
            .rposition(|inst| !matches!(inst.op, TealOp::Comment(_)));

        let ends_in_retsub = last_real_idx
            .is_some_and(|idx| matches!(cb.insts[idx].op, TealOp::RetSub));
        let ends_in_err = last_real_idx
            .is_some_and(|idx| matches!(cb.insts[idx].op, TealOp::Err));

        if !has_internal_branch
            && ((retsub_count == 1 && ends_in_retsub) || (retsub_count == 0 && ends_in_err))
        {
            let mut spliced = arg_pops;
            for (idx, inst) in cb.insts.iter().enumerate() {
                if ends_in_retsub && Some(idx) == last_real_idx {
                    continue;
                }
                spliced.push(TealInst {
                    op: remap_op(&inst.op),
                    span: inst.span.clone().or_else(|| call_span.clone()),
                    comment: inst.comment.clone(),
                });
            }
            if ends_in_err {
                // Callee diverges unconditionally; drop instructions after `CallSub` in `b_idx`.
                caller.blocks[b_idx].insts.truncate(call_idx);
                caller.blocks[b_idx].insts.extend(spliced);
            } else {
                caller.blocks[b_idx]
                    .insts
                    .splice(call_idx..=call_idx, spliced);
            }
            return false;
        }
    }

    // General multi-block path: split caller block at `call_idx`, insert cloned callee blocks
    // (with `RetSub` rewritten to `Branch(cont_lbl)`), followed by the continuation block.
    let cont_label = format!("{}_i{seq}_cont", caller.name);
    let cont_insts = caller.blocks[b_idx].insts.split_off(call_idx + 1);
    // Remove the `CallSub` instruction itself and append argument pops.
    caller.blocks[b_idx].insts.pop();
    caller.blocks[b_idx].insts.extend(arg_pops);

    let mut new_blocks: Vec<TealBlock> = Vec::with_capacity(callee.blocks.len() + 1);
    for cb in &callee.blocks {
        let mut nb = TealBlock::new(label_remap[&cb.label].clone());
        for inst in &cb.insts {
            let op = if matches!(inst.op, TealOp::RetSub) {
                TealOp::Branch(cont_label.clone())
            } else {
                remap_op(&inst.op)
            };
            nb.insts.push(TealInst {
                op,
                span: inst.span.clone().or_else(|| call_span.clone()),
                comment: inst.comment.clone(),
            });
        }
        new_blocks.push(nb);
    }

    new_blocks.push(TealBlock {
        label: cont_label,
        insts: cont_insts,
    });

    caller
        .blocks
        .splice((b_idx + 1)..(b_idx + 1), new_blocks);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    #[test]
    fn inlines_single_use_callee_and_respects_no_inline() {
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushInt(10));
        entry_bb.push(TealOp::CallSub("helper".to_string()));
        entry_bb.push(TealOp::CallSub("pinned".to_string()));
        entry_bb.push(TealOp::RetSub);

        let mut helper_bb = TealBlock::new("helper_bb0");
        helper_bb.push(TealOp::FrameDig(-1));
        helper_bb.push(TealOp::PushInt(5));
        helper_bb.push(TealOp::Add);
        helper_bb.push(TealOp::RetSub);

        let mut pinned_bb = TealBlock::new("pinned_bb0");
        pinned_bb.push(TealOp::FrameDig(-1));
        pinned_bb.push(TealOp::PushInt(2));
        pinned_bb.push(TealOp::Mul);
        pinned_bb.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![
                TealFn {
                    name: "approval".to_string(),
                    args: 0,
                    returns: 1,
                    locals: 0,
                    blocks: vec![entry_bb],
                },
                TealFn {
                    name: "helper".to_string(),
                    args: 1,
                    returns: 1,
                    locals: 0,
                    blocks: vec![helper_bb],
                },
                TealFn {
                    name: "pinned".to_string(),
                    args: 1,
                    returns: 1,
                    locals: 0,
                    blocks: vec![pinned_bb],
                },
            ],
        );
        prog.no_inline_fns.insert("pinned".to_string());

        let count = inline_program(&mut prog);
        assert_eq!(count, 1);
        assert_eq!(prog.functions.len(), 2);
        assert_eq!(prog.functions[0].name, "approval");
        assert_eq!(prog.functions[1].name, "pinned");
    }

    #[test]
    fn does_not_inline_recursive_functions() {
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushInt(5));
        entry_bb.push(TealOp::CallSub("fact".to_string()));
        entry_bb.push(TealOp::RetSub);

        let mut fact_bb = TealBlock::new("fact_bb0");
        fact_bb.push(TealOp::FrameDig(-1));
        fact_bb.push(TealOp::BranchZero("fact_bb1".to_string()));
        fact_bb.push(TealOp::FrameDig(-1));
        fact_bb.push(TealOp::PushInt(1));
        fact_bb.push(TealOp::Sub);
        fact_bb.push(TealOp::CallSub("fact".to_string()));
        fact_bb.push(TealOp::RetSub);

        let mut fact_bb1 = TealBlock::new("fact_bb1");
        fact_bb1.push(TealOp::PushInt(1));
        fact_bb1.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![
                TealFn {
                    name: "approval".to_string(),
                    args: 0,
                    returns: 1,
                    locals: 0,
                    blocks: vec![entry_bb],
                },
                TealFn {
                    name: "fact".to_string(),
                    args: 1,
                    returns: 1,
                    locals: 0,
                    blocks: vec![fact_bb, fact_bb1],
                },
            ],
        );

        assert_eq!(inline_program(&mut prog), 0);
        assert_eq!(prog.functions.len(), 2);
    }
}
