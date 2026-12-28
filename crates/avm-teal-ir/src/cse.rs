//! Intra-block Common Subexpression Elimination (CSE) for pure TEAL byte expressions.
//!
//! Performs intra-block value numbering over pure, deterministic expressions (`Concat`
//! with associative flattening and empty/constant coalescing, `SetBit`, `Extract`,
//! `Substring`, and their pure operand producers). Because `Concat` is strictly associative
//! on AVM (both result bytes and `<= 4096` length trap conditions are identical for
//! `(a || b) || c` and `a || (b || c)`), flattening concatenations discovers shared
//! event payloads, tuple fragments, and repeated ARC-4 encodings across basic blocks.
//!
//! Safety invariants:
//! - Only pure, deterministic expressions are value-numbered (never mutable state reads
//!   like `AppGlobalGet`, `AppLocalGet`, `BoxGet`, `Load`, etc.).
//! - A later occurrence `i2` of expression `E` is only replaced when `i1 < i2` already
//!   computed the exact same `ValId` earlier in the same basic block, guaranteeing `i2`
//!   cannot trap (since `i1` succeeded on the identical inputs).
//! - Replacement emits `[Pop; pops]` followed by loading `i1`'s value; operand producers
//!   are only removed later by DPE/SCCP if proven pure and non-trapping.

use std::collections::HashMap;

use crate::alloc::MAX_LOCAL_SLOTS;
use crate::ir::{StackEffect, TealFn, TealInst, TealOp};

type ValId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogicalAnd,
    LogicalOr,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Expr {
    ConstInt(u64),
    ConstBytes(Vec<u8>),
    Txn(String),
    Txna(String, u8),
    Arg(u8),
    Global(String),
    /// Value of frame slot `s` on entry to the basic block.
    SlotInit(i8),
    /// Opaque / unique value (stateful read, call result, or entry-stack underflow).
    Opaque(usize),
    /// Associatively flattened concatenation of `>= 2` non-empty parts with adjacent
    /// `ConstBytes` merged.
    Concat(Vec<ValId>),
    SetBit(ValId, ValId, ValId),
    Extract(ValId, u8, u8),
    Substring(ValId, u8, u8),
    GetByte(ValId, ValId),
    GetBit(ValId, ValId),
    ExtractUint16(ValId, ValId),
    ExtractUint32(ValId, ValId),
    ExtractUint64(ValId, ValId),
    Itob(ValId),
    Btoi(ValId),
    Len(ValId),
    BitLen(ValId),
    BZero(ValId),
    LogicalNot(ValId),
    BitwiseNot(ValId),
    BinOp(BinOpKind, ValId, ValId),
    /// Epoch-tagged `box_extract(key, start, len)` invalidated on box mutations/barriers.
    BoxExtract(ValId, ValId, ValId, u32),
}

#[derive(Clone, Default)]
struct ExprTable {
    expr_to_id: HashMap<Expr, ValId>,
    id_to_expr: Vec<Expr>,
    next_opaque: usize,
}

impl ExprTable {
    fn intern(&mut self, expr: Expr) -> ValId {
        if let Some(&id) = self.expr_to_id.get(&expr) {
            return id;
        }
        let id = self.id_to_expr.len() as ValId;
        self.id_to_expr.push(expr.clone());
        self.expr_to_id.insert(expr, id);
        id
    }

    fn fresh_opaque(&mut self) -> ValId {
        let k = self.next_opaque;
        self.next_opaque += 1;
        self.intern(Expr::Opaque(k))
    }

    fn expr(&self, id: ValId) -> &Expr {
        &self.id_to_expr[id as usize]
    }

    fn intern_concat(&mut self, lhs: ValId, rhs: ValId) -> ValId {
        let mut raw_parts: Vec<ValId> = Vec::new();
        for side in [lhs, rhs] {
            match self.expr(side).clone() {
                Expr::Concat(ps) => raw_parts.extend(ps),
                Expr::ConstBytes(b) if b.is_empty() => {}
                _ => raw_parts.push(side),
            }
        }

        // Merge adjacent `ConstBytes` when total length fits within AVM's 4096-byte limit.
        let mut merged: Vec<ValId> = Vec::with_capacity(raw_parts.len());
        for part in raw_parts {
            let merged_const = if let Some(&prev) = merged.last()
                && let (Expr::ConstBytes(a), Expr::ConstBytes(b)) =
                    (self.expr(prev), self.expr(part))
                && a.len() + b.len() <= 4096
            {
                let mut combined = Vec::with_capacity(a.len() + b.len());
                combined.extend_from_slice(a);
                combined.extend_from_slice(b);
                Some(combined)
            } else {
                None
            };
            if let Some(combined) = merged_const {
                let cid = self.intern(Expr::ConstBytes(combined));
                *merged.last_mut().unwrap() = cid;
            } else {
                merged.push(part);
            }
        }

        match merged.len() {
            0 => self.intern(Expr::ConstBytes(Vec::new())),
            1 => merged[0],
            _ => self.intern(Expr::Concat(merged)),
        }
    }

    fn is_compound(&self, id: ValId) -> bool {
        matches!(
            self.expr(id),
            Expr::Concat(_)
                | Expr::SetBit(..)
                | Expr::Extract(..)
                | Expr::Substring(..)
                | Expr::GetByte(..)
                | Expr::GetBit(..)
                | Expr::ExtractUint16(..)
                | Expr::ExtractUint32(..)
                | Expr::ExtractUint64(..)
                | Expr::Itob(_)
                | Expr::Btoi(_)
        )
    }
}

struct Occurrence {
    inst_idx: usize,
    pops: usize,
    branch_epoch: usize,
    next_is_log: bool,
    live_slot: Option<i8>,
    stack_depth: Option<u8>,
}

/// Runs intra-block pure-expression CSE on `func`.
/// Returns `true` if any common subexpression was eliminated.
pub(crate) fn cse_fn(func: &mut TealFn, callee_sigs: &HashMap<String, (u8, u8)>) -> bool {
    let mut changed = false;
    for b_idx in 0..func.blocks.len() {
        if cse_block(func, b_idx, callee_sigs) {
            changed = true;
        }
    }
    changed
}

fn keys_definitely_distinct(table: &ExprTable, k1: ValId, k2: ValId) -> bool {
    matches!(
        (table.expr(k1), table.expr(k2)),
        (Expr::ConstBytes(a), Expr::ConstBytes(b)) if a != b
    )
}

