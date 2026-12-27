//! CFG liveness-based frame slot allocator for `avm-teal-ir`.
//!
//! Lowers virtual locals (`LocalGet(v)` / `LocalSet(v)`) into physical AVM stack frame
//! slots (`FrameDig(0..127)` / `FrameBury(0..127)`), reusing slots for non-overlapping
//! live ranges across branches and loops, coalescing non-interfering copies, and failing
//! cleanly if simultaneously live locals exceed [`MAX_LOCAL_SLOTS`] (127).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use crate::cfg;
use crate::ir::{TealFn, TealOp, TealProgram};

/// Maximum number of local frame slots (`0..127`) addressable via AVM `frame_dig`/`frame_bury`.
pub const MAX_LOCAL_SLOTS: usize = 127;

/// Error returned when a function requires more simultaneously live frame slots than AVM supports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameAllocError {
    pub fn_name: String,
    pub required: usize,
    pub max: usize,
}

impl fmt::Display for FrameAllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "AVM function `{}` requires at least {} simultaneously live local frame slots (maximum is {})",
            self.fn_name, self.required, self.max
        )
    }
}

impl std::error::Error for FrameAllocError {}

/// Allocates physical frame slots for every function in `program`.
pub fn allocate_frames(program: &mut TealProgram) -> Result<(), FrameAllocError> {
    for func in &mut program.functions {
        allocate_fn_frames(func)?;
    }
    Ok(())
}

