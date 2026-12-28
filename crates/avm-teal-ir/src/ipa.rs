//! Interprocedural analysis & transformations (IPCP and DAE) for `avm-teal-ir`.
//!
//! - **IPCP (Interprocedural Constant Propagation):** When every reachable callsite to a
//!   non-entry, non-`no_inline` subroutine passes the exact same constant (`PushInt` or
//!   `PushBytes` <= 64 B) for a read-only argument slot `-k`, materializes that constant
//!   directly inside the callee (replacing `FrameDig(-k)`).
//! - **DAE (Dead Argument Elimination):** Drops argument slots that are never read or
//!   written inside a callee from `callee.args`, remaps surviving negative argument slots,
//!   and removes the dead argument push at every callsite (via direct in-place deletion
//!   when the push is provably isolated on the evaluation stack, or via `pop`/`swap; pop`/
//!   `uncover d; pop` only when net bytecode size does not increase).

use std::collections::{HashMap, HashSet};

use crate::ir::{StackEffect, TealBlock, TealInst, TealOp, TealProgram};
use crate::sccp::{CallsiteArgVal, ConstVal, IpceContext, analyze_callsite_args};

/// Runs IPCP, DAE, and DRE on `program`. Returns `true` if any function was modified.
pub fn run_ipa(program: &mut TealProgram) -> bool {
    let mut changed = false;
    changed |= run_ipcp(program);
    changed |= run_dae(program);
    changed |= run_dre(program);
    changed
}

/// Propagates invariant constant arguments into callees.
fn run_ipcp(program: &mut TealProgram) -> bool {
    if program.functions.len() < 2 {
        return false;
    }

    // Collect SCCP-derived invariant argument values at every reachable callsite.
    let mut per_callee_args: HashMap<String, Vec<Vec<Option<CallsiteArgVal>>>> = HashMap::new();
    {
        let ipce = IpceContext::from_program(program);
        for func in &program.functions {
            for cs in analyze_callsite_args(func, &ipce) {
                per_callee_args.entry(cs.target).or_default().push(cs.args);
            }
        }
    }

    let mut changed = false;

    for func in &mut program.functions {
        if func.name == program.entry
            || func.args == 0
            || program.no_inline_fns.contains(&func.name)
        {
            continue;
        }
        let Some(callsites) = per_callee_args.get(&func.name) else {
            continue;
        };
        if callsites.is_empty() {
            continue;
        }

        // Check which argument slots are written (`FrameBury`) or read (`FrameDig`).
        let mut written_slots: HashSet<i8> = HashSet::new();
        let mut read_slots: HashSet<i8> = HashSet::new();
        for block in &func.blocks {
            for inst in &block.insts {
                match inst.op {
                    TealOp::FrameBury(s) if s < 0 => {
                        written_slots.insert(s);
                    }
                    TealOp::FrameDig(s) if s < 0 => {
                        read_slots.insert(s);
                    }
                    _ => {}
                }
            }
        }

        let num_args = usize::from(func.args);
        let mut slot_consts: HashMap<i8, CallsiteArgVal> = HashMap::new();

        for arg_k in 0..num_args {
            let slot = -(func.args as i8) + (arg_k as i8);
            if written_slots.contains(&slot) || !read_slots.contains(&slot) {
                continue;
            }
            let first = match callsites[0].get(arg_k).and_then(|o| o.as_ref()) {
                Some(c) => c,
                None => continue,
            };
            if matches!(first, CallsiteArgVal::Const(ConstVal::Bytes(b)) if b.len() > 64) {
                continue;
            }
            let all_same = callsites[1..]
                .iter()
                .all(|cs| cs.get(arg_k).and_then(|o| o.as_ref()) == Some(first));
            if all_same {
                slot_consts.insert(slot, first.clone());
            }
        }

        if slot_consts.is_empty() {
            continue;
        }

        for block in &mut func.blocks {
            for inst in &mut block.insts {
                if let TealOp::FrameDig(s) = inst.op
                    && let Some(c) = slot_consts.get(&s)
                {
                    inst.op = c.to_push_op();
                    changed = true;
                }
            }
        }
    }

    changed
}