#[derive(Clone, Copy)]
enum Materialize {
    ConstInt(u64),
    ConstBytes(ValId),
    Slot(i8),
    Stack(u8),
}

fn find_materialize(
    table: &ExprTable,
    val_id: ValId,
    rem_stack: &[ValId],
    slot_vals: &HashMap<i8, ValId>,
) -> Option<Materialize> {
    if let Expr::ConstInt(v) = table.expr(val_id) {
        return Some(Materialize::ConstInt(*v));
    }
    if let Expr::ConstBytes(b) = table.expr(val_id)
        && b.len() <= 32
    {
        return Some(Materialize::ConstBytes(val_id));
    }
    if let Some(&s) = slot_vals.iter().find(|(_, v)| **v == val_id).map(|(s, _)| s) {
        return Some(Materialize::Slot(s));
    }
    if let Some(d) = rem_stack
        .iter()
        .rev()
        .enumerate()
        .take(16)
        .find(|(_, v)| **v == val_id)
        .map(|(d, _)| d as u8)
    {
        return Some(Materialize::Stack(d));
    }
    None
}

fn emit_materialize(
    mat: Materialize,
    table: &ExprTable,
    extra_depth: u8,
    span: Option<crate::ir::SourceSpan>,
) -> TealInst {
    let op = match mat {
        Materialize::ConstInt(v) => TealOp::PushInt(v),
        Materialize::ConstBytes(id) => match table.expr(id) {
            Expr::ConstBytes(b) => TealOp::PushBytes(b.clone()),
            _ => unreachable!(),
        },
        Materialize::Slot(s) => TealOp::FrameDig(s),
        Materialize::Stack(d) => {
            let depth = d + extra_depth;
            if depth == 0 {
                TealOp::Dup
            } else {
                TealOp::Dig(depth)
            }
        }
    };
    TealInst {
        op,
        span,
        comment: None,
    }
}

struct BoxCache {
    epoch: u32,
    extracts: HashMap<(ValId, ValId, ValId), ValId>,
    gets: HashMap<ValId, (ValId, ValId)>,
    lens: HashMap<ValId, (ValId, ValId)>,
}

impl BoxCache {
    fn new() -> Self {
        Self {
            epoch: 0,
            extracts: HashMap::new(),
            gets: HashMap::new(),
            lens: HashMap::new(),
        }
    }

    fn invalidate_key(&mut self, table: &ExprTable, mutated_key: ValId) {
        self.epoch += 1;
        self.extracts
            .retain(|(k, _, _), _| keys_definitely_distinct(table, *k, mutated_key));
        self.gets
            .retain(|k, _| keys_definitely_distinct(table, *k, mutated_key));
        self.lens
            .retain(|k, _| keys_definitely_distinct(table, *k, mutated_key));
    }

    fn invalidate_all(&mut self) {
        self.epoch += 1;
        self.extracts.clear();
        self.gets.clear();
        self.lens.clear();
    }
}

/// Intra-block global-state write/read forwarding and dead-store cache.
struct GlobalStateCache {
    /// Known `(value, exists)` for current-app global keys (`app_id == 0`).
    vals: HashMap<ValId, (ValId, ValId)>,
    /// Most recent unobserved `app_global_put(key, val)` in this block:
    /// `key -> (put_inst_idx, branch_epoch, val_id)`.
    unobserved_puts: HashMap<ValId, (usize, usize, ValId)>,
}

impl GlobalStateCache {
    fn new() -> Self {
        Self {
            vals: HashMap::new(),
            unobserved_puts: HashMap::new(),
        }
    }

    fn observe_key(&mut self, table: &ExprTable, key: ValId) {
        self.unobserved_puts
            .retain(|k, _| keys_definitely_distinct(table, *k, key));
    }

    fn invalidate_key(&mut self, table: &ExprTable, mutated_key: ValId) {
        self.vals
            .retain(|k, _| keys_definitely_distinct(table, *k, mutated_key));
        self.unobserved_puts
            .retain(|k, _| keys_definitely_distinct(table, *k, mutated_key));
    }

    fn invalidate_all(&mut self) {
        self.vals.clear();
        self.unobserved_puts.clear();
    }
}

/// Returns `Some(true)` if `expr` definitely evaluates to a `uint64`,
/// `Some(false)` if it definitely evaluates to `bytes`, or `None` if unknown.
fn expr_is_uint(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::ConstInt(_)
        | Expr::Btoi(_)
        | Expr::Len(_)
        | Expr::BitLen(_)
        | Expr::GetByte(..)
        | Expr::GetBit(..)
        | Expr::ExtractUint16(..)
        | Expr::ExtractUint32(..)
        | Expr::ExtractUint64(..)
        | Expr::LogicalNot(_)
        | Expr::BitwiseNot(_)
        | Expr::BinOp(..) => Some(true),
        Expr::ConstBytes(_)
        | Expr::Concat(_)
        | Expr::SetBit(..)
        | Expr::Extract(..)
        | Expr::Substring(..)
        | Expr::Itob(_)
        | Expr::BZero(_)
        | Expr::BoxExtract(..) => Some(false),
        _ => None,
    }
}

fn is_current_app_id(table: &ExprTable, app_id: ValId) -> bool {
    match table.expr(app_id) {
        Expr::ConstInt(0) => true,
        Expr::Global(name) if name == "CurrentApplicationID" => true,
        _ => false,
    }
}