/// Allocates physical frame slots for a single [`TealFn`].
pub fn allocate_fn_frames(func: &mut TealFn) -> Result<(), FrameAllocError> {
    if func.blocks.is_empty() {
        func.locals = 0;
        return Ok(());
    }

    // 1. Prune basic blocks unreachable from block 0 so dead blocks never consume slots
    //    or leave unlowered virtual locals behind.
    cfg::prune_unreachable_blocks(func);

    // 2. Collect all virtual locals in deterministic first-appearance order.
    let mut appearance_order: Vec<u32> = Vec::new();
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    for block in &func.blocks {
        for inst in &block.insts {
            match inst.op {
                TealOp::LocalGet(v) | TealOp::LocalSet(v) => {
                    if seen.insert(v) {
                        appearance_order.push(v);
                    }
                }
                _ => {}
            }
        }
    }

    if appearance_order.is_empty() {
        func.locals = 0;
        return Ok(());
    }

    // 3. Exact backward dataflow fixed-point liveness analysis (handles loops/back-edges
    //    and mid-block conditional branches accurately).
    let n_blocks = func.blocks.len();
    let label_to_idx: HashMap<&str, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let mut live_in: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); n_blocks];

    loop {
        let mut changed = false;
        for b in (0..n_blocks).rev() {
            let new_in = eval_vreg_liveness_backwards(func, b, &label_to_idx, &live_in);
            if new_in != live_in[b] {
                live_in[b] = new_in;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // 4. Build exact instruction-level interference graph and collect move-coalesce hints.
    let mut adj: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &v in &appearance_order {
        adj.insert(v, BTreeSet::new());
    }

    let mut copy_pairs: Vec<(u32, u32)> = Vec::new();

    for (b_idx, block) in func.blocks.iter().enumerate() {
        // Collect direct `LocalGet(u); LocalSet(v)` copy hints.
        for pair in block.insts.windows(2) {
            if let (TealOp::LocalGet(u), TealOp::LocalSet(v)) = (&pair[0].op, &pair[1].op)
                && u != v
            {
                copy_pairs.push((*u, *v));
            }
        }

        let last_real = block
            .insts
            .iter()
            .rev()
            .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
            .map(|inst| &inst.op);
        let falls_through = !matches!(last_real, Some(op) if op.is_unconditional_terminator());

        let mut live = if falls_through && b_idx + 1 < n_blocks {
            live_in[b_idx + 1].clone()
        } else {
            BTreeSet::new()
        };
        add_clique(&mut adj, &live);

        for inst in block.insts.iter().rev() {
            match &inst.op {
                TealOp::Branch(lbl) => {
                    live = label_to_idx
                        .get(lbl.as_str())
                        .map(|&t| live_in[t].clone())
                        .unwrap_or_default();
                    add_clique(&mut adj, &live);
                }
                TealOp::RetSub | TealOp::Return | TealOp::Err => {
                    live.clear();
                }
                TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                        live.extend(live_in[t].iter().copied());
                        add_clique(&mut adj, &live);
                    }
                }
                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
                    for lbl in lbls {
                        if let Some(&t) = label_to_idx.get(lbl.as_str()) {
                            live.extend(live_in[t].iter().copied());
                        }
                    }
                    add_clique(&mut adj, &live);
                }
                TealOp::LocalSet(d) => {
                    // `d` overwrites its slot, so it interferes with every other live variable
                    // at this point (even if `d` is never read afterwards).
                    for &u in &live {
                        if u != *d {
                            adj.get_mut(d).unwrap().insert(u);
                            adj.get_mut(&u).unwrap().insert(*d);
                        }
                    }
                    live.remove(d);
                }
                TealOp::LocalGet(u) => {
                    for &w in &live {
                        if w != *u {
                            adj.get_mut(u).unwrap().insert(w);
                            adj.get_mut(&w).unwrap().insert(*u);
                        }
                    }
                    live.insert(*u);
                }
                _ => {}
            }
        }
    }

    // 7. Conservative copy coalescing: merge non-interfering `(u, v)` copy pairs when the
    //    merged node stays safely below `MAX_LOCAL_SLOTS` degree.
    let mut parent: HashMap<u32, u32> = appearance_order.iter().map(|&v| (v, v)).collect();

    for (u, v) in copy_pairs {
        let ru = uf_find(&mut parent, u);
        let rv = uf_find(&mut parent, v);
        if ru == rv {
            continue;
        }
        if adj[&ru].contains(&rv) {
            continue;
        }
        // Check combined neighborhood size before merging.
        let combined_deg = adj[&ru].union(&adj[&rv]).count();
        if combined_deg >= MAX_LOCAL_SLOTS {
            continue;
        }
        // Merge `rv` into `ru` (prefer the one appearing earlier for tidy slot indices).
        parent.insert(rv, ru);
        let rv_neighbors: Vec<u32> = adj.remove(&rv).unwrap_or_default().into_iter().collect();
        for nb in rv_neighbors {
            if let Some(nb_set) = adj.get_mut(&nb) {
                nb_set.remove(&rv);
                if nb != ru {
                    nb_set.insert(ru);
                    adj.get_mut(&ru).unwrap().insert(nb);
                }
            }
        }
    }

    // Collect canonical representatives in first-appearance order.
    let mut reps: Vec<u32> = Vec::new();
    let mut seen_reps: BTreeSet<u32> = BTreeSet::new();
    for &v in &appearance_order {
        let r = uf_find(&mut parent, v);
        if seen_reps.insert(r) {
            reps.push(r);
        }
    }

    // 8. Greedy graph coloring into slots `0..MAX_LOCAL_SLOTS`.
    //    First try first-appearance order (yields clean, intuitive slot numbers);
    //    if that exceeds `MAX_LOCAL_SLOTS`, retry with Welsh-Powell descending-degree order.
    let color_map = match try_color(&reps, &adj) {
        Ok(map) => map,
        Err(_) => {
            let mut by_degree = reps.clone();
            by_degree.sort_by(|a, b| {
                adj[b]
                    .len()
                    .cmp(&adj[a].len())
                    .then_with(|| a.cmp(b))
            });
            try_color(&by_degree, &adj).map_err(|required| FrameAllocError {
                fn_name: func.name.clone(),
                required,
                max: MAX_LOCAL_SLOTS,
            })?
        }
    };

    let num_slots = color_map.values().copied().max().map_or(0, |m| m + 1);

    // 9. Rewrite `LocalGet`/`LocalSet` -> `FrameDig`/`FrameBury` and strip self-copies.
    for block in &mut func.blocks {
        for inst in &mut block.insts {
            match inst.op {
                TealOp::LocalGet(v) => {
                    let r = uf_find(&mut parent, v);
                    inst.op = TealOp::FrameDig(color_map[&r] as i8);
                }
                TealOp::LocalSet(v) => {
                    let r = uf_find(&mut parent, v);
                    inst.op = TealOp::FrameBury(color_map[&r] as i8);
                }
                _ => {}
            }
        }

        // Remove no-op `frame_dig S; frame_bury S` left over from coalesced copies.
        let mut i = 0;
        while i + 1 < block.insts.len() {
            if let (TealOp::FrameDig(s1), TealOp::FrameBury(s2)) =
                (&block.insts[i].op, &block.insts[i + 1].op)
                && s1 == s2
            {
                block.insts.remove(i + 1);
                block.insts.remove(i);
                continue;
            }
            i += 1;
        }
    }

    func.locals = num_slots as u8;
    Ok(())
}

