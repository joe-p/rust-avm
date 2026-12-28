//! Pre-allocation TEAL subroutine inliner for `avm-teal-ir`.
//!
//! Operates on virtual-local IR (after `optimize_pre_alloc` and before `stackify_program`)
//! so inlined arguments become fresh virtual locals (`LocalSet`/`LocalGet`) that
//! `stackify_program` immediately folds back onto the evaluation stack.
//!
//! Honors `program.no_inline_fns` (`#[inline(never)]`) and never inlines recursive
//! subroutines or `program.entry`.

use std::collections::{HashMap, HashSet};

use crate::alloc::MAX_LOCAL_SLOTS;
use crate::ir::{TealBlock, TealFn, TealInst, TealOp, TealProgram};

const MAX_INLINE_ROUNDS: usize = 64;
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
            let allow_multi_call_inline = caller_inst_count <= MAX_CALLER_INSTS;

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

                // Single-callsite inlining strictly shrinks bytecode (eliminates proto + callsub
                // + retsub and unlocks cross-boundary folding), so never gate it on MAX_CALLER_INSTS.
                // Ultra-tiny callees (`net_body_bytes <= 3`) with exact-order single-use args
                // are at most the size of a single `callsub` (3 B) at every callsite.
                let always_shrink = info.is_empty_void
                    || info.is_identity
                    || info.is_const_only
                    || calls == 1
                    || (info.exact_order_leading_args && info.net_body_bytes <= 3);
                let multi_call_ok = allow_multi_call_inline
                    && (info.body_bytes <= 10
                        || (calls == 2 && info.body_bytes <= 32)
                        || (calls <= 6 && info.body_bytes <= 18)
                        || (const_args && info.body_bytes <= 48));

                if !(always_shrink || multi_call_ok) {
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
    net_body_bytes: usize,
    exact_order_leading_args: bool,
}

/// Checks if a single-block, branch-free callee's negative argument slots `-A..-1` are each
/// read at most once, never written, and either:
/// - `exact_order_leading`: the first `A` real ops are `FrameDig(-A), ..., FrameDig(-1)` (or `A == 0`)
/// - `in_order`: every arg `-A..-1` is read once in ascending order `-A..-1`.
fn analyze_single_use_params(func: &TealFn, real_ops: &[&TealOp]) -> (bool, bool, usize) {
    let a = usize::from(func.args);
    let single_block_no_branch = func.blocks.len() == 1
        && !real_ops.iter().any(|op| {
            matches!(
                op,
                TealOp::Branch(_)
                    | TealOp::BranchZero(_)
                    | TealOp::BranchNonZero(_)
                    | TealOp::Switch(_)
                    | TealOp::Match(_)
            )
        });
    if !single_block_no_branch {
        return (false, false, 0);
    }
    if a == 0 {
        return (true, true, 0);
    }

    let mut read_counts = vec![0usize; a];
    let mut read_order: Vec<usize> = Vec::with_capacity(a);
    let mut any_param_write = false;
    for op in real_ops {
        match **op {
            TealOp::FrameDig(s) if s < 0 => {
                let idx = (func.args as i8 + s) as usize;
                if idx < a {
                    read_counts[idx] += 1;
                    read_order.push(idx);
                }
            }
            TealOp::FrameBury(s) if s < 0 => {
                any_param_write = true;
            }
            _ => {}
        }
    }

    if any_param_write {
        return (false, false, 0);
    }

    let single_use_dig_bytes = read_counts.iter().filter(|&&c| c == 1).count() * 2;
    let all_read_once = read_counts.iter().all(|&c| c == 1);
    if !all_read_once {
        return (false, false, single_use_dig_bytes);
    }

    let in_order = read_order.iter().enumerate().all(|(pos, &idx)| pos == idx);
    let exact_order_leading = in_order
        && real_ops.len() >= a
        && (0..a).all(|i| {
            let expected = -(func.args as i8) + i as i8;
            matches!(real_ops[i], TealOp::FrameDig(s) if *s == expected)
        });

    (exact_order_leading, in_order, single_use_dig_bytes)
}