fn cse_block(
    func: &mut TealFn,
    b_idx: usize,
    callee_sigs: &HashMap<String, (u8, u8)>,
) -> bool {
    let real: Vec<usize> = func.blocks[b_idx]
        .insts
        .iter()
        .enumerate()
        .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
        .map(|(i, _)| i)
        .collect();

    if real.len() < 4 {
        return false;
    }

    let mut table = ExprTable::default();
    let mut stack: Vec<ValId> = Vec::new();
    let mut slot_vals: HashMap<i8, ValId> = HashMap::new();
    let mut branch_epoch: usize = 0;
    let mut box_cache = BoxCache::new();
    let mut last_box_check: Option<(ValId, ValId, bool)> = None; // (key, exists_id, is_get)
    let mut global_cache = GlobalStateCache::new();
    let mut last_global_check: Option<(ValId, ValId)> = None; // (key, exists_id)

    // Preserve first-seen order of candidate ValIds so bottom-up (innermost) CSE runs first.
    let mut cand_order: Vec<ValId> = Vec::new();
    let mut occurrences: HashMap<ValId, Vec<Occurrence>> = HashMap::new();

    let pop_or_fresh = |stack: &mut Vec<ValId>, table: &mut ExprTable| -> ValId {
        stack.pop().unwrap_or_else(|| table.fresh_opaque())
    };

    for (rpos, &i_idx) in real.iter().enumerate() {
        let op = &func.blocks[b_idx].insts[i_idx].op;
        let next_is_log = real
            .get(rpos + 1)
            .is_some_and(|&j| matches!(func.blocks[b_idx].insts[j].op, TealOp::Log));

        // Capture pre-op stack & slot snapshot for candidate matching.
        let mut record_cand = |val_id: ValId,
                               pops: usize,
                               rem_stack: &[ValId],
                               slot_vals: &HashMap<i8, ValId>,
                               branch_epoch: usize| {
            let live_slot = slot_vals
                .iter()
                .find(|(_, v)| **v == val_id)
                .map(|(&s, _)| s);
            let stack_depth = rem_stack
                .iter()
                .rev()
                .enumerate()
                .take(17)
                .find(|(_, v)| **v == val_id)
                .map(|(d, _)| d as u8);

            let entry = occurrences.entry(val_id).or_insert_with(|| {
                cand_order.push(val_id);
                Vec::new()
            });
            entry.push(Occurrence {
                inst_idx: i_idx,
                pops,
                branch_epoch,
                next_is_log,
                live_slot,
                stack_depth,
            });
        };

        match op {
            TealOp::PushInt(v) => {
                let id = table.intern(Expr::ConstInt(*v));
                stack.push(id);
            }
            TealOp::PushInts(vs) => {
                for &v in vs {
                    let id = table.intern(Expr::ConstInt(v));
                    stack.push(id);
                }
            }
            TealOp::PushBytes(b) => {
                let id = table.intern(Expr::ConstBytes(b.clone()));
                stack.push(id);
            }
            TealOp::PushBytess(bs) => {
                for b in bs {
                    let id = table.intern(Expr::ConstBytes(b.clone()));
                    stack.push(id);
                }
            }
            TealOp::Txn(f) => {
                let id = table.intern(Expr::Txn(f.clone()));
                stack.push(id);
            }
            TealOp::Txna(f, k) => {
                let id = table.intern(Expr::Txna(f.clone(), *k));
                stack.push(id);
            }
            TealOp::Arg(k) => {
                let id = table.intern(Expr::Arg(*k));
                stack.push(id);
            }
            TealOp::Global(f) => {
                let id = table.intern(Expr::Global(f.clone()));
                stack.push(id);
            }
            TealOp::FrameDig(s) => {
                let id = *slot_vals
                    .entry(*s)
                    .or_insert_with(|| table.intern(Expr::SlotInit(*s)));
                stack.push(id);
            }
            TealOp::FrameBury(s) => {
                let v = pop_or_fresh(&mut stack, &mut table);
                slot_vals.insert(*s, v);
            }
            TealOp::Pop => {
                let _ = pop_or_fresh(&mut stack, &mut table);
            }
            TealOp::PopN(n) => {
                for _ in 0..*n {
                    let _ = pop_or_fresh(&mut stack, &mut table);
                }
            }
            TealOp::Dup => {
                let Some(&v) = stack.last() else {
                    break;
                };
                stack.push(v);
            }
            TealOp::Dup2 => {
                if stack.len() < 2 {
                    break;
                }
                let a = stack[stack.len() - 2];
                let b = stack[stack.len() - 1];
                stack.push(a);
                stack.push(b);
            }
            TealOp::DupN(n) => {
                let Some(&v) = stack.last() else {
                    break;
                };
                for _ in 0..*n {
                    stack.push(v);
                }
            }
            TealOp::Swap => {
                let len = stack.len();
                if len < 2 {
                    break;
                }
                stack.swap(len - 1, len - 2);
            }
            TealOp::Dig(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    break;
                }
                let v = stack[stack.len() - 1 - d];
                stack.push(v);
            }
            TealOp::Bury(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    break;
                }
                let v = stack.pop().unwrap();
                if d >= 1 {
                    let target = stack.len() - d;
                    stack[target] = v;
                }
            }
            TealOp::Cover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    break;
                }
                let v = stack.pop().unwrap();
                let pos = stack.len() - d;
                stack.insert(pos, v);
            }
            TealOp::Uncover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    break;
                }
                let pos = stack.len() - 1 - d;
                let v = stack.remove(pos);
                stack.push(v);
            }
            TealOp::Concat => {
                let rhs = pop_or_fresh(&mut stack, &mut table);
                let lhs = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern_concat(lhs, rhs);
                if matches!(table.expr(id), Expr::Concat(_)) {
                    record_cand(id, 2, &stack, &slot_vals, branch_epoch);
                }
                stack.push(id);
            }
            TealOp::SetBit => {
                let val = pop_or_fresh(&mut stack, &mut table);
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::SetBit(base, idx, val));
                record_cand(id, 3, &stack, &slot_vals, branch_epoch);
                stack.push(id);
            }
            TealOp::Extract(s, l) => {
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::Extract(base, *s, *l));
                record_cand(id, 1, &stack, &slot_vals, branch_epoch);
                stack.push(id);
            }
            TealOp::Substring(s, e) => {
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::Substring(base, *s, *e));
                record_cand(id, 1, &stack, &slot_vals, branch_epoch);
                stack.push(id);
            }
            TealOp::GetByte => {
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::GetByte(base, idx));
                stack.push(id);
            }
            TealOp::GetBit => {
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::GetBit(base, idx));
                stack.push(id);
            }
            TealOp::ExtractUint16 => {
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::ExtractUint16(base, idx));
                stack.push(id);
            }
            TealOp::ExtractUint32 => {
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::ExtractUint32(base, idx));
                stack.push(id);
            }
            TealOp::ExtractUint64 => {
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::ExtractUint64(base, idx));
                stack.push(id);
            }
            TealOp::Itob => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::Itob(a));
                stack.push(id);
            }
            TealOp::Btoi => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::Btoi(a));
                stack.push(id);
            }
            TealOp::Len => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::Len(a));
                stack.push(id);
            }
            TealOp::BitLen => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::BitLen(a));
                stack.push(id);
            }
            TealOp::BZero => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::BZero(a));
                stack.push(id);
            }
            TealOp::LogicalNot => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::LogicalNot(a));
                stack.push(id);
            }
            TealOp::BitwiseNot => {
                let a = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::BitwiseNot(a));
                stack.push(id);
            }
            TealOp::Add
            | TealOp::Sub
            | TealOp::Mul
            | TealOp::Div
            | TealOp::Mod
            | TealOp::BitwiseAnd
            | TealOp::BitwiseOr
            | TealOp::BitwiseXor
            | TealOp::Shl
            | TealOp::Shr
            | TealOp::Eq
            | TealOp::Ne
            | TealOp::Lt
            | TealOp::Le
            | TealOp::Gt
            | TealOp::Ge
            | TealOp::LogicalAnd
            | TealOp::LogicalOr => {
                let b = pop_or_fresh(&mut stack, &mut table);
                let a = pop_or_fresh(&mut stack, &mut table);
                let (kind, commutative) = match op {
                    TealOp::Add => (BinOpKind::Add, true),
                    TealOp::Sub => (BinOpKind::Sub, false),
                    TealOp::Mul => (BinOpKind::Mul, true),
                    TealOp::Div => (BinOpKind::Div, false),
                    TealOp::Mod => (BinOpKind::Mod, false),
                    TealOp::BitwiseAnd => (BinOpKind::BitwiseAnd, true),
                    TealOp::BitwiseOr => (BinOpKind::BitwiseOr, true),
                    TealOp::BitwiseXor => (BinOpKind::BitwiseXor, true),
                    TealOp::Shl => (BinOpKind::Shl, false),
                    TealOp::Shr => (BinOpKind::Shr, false),
                    TealOp::Eq => (BinOpKind::Eq, true),
                    TealOp::Ne => (BinOpKind::Ne, true),
                    TealOp::Lt => (BinOpKind::Lt, false),
                    TealOp::Le => (BinOpKind::Le, false),
                    TealOp::Gt => (BinOpKind::Gt, false),
                    TealOp::Ge => (BinOpKind::Ge, false),
                    TealOp::LogicalAnd => (BinOpKind::LogicalAnd, true),
                    TealOp::LogicalOr => (BinOpKind::LogicalOr, true),
                    _ => unreachable!(),
                };
                let (lhs, rhs) = if commutative && b < a { (b, a) } else { (a, b) };
                let id = table.intern(Expr::BinOp(kind, lhs, rhs));
                stack.push(id);
            }
            TealOp::BranchZero(_) | TealOp::BranchNonZero(_) => {
                let _ = pop_or_fresh(&mut stack, &mut table);
                branch_epoch += 1;
            }
            TealOp::Branch(target_lbl) => {
                // If this block ends with an unconditional branch to a small, branch-free
                // terminal block (e.g. tail-deduplicated `concat; log; pushint 1; retsub`),
                // peek into `target_lbl` to see if duplicating its tail exposes a CSE hit
                // against an expression already computed in `b_idx`!
                if let Some(t_idx) = func.blocks.iter().position(|b| b.label == *target_lbl)
                    && t_idx != b_idx
                    && tail_block_has_cse_hit(&func.blocks[t_idx], &table, &stack, &slot_vals, &occurrences)
                {
                    let tail_insts = func.blocks[t_idx].insts.clone();
                    func.blocks[b_idx].insts.splice(i_idx..=i_idx, tail_insts);
                    return true;
                }
                break;
            }
            TealOp::RetSub
            | TealOp::Return
            | TealOp::Err
            | TealOp::Switch(_)
            | TealOp::Match(_) => {
                break;
            }
            TealOp::CallSub(target) => {
                // Any subroutine call may mutate boxes, global state, or submit an inner txn.
                box_cache.invalidate_all();
                last_box_check = None;
                global_cache.invalidate_all();
                last_global_check = None;
                let Some(&(args, rets)) = callee_sigs.get(target) else {
                    break;
                };
                for _ in 0..args {
                    let _ = pop_or_fresh(&mut stack, &mut table);
                }
                for _ in 0..rets {
                    let id = table.fresh_opaque();
                    stack.push(id);
                }
            }
            TealOp::AppGlobalPut => {
                last_box_check = None;
                last_global_check = None;
                let val = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                // Dead-store elimination: an earlier unobserved put to the exact same valid
                // constant key with the same AVM slot type in the same branch epoch is dead.
                if let Expr::ConstBytes(kb) = table.expr(key)
                    && kb.len() <= 64
                    && let Some(&(prev_idx, prev_epoch, prev_val)) =
                        global_cache.unobserved_puts.get(&key)
                    && prev_epoch == branch_epoch
                    && let (Some(t1), Some(t2)) = (
                        expr_is_uint(table.expr(prev_val)),
                        expr_is_uint(table.expr(val)),
                    )
                    && t1 == t2
                {
                    let span = func.blocks[b_idx].insts[prev_idx].span.clone();
                    let repl = vec![
                        TealInst {
                            op: TealOp::Pop,
                            span: span.clone(),
                            comment: None,
                        },
                        TealInst {
                            op: TealOp::Pop,
                            span,
                            comment: None,
                        },
                    ];
                    func.blocks[b_idx].insts.splice(prev_idx..=prev_idx, repl);
                    return true;
                }
                global_cache.invalidate_key(&table, key);
                let const_one = table.intern(Expr::ConstInt(1));
                global_cache.vals.insert(key, (val, const_one));
                global_cache
                    .unobserved_puts
                    .insert(key, (i_idx, branch_epoch, val));
            }
            TealOp::AppGlobalDel => {
                last_box_check = None;
                last_global_check = None;
                let key = pop_or_fresh(&mut stack, &mut table);
                global_cache.invalidate_key(&table, key);
            }
            TealOp::AppGlobalGet => {
                last_box_check = None;
                last_global_check = None;
                let key = pop_or_fresh(&mut stack, &mut table);
                if let Some(&(val_id, exists_id)) = global_cache.vals.get(&key)
                    && matches!(table.expr(exists_id), Expr::ConstInt(1))
                    && let Some(v_mat) = find_materialize(&table, val_id, &stack, &slot_vals)
                {
                    let span = func.blocks[b_idx].insts[i_idx].span.clone();
                    let repl = vec![
                        TealInst {
                            op: TealOp::Pop,
                            span: span.clone(),
                            comment: None,
                        },
                        emit_materialize(v_mat, &table, 0, span),
                    ];
                    func.blocks[b_idx].insts.splice(i_idx..=i_idx, repl);
                    return true;
                }
                global_cache.observe_key(&table, key);
                let val_id = table.fresh_opaque();
                stack.push(val_id);
            }
            TealOp::AppGlobalGetEx => {
                last_box_check = None;
                last_global_check = None;
                let key = pop_or_fresh(&mut stack, &mut table);
                let app_id = pop_or_fresh(&mut stack, &mut table);
                if is_current_app_id(&table, app_id) {
                    if let Some(&(val_id, exists_id)) = global_cache.vals.get(&key)
                        && let (Some(v_mat), Some(e_mat)) = (
                            find_materialize(&table, val_id, &stack, &slot_vals),
                            find_materialize(&table, exists_id, &stack, &slot_vals),
                        )
                    {
                        let span = func.blocks[b_idx].insts[i_idx].span.clone();
                        let repl = vec![
                            TealInst {
                                op: TealOp::Pop,
                                span: span.clone(),
                                comment: None,
                            },
                            TealInst {
                                op: TealOp::Pop,
                                span: span.clone(),
                                comment: None,
                            },
                            emit_materialize(v_mat, &table, 0, span.clone()),
                            emit_materialize(e_mat, &table, 1, span),
                        ];
                        func.blocks[b_idx].insts.splice(i_idx..=i_idx, repl);
                        return true;
                    }
                    global_cache.observe_key(&table, key);
                    let val_id = table.fresh_opaque();
                    let exists_id = table.fresh_opaque();
                    global_cache.vals.insert(key, (val_id, exists_id));
                    last_global_check = Some((key, exists_id));
                    stack.push(val_id);
                    stack.push(exists_id);
                } else {
                    global_cache.observe_key(&table, key);
                    let val_id = table.fresh_opaque();
                    let exists_id = table.fresh_opaque();
                    stack.push(val_id);
                    stack.push(exists_id);
                }
            }
            TealOp::BoxExtract => {
                last_box_check = None;
                let len = pop_or_fresh(&mut stack, &mut table);
                let start = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                let id = if let Some(&cached) = box_cache.extracts.get(&(key, start, len)) {
                    cached
                } else {
                    let fresh = table.intern(Expr::BoxExtract(key, start, len, box_cache.epoch));
                    box_cache.extracts.insert((key, start, len), fresh);
                    fresh
                };
                record_cand(id, 3, &stack, &slot_vals, branch_epoch);
                stack.push(id);
            }
            TealOp::BoxGet => {
                let key = pop_or_fresh(&mut stack, &mut table);
                if let Some(&(val_id, exists_id)) = box_cache.gets.get(&key)
                    && let (Some(v_mat), Some(e_mat)) = (
                        find_materialize(&table, val_id, &stack, &slot_vals),
                        find_materialize(&table, exists_id, &stack, &slot_vals),
                    )
                {
                    let span = func.blocks[b_idx].insts[i_idx].span.clone();
                    let repl = vec![
                        TealInst {
                            op: TealOp::Pop,
                            span: span.clone(),
                            comment: None,
                        },
                        emit_materialize(v_mat, &table, 0, span.clone()),
                        emit_materialize(e_mat, &table, 1, span),
                    ];
                    func.blocks[b_idx].insts.splice(i_idx..=i_idx, repl);
                    return true;
                }
                let val_id = table.fresh_opaque();
                let exists_id = table.fresh_opaque();
                box_cache.gets.insert(key, (val_id, exists_id));
                last_box_check = Some((key, exists_id, true));
                stack.push(val_id);
                stack.push(exists_id);
            }
            TealOp::BoxLen => {
                let key = pop_or_fresh(&mut stack, &mut table);
                if let Some(&(len_id, exists_id)) = box_cache.lens.get(&key)
                    && let (Some(l_mat), Some(e_mat)) = (
                        find_materialize(&table, len_id, &stack, &slot_vals),
                        find_materialize(&table, exists_id, &stack, &slot_vals),
                    )
                {
                    let span = func.blocks[b_idx].insts[i_idx].span.clone();
                    let repl = vec![
                        TealInst {
                            op: TealOp::Pop,
                            span: span.clone(),
                            comment: None,
                        },
                        emit_materialize(l_mat, &table, 0, span.clone()),
                        emit_materialize(e_mat, &table, 1, span),
                    ];
                    func.blocks[b_idx].insts.splice(i_idx..=i_idx, repl);
                    return true;
                }
                let len_id = table.fresh_opaque();
                let exists_id = table.fresh_opaque();
                box_cache.lens.insert(key, (len_id, exists_id));
                last_box_check = Some((key, exists_id, false));
                stack.push(len_id);
                stack.push(exists_id);
            }
            TealOp::Assert => {
                let cond = pop_or_fresh(&mut stack, &mut table);
                if let Some((key, exists_id, is_get)) = last_box_check.take()
                    && cond == exists_id
                {
                    let const_one = table.intern(Expr::ConstInt(1));
                    if is_get {
                        if let Some(entry) = box_cache.gets.get_mut(&key) {
                            entry.1 = const_one;
                        }
                    } else if let Some(entry) = box_cache.lens.get_mut(&key) {
                        entry.1 = const_one;
                    }
                }
                if let Some((key, exists_id)) = last_global_check.take()
                    && cond == exists_id
                {
                    let const_one = table.intern(Expr::ConstInt(1));
                    if let Some(entry) = global_cache.vals.get_mut(&key) {
                        entry.1 = const_one;
                    }
                }
            }
            TealOp::BoxPut => {
                last_box_check = None;
                let val = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
                let const_one = table.intern(Expr::ConstInt(1));
                box_cache.gets.insert(key, (val, const_one));
            }
            TealOp::BoxResize => {
                last_box_check = None;
                let new_size = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
                let const_one = table.intern(Expr::ConstInt(1));
                box_cache.lens.insert(key, (new_size, const_one));
            }
            TealOp::BoxCreate => {
                last_box_check = None;
                let _size = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
                let created = table.fresh_opaque();
                stack.push(created);
            }
            TealOp::BoxDel => {
                last_box_check = None;
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
                let existed = table.fresh_opaque();
                stack.push(existed);
            }
            TealOp::BoxReplace => {
                last_box_check = None;
                let _val = pop_or_fresh(&mut stack, &mut table);
                let _start = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
            }
            TealOp::BoxSplice => {
                last_box_check = None;
                let _val = pop_or_fresh(&mut stack, &mut table);
                let _del_len = pop_or_fresh(&mut stack, &mut table);
                let _start = pop_or_fresh(&mut stack, &mut table);
                let key = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_key(&table, key);
            }
            TealOp::AppBoxPut => {
                last_box_check = None;
                let _val = pop_or_fresh(&mut stack, &mut table);
                let _key = pop_or_fresh(&mut stack, &mut table);
                let _app_id = pop_or_fresh(&mut stack, &mut table);
                box_cache.invalidate_all();
            }
            TealOp::AppBoxCreate
            | TealOp::AppBoxDel
            | TealOp::AppBoxReplace
            | TealOp::AppBoxResize
            | TealOp::AppBoxSplice => {
                last_box_check = None;
                if let StackEffect::Normal { pops, pushes, .. } =
                    op.stack_effect(|lbl| callee_sigs.get(lbl).copied())
                {
                    for _ in 0..pops {
                        let _ = pop_or_fresh(&mut stack, &mut table);
                    }
                    for _ in 0..pushes {
                        let id = table.fresh_opaque();
                        stack.push(id);
                    }
                }
                box_cache.invalidate_all();
            }
            TealOp::ItxnSubmit => {
                last_box_check = None;
                last_global_check = None;
                box_cache.invalidate_all();
                global_cache.invalidate_all();
            }
            _ => {
                last_box_check = None;
                last_global_check = None;
                match op.stack_effect(|lbl| callee_sigs.get(lbl).copied()) {
                    StackEffect::ControlFlow => break,
                    StackEffect::Normal { pops, pushes, .. } => {
                        for _ in 0..pops {
                            let _ = pop_or_fresh(&mut stack, &mut table);
                        }
                        for _ in 0..pushes {
                            let id = table.fresh_opaque();
                            stack.push(id);
                        }
                    }
                }
            }
        }
    }

    // 1. Prefer zero-cost reuse: replace any occurrence whose value is already live in a
    //    frame slot or sitting on the evaluation stack below its operands (no new local slot!).
    for &val_id in &cand_order {
        let occs = &occurrences[&val_id];
        for occ in occs {
            if let Some(s) = occ.live_slot {
                let span = func.blocks[b_idx].insts[occ.inst_idx].span.clone();
                let mut repl = Vec::with_capacity(occ.pops + 1);
                for _ in 0..occ.pops {
                    repl.push(TealInst {
                        op: TealOp::Pop,
                        span: span.clone(),
                        comment: None,
                    });
                }
                repl.push(TealInst {
                    op: TealOp::FrameDig(s),
                    span,
                    comment: None,
                });
                func.blocks[b_idx]
                    .insts
                    .splice(occ.inst_idx..=occ.inst_idx, repl);
                return true;
            }
            if let Some(d) = occ.stack_depth {
                let span = func.blocks[b_idx].insts[occ.inst_idx].span.clone();
                let mut repl = Vec::with_capacity(occ.pops + 1);
                for _ in 0..occ.pops {
                    repl.push(TealInst {
                        op: TealOp::Pop,
                        span: span.clone(),
                        comment: None,
                    });
                }
                repl.push(TealInst {
                    op: if d == 0 { TealOp::Dup } else { TealOp::Dig(d) },
                    span,
                    comment: None,
                });
                func.blocks[b_idx]
                    .insts
                    .splice(occ.inst_idx..=occ.inst_idx, repl);
                return true;
            }
        }
    }

    // 2. Frame-slot-backed CSE for repeated pure expressions (reclaimed to stack `dup`/`dig`
    //    by `liveness_frame_opt` and `lstack`).
    if usize::from(func.locals) >= MAX_LOCAL_SLOTS {
        return false;
    }

    for &val_id in &cand_order {
        let occs = &occurrences[&val_id];
        if occs.len() < 2 {
            continue;
        }
        let uses = occs.len();
        let no_branch_between = occs[0].branch_epoch == occs[1].branch_epoch;
        let is_log_dup = occs[0].next_is_log && occs[1].next_is_log;

        let profitable = match table.expr(val_id) {
            Expr::SetBit(..) => true,
            Expr::Concat(parts) => {
                uses >= 3
                    || is_log_dup
                    || parts.len() >= 3
                    || parts.iter().any(|&p| {
                        table.is_compound(p)
                            || matches!(table.expr(p), Expr::ConstBytes(b) if b.len() >= 2)
                    })
                    || no_branch_between
            }
            Expr::Extract(..) | Expr::Substring(..) => uses >= 3 || no_branch_between,
            Expr::BoxExtract(..) => true,
            _ => false,
        };
        if !profitable {
            continue;
        }

        let tmp = func.locals as i8;
        func.locals += 1;

        // Replace later occurrences in reverse order so earlier indices stay valid.
        for occ in occs[1..].iter().rev() {
            let span = func.blocks[b_idx].insts[occ.inst_idx].span.clone();
            let mut repl = Vec::with_capacity(occ.pops + 1);
            for _ in 0..occ.pops {
                repl.push(TealInst {
                    op: TealOp::Pop,
                    span: span.clone(),
                    comment: None,
                });
            }
            repl.push(TealInst {
                op: TealOp::FrameDig(tmp),
                span,
                comment: None,
            });
            func.blocks[b_idx]
                .insts
                .splice(occ.inst_idx..=occ.inst_idx, repl);
        }

        // Save result right after the first occurrence.
        let first_idx = occs[0].inst_idx;
        let first_span = func.blocks[b_idx].insts[first_idx].span.clone();
        func.blocks[b_idx].insts.splice(
            (first_idx + 1)..(first_idx + 1),
            [
                TealInst {
                    op: TealOp::Dup,
                    span: first_span.clone(),
                    comment: None,
                },
                TealInst {
                    op: TealOp::FrameBury(tmp),
                    span: first_span,
                    comment: None,
                },
            ],
        );
        return true;
    }

    false
}

