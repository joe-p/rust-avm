//! Frequency-sorted constant pooling (`intcblock` / `bytecblock`) for `avm-teal-ir`.
//!
//! Computes exact AVM TEAL bytecode savings per constant so that:
//! - The top 4 highest-savings constants occupy the 1-byte `intc_0..3` / `bytec_0..3` slots.
//! - Additional constants are only placed into 2-byte `intc i` / `bytec i` slots (`4..255`)
//!   when doing so strictly reduces assembled bytecode size.
//! - `intcblock` / `bytecblock` headers are only emitted when total savings exceed the
//!   header cost.

use std::collections::{BTreeMap, HashMap};

use crate::ir::{TealInst, TealOp, TealProgram, estimate_bytecode_size, varuint_len};

const MAX_POOL_ENTRIES: usize = 255;

/// Populates `program.intc_block` and `program.bytec_block` with frequency-sorted,
/// size-profitable constants and rewrites matching `PushInt`/`PushBytes` ops to
/// `IntC`/`ByteC`.
pub fn pool_constants(program: &mut TealProgram) {
    compact_zero_bytes(program);
    fold_repeated_itob_concats(program);
    pool_ints(program);
    pool_bytes(program);
}

/// Compacts all-zero `PushBytes([0; N])` literals (`3 <= N <= 4096`):
/// - `N == 32` -> `Global("ZeroAddress")` (2 B vs 34 B inline, or `33 + count` pooled).
/// - Other `N` -> `PushInt(N); BZero` (3-4 B, or 2 B if `N` pools into `intc_0..3`) whenever
///   cheaper than or equal to inline/pooled `PushBytes`.
fn compact_zero_bytes(program: &mut TealProgram) {
    if !program.bytec_block.is_empty() || !program.intc_block.is_empty() {
        return;
    }

    let mut zero_counts: HashMap<usize, usize> = HashMap::new();
    for func in &program.functions {
        for block in &func.blocks {
            for inst in &block.insts {
                if let TealOp::PushBytes(bytes) = &inst.op
                    && bytes.len() >= 3
                    && bytes.len() <= 4096
                    && bytes.iter().all(|&b| b == 0)
                {
                    *zero_counts.entry(bytes.len()).or_insert(0) += 1;
                }
            }
        }
    }

    if zero_counts.is_empty() {
        return;
    }

    for func in &mut program.functions {
        for block in &mut func.blocks {
            let mut i = 0;
            while i < block.insts.len() {
                let zero_len = match &block.insts[i].op {
                    TealOp::PushBytes(bytes)
                        if bytes.len() >= 3
                            && bytes.len() <= 4096
                            && bytes.iter().all(|&b| b == 0) =>
                    {
                        Some(bytes.len())
                    }
                    _ => None,
                };
                let Some(len) = zero_len else {
                    i += 1;
                    continue;
                };
                let count = zero_counts.get(&len).copied().unwrap_or(1);
                let span = block.insts[i].span.clone();
                if len == 32 && count < 34 {
                    block.insts[i] = TealInst {
                        op: TealOp::Global("ZeroAddress".to_string()),
                        span,
                        comment: None,
                    };
                    i += 1;
                    continue;
                }
                let bzero_cost = (if len < 128 { 3 } else { 4 }) * count;
                let entry_len = varuint_len(len as u64) + len;
                let lit_or_pooled_cost = if count == 1 {
                    1 + entry_len
                } else {
                    entry_len + count
                };
                if bzero_cost <= lit_or_pooled_cost {
                    block.insts.splice(
                        i..=i,
                        [
                            TealInst {
                                op: TealOp::PushInt(len as u64),
                                span: span.clone(),
                                comment: None,
                            },
                            TealInst {
                                op: TealOp::BZero,
                                span,
                                comment: None,
                            },
                        ],
                    );
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
}

/// Folds repeated constant `PushBytes(a); PushInt(x); Itob; Concat` (plus any trailing
/// constant `PushBytes(b); Concat` or `PushInt(y); Itob; Concat`) into a single pooled
/// `PushBytes` literal ONLY when doing so strictly reduces assembled bytecode size after
/// constant pooling.
fn fold_repeated_itob_concats(program: &mut TealProgram) {
    if !program.bytec_block.is_empty() || !program.intc_block.is_empty() {
        return;
    }

    let mut counts: HashMap<Vec<u8>, usize> = HashMap::new();
    for func in &program.functions {
        for block in &func.blocks {
            let mut i = 0;
            while i < block.insts.len() {
                if let Some((end, bytes)) = match_itob_concat_chain(&block.insts, i) {
                    *counts.entry(bytes).or_insert(0) += 1;
                    i = end;
                } else {
                    i += 1;
                }
            }
        }
    }

    let repeated: HashMap<Vec<u8>, usize> = counts
        .into_iter()
        .filter(|(b, c)| *c >= 2 && b.len() <= 64)
        .collect();
    if repeated.is_empty() {
        return;
    }

    // Build a candidate program with repeated chains folded, and keep it only if
    // exact post-pooling bytecode size strictly decreases.
    let mut base_pooled = program.clone();
    pool_ints(&mut base_pooled);
    pool_bytes(&mut base_pooled);
    let base_size = estimate_bytecode_size(&base_pooled);

    let mut cand = program.clone();
    for func in &mut cand.functions {
        for block in &mut func.blocks {
            let mut i = 0;
            while i < block.insts.len() {
                if let Some((end, bytes)) = match_itob_concat_chain(&block.insts, i)
                    && repeated.contains_key(&bytes)
                {
                    let span = block.insts[i].span.clone();
                    block.insts.splice(
                        i..end,
                        std::iter::once(TealInst {
                            op: TealOp::PushBytes(bytes),
                            span,
                            comment: None,
                        }),
                    );
                    i += 1;
                } else {
                    i += 1;
                }
            }
        }
    }

    let mut cand_pooled = cand.clone();
    pool_ints(&mut cand_pooled);
    pool_bytes(&mut cand_pooled);
    if estimate_bytecode_size(&cand_pooled) < base_size {
        *program = cand;
    }
}

fn match_itob_concat_chain(insts: &[TealInst], start: usize) -> Option<(usize, Vec<u8>)> {
    if start + 4 > insts.len() {
        return None;
    }
    let TealOp::PushBytes(ref prefix) = insts[start].op else {
        return None;
    };
    let TealOp::PushInt(x) = insts[start + 1].op else {
        return None;
    };
    if insts[start + 2].op != TealOp::Itob || insts[start + 3].op != TealOp::Concat {
        return None;
    }
    let mut out = Vec::with_capacity(prefix.len() + 8);
    out.extend_from_slice(prefix);
    out.extend_from_slice(&x.to_be_bytes());
    let mut pos = start + 4;
    while pos < insts.len() && out.len() <= 64 {
        if pos + 2 <= insts.len()
            && let TealOp::PushBytes(ref b) = insts[pos].op
            && insts[pos + 1].op == TealOp::Concat
        {
            out.extend_from_slice(b);
            pos += 2;
        } else if pos + 3 <= insts.len()
            && let TealOp::PushInt(y) = insts[pos].op
            && insts[pos + 1].op == TealOp::Itob
            && insts[pos + 2].op == TealOp::Concat
        {
            out.extend_from_slice(&y.to_be_bytes());
            pos += 3;
        } else {
            break;
        }
    }
    Some((pos, out))
}

fn pool_ints(program: &mut TealProgram) {
    if !program.intc_block.is_empty() {
        return;
    }

    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();

    // Count explicit `PushInt` instructions across all functions, plus local zero-inits
    // (accounting for `dupn` compaction when `locals >= 4` / `>= 3`).
    for func in &program.functions {
        if func.locals > 0 {
            let zero_pushes = if func.locals >= 4 {
                1
            } else {
                usize::from(func.locals)
            };
            *counts.entry(0).or_insert(0) += zero_pushes;
        }
        for block in &func.blocks {
            for inst in &block.insts {
                if let TealOp::PushInt(v) = inst.op {
                    *counts.entry(v).or_insert(0) += 1;
                }
            }
        }
    }

    // Account for implicit `pushint 1` when the entry returns 0 values.
    let entry_fn = program.functions.iter().find(|f| f.name == program.entry);
    let entry_returns = entry_fn.map(|f| f.returns).unwrap_or(1);
    if entry_returns == 0 {
        if program.uses_entry_trampoline() {
            *counts.entry(1).or_insert(0) += 1;
        } else if let Some(ef) = entry_fn {
            let retsubs = ef
                .blocks
                .iter()
                .flat_map(|b| b.insts.iter())
                .filter(|inst| matches!(inst.op, TealOp::RetSub))
                .count();
            if retsubs > 0 {
                *counts.entry(1).or_insert(0) += retsubs;
            }
        }
    }

    if counts.is_empty() {
        return;
    }

    // 1. Rank candidates for the 4 single-byte `intc_0..3` slots.
    //    Marginal savings at slot 0..3: (count - 1) * varuint_len(v).
    let mut fast_candidates: Vec<(usize, usize, u64)> = counts
        .iter()
        .filter_map(|(&v, &count)| {
            let vlen = varuint_len(v);
            let savings = count.saturating_sub(1) * vlen;
            (savings > 0).then_some((savings, count, v))
        })
        .collect();

    fast_candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut pool: Vec<u64> = Vec::new();
    let mut total_savings: usize = 0;

    for (savings, _count, v) in fast_candidates.into_iter().take(4) {
        pool.push(v);
        total_savings += savings;
    }

    // 2. Rank remaining candidates for 2-byte `intc i` slots (4..255).
    //    Marginal savings at slot >= 4: count * (vlen - 1) - vlen.
    let mut slow_candidates: Vec<(isize, usize, u64)> = counts
        .iter()
        .filter(|&(v, _)| !pool.contains(v))
        .filter_map(|(&v, &count)| {
            let vlen = varuint_len(v) as isize;
            let savings = (count as isize) * (vlen - 1) - vlen;
            (savings > 0).then_some((savings, count, v))
        })
        .collect();

    slow_candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    for (savings, _count, v) in slow_candidates
        .into_iter()
        .take(MAX_POOL_ENTRIES.saturating_sub(pool.len()))
    {
        pool.push(v);
        total_savings += savings as usize;
    }

    if pool.is_empty() {
        return;
    }

    // Only emit `intcblock` when total savings strictly beat the header cost (`1 + varuint(len)`).
    let header_cost = 1 + varuint_len(pool.len() as u64);
    if total_savings <= header_cost {
        return;
    }

    let index_map: HashMap<u64, u8> = pool
        .iter()
        .enumerate()
        .map(|(i, &v)| (v, i as u8))
        .collect();

    for func in &mut program.functions {
        for block in &mut func.blocks {
            for inst in &mut block.insts {
                if let TealOp::PushInt(v) = inst.op
                    && let Some(&idx) = index_map.get(&v)
                {
                    inst.op = TealOp::IntC(idx);
                }
            }
        }
    }

    program.intc_block = pool;
}

fn pool_bytes(program: &mut TealProgram) {
    if !program.bytec_block.is_empty() {
        return;
    }

    let mut counts: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    for func in &program.functions {
        for block in &func.blocks {
            for inst in &block.insts {
                if let TealOp::PushBytes(bytes) = &inst.op {
                    *counts.entry(bytes.clone()).or_insert(0) += 1;
                }
            }
        }
    }

    if counts.is_empty() {
        return;
    }

    // 1. Top 4 slots (`bytec_0..3`, 1 byte each):
    //    entry_len = varuint(len) + len.
    //    Marginal savings = (count - 1) * entry_len.
    let mut fast_candidates: Vec<(usize, usize, Vec<u8>)> = counts
        .iter()
        .filter_map(|(bytes, &count)| {
            let entry_len = varuint_len(bytes.len() as u64) + bytes.len();
            let savings = count.saturating_sub(1) * entry_len;
            (savings > 0).then(|| (savings, count, bytes.clone()))
        })
        .collect();

    fast_candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut pool: Vec<Vec<u8>> = Vec::new();
    let mut total_savings: usize = 0;

    for (savings, _count, bytes) in fast_candidates.into_iter().take(4) {
        pool.push(bytes);
        total_savings += savings;
    }

    // 2. Remaining slots (`bytec i`, 2 bytes each):
    //    Marginal savings = count * (entry_len - 1) - entry_len.
    let mut slow_candidates: Vec<(isize, usize, Vec<u8>)> = counts
        .iter()
        .filter(|(bytes, _)| !pool.contains(bytes))
        .filter_map(|(bytes, &count)| {
            let entry_len = (varuint_len(bytes.len() as u64) + bytes.len()) as isize;
            let savings = (count as isize) * (entry_len - 1) - entry_len;
            (savings > 0).then(|| (savings, count, bytes.clone()))
        })
        .collect();

    slow_candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    for (savings, _count, bytes) in slow_candidates
        .into_iter()
        .take(MAX_POOL_ENTRIES.saturating_sub(pool.len()))
    {
        pool.push(bytes);
        total_savings += savings as usize;
    }

    if pool.is_empty() {
        return;
    }

    let header_cost = 1 + varuint_len(pool.len() as u64);
    if total_savings <= header_cost {
        return;
    }

    let index_map: HashMap<Vec<u8>, u8> = pool
        .iter()
        .enumerate()
        .map(|(i, b)| (b.clone(), i as u8))
        .collect();

    for func in &mut program.functions {
        for block in &mut func.blocks {
            for inst in &mut block.insts {
                if let TealOp::PushBytes(bytes) = &inst.op
                    && let Some(&idx) = index_map.get(bytes)
                {
                    inst.op = TealOp::ByteC(idx);
                }
            }
        }
    }

    program.bytec_block = pool;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::emit_teal;
    use crate::ir::{TealBlock, TealFn, estimate_bytecode_size};

    #[test]
    fn pools_most_frequent_ints_into_intc_0_to_3_and_skips_unprofitable_small_ints() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // 5 distinct small ints with different frequencies: only top 4 should be pooled,
        // because the 5th small int (< 128) in slot 4 (`intc 4`, 2 bytes) is larger than `pushint` (2 bytes) + 1 byte in pool!
        for _ in 0..6 {
            bb0.push(TealOp::PushInt(10));
            bb0.push(TealOp::Pop);
        }
        for _ in 0..5 {
            bb0.push(TealOp::PushInt(20));
            bb0.push(TealOp::Pop);
        }
        for _ in 0..4 {
            bb0.push(TealOp::PushInt(30));
            bb0.push(TealOp::Pop);
        }
        for _ in 0..3 {
            bb0.push(TealOp::PushInt(40));
            bb0.push(TealOp::Pop);
        }
        for _ in 0..2 {
            bb0.push(TealOp::PushInt(50));
            bb0.push(TealOp::Pop);
        }
        // Large int (varuint_len = 3) appearing 3 times IS profitable even in slot 4!
        for _ in 0..3 {
            bb0.push(TealOp::PushInt(100_000));
            bb0.push(TealOp::Pop);
        }
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut program = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        let before = estimate_bytecode_size(&program);
        pool_constants(&mut program);
        let after = estimate_bytecode_size(&program);

        assert!(after < before, "expected pooling to shrink bytecode ({before} -> {after})");
        assert_eq!(program.intc_block, vec![100_000, 10, 20, 30]);
        // Wait: 40 has savings (3-1)*1 = 2, 100_000 has (3-1)*3 = 6 -> 100_000 takes slot 0!
        // And 40, 50 are small ints (<128) so they stay `pushint 40` / `pushint 50` (not in slot >= 4).
        let teal = emit_teal(&program);
        assert!(teal.contains("intcblock 100000 10 20 30\n"));
        assert!(teal.contains("    intc_0\n"));
        assert!(teal.contains("    pushint 40\n"));
        assert!(teal.contains("    pushint 50\n"));
    }

    #[test]
    fn does_not_emit_pools_when_not_profitable() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::PushInt(32));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::RetSub);

        let mut program = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        pool_constants(&mut program);
        assert!(program.intc_block.is_empty());
        assert!(program.bytec_block.is_empty());
    }

    #[test]
    fn pools_repeated_byte_constants_into_bytecblock() {
        let mut bb0 = TealBlock::new("approval_bb0");
        let sig = vec![0x15, 0x1f, 0x7c, 0x75];
        bb0.push(TealOp::PushBytes(sig.clone()));
        bb0.push(TealOp::PushBytes(sig.clone()));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Len);
        bb0.push(TealOp::RetSub);

        let mut program = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        let before = estimate_bytecode_size(&program);
        pool_constants(&mut program);
        let after = estimate_bytecode_size(&program);

        assert!(after < before);
        assert_eq!(program.bytec_block, vec![sig]);
        let teal = emit_teal(&program);
        assert!(teal.contains("bytecblock 0x151f7c75\n"));
        assert!(teal.contains("    bytec_0\n"));
    }

    #[test]
    fn compacts_zero_address_and_zero_buffers_while_respecting_pooling_threshold() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // 32 zero bytes -> `global ZeroAddress` (2 B instead of 34 B)
        bb0.push(TealOp::PushBytes(vec![0u8; 32]));
        bb0.push(TealOp::Log);
        // Single 16-byte zero buffer -> `pushint 16; bzero` (3 B instead of 18 B)
        bb0.push(TealOp::PushBytes(vec![0u8; 16]));
        bb0.push(TealOp::Log);
        // Repeated 4-byte zero buffer (6x): pooled `bytec_0` costs `5 + 6 = 11 B` < `3 * 6 = 18 B`!
        for _ in 0..6 {
            bb0.push(TealOp::PushBytes(vec![0u8; 4]));
            bb0.push(TealOp::Log);
        }
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut program = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        let before = estimate_bytecode_size(&program);
        pool_constants(&mut program);
        let after = estimate_bytecode_size(&program);

        assert!(after < before);
        let teal = emit_teal(&program);
        assert!(teal.contains("    global ZeroAddress\n"), "{teal}");
        assert!(teal.contains("    pushint 16\n    bzero\n"), "{teal}");
        assert!(
            program.bytec_block.contains(&vec![0u8; 4]),
            "repeated 4-byte zeros should stay pooled: {:?}",
            program.bytec_block
        );
    }
}