/// Drops unused argument slots from non-entry, non-`no_inline` subroutines and updates
/// every callsite.
fn run_dae(program: &mut TealProgram) -> bool {
    let mut any_changed = false;

    loop {
        let mut step_changed = false;
        let callee_sigs: HashMap<String, (u8, u8)> = program
            .functions
            .iter()
            .map(|f| (f.name.clone(), (f.args, f.returns)))
            .collect();

        for callee_idx in 0..program.functions.len() {
            let callee_name = program.functions[callee_idx].name.clone();
            let num_args = program.functions[callee_idx].args;
            if callee_name == program.entry
                || num_args == 0
                || program.no_inline_fns.contains(&callee_name)
            {
                continue;
            }

            // Find argument slots that are neither read nor written inside `callee`.
            let mut used_arg_slots: HashSet<i8> = HashSet::new();
            for block in &program.functions[callee_idx].blocks {
                for inst in &block.insts {
                    match inst.op {
                        TealOp::FrameDig(s) | TealOp::FrameBury(s) if s < 0 => {
                            used_arg_slots.insert(s);
                        }
                        _ => {}
                    }
                }
            }

            let mut dead_args: Vec<usize> = Vec::new();
            for arg_k in 0..usize::from(num_args) {
                let slot = -(num_args as i8) + (arg_k as i8);
                if !used_arg_slots.contains(&slot) {
                    dead_args.push(arg_k);
                }
            }
            if dead_args.is_empty() {
                continue;
            }

            // Collect all callsites `(caller_idx, block_idx, inst_idx)` to `callee_name`.
            let mut callsites: Vec<(usize, usize, usize)> = Vec::new();
            for (ci, func) in program.functions.iter().enumerate() {
                for (bi, block) in func.blocks.iter().enumerate() {
                    for (ii, inst) in block.insts.iter().enumerate() {
                        if matches!(&inst.op, TealOp::CallSub(t) if t == &callee_name) {
                            callsites.push((ci, bi, ii));
                        }
                    }
                }
            }
            if callsites.is_empty() {
                continue;
            }

            // Query SCCP callsite argument constants so dead constant-valued args (e.g.,
            // after IPCP on stackified `dup2`/`dig` constants) are recognized as profitable
            // to pop (DPE + peepholes then delete the original pushes & `dup2`).
            let mut cs_const_args: HashMap<(usize, usize, usize), Vec<Option<CallsiteArgVal>>> =
                HashMap::new();
            {
                let ipce = IpceContext::from_program(program);
                for (ci, func) in program.functions.iter().enumerate() {
                    for cs in analyze_callsite_args(func, &ipce) {
                        if cs.target == callee_name {
                            cs_const_args.insert((ci, cs.block_idx, cs.inst_idx), cs.args);
                        }
                    }
                }
            }

            // Analyze each callsite's isolated pure-push producers for the `num_args` arguments.
            let mut site_producers: Vec<Vec<Option<usize>>> = Vec::with_capacity(callsites.len());
            for &(ci, bi, ii) in &callsites {
                site_producers.push(find_callsite_arg_producers(
                    &program.functions[ci].blocks[bi],
                    ii,
                    usize::from(num_args),
                    &callee_sigs,
                ));
            }

            // Decide which dead args are profitable (non-bloating) to drop across all callsites.
            let mut drop_set: HashSet<usize> = HashSet::new();
            for &arg_k in &dead_args {
                let mut direct_savings: usize = 0;
                let mut fallback_cost: usize = 0;
                let mut pop_d0_count: usize = 0;
                let mut all_const_or_direct = true;
                for (s_idx, &(ci, bi, ii)) in callsites.iter().enumerate() {
                    if let Some(prod_idx) = site_producers[s_idx][arg_k] {
                        direct_savings += program.functions[ci].blocks[bi].insts[prod_idx]
                            .op
                            .encoded_len();
                    } else {
                        let is_const_arg = cs_const_args
                            .get(&(ci, bi, ii))
                            .and_then(|v| v.get(arg_k))
                            .is_some_and(Option::is_some);
                        if !is_const_arg {
                            all_const_or_direct = false;
                        }
                        let depth_from_top = usize::from(num_args) - 1 - arg_k;
                        match depth_from_top {
                            0 => {
                                fallback_cost += 1;
                                pop_d0_count += 1;
                            }
                            1 => fallback_cost += 2,
                            _ => fallback_cost += 3,
                        }
                    }
                }
                if all_const_or_direct || fallback_cost <= direct_savings + pop_d0_count {
                    drop_set.insert(arg_k);
                }
            }

            if drop_set.is_empty() {
                continue;
            }

            // Rewrite all callsites in descending `(caller_idx, block_idx, inst_idx)` order so
            // multiple calls to `callee_name` in the same block never invalidate earlier indices!
            let mut site_order: Vec<usize> = (0..callsites.len()).collect();
            site_order.sort_by(|&a, &b| callsites[b].cmp(&callsites[a]));

            for s_idx in site_order {
                let (ci, bi, call_ii) = callsites[s_idx];
                let producers = &site_producers[s_idx];
                let block = &mut program.functions[ci].blocks[bi];
                let call_span = block.insts[call_ii].span.clone();

                // Partition dropped args into direct-deleted pure pushes vs. stack-popped args.
                let mut direct_del_indices: Vec<usize> = Vec::new();
                let mut remaining_after_direct: Vec<(usize, bool)> = Vec::new(); // (arg_k, is_dropped)
                for (arg_k, &prod_opt) in producers.iter().enumerate().take(usize::from(num_args)) {
                    if drop_set.contains(&arg_k) {
                        if let Some(prod_idx) = prod_opt {
                            direct_del_indices.push(prod_idx);
                        } else {
                            remaining_after_direct.push((arg_k, true));
                        }
                    } else {
                        remaining_after_direct.push((arg_k, false));
                    }
                }

                // Build minimal `Pop` / `Swap; Pop` / `Uncover(d); Pop` sequence for any
                // dropped args that couldn't be direct-deleted, dropping from top down.
                let mut cleanup_ops: Vec<TealOp> = Vec::new();
                let mut sim = remaining_after_direct;
                while let Some(pos) = sim.iter().rposition(|&(_, dropped)| dropped) {
                    let depth = sim.len() - 1 - pos;
                    match depth {
                        0 => cleanup_ops.push(TealOp::Pop),
                        1 => {
                            cleanup_ops.push(TealOp::Swap);
                            cleanup_ops.push(TealOp::Pop);
                        }
                        d => {
                            cleanup_ops.push(TealOp::Uncover(d as u8));
                            cleanup_ops.push(TealOp::Pop);
                        }
                    }
                    sim.remove(pos);
                }

                // Insert cleanup ops right before `call_ii` FIRST (since all `prod_idx < call_ii`).
                if !cleanup_ops.is_empty() {
                    let cleanup_insts = cleanup_ops.into_iter().map(|op| TealInst {
                        op,
                        span: call_span.clone(),
                        comment: None,
                    });
                    block.insts.splice(call_ii..call_ii, cleanup_insts);
                }

                // Delete direct-deleted producer instructions in descending order.
                direct_del_indices.sort_unstable_by(|a, b| b.cmp(a));
                for prod_idx in direct_del_indices {
                    block.insts.remove(prod_idx);
                }
            }

            // Update `callee.args` and remap surviving negative argument slots in `callee`.
            let keep_indices: Vec<usize> = (0..usize::from(num_args))
                .filter(|k| !drop_set.contains(k))
                .collect();
            let new_args = keep_indices.len() as u8;
            let mut slot_remap: HashMap<i8, i8> = HashMap::new();
            for (new_k, &old_k) in keep_indices.iter().enumerate() {
                let old_slot = -(num_args as i8) + (old_k as i8);
                let new_slot = -(new_args as i8) + (new_k as i8);
                slot_remap.insert(old_slot, new_slot);
            }

            let callee = &mut program.functions[callee_idx];
            callee.args = new_args;
            for block in &mut callee.blocks {
                for inst in &mut block.insts {
                    match &mut inst.op {
                        TealOp::FrameDig(s) | TealOp::FrameBury(s) if *s < 0 => {
                            *s = slot_remap[s];
                        }
                        _ => {}
                    }
                }
            }

            step_changed = true;
            any_changed = true;
            break;
        }

        if !step_changed {
            break;
        }
    }

    any_changed
}