/// Checks whether a small, branch-free terminal block `tail` (such as a tail-merged
/// `concat; log; pushint 1; retsub` block) computes a `Concat` or `SetBit` expression
/// that already exists in `occurrences`, so duplicating `tail` into the predecessor
/// unlocks CSE / `dup; log; log` folding.
fn tail_block_has_cse_hit(
    tail: &crate::ir::TealBlock,
    base_table: &ExprTable,
    base_stack: &[ValId],
    base_slots: &HashMap<i8, ValId>,
    occurrences: &HashMap<ValId, Vec<Occurrence>>,
) -> bool {
    let real: Vec<&TealOp> = tail
        .insts
        .iter()
        .filter(|inst| !matches!(inst.op, TealOp::Comment(_)))
        .map(|inst| &inst.op)
        .collect();
    if real.is_empty() || real.len() > 8 {
        return false;
    }
    if !matches!(real.last(), Some(TealOp::RetSub | TealOp::Return)) {
        return false;
    }
    if real.iter().any(|op| {
        matches!(
            op,
            TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::CallSub(_)
        )
    }) {
        return false;
    }

    let mut table = base_table.clone();
    let mut stack = base_stack.to_vec();
    let mut slot_vals = base_slots.clone();

    let pop_or_fresh = |stack: &mut Vec<ValId>, table: &mut ExprTable| -> ValId {
        stack.pop().unwrap_or_else(|| table.fresh_opaque())
    };

    for op in real {
        match op {
            TealOp::PushInt(v) => stack.push(table.intern(Expr::ConstInt(*v))),
            TealOp::PushBytes(b) => stack.push(table.intern(Expr::ConstBytes(b.clone()))),
            TealOp::FrameDig(s) => {
                let id = *slot_vals
                    .entry(*s)
                    .or_insert_with(|| table.intern(Expr::SlotInit(*s)));
                stack.push(id);
            }
            TealOp::FrameBury(s) => {
                let v = pop_or_fresh(&mut stack, &mut table);
                slot_vals.insert(*s, v);
            }
            TealOp::Pop => {
                let _ = pop_or_fresh(&mut stack, &mut table);
            }
            TealOp::Dup => {
                let Some(&v) = stack.last() else {
                    return false;
                };
                stack.push(v);
            }
            TealOp::Swap => {
                let len = stack.len();
                if len < 2 {
                    return false;
                }
                stack.swap(len - 1, len - 2);
            }
            TealOp::Dig(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return false;
                }
                let v = stack[stack.len() - 1 - d];
                stack.push(v);
            }
            TealOp::Cover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return false;
                }
                let v = stack.pop().unwrap();
                let pos = stack.len() - d;
                stack.insert(pos, v);
            }
            TealOp::Uncover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return false;
                }
                let pos = stack.len() - 1 - d;
                let v = stack.remove(pos);
                stack.push(v);
            }
            TealOp::Concat => {
                let rhs = pop_or_fresh(&mut stack, &mut table);
                let lhs = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern_concat(lhs, rhs);
                if occurrences.contains_key(&id) {
                    return true;
                }
                stack.push(id);
            }
            TealOp::SetBit => {
                let val = pop_or_fresh(&mut stack, &mut table);
                let idx = pop_or_fresh(&mut stack, &mut table);
                let base = pop_or_fresh(&mut stack, &mut table);
                let id = table.intern(Expr::SetBit(base, idx, val));
                if occurrences.contains_key(&id) {
                    return true;
                }
                stack.push(id);
            }
            TealOp::Log | TealOp::Assert => {
                let _ = pop_or_fresh(&mut stack, &mut table);
            }
            TealOp::RetSub | TealOp::Return => break,
            _ => return false,
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use crate::ir::{TealBlock, TealFn, TealOp, TealProgram};
    use crate::opt::optimize_program;

    #[test]
    fn cse_folds_repeated_event_logs_to_dup_log_log_and_flattens_associative_concat() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Load `a` and `b` once into frame slots (as real ABI routers do).
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        bb0.push(TealOp::FrameBury(1));
        // Emit identical event payload `(0x0b6325ed || (b || a))` twice consecutively.
        let prefix = vec![0x0b, 0x63, 0x25, 0xed];
        for _ in 0..2 {
            bb0.push(TealOp::PushBytes(prefix.clone()));
            bb0.push(TealOp::FrameDig(1));
            bb0.push(TealOp::FrameDig(0));
            bb0.push(TealOp::Concat);
            bb0.push(TealOp::Concat);
            bb0.push(TealOp::Log);
        }
        // Emit `(0x0002 || b) || a` and `0x0002 || (b || a)` — associatively equal!
        bb0.push(TealOp::PushBytes(vec![0x00, 0x02]));
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);

        bb0.push(TealOp::PushBytes(vec![0x00, 0x02]));
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);

        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 2,
                blocks: vec![bb0],
            }],
        );

        optimize_program(&mut prog);

        let ops: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        let concat_count = ops.iter().filter(|op| matches!(op, TealOp::Concat)).count();
        let log_count = ops.iter().filter(|op| matches!(op, TealOp::Log)).count();
        assert_eq!(log_count, 4, "all 4 logs must be preserved: {ops:?}");
        assert!(
            concat_count <= 4,
            "expected associative CSE to collapse 8 concats to <= 4, got {concat_count}: {ops:?}"
        );
        // First two consecutive identical logs collapse directly to `dup; log; log`.
        assert!(
            ops.windows(3)
                .any(|w| matches!(w, [TealOp::Dup, TealOp::Log, TealOp::Log])),
            "expected `dup; log; log` for consecutive identical events: {ops:?}"
        );
    }

    #[test]
    fn cse_does_not_deduplicate_across_mutating_state_writes() {
        // 1. After `AppGlobalPut("k", "new")`, the second read may forward `"new"` (never
        //    reusing the pre-mutation value of `"k"`).
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushBytes(b"k".to_vec()));
        bb0.push(TealOp::AppGlobalGet);
        bb0.push(TealOp::PushBytes(b"x".to_vec()));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushBytes(b"k".to_vec()));
        bb0.push(TealOp::PushBytes(b"new".to_vec()));
        bb0.push(TealOp::AppGlobalPut);
        bb0.push(TealOp::PushBytes(b"k".to_vec()));
        bb0.push(TealOp::AppGlobalGet);
        bb0.push(TealOp::PushBytes(b"x".to_vec()));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        optimize_program(&mut prog);

        let ops: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        assert!(
            ops.iter()
                .any(|op| matches!(op, TealOp::PushBytes(b) if b == b"newx")),
            "post-put read should forward \"new\" rather than reusing pre-put value: {ops:?}"
        );

        // 2. Across an unknown mutation (`AppGlobalDel("k")`), both reads & concats MUST stay.
        let mut bb1 = TealBlock::new("approval_bb0");
        bb1.push(TealOp::PushBytes(b"k".to_vec()));
        bb1.push(TealOp::AppGlobalGet);
        bb1.push(TealOp::PushBytes(b"x".to_vec()));
        bb1.push(TealOp::Concat);
        bb1.push(TealOp::Log);
        bb1.push(TealOp::PushBytes(b"k".to_vec()));
        bb1.push(TealOp::AppGlobalDel);
        bb1.push(TealOp::PushBytes(b"k".to_vec()));
        bb1.push(TealOp::AppGlobalGet);
        bb1.push(TealOp::PushBytes(b"x".to_vec()));
        bb1.push(TealOp::Concat);
        bb1.push(TealOp::Log);
        bb1.push(TealOp::PushInt(1));
        bb1.push(TealOp::RetSub);

        let mut prog2 = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb1],
            }],
        );
        optimize_program(&mut prog2);
        let ops2: Vec<&TealOp> = prog2.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        assert_eq!(
            ops2.iter()
                .filter(|op| matches!(op, TealOp::AppGlobalGet))
                .count(),
            2,
            "both AppGlobalGet reads across AppGlobalDel must stay: {ops2:?}"
        );
        assert_eq!(
            ops2.iter().filter(|op| matches!(op, TealOp::Concat)).count(),
            2,
            "concat on mutable state must not be CSE'd across AppGlobalDel: {ops2:?}"
        );
    }

    #[test]
    fn cse_caches_box_reads_and_honors_box_and_itxn_barriers() {
        // 1. Repeated `box_extract` on same key with no mutation -> eliminated to 1.
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushBytes(b"box".to_vec()));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BoxExtract);
        bb0.push(TealOp::Log);
        // Unrelated mutation on a distinct constant key `"other"` must NOT invalidate `"box"`.
        bb0.push(TealOp::PushBytes(b"other".to_vec()));
        bb0.push(TealOp::PushBytes(b"abc".to_vec()));
        bb0.push(TealOp::BoxPut);
        bb0.push(TealOp::PushBytes(b"box".to_vec()));
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BoxExtract);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );
        optimize_program(&mut prog);
        let ops: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        let extract_count = ops
            .iter()
            .filter(|op| matches!(op, TealOp::BoxExtract))
            .count();
        assert_eq!(
            extract_count, 1,
            "expected duplicate box_extract across distinct-key box_put to be CSE'd: {ops:?}"
        );

        // 2. Barriers (`box_create`, `itxn_submit`, `app_box_put`) MUST prevent box_get reuse.
        let mut bb1 = TealBlock::new("approval_bb0");
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 0));
        bb1.push(TealOp::FrameBury(0));
        // box_get(arg0); assert; log
        bb1.push(TealOp::FrameDig(0));
        bb1.push(TealOp::BoxGet);
        bb1.push(TealOp::Assert);
        bb1.push(TealOp::Log);
        // itxn_submit barrier
        bb1.push(TealOp::ItxnBegin);
        bb1.push(TealOp::ItxnSubmit);
        // box_get(arg0); assert; log (MUST NOT be eliminated!)
        bb1.push(TealOp::FrameDig(0));
        bb1.push(TealOp::BoxGet);
        bb1.push(TealOp::Assert);
        bb1.push(TealOp::Log);
        // app_box_put barrier
        bb1.push(TealOp::Txn("ApplicationID".to_string()));
        bb1.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        bb1.push(TealOp::FrameDig(0));
        bb1.push(TealOp::AppBoxPut);
        // box_get(arg0); assert; log (MUST NOT be eliminated!)
        bb1.push(TealOp::FrameDig(0));
        bb1.push(TealOp::BoxGet);
        bb1.push(TealOp::Assert);
        bb1.push(TealOp::Log);
        bb1.push(TealOp::PushInt(1));
        bb1.push(TealOp::RetSub);

        let mut prog2 = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 1,
                blocks: vec![bb1],
            }],
        );
        optimize_program(&mut prog2);
        let ops2: Vec<&TealOp> = prog2.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        let get_count = ops2
            .iter()
            .filter(|op| matches!(op, TealOp::BoxGet))
            .count();
        assert_eq!(
            get_count, 3,
            "all 3 box_get reads across itxn_submit and app_box_put barriers must be kept: {ops2:?}"
        );
    }

    #[test]
    fn cse_eliminates_dead_global_puts_and_forwards_final_write() {
        let mut bb = TealBlock::new("approval_bb0");
        // Three consecutive writes to "stored": 33 (dead), 22 (dead), 11 (live).
        bb.push(TealOp::PushBytes(b"stored".to_vec()));
        bb.push(TealOp::PushInt(33));
        bb.push(TealOp::AppGlobalPut);
        bb.push(TealOp::PushBytes(b"stored".to_vec()));
        bb.push(TealOp::PushInt(22));
        bb.push(TealOp::AppGlobalPut);
        bb.push(TealOp::PushBytes(b"stored".to_vec()));
        bb.push(TealOp::PushInt(11));
        bb.push(TealOp::AppGlobalPut);
        // Read back "stored" and assert == 11 (must forward 11, not stale 22!).
        bb.push(TealOp::PushInt(0));
        bb.push(TealOp::PushBytes(b"stored".to_vec()));
        bb.push(TealOp::AppGlobalGetEx);
        bb.push(TealOp::Assert);
        bb.push(TealOp::PushInt(11));
        bb.push(TealOp::Eq);
        bb.push(TealOp::Assert);
        bb.push(TealOp::PushInt(1));
        bb.push(TealOp::RetSub);

        let mut prog = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb],
            }],
        );
        optimize_program(&mut prog);
        let ops: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        let put_count = ops
            .iter()
            .filter(|op| matches!(op, TealOp::AppGlobalPut))
            .count();
        let get_ex_count = ops
            .iter()
            .filter(|op| matches!(op, TealOp::AppGlobalGetEx))
            .count();
        assert_eq!(put_count, 1, "only final write should survive: {ops:?}");
        assert_eq!(get_ex_count, 0, "read should be forwarded and folded: {ops:?}");
        assert!(
            ops.iter().any(|op| matches!(op, TealOp::PushInt(11))),
            "final value 11 must be written: {ops:?}"
        );
    }
}