fn uf_find(parent: &mut HashMap<u32, u32>, mut x: u32) -> u32 {
    while parent[&x] != x {
        let gp = parent[&parent[&x]];
        parent.insert(x, gp);
        x = gp;
    }
    x
}

fn add_clique(adj: &mut BTreeMap<u32, BTreeSet<u32>>, set: &BTreeSet<u32>) {
    let items: Vec<u32> = set.iter().copied().collect();
    for (i, &u) in items.iter().enumerate() {
        for &v in &items[(i + 1)..] {
            adj.get_mut(&u).unwrap().insert(v);
            adj.get_mut(&v).unwrap().insert(u);
        }
    }
}

fn try_color(
    order: &[u32],
    adj: &BTreeMap<u32, BTreeSet<u32>>,
) -> Result<HashMap<u32, usize>, usize> {
    let mut colors: HashMap<u32, usize> = HashMap::with_capacity(order.len());
    let mut max_used_plus_one: usize = 0;

    for &node in order {
        let mut used = [false; MAX_LOCAL_SLOTS];
        for &nb in &adj[&node] {
            if let Some(&c) = colors.get(&nb)
                && c < MAX_LOCAL_SLOTS
            {
                used[c] = true;
            }
        }

        let Some(slot) = used.iter().position(|&taken| !taken) else {
            return Err(max_used_plus_one.max(MAX_LOCAL_SLOTS) + 1);
        };
        colors.insert(node, slot);
        max_used_plus_one = max_used_plus_one.max(slot + 1);
    }

    Ok(colors)
}