/// Dead Return Elimination (DRE): if every callsite of a non-entry, non-`no_inline`
/// subroutine immediately pops its top `k` return values (`1 <= k <= callee.returns`),
/// drops those `k` returns from `callee.returns`, inserts `k` `Pop`s before each `RetSub`
/// inside `callee` (allowing SCCP/DPE to delete the dead computations inside `callee`),
/// and removes the `k` trailing `Pop`s from every callsite.
fn run_dre(program: &mut TealProgram) -> bool {
    let mut any_changed = false;

    loop {
        let mut step_changed = false;

        for callee_idx in 0..program.functions.len() {
            let callee_name = program.functions[callee_idx].name.clone();
            let num_returns = usize::from(program.functions[callee_idx].returns);
            if callee_name == program.entry
                || num_returns == 0
                || program.no_inline_fns.contains(&callee_name)
            {
                continue;
            }

            let mut callsites: Vec<(usize, usize, usize)> = Vec::new();
            for (ci, func) in program.functions.iter().enumerate() {
                for (bi, block) in func.blocks.iter().enumerate() {
                    for (ii, inst) in block.insts.iter().enumerate() {
                        if matches!(&inst.op, TealOp::CallSub(t) if t == &callee_name) {
                            callsites.push((ci, bi, ii));
                        }
                    }
                }
            }
            if callsites.is_empty() {
                continue;
            }

            let mut min_popped = num_returns;
            for &(ci, bi, call_ii) in &callsites {
                let insts = &program.functions[ci].blocks[bi].insts;
                let mut popped = 0usize;
                for inst in &insts[call_ii + 1..] {
                    match inst.op {
                        TealOp::Comment(_) => continue,
                        TealOp::Pop => {
                            popped += 1;
                            if popped >= min_popped {
                                break;
                            }
                        }
                        TealOp::PopN(n) => {
                            popped += usize::from(n);
                            if popped >= min_popped {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
                min_popped = min_popped.min(popped);
                if min_popped == 0 {
                    break;
                }
            }

            if min_popped == 0 {
                continue;
            }

            // Delete `min_popped` trailing pops after every callsite in descending order.
            callsites.sort_unstable_by(|a, b| b.cmp(a));
            for &(ci, bi, call_ii) in &callsites {
                let insts = &mut program.functions[ci].blocks[bi].insts;
                let mut remaining = min_popped;
                let mut pos = call_ii + 1;
                while remaining > 0 && pos < insts.len() {
                    match insts[pos].op {
                        TealOp::Comment(_) => {
                            pos += 1;
                        }
                        TealOp::Pop => {
                            insts.remove(pos);
                            remaining -= 1;
                        }
                        TealOp::PopN(n) => {
                            let nu = usize::from(n);
                            if nu <= remaining {
                                insts.remove(pos);
                                remaining -= nu;
                            } else {
                                let left = (nu - remaining) as u8;
                                insts[pos].op = if left == 1 {
                                    TealOp::Pop
                                } else {
                                    TealOp::PopN(left)
                                };
                                remaining = 0;
                            }
                        }
                        _ => break,
                    }
                }
            }

            // Update `callee.returns` and insert `min_popped` `Pop`s before every `RetSub`.
            let callee = &mut program.functions[callee_idx];
            callee.returns -= min_popped as u8;
            for block in &mut callee.blocks {
                let retsub_indices: Vec<usize> = block
                    .insts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, inst)| matches!(inst.op, TealOp::RetSub).then_some(i))
                    .collect();
                for ret_idx in retsub_indices.into_iter().rev() {
                    let span = block.insts[ret_idx].span.clone();
                    let pops = (0..min_popped).map(|_| TealInst {
                        op: TealOp::Pop,
                        span: span.clone(),
                        comment: None,
                    });
                    block.insts.splice(ret_idx..ret_idx, pops);
                }
            }

            step_changed = true;
            any_changed = true;
            break;
        }

        if !step_changed {
            break;
        }
    }

    any_changed
}

/// Traces the straight-line stack segment ending at `call_idx` and returns, for each of
/// the `num_args` arguments (bottom-to-top, `0..num_args`), `Some(prod_idx)` if and only if
/// that argument was produced by a pure 0-in 1-out push at `prod_idx` and NO instruction
/// strictly between `prod_idx` and `call_idx` touched or indexed at or below that stack slot.
fn find_callsite_arg_producers(
    block: &TealBlock,
    call_idx: usize,
    num_args: usize,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> Vec<Option<usize>> {
    let mut sym_stack: Vec<Option<usize>> = Vec::new();

    for (i, inst) in block.insts[..call_idx].iter().enumerate() {
        if matches!(inst.op, TealOp::Comment(_)) {
            continue;
        }
        match inst.op.stack_effect(|lbl| callee_sigs.get(lbl).copied()) {
            StackEffect::ControlFlow => {
                sym_stack.clear();
            }
            StackEffect::Normal {
                min_depth,
                pops,
                pushes,
            } => {
                if min_depth > sym_stack.len() {
                    sym_stack.fill(None);
                    let drop = pops.min(sym_stack.len());
                    sym_stack.truncate(sym_stack.len() - drop);
                } else {
                    let lowest_touched = sym_stack.len() - min_depth;
                    sym_stack[lowest_touched..].fill(None);
                    sym_stack.truncate(sym_stack.len() - pops);
                }

                if inst.op.is_pure_push() || matches!(inst.op, TealOp::Dig(_)) {
                    sym_stack.push(Some(i));
                } else if matches!(inst.op, TealOp::Dup) {
                    sym_stack.push(None);
                    sym_stack.push(Some(i));
                } else {
                    for _ in 0..pushes {
                        sym_stack.push(None);
                    }
                }
            }
        }
    }

    let mut result = vec![None; num_args];
    for (k, slot) in result.iter_mut().enumerate() {
        let depth_from_top = num_args - 1 - k;
        if sym_stack.len() > depth_from_top {
            *slot = sym_stack[sym_stack.len() - 1 - depth_from_top];
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{TealBlock, TealFn};
    use crate::opt::optimize_program;

    #[test]
    fn ipcp_and_dae_propagate_constant_keys_and_drop_dead_args() {
        // Caller initializes 2 constant keys in frame slots 0 and 1, then calls `helper`
        // twice with those same constant keys and varying runtime arg `Txn("NumAppArgs")`.
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushBytes(b"key_a".to_vec()));
        entry_bb.push(TealOp::FrameBury(0));
        entry_bb.push(TealOp::PushBytes(b"key_b".to_vec()));
        entry_bb.push(TealOp::FrameBury(1));
        // Call 1
        entry_bb.push(TealOp::FrameDig(0));
        entry_bb.push(TealOp::FrameDig(1));
        entry_bb.push(TealOp::Txn("NumAppArgs".to_string()));
        entry_bb.push(TealOp::CallSub("store_both".to_string()));
        // Call 2 & Call 3 (different runtime args so `store_both` stays out-of-line)
        entry_bb.push(TealOp::FrameDig(0));
        entry_bb.push(TealOp::FrameDig(1));
        entry_bb.push(TealOp::Global("Round".to_string()));
        entry_bb.push(TealOp::CallSub("store_both".to_string()));
        entry_bb.push(TealOp::FrameDig(0));
        entry_bb.push(TealOp::FrameDig(1));
        entry_bb.push(TealOp::Txn("Fee".to_string()));
        entry_bb.push(TealOp::CallSub("store_both".to_string()));
        entry_bb.push(TealOp::PushInt(1));
        entry_bb.push(TealOp::RetSub);

        let mut helper_bb = TealBlock::new("store_both_bb0");
        helper_bb.push(TealOp::FrameDig(-3));
        helper_bb.push(TealOp::FrameDig(-1));
        helper_bb.push(TealOp::AppGlobalPut);
        helper_bb.push(TealOp::FrameDig(-2));
        helper_bb.push(TealOp::FrameDig(-1));
        helper_bb.push(TealOp::PushInt(1));
        helper_bb.push(TealOp::Add);
        helper_bb.push(TealOp::AppGlobalPut);
        helper_bb.push(TealOp::FrameDig(-2));
        helper_bb.push(TealOp::AppGlobalGet);
        helper_bb.push(TealOp::Itob);
        helper_bb.push(TealOp::Log);
        helper_bb.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![
                TealFn {
                    name: "approval".to_string(),
                    args: 0,
                    returns: 1,
                    locals: 2,
                    blocks: vec![entry_bb],
                },
                TealFn {
                    name: "store_both".to_string(),
                    args: 3,
                    returns: 0,
                    locals: 0,
                    blocks: vec![helper_bb],
                },
            ],
        );

        optimize_program(&mut prog);

        let helper = prog
            .functions
            .iter()
            .find(|f| f.name == "store_both")
            .expect("store_both should remain out-of-line");
        assert_eq!(
            helper.args, 1,
            "both constant keys should be propagated & dropped from proto"
        );
        assert_eq!(
            prog.functions[0].locals, 0,
            "caller frame slots 0 and 1 should be dead and compacted away"
        );
    }

    #[test]
    fn dre_drops_unused_returns_and_respects_no_inline() {
        let make_validator = |name: &str| {
            let mut bb = TealBlock::new(format!("{name}_bb0"));
            bb.push(TealOp::FrameDig(-1));
            bb.push(TealOp::Len);
            bb.push(TealOp::PushInt(16));
            bb.push(TealOp::Eq);
            bb.push(TealOp::Assert);
            bb.push(TealOp::FrameDig(-1));
            bb.push(TealOp::PushInt(0));
            bb.push(TealOp::ExtractUint64);
            bb.push(TealOp::FrameDig(-1));
            bb.push(TealOp::PushInt(8));
            bb.push(TealOp::ExtractUint64);
            bb.push(TealOp::RetSub);
            TealFn {
                name: name.to_string(),
                args: 1,
                returns: 2,
                locals: 0,
                blocks: vec![bb],
            }
        };

        let mut entry_bb = TealBlock::new("approval_bb0");
        // Call `val` 4 times (all returns popped) so it remains shared out-of-line after DRE.
        for idx in 1..=4 {
            entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), idx));
            entry_bb.push(TealOp::CallSub("val".to_string()));
            entry_bb.push(TealOp::Pop);
            entry_bb.push(TealOp::Pop);
        }
        // Call to `pinned_val` (`#[inline(never)]`) must keep `returns == 2`.
        entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 5));
        entry_bb.push(TealOp::CallSub("pinned_val".to_string()));
        entry_bb.push(TealOp::Pop);
        entry_bb.push(TealOp::Pop);
        entry_bb.push(TealOp::PushInt(1));
        entry_bb.push(TealOp::RetSub);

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
                make_validator("val"),
                make_validator("pinned_val"),
            ],
        );
        prog.no_inline_fns.insert("pinned_val".to_string());

        assert!(run_dre(&mut prog));
        let val_after_dre = prog.functions.iter().find(|f| f.name == "val").unwrap();
        assert_eq!(val_after_dre.returns, 0, "DRE should drop both dead returns");

        optimize_program(&mut prog);

        // Inside `val` (still shared across 4 callsites), both dead `extract_uint64` ops are gone!
        if let Some(val_fn) = prog.functions.iter().find(|f| f.name == "val") {
            assert_eq!(val_fn.returns, 0);
            assert!(
                !val_fn.blocks[0]
                    .insts
                    .iter()
                    .any(|i| matches!(i.op, TealOp::ExtractUint64)),
                "dead extract_uint64 ops inside `val` should be eliminated after DRE"
            );
        }

        let pinned_fn = prog
            .functions
            .iter()
            .find(|f| f.name == "pinned_val")
            .unwrap();
        assert_eq!(
            pinned_fn.returns, 2,
            "pinned `#[inline(never)]` function must keep its signature"
        );
    }
}