fn classify_callee(func: &TealFn) -> CalleeInfo {
    let mut body_bytes = 0usize;
    let mut real_ops: Vec<&TealOp> = Vec::new();
    let mut vreg_sets: HashMap<u32, usize> = HashMap::new();
    let mut vreg_gets: HashMap<u32, usize> = HashMap::new();

    for block in &func.blocks {
        for inst in &block.insts {
            if !matches!(inst.op, TealOp::Comment(_)) {
                body_bytes += inst.op.encoded_len();
                real_ops.push(&inst.op);
                match inst.op {
                    TealOp::LocalSet(v) => *vreg_sets.entry(v).or_insert(0) += 1,
                    TealOp::LocalGet(v) => *vreg_gets.entry(v).or_insert(0) += 1,
                    _ => {}
                }
            }
        }
    }

    let (exact_order_leading_args, _, single_use_dig_bytes) =
        analyze_single_use_params(func, &real_ops);

    // Compute post-argument-elision, post-stackification body size (excluding `retsub`,
    // single-use param `frame_dig -k`, and single-def-single-use virtual local pairs).
    let mut net_body_bytes = 0usize;
    for op in &real_ops {
        match **op {
            TealOp::RetSub => continue,
            TealOp::LocalSet(v) | TealOp::LocalGet(v)
                if vreg_sets.get(&v).copied().unwrap_or(0) == 1
                    && vreg_gets.get(&v).copied().unwrap_or(0) == 1 =>
            {
                continue;
            }
            TealOp::PushBytes(ref b) if b.len() >= 2 => {
                // Multi-byte literals (`>= 2` B, encoded >= 4 B) pool to <= 2 B when repeated.
                net_body_bytes += 2;
            }
            _ => net_body_bytes += op.encoded_len(),
        }
    }
    net_body_bytes = net_body_bytes.saturating_sub(single_use_dig_bytes);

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
        net_body_bytes,
        exact_order_leading_args,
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

/// Post-allocation re-inliner executed after SCCP, ICF, and IPA.
///
/// Uses an exact AVM bytecode-size cost model (accounting for constant pooling of repeated
/// literals and local frame slot budgets) to inline single-callsite and tiny post-SCCP
/// subroutines (`get`, `set`, `push`, `log_return`, `arc4_decode`/`arc4_encode`, etc.)
/// that exceeded pre-SCCP thresholds or became single-use after dead-branch elimination.
pub(crate) fn inline_post_alloc(program: &mut TealProgram) -> usize {
    let mut call_counts: HashMap<String, usize> = HashMap::new();
    let mut call_graph: HashMap<String, HashSet<String>> = HashMap::new();
    let mut byte_lit_counts: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut int_lit_counts: HashMap<u64, usize> = HashMap::new();

    for func in &program.functions {
        let edges = call_graph.entry(func.name.clone()).or_default();
        for block in &func.blocks {
            for inst in &block.insts {
                match &inst.op {
                    TealOp::CallSub(target) => {
                        *call_counts.entry(target.clone()).or_insert(0) += 1;
                        edges.insert(target.clone());
                    }
                    TealOp::PushBytes(b) => {
                        *byte_lit_counts.entry(b.clone()).or_insert(0) += 1;
                    }
                    TealOp::PushInt(v) => {
                        *int_lit_counts.entry(*v).or_insert(0) += 1;
                    }
                    _ => {}
                }
            }
        }
    }

    let recursive_fns = find_recursive_fns(&call_graph);

    struct PostCalleeInfo {
        is_empty_void: bool,
        is_identity: bool,
        is_const_only: bool,
        always_tiny: bool,
        const_top_arg_folds: bool,
        exact_order_leading_args: bool,
        out_of_line_def_bytes: usize,
        inlined_per_call_bytes: usize,
        live_in_locals: Vec<i8>,
    }

    let mut snapshots: HashMap<String, (TealFn, PostCalleeInfo)> = HashMap::new();
    for func in &program.functions {
        if func.name == program.entry
            || program.no_inline_fns.contains(&func.name)
            || recursive_fns.contains(&func.name)
        {
            continue;
        }
        let calls = call_counts.get(&func.name).copied().unwrap_or(0);
        if calls == 0 || !can_safely_inline_post_alloc(func) {
            continue;
        }

        let mut real_ops: Vec<&TealOp> = Vec::new();
        let mut raw_body_bytes = 0usize;
        let mut eff_body_bytes = 0usize;
        let mut retsub_count = 0usize;
        let mut arg_neg1_reads = 0usize;

        for block in &func.blocks {
            for inst in &block.insts {
                if matches!(inst.op, TealOp::Comment(_)) {
                    continue;
                }
                real_ops.push(&inst.op);
                let raw_len = inst.op.encoded_len();
                raw_body_bytes += raw_len;

                let eff_len = match &inst.op {
                    TealOp::PushBytes(b)
                        if b.len() >= 2
                            && (calls >= 2
                                || byte_lit_counts.get(b).copied().unwrap_or(0) >= 2) =>
                    {
                        2
                    }
                    TealOp::PushInt(v)
                        if *v >= 128
                            && (calls >= 2
                                || int_lit_counts.get(v).copied().unwrap_or(0) >= 2) =>
                    {
                        2
                    }
                    _ => raw_len,
                };
                eff_body_bytes += eff_len;

                if matches!(inst.op, TealOp::RetSub) {
                    retsub_count += 1;
                }
                if matches!(inst.op, TealOp::FrameDig(-1)) {
                    arg_neg1_reads += 1;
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
            && real_ops[..real_ops.len() - 1]
                .iter()
                .all(|op| matches!(op, TealOp::PushInt(_) | TealOp::PushBytes(_) | TealOp::BZero));

        let local_init_bytes = if func.locals == 0 {
            0
        } else if func.locals >= 3 {
            3
        } else {
            usize::from(func.locals)
        };
        let out_of_line_def_bytes = 3 + local_init_bytes + raw_body_bytes;

        let single_block_no_branch = func.blocks.len() == 1
            && !real_ops.iter().any(|op| {
                matches!(
                    op,
                    TealOp::Branch(_)
                        | TealOp::BranchZero(_)
                        | TealOp::BranchNonZero(_)
                        | TealOp::Switch(_)
                        | TealOp::Match(_)
                )
            });
        let branch_overhead = if single_block_no_branch {
            0
        } else {
            2 * retsub_count.saturating_sub(1)
        };
        let (exact_order_leading_args, single_use_in_order_args, single_use_dig_bytes) =
            analyze_single_use_params(func, &real_ops);

        // Accurate post-argument-elision per-call cost:
        // - If all `A` args are single-use and appear first in exact order `-A..-1`,
        //   both `frame_bury` and `frame_dig` elide completely (`0 B` arg overhead!).
        // - If a 1-arg callee's first real op reads `frame_dig -1` once, same (-2 B).
        // - If a single-block, 0-local callee reads all `A` args once in ascending order
        //   (interleaved with constants/ops like `bytec; frame_dig -2; concat; frame_dig -1; concat`),
        //   `lstack` replaces `frame_bury`/`frame_dig` with ~1 B per arg (`swap`/`uncover`).
        let top_arg_elides = func.args == 1
            && arg_neg1_reads == 1
            && matches!(real_ops.first(), Some(TealOp::FrameDig(-1)));
        let body_no_retsub = eff_body_bytes.saturating_sub(1);
        let net_body_bytes = body_no_retsub.saturating_sub(single_use_dig_bytes);
        let inlined_per_call_bytes = if exact_order_leading_args {
            net_body_bytes + branch_overhead
        } else if top_arg_elides {
            body_no_retsub.saturating_sub(2) + branch_overhead
        } else if single_use_in_order_args && func.locals == 0 {
            let stack_shuffle = usize::from(func.args);
            net_body_bytes + stack_shuffle + branch_overhead
        } else {
            let arg_shuffle = 2 * usize::from(func.args);
            body_no_retsub + arg_shuffle + branch_overhead
        };
        let always_tiny = exact_order_leading_args && net_body_bytes <= 3;
        let const_top_arg_folds = single_block_no_branch
            && func.locals == 0
            && func.args == 1
            && out_of_line_def_bytes <= 40
            && arg_neg1_reads >= 1
            && real_ops.iter().any(|op| {
                matches!(
                    op,
                    TealOp::Select
                        | TealOp::Extract3
                        | TealOp::Substring3
                        | TealOp::Mul
                        | TealOp::Add
                        | TealOp::Sub
                )
            });

        let live_in = crate::opt::compute_frame_liveness(func);
        let live_in_locals: Vec<i8> = live_in
            .first()
            .map(|set| set.iter().copied().filter(|&s| s >= 0).collect())
            .unwrap_or_default();

        snapshots.insert(
            func.name.clone(),
            (
                func.clone(),
                PostCalleeInfo {
                    is_empty_void,
                    is_identity,
                    is_const_only,
                    always_tiny,
                    const_top_arg_folds,
                    exact_order_leading_args,
                    out_of_line_def_bytes,
                    inlined_per_call_bytes,
                    live_in_locals,
                },
            ),
        );
    }

    if snapshots.is_empty() {
        return 0;
    }

    let mut inlined = 0usize;
    let mut seq = 0usize;

    for caller_idx in 0..program.functions.len() {
        let caller_name = program.functions[caller_idx].name.clone();
        if caller_name != program.entry && call_counts.get(&caller_name).copied().unwrap_or(0) == 0
        {
            continue;
        }

        let mut b_idx = 0;
        while b_idx < program.functions[caller_idx].blocks.len() {
            let mut i_idx = 0;
            while i_idx < program.functions[caller_idx].blocks[b_idx].insts.len() {
                let target = match &program.functions[caller_idx].blocks[b_idx].insts[i_idx].op {
                    TealOp::CallSub(t) => t.clone(),
                    _ => {
                        i_idx += 1;
                        continue;
                    }
                };
                if target == caller_name {
                    i_idx += 1;
                    continue;
                }
                let Some((callee, info)) = snapshots.get(&target) else {
                    i_idx += 1;
                    continue;
                };

                let calls = call_counts.get(&target).copied().unwrap_or(0);
                let out_of_line_total = calls * 3 + info.out_of_line_def_bytes;
                let inlined_total = calls * info.inlined_per_call_bytes;

                let prev_is_const_int = i_idx > 0
                    && program.functions[caller_idx].blocks[b_idx].insts[..i_idx]
                        .iter()
                        .rev()
                        .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
                        .is_some_and(|inst| matches!(inst.op, TealOp::PushInt(_)));

                let should_inline = info.is_empty_void
                    || info.is_identity
                    || info.is_const_only
                    || info.always_tiny
                    || calls == 1
                    || inlined_total <= out_of_line_total
                    || (info.const_top_arg_folds && calls <= 2 && prev_is_const_int);

                if !should_inline {
                    i_idx += 1;
                    continue;
                }

                if info.is_empty_void || info.is_identity {
                    program.functions[caller_idx].blocks[b_idx]
                        .insts
                        .remove(i_idx);
                    inlined += 1;
                    continue;
                }

                let arg_slots_needed = if info.exact_order_leading_args {
                    0
                } else {
                    usize::from(callee.args)
                };
                let needed_slots = usize::from(program.functions[caller_idx].locals)
                    + arg_slots_needed
                    + usize::from(callee.locals);
                if needed_slots > MAX_LOCAL_SLOTS {
                    i_idx += 1;
                    continue;
                }

                seq += 1;
                let split_block = splice_callee_post_alloc(
                    &mut program.functions[caller_idx],
                    b_idx,
                    i_idx,
                    callee,
                    &info.live_in_locals,
                    info.exact_order_leading_args,
                    seq,
                );
                inlined += 1;

                if split_block {
                    break;
                }
            }
            b_idx += 1;
        }
    }

    if inlined > 0 {
        crate::opt::prune_unreachable_functions(program);
    }

    inlined
}

fn can_safely_inline_post_alloc(func: &TealFn) -> bool {
    if func.blocks.is_empty() {
        return false;
    }
    let min_arg_slot = -(func.args as i8);
    let max_local_slot = func.locals as i8;
    for block in &func.blocks {
        for inst in &block.insts {
            match inst.op {
                TealOp::Return
                | TealOp::Proto(_, _)
                | TealOp::LocalGet(_)
                | TealOp::LocalSet(_) => return false,
                TealOp::FrameDig(s) | TealOp::FrameBury(s)
                    if s < min_arg_slot || s >= max_local_slot =>
                {
                    return false;
                }
                _ => {}
            }
        }
    }
    true
}

/// Splices a post-allocation `callee` into `caller` at `(b_idx, call_idx)`, allocating
/// disjoint physical frame slots `arg_base..` for `callee`'s args and locals.
fn splice_callee_post_alloc(
    caller: &mut TealFn,
    b_idx: usize,
    call_idx: usize,
    callee: &TealFn,
    live_in_locals: &[i8],
    exact_order_leading_args: bool,
    seq: usize,
) -> bool {
    let call_span = caller.blocks[b_idx].insts[call_idx].span.clone();
    let arg_base = caller.locals as i8;
    let arg_slots = if exact_order_leading_args {
        0
    } else {
        callee.args as i8
    };
    let local_base = arg_base + arg_slots;
    caller.locals = (local_base + callee.locals as i8) as u8;

    let mut prologue: Vec<TealInst> =
        Vec::with_capacity(usize::from(arg_slots as u8) + live_in_locals.len() * 2);
    // Pop stack arguments in reverse order (top of stack is arg `A-1`, deepest is arg `0`).
    if !exact_order_leading_args {
        for arg_i in (0..callee.args).rev() {
            prologue.push(TealInst {
                op: TealOp::FrameBury(arg_base + arg_i as i8),
                span: call_span.clone(),
                comment: None,
            });
        }
    }
    // Zero-initialize any callee local slot that was live-in at callee entry (loop-safe).
    for &s in live_in_locals {
        prologue.push(TealInst {
            op: TealOp::PushInt(0),
            span: call_span.clone(),
            comment: None,
        });
        prologue.push(TealInst {
            op: TealOp::FrameBury(local_base + s),
            span: call_span.clone(),
            comment: None,
        });
    }

    let existing_labels: HashSet<&str> = caller.blocks.iter().map(|b| b.label.as_str()).collect();
    let mut salt = seq;
    let prefix = loop {
        let cand = format!("{}_pi{salt}", caller.name);
        let cont = format!("{cand}_cont");
        let collides = existing_labels.contains(cont.as_str())
            || callee
                .blocks
                .iter()
                .any(|b| existing_labels.contains(format!("{cand}_{}", b.label).as_str()));
        if !collides {
            break cand;
        }
        salt += 1;
    };

    let label_remap: HashMap<String, String> = callee
        .blocks
        .iter()
        .map(|b| (b.label.clone(), format!("{prefix}_{}", b.label)))
        .collect();

    let remap_op = |op: &TealOp| -> TealOp {
        match op {
            TealOp::FrameDig(s) if *s < 0 => {
                let idx = callee.args as i8 + *s;
                TealOp::FrameDig(arg_base + idx)
            }
            TealOp::FrameBury(s) if *s < 0 => {
                let idx = callee.args as i8 + *s;
                TealOp::FrameBury(arg_base + idx)
            }
            TealOp::FrameDig(s) => TealOp::FrameDig(local_base + *s),
            TealOp::FrameBury(s) => TealOp::FrameBury(local_base + *s),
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

    // Fast path: single-block callee with no internal branches and single trailing `RetSub`/`Err`.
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
        let ends_in_retsub =
            last_real_idx.is_some_and(|idx| matches!(cb.insts[idx].op, TealOp::RetSub));
        let ends_in_err = last_real_idx.is_some_and(|idx| matches!(cb.insts[idx].op, TealOp::Err));

        if !has_internal_branch
            && ((retsub_count == 1 && ends_in_retsub) || (retsub_count == 0 && ends_in_err))
        {
            let mut spliced = prologue;
            let mut leading_to_skip = if exact_order_leading_args {
                usize::from(callee.args)
            } else {
                0
            };
            for (idx, inst) in cb.insts.iter().enumerate() {
                if ends_in_retsub && Some(idx) == last_real_idx {
                    continue;
                }
                if leading_to_skip > 0 && !matches!(inst.op, TealOp::Comment(_)) {
                    leading_to_skip -= 1;
                    continue;
                }
                spliced.push(TealInst {
                    op: remap_op(&inst.op),
                    span: inst.span.clone().or_else(|| call_span.clone()),
                    comment: inst.comment.clone(),
                });
            }
            if ends_in_err {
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

    // General multi-block path.
    let cont_label = format!("{prefix}_cont");
    let cont_insts = caller.blocks[b_idx].insts.split_off(call_idx + 1);
    caller.blocks[b_idx].insts.pop();
    caller.blocks[b_idx].insts.extend(prologue);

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

    #[test]
    fn post_alloc_inlines_single_callsite_with_locals_and_loop_safe_zero_init() {
        // Callee reads local 0 before writing it (relying on zero init!) and is called once.
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::Txn("Round".to_string()));
        entry_bb.push(TealOp::CallSub("helper".to_string()));
        entry_bb.push(TealOp::RetSub);

        let mut helper_bb = TealBlock::new("helper_bb0");
        helper_bb.push(TealOp::FrameDig(-1));
        helper_bb.push(TealOp::FrameDig(0)); // live-in local 0 (zero-initialized)
        helper_bb.push(TealOp::Add);
        helper_bb.push(TealOp::Log);
        helper_bb.push(TealOp::PushInt(1));
        helper_bb.push(TealOp::RetSub);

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
                    locals: 1,
                    blocks: vec![helper_bb],
                },
            ],
        );

        let count = inline_post_alloc(&mut prog);
        assert_eq!(count, 1);
        assert_eq!(prog.functions.len(), 1);
        // After post-alloc optimization, `0 + round` folds to `round` and locals compact to 0!
        crate::opt::optimize_program(&mut prog);
        assert_eq!(prog.functions[0].locals, 0);
    }

    #[test]
    fn inlines_ultra_tiny_exact_order_callee_across_many_callsites_and_respects_no_inline() {
        let mut entry_bb = TealBlock::new("approval_bb0");
        for _ in 0..7 {
            entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
            entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
            entry_bb.push(TealOp::CallSub("tiny_concat".to_string()));
            entry_bb.push(TealOp::Log);
        }
        entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        entry_bb.push(TealOp::CallSub("pinned_concat".to_string()));
        entry_bb.push(TealOp::Log);
        entry_bb.push(TealOp::PushInt(1));
        entry_bb.push(TealOp::RetSub);

        let make_concat = |name: &str| {
            let mut bb = TealBlock::new(format!("{name}_bb0"));
            bb.push(TealOp::FrameDig(-2));
            bb.push(TealOp::FrameDig(-1));
            bb.push(TealOp::Concat);
            bb.push(TealOp::RetSub);
            TealFn {
                name: name.to_string(),
                args: 2,
                returns: 1,
                locals: 0,
                blocks: vec![bb],
            }
        };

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
                make_concat("tiny_concat"),
                make_concat("pinned_concat"),
            ],
        );
        prog.no_inline_fns.insert("pinned_concat".to_string());

        let inlined = inline_post_alloc(&mut prog);
        assert_eq!(inlined, 7);
        assert_eq!(prog.functions.len(), 2);
        assert_eq!(prog.functions[1].name, "pinned_concat");
        // Exact-order leading arg elision should allocate 0 extra locals in caller!
        assert_eq!(prog.functions[0].locals, 0);
    }
}