fn eval_vreg_liveness_backwards(
    func: &TealFn,
    b: usize,
    label_to_idx: &HashMap<&str, usize>,
    live_in: &[BTreeSet<u32>],
) -> BTreeSet<u32> {
    let block = &func.blocks[b];
    let last_real = block
        .insts
        .iter()
        .rev()
        .find(|inst| !matches!(inst.op, TealOp::Comment(_)))
        .map(|inst| &inst.op);
    let falls_through = !matches!(last_real, Some(op) if op.is_unconditional_terminator());

    let mut live: BTreeSet<u32> = if falls_through && b + 1 < func.blocks.len() {
        live_in[b + 1].clone()
    } else {
        BTreeSet::new()
    };

    for inst in block.insts.iter().rev() {
        match &inst.op {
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
            TealOp::LocalSet(d) => {
                live.remove(d);
            }
            TealOp::LocalGet(u) => {
                live.insert(*u);
            }
            _ => {}
        }
    }

    live
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    #[test]
    fn reuses_slots_for_non_overlapping_locals() {
        // v1 live in bb0 -> bb1, then dies; v2 live in bb1 -> bb2.
        // Should reuse a single frame slot (locals == 1).
        let mut bb0 = TealBlock::new("f_bb0");
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::LocalSet(1));
        bb0.push(TealOp::Branch("f_bb1".to_string()));

        let mut bb1 = TealBlock::new("f_bb1");
        bb1.push(TealOp::LocalGet(1));
        bb1.push(TealOp::PushInt(5));
        bb1.push(TealOp::Add);
        bb1.push(TealOp::LocalSet(2));
        bb1.push(TealOp::Branch("f_bb2".to_string()));

        let mut bb2 = TealBlock::new("f_bb2");
        bb2.push(TealOp::LocalGet(2));
        bb2.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1, bb2],
        };

        allocate_fn_frames(&mut func).expect("allocation succeeds");
        assert_eq!(func.locals, 1);
    }

    #[test]
    fn keeps_loop_carried_variables_in_distinct_slots() {
        // acc = 0 (v1); i = 0 (v2);
        // loop: if i >= n goto exit; acc = acc + i; i = i + 1; goto loop;
        // exit: return acc;
        let mut bb0 = TealBlock::new("sum_bb0");
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::LocalSet(1)); // acc
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::LocalSet(2)); // i

        let mut bb1 = TealBlock::new("sum_bb1");
        bb1.push(TealOp::LocalGet(2));
        bb1.push(TealOp::FrameDig(-1)); // n
        bb1.push(TealOp::Lt);
        bb1.push(TealOp::BranchZero("sum_bb3".to_string()));

        let mut bb2 = TealBlock::new("sum_bb2");
        bb2.push(TealOp::LocalGet(1));
        bb2.push(TealOp::LocalGet(2));
        bb2.push(TealOp::Add);
        bb2.push(TealOp::LocalSet(1));
        bb2.push(TealOp::LocalGet(2));
        bb2.push(TealOp::PushInt(1));
        bb2.push(TealOp::Add);
        bb2.push(TealOp::LocalSet(2));
        bb2.push(TealOp::Branch("sum_bb1".to_string()));

        let mut bb3 = TealBlock::new("sum_bb3");
        bb3.push(TealOp::LocalGet(1));
        bb3.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "sum".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1, bb2, bb3],
        };

        allocate_fn_frames(&mut func).expect("allocation succeeds");
        assert_eq!(func.locals, 2);

        // Verify v1 and v2 received distinct slots.
        let acc_slot = match func.blocks[0].insts[1].op {
            TealOp::FrameBury(s) => s,
            ref other => panic!("expected FrameBury, got {other:?}"),
        };
        let i_slot = match func.blocks[0].insts[3].op {
            TealOp::FrameBury(s) => s,
            ref other => panic!("expected FrameBury, got {other:?}"),
        };
        assert_ne!(acc_slot, i_slot);
    }

    #[test]
    fn coalesces_non_interfering_copy_and_eliminates_self_move() {
        let mut bb0 = TealBlock::new("c_bb0");
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::LocalSet(1));

        let mut bb1 = TealBlock::new("c_bb1");
        bb1.push(TealOp::LocalGet(1));
        bb1.push(TealOp::LocalSet(2));
        bb1.push(TealOp::LocalGet(2));
        bb1.push(TealOp::PushInt(2));
        bb1.push(TealOp::Mul);
        bb1.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "c".to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, bb1],
        };

        allocate_fn_frames(&mut func).expect("allocation succeeds");
        assert_eq!(func.locals, 1);

        // The redundant `frame_dig 0; frame_bury 0` should have been eliminated.
        let bb1_ops: Vec<TealOp> = func.blocks[1].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            bb1_ops,
            vec![
                TealOp::FrameDig(0),
                TealOp::PushInt(2),
                TealOp::Mul,
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn fails_cleanly_when_simultaneously_live_locals_exceed_127() {
        // Create 128 simultaneously live locals: define 0..128, then read all 0..128.
        let mut bb0 = TealBlock::new("overflow_bb0");
        for v in 0..128u32 {
            bb0.push(TealOp::PushInt(u64::from(v)));
            bb0.push(TealOp::LocalSet(v));
        }
        bb0.push(TealOp::LocalGet(0));
        for v in 1..128u32 {
            bb0.push(TealOp::LocalGet(v));
            bb0.push(TealOp::Add);
        }
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "too_many".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        let err = allocate_fn_frames(&mut func).expect_err("should exceed 127 slots");
        assert_eq!(err.fn_name, "too_many");
        assert_eq!(err.max, MAX_LOCAL_SLOTS);
        assert!(err.required > MAX_LOCAL_SLOTS);
    }

    #[test]
    fn succeeds_with_200_sequential_non_overlapping_locals() {
        // 200 virtual locals whose live ranges do NOT overlap -> only 1 physical slot!
        let mut blocks = Vec::new();
        for v in 0..200u32 {
            let mut bb = TealBlock::new(format!("seq_bb{v}"));
            if v == 0 {
                bb.push(TealOp::PushInt(1));
            } else {
                bb.push(TealOp::LocalGet(v - 1));
                bb.push(TealOp::PushInt(1));
                bb.push(TealOp::Add);
            }
            bb.push(TealOp::LocalSet(v));
            blocks.push(bb);
        }
        let mut end = TealBlock::new("seq_end");
        end.push(TealOp::LocalGet(199));
        end.push(TealOp::RetSub);
        blocks.push(end);

        let mut func = TealFn {
            name: "seq".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks,
        };

        allocate_fn_frames(&mut func).expect("non-overlapping locals should reuse 1 slot");
        assert_eq!(func.locals, 1);
    }
}
