//! Flow-sensitive abstract interpretation & Sparse Conditional Constant Propagation (SCCP)
//! for `avm-teal-ir`.
//!
//! Tracks exact constants (`Int(u64)`, `Bytes`), symbolic compact byte origins (`Itob`,
//! `BZero`), known byte lengths (`KnownLen`), and uint64 bit-width bounds (`KnownBits`)
//! across both the evaluation stack and physical frame slots across basic blocks.
//!
//! All constant folds strictly enforce AVM v11 trapping semantics (overflow, underflow,
//! div-by-zero, shift > 63, >64-byte BigUInt, >4096-byte concat/bzero, OOB byte/bit
//! indexing) so trapping operations are NEVER folded away.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::ir::{StackEffect, TealFn, TealInst, TealOp, TealProgram};

/// Concrete AVM stack value used by IPCE and interprocedural constant propagation (IPCP).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ConstVal {
    Int(u64),
    Bytes(Vec<u8>),
}

impl ConstVal {
    pub(crate) fn to_push_op(&self) -> TealOp {
        match self {
            Self::Int(v) => TealOp::PushInt(*v),
            Self::Bytes(b) => TealOp::PushBytes(b.clone()),
        }
    }
}

/// Read-only program context passed to SCCP for Interprocedural Constant Evaluation (IPCE)
/// and exact `CallSub` stack-effect tracking.
pub(crate) struct IpceContext<'a> {
    pub fns: HashMap<&'a str, &'a TealFn>,
    pub pure_fns: HashSet<&'a str>,
}

impl<'a> IpceContext<'a> {
    pub(crate) fn from_program(program: &'a TealProgram) -> Self {
        let fns: HashMap<&'a str, &'a TealFn> = program
            .functions
            .iter()
            .map(|f| (f.name.as_str(), f))
            .collect();

        // Greatest fixed point: start with locally pure functions (excluding `no_inline_fns`
        // so `#[inline(never)]` subroutines are never folded away) and remove any function
        // that calls an impure or unknown target.
        let mut pure_fns: HashSet<&'a str> = program
            .functions
            .iter()
            .filter(|f| {
                !program.no_inline_fns.contains(&f.name) && is_locally_pure_for_ipce(f, &fns)
            })
            .map(|f| f.name.as_str())
            .collect();

        loop {
            let mut removed = Vec::new();
            for &name in &pure_fns {
                let func = fns[name];
                let calls_impure = func.blocks.iter().any(|b| {
                    b.insts.iter().any(|inst| match &inst.op {
                        TealOp::CallSub(target) => !pure_fns.contains(target.as_str()),
                        _ => false,
                    })
                });
                if calls_impure {
                    removed.push(name);
                }
            }
            if removed.is_empty() {
                break;
            }
            for name in removed {
                pure_fns.remove(name);
            }
        }

        Self { fns, pure_fns }
    }
}

fn is_locally_pure_for_ipce(func: &TealFn, fns: &HashMap<&str, &TealFn>) -> bool {
    if func.blocks.is_empty() {
        return false;
    }
    let min_slot = -(func.args as i8);
    let max_slot = func.locals as i8;
    for block in &func.blocks {
        for inst in &block.insts {
            let ok = match &inst.op {
                TealOp::PushInt(_)
                | TealOp::PushInts(_)
                | TealOp::PushBytes(_)
                | TealOp::PushBytess(_)
                | TealOp::Pop
                | TealOp::PopN(_)
                | TealOp::Dup
                | TealOp::Dup2
                | TealOp::DupN(_)
                | TealOp::Swap
                | TealOp::Dig(_)
                | TealOp::Bury(_)
                | TealOp::Uncover(_)
                | TealOp::Cover(_)
                | TealOp::Add
                | TealOp::Sub
                | TealOp::Mul
                | TealOp::Div
                | TealOp::Mod
                | TealOp::Exp
                | TealOp::Sqrt
                | TealOp::Addw
                | TealOp::Mulw
                | TealOp::Expw
                | TealOp::Divmodw
                | TealOp::BitwiseAnd
                | TealOp::BitwiseOr
                | TealOp::BitwiseXor
                | TealOp::BitwiseNot
                | TealOp::Shl
                | TealOp::Shr
                | TealOp::Eq
                | TealOp::Ne
                | TealOp::Lt
                | TealOp::Le
                | TealOp::Gt
                | TealOp::Ge
                | TealOp::LogicalAnd
                | TealOp::LogicalOr
                | TealOp::LogicalNot
                | TealOp::Select
                | TealOp::Extract(_, _)
                | TealOp::Extract3
                | TealOp::ExtractUint16
                | TealOp::ExtractUint32
                | TealOp::ExtractUint64
                | TealOp::Replace2(_)
                | TealOp::Replace3
                | TealOp::Substring(_, _)
                | TealOp::Substring3
                | TealOp::GetByte
                | TealOp::SetByte
                | TealOp::GetBit
                | TealOp::SetBit
                | TealOp::Concat
                | TealOp::Len
                | TealOp::BitLen
                | TealOp::BZero
                | TealOp::Itob
                | TealOp::Btoi
                | TealOp::BAdd
                | TealOp::BSub
                | TealOp::BMul
                | TealOp::BDiv
                | TealOp::BMod
                | TealOp::BSqrt
                | TealOp::BLt
                | TealOp::BLe
                | TealOp::BGt
                | TealOp::BGe
                | TealOp::BEq
                | TealOp::BNe
                | TealOp::BAnd
                | TealOp::BOr
                | TealOp::BXor
                | TealOp::BNot
                | TealOp::Sha256
                | TealOp::Sha512_256
                | TealOp::Sha3_256
                | TealOp::Keccak256
                | TealOp::Sha512
                | TealOp::Branch(_)
                | TealOp::BranchZero(_)
                | TealOp::BranchNonZero(_)
                | TealOp::Switch(_)
                | TealOp::Match(_)
                | TealOp::RetSub
                | TealOp::Assert
                | TealOp::Err
                | TealOp::Comment(_) => true,
                TealOp::FrameDig(s) | TealOp::FrameBury(s) => *s >= min_slot && *s < max_slot,
                TealOp::CallSub(target) => fns.contains_key(target.as_str()),
                _ => false,
            };
            if !ok {
                return false;
            }
        }
    }
    true
}

type IpceMemo = HashMap<(String, Vec<ConstVal>), Option<Vec<ConstVal>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompactOrigin {
    Literal,
    Itob(u64),
    BZero(usize),
}

/// Identifies a runtime `Bytes` value created at a specific program point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum BaseRef {
    /// Function argument slot (`s < 0`).
    ArgSlot(i8),
    /// Frame slot value on entry to `block` (after CFG merge).
    BlockEntrySlot { block: usize, slot: i8 },
    /// Value produced by instruction `(block, inst)` in the current function.
    Inst { block: usize, inst: usize },
    /// Deterministic interned sub-slice anchor (used when passing a proper sub-slice
    /// into a pure callee); lifts back to its parent slice via [`SliceInterner`].
    Synthetic(u32),
}

/// Symbolic byte position within a [`BaseRef`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum SymPos {
    /// Exact constant byte offset from start of `base`.
    Const(usize),
    /// Exact length of `base` (`len(base)`).
    BaseLen,
    /// Dynamic 16-bit big-endian offset read from `extract_uint16(base, off)`.
    DynOff16(usize),
}

/// Symbolic boolean condition that, when asserted true, proves a [`SymFacts`] entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SymCond {
    /// Proves `len(base) == len`.
    LenEq { base: BaseRef, len: usize },
    /// Proves `bitlen(base) <= max_bits`.
    BitLenLe { base: BaseRef, max_bits: u64 },
    /// Proves `extract_uint16(base, off) == val` (`base[off..off+2] == val.to_be_bytes()`).
    ConstU16At { base: BaseRef, off: usize, val: u16 },
    /// Proves `extract_uint16(base, 0) + 2 == len(base)` (ARC-4 `byte[]`/`string` header).
    Arc4ByteArray { base: BaseRef },
}

/// Deterministic append-only interner mapping `(parent_base, start, end)` to `BaseRef::Synthetic(id)`.
#[derive(Default)]
struct SliceInterner {
    to_id: HashMap<(BaseRef, SymPos, SymPos), u32>,
    entries: Vec<(BaseRef, SymPos, SymPos)>,
}

impl SliceInterner {
    fn intern(&mut self, base: BaseRef, start: SymPos, end: SymPos) -> BaseRef {
        if let Some(&id) = self.to_id.get(&(base, start, end)) {
            return BaseRef::Synthetic(id);
        }
        let id = self.entries.len() as u32;
        self.entries.push((base, start, end));
        self.to_id.insert((base, start, end), id);
        BaseRef::Synthetic(id)
    }

    fn parent_of(&self, id: u32) -> Option<(BaseRef, SymPos, SymPos)> {
        self.entries.get(id as usize).copied()
    }
}

/// Path-sensitive symbolic facts proven by `assert`s along all incoming paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SymFacts {
    known_len: BTreeMap<BaseRef, usize>,
    max_bitlen: BTreeMap<BaseRef, u64>,
    const_u16: BTreeMap<(BaseRef, usize), u16>,
    arc4_byte_arrays: BTreeSet<BaseRef>,
    /// 1-byte slices guaranteed to be canonical ARC-4 booleans (`0x00` or `0x80`).
    canonical_bool: BTreeSet<BaseRef>,
}

impl SymFacts {
    fn meet(&mut self, other: &Self) -> bool {
        let mut changed = false;

        let before_kl = self.known_len.len();
        self.known_len
            .retain(|k, v| other.known_len.get(k) == Some(v));
        if self.known_len.len() != before_kl {
            changed = true;
        }

        let mut new_mb = BTreeMap::new();
        for (&k, &v1) in &self.max_bitlen {
            if let Some(&v2) = other.max_bitlen.get(&k) {
                let m = v1.max(v2);
                new_mb.insert(k, m);
                if m != v1 {
                    changed = true;
                }
            } else {
                changed = true;
            }
        }
        if new_mb.len() != self.max_bitlen.len() {
            changed = true;
        }
        self.max_bitlen = new_mb;

        let before_u16 = self.const_u16.len();
        self.const_u16
            .retain(|k, v| other.const_u16.get(k) == Some(v));
        if self.const_u16.len() != before_u16 {
            changed = true;
        }

        let before_arr = self.arc4_byte_arrays.len();
        self.arc4_byte_arrays
            .retain(|k| other.arc4_byte_arrays.contains(k));
        if self.arc4_byte_arrays.len() != before_arr {
            changed = true;
        }

        let before_bool = self.canonical_bool.len();
        self.canonical_bool
            .retain(|k| other.canonical_bool.contains(k));
        if self.canonical_bool.len() != before_bool {
            changed = true;
        }

        changed
    }

    fn merge_from_callee(&mut self, callee_facts: &Self) {
        for (&k, &v) in &callee_facts.known_len {
            self.known_len.entry(k).or_insert(v);
        }
        for (&k, &v) in &callee_facts.max_bitlen {
            self.max_bitlen
                .entry(k)
                .and_modify(|old| *old = (*old).min(v))
                .or_insert(v);
        }
        for (&k, &v) in &callee_facts.const_u16 {
            self.const_u16.entry(k).or_insert(v);
        }
        for &k in &callee_facts.arc4_byte_arrays {
            self.arc4_byte_arrays.insert(k);
        }
        for &k in &callee_facts.canonical_bool {
            self.canonical_bool.insert(k);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BlockState {
    slots: BTreeMap<i8, AbsVal>,
    facts: SymFacts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum AbsVal {
    Int(u64),
    Bytes {
        data: Vec<u8>,
        origin: CompactOrigin,
    },
    KnownLen(usize),
    /// Byte slice composed of `prefix` leading zero bytes followed by `payload_len` arbitrary
    /// bytes (e.g., `bzero(8) || itob(x)`). Has total length `prefix + payload_len` and
    /// `bitlen <= payload_len * 8`.
    ZeroPadded {
        prefix: usize,
        payload_len: usize,
        payload_slice: Option<(BaseRef, usize)>,
    },
    /// Unknown uint64 guaranteed to be `<= max` (covers booleans `MaxVal(1)`,
    /// `getbyte` `MaxVal(255)`, `extract_uint16` `MaxVal(65535)`, `extract_uint32`
    /// `MaxVal(u32::MAX)`, `bitlen` of `MaxVal(m)` -> `MaxVal(bitlen(m))`, etc.).
    MaxVal(u64),
    /// Contiguous byte slice `base[start..end]` of runtime `Bytes` value `base`.
    Slice {
        base: BaseRef,
        start: SymPos,
        end: SymPos,
        known_len: Option<usize>,
    },
    /// Big-endian integer extracted from `base[off..off+width]` (`width` in `1..=8`).
    ExtractInt {
        base: BaseRef,
        off: usize,
        width: u8,
    },
    /// 8-byte `itob(ExtractInt { base, off, width })` (`width` in `1..=7`):
    /// `8 - width` leading zero bytes followed by `base[off..off+width]`.
    ZeroPaddedExtract {
        base: BaseRef,
        off: usize,
        width: u8,
    },
    /// `ExtractInt { base, off, width } + add` (used to detect `extract_uint16(b, 0) + 2 == len(b)`).
    ExtractIntPlus {
        base: BaseRef,
        off: usize,
        width: u8,
        add: usize,
    },
    /// Symbolic byte length `end - start` of `Slice { base, start, end }`.
    SliceLen {
        base: BaseRef,
        start: SymPos,
        end: SymPos,
    },
    /// `bitlen(base)` with optional static upper bound `max_val`.
    BitLenOf {
        base: BaseRef,
        max_val: Option<u64>,
    },
    /// `getbit(base, 0)` extracted from a canonical 1-byte ARC-4 bool (`0x00`/`0x80`).
    BitZeroOf(BaseRef),
    /// Boolean condition proving a [`SymCond`] fact when asserted true.
    CondFact(SymCond),
    Unknown,
}

impl AbsVal {
    fn lit_bytes(data: Vec<u8>) -> Self {
        Self::Bytes {
            data,
            origin: CompactOrigin::Literal,
        }
    }

    fn full_base(base: BaseRef, known_len: Option<usize>) -> Self {
        Self::Slice {
            base,
            start: SymPos::Const(0),
            end: SymPos::BaseLen,
            known_len,
        }
    }

    fn known_len(&self) -> Option<usize> {
        match self {
            Self::Bytes { data, .. } => Some(data.len()),
            Self::KnownLen(n) => Some(*n),
            Self::ZeroPadded {
                prefix,
                payload_len,
                ..
            } => Some(prefix + payload_len),
            Self::Slice { known_len, .. } => *known_len,
            Self::ZeroPaddedExtract { .. } => Some(8),
            _ => None,
        }
    }

    fn is_all_zero_bytes(&self) -> Option<usize> {
        match self {
            Self::Bytes { data, .. } if data.iter().all(|&b| b == 0) => Some(data.len()),
            _ => None,
        }
    }

    fn known_max(&self) -> Option<u64> {
        match self {
            Self::Int(v) => Some(*v),
            Self::MaxVal(m) => Some(*m),
            Self::ExtractInt { width, .. } => Some(width_max(*width)),
            Self::ExtractIntPlus { width, add, .. } => {
                width_max(*width).checked_add(*add as u64)
            }
            Self::SliceLen { .. } => Some(4096),
            Self::BitLenOf { max_val, .. } => *max_val,
            Self::BitZeroOf(_) | Self::CondFact(_) => Some(1),
            _ => None,
        }
    }

    fn known_max_with_facts(&self, facts: &SymFacts) -> Option<u64> {
        if let Self::ExtractInt {
            base,
            off: 0,
            width,
        } = *self
            && facts.known_len.get(&base) == Some(&(usize::from(width)))
            && let Some(&mb) = facts.max_bitlen.get(&base)
        {
            let bit_bound = if mb == 0 {
                0
            } else if mb >= 64 {
                u64::MAX
            } else {
                (1u64 << mb) - 1
            };
            return Some(width_max(width).min(bit_bound));
        }
        self.known_max()
    }

    fn is_full_base(&self, facts: &SymFacts) -> Option<BaseRef> {
        match *self {
            Self::Slice {
                base,
                start: SymPos::Const(0),
                end: SymPos::BaseLen,
                ..
            } => Some(base),
            Self::Slice {
                base,
                start: SymPos::Const(0),
                end: SymPos::Const(e),
                ..
            } if facts.known_len.get(&base) == Some(&e) => Some(base),
            _ => None,
        }
    }

    fn meet(&self, other: &Self) -> Self {
        if self == other {
            return self.clone();
        }
        if let (Some(l1), Some(l2)) = (self.known_len(), other.known_len())
            && l1 == l2
        {
            return Self::KnownLen(l1);
        }
        if let (Some(m1), Some(m2)) = (self.known_max(), other.known_max()) {
            return Self::MaxVal(m1.max(m2));
        }
        Self::Unknown
    }
}

fn width_max(width: u8) -> u64 {
    match width {
        0 => 0,
        1..=7 => (1u64 << (width * 8)) - 1,
        _ => u64::MAX,
    }
}

fn compute_slice_len(
    base: BaseRef,
    start: SymPos,
    end: SymPos,
    facts: &SymFacts,
) -> Option<usize> {
    match (start, end) {
        (SymPos::Const(s), SymPos::Const(e)) => e.checked_sub(s),
        (SymPos::Const(s), SymPos::BaseLen) => {
            facts.known_len.get(&base).and_then(|&n| n.checked_sub(s))
        }
        _ => None,
    }
}

fn try_lift_slice(mut val: AbsVal, facts: &SymFacts, interner: &SliceInterner) -> AbsVal {
    for _ in 0..8 {
        if let Some(BaseRef::Synthetic(id)) = val.is_full_base(facts)
            && let Some((parent_base, ps, pe)) = interner.parent_of(id)
        {
            let kl = compute_slice_len(parent_base, ps, pe, facts);
            val = AbsVal::Slice {
                base: parent_base,
                start: ps,
                end: pe,
                known_len: kl,
            };
        } else {
            break;
        }
    }
    val
}

fn resolve_sym_pos(val: &AbsVal, base: BaseRef, facts: &SymFacts) -> Option<SymPos> {
    match val {
        AbsVal::Int(v) => usize::try_from(*v).ok().map(SymPos::Const),
        AbsVal::SliceLen {
            base: b,
            start: SymPos::Const(0),
            end: SymPos::BaseLen,
        } if *b == base => Some(SymPos::BaseLen),
        AbsVal::ExtractInt {
            base: b,
            off,
            width: 2,
        } if *b == base => {
            if let Some(&c) = facts.const_u16.get(&(*b, *off)) {
                Some(SymPos::Const(usize::from(c)))
            } else {
                Some(SymPos::DynOff16(*off))
            }
        }
        _ => None,
    }
}

fn apply_assert_fact(
    cond: &AbsVal,
    stack: &mut [AbsVal],
    slots: &mut BTreeMap<i8, AbsVal>,
    facts: &mut SymFacts,
) {
    let AbsVal::CondFact(c) = *cond else {
        return;
    };
    match c {
        SymCond::LenEq { base, len } => {
            facts.known_len.insert(base, len);
            let refine = |v: &mut AbsVal| {
                if let AbsVal::Slice {
                    base: b,
                    start: SymPos::Const(0),
                    end: SymPos::BaseLen,
                    known_len,
                } = v
                    && *b == base
                {
                    *known_len = Some(len);
                }
            };
            for v in stack.iter_mut() {
                refine(v);
            }
            for v in slots.values_mut() {
                refine(v);
            }
        }
        SymCond::BitLenLe { base, max_bits } => {
            facts
                .max_bitlen
                .entry(base)
                .and_modify(|old| *old = (*old).min(max_bits))
                .or_insert(max_bits);
        }
        SymCond::ConstU16At { base, off, val } => {
            facts.const_u16.insert((base, off), val);
        }
        SymCond::Arc4ByteArray { base } => {
            facts.arc4_byte_arrays.insert(base);
        }
    }
}

fn seed_block_entry_slots(b_idx: usize, slots: &mut BTreeMap<i8, AbsVal>) {
    for (&s, val) in slots.iter_mut() {
        match *val {
            AbsVal::Unknown => {
                *val = AbsVal::full_base(BaseRef::BlockEntrySlot { block: b_idx, slot: s }, None);
            }
            AbsVal::KnownLen(n) => {
                *val = AbsVal::full_base(
                    BaseRef::BlockEntrySlot { block: b_idx, slot: s },
                    Some(n),
                );
            }
            _ => {}
        }
    }
}

fn rematerializable_op(func: &TealFn, base: BaseRef) -> Option<TealOp> {
    if let BaseRef::Inst { block, inst } = base {
        match &func.blocks[block].insts[inst].op {
            op @ (TealOp::Txn(_) | TealOp::Global(_)) => Some(op.clone()),
            op @ TealOp::Arg(_) => Some(op.clone()),
            op @ TealOp::Txna(field, _)
                if matches!(
                    field.as_str(),
                    "ApplicationArgs" | "Accounts" | "Assets" | "Applications"
                ) =>
            {
                Some(op.clone())
            }
            _ => None,
        }
    } else {
        None
    }
}

/// Runs one pass of flow-sensitive SCCP, sound AVM constant folding, non-trapping dead-op
/// elimination, symbolic byte-slice reconstruction, and round-trip simplification on a
/// post-allocation [`TealFn`].
pub fn sccp_fn(func: &mut TealFn) -> bool {
    sccp_fn_with_ipce(func, None)
}

/// Same as [`sccp_fn`], but supplies an [`IpceContext`] for interprocedural constant
/// evaluation of pure callees, symbolic callee analysis, and exact `CallSub` stack-effect tracking.
pub(crate) fn sccp_fn_with_ipce(func: &mut TealFn, ipce: Option<&IpceContext<'_>>) -> bool {
    if func.blocks.is_empty() {
        return false;
    }

    let n = func.blocks.len();
    let mut memo: IpceMemo = HashMap::new();
    let mut interner = SliceInterner::default();
    let in_states = compute_in_states(func, ipce, &mut memo, &mut interner);

    // Precompute per-slot `FrameDig` counts and byte-literal frequencies so we can safely
    // forward cheap / already-pooled / single-use byte constants out of frame slots.
    let mut slot_dig_counts: HashMap<i8, usize> = HashMap::new();
    let mut bytes_counts: HashMap<&[u8], usize> = HashMap::new();
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::FrameDig(s) => *slot_dig_counts.entry(*s).or_insert(0) += 1,
                TealOp::PushBytes(b) => *bytes_counts.entry(b.as_slice()).or_insert(0) += 1,
                _ => {}
            }
        }
    }

    let mut safe_one_in_cands: Vec<(usize, HashSet<usize>)> = Vec::new();

    // Rewrite pass using converged `in_states`.
    for b_idx in 0..n {
        let Some(mut state) = in_states[b_idx].clone() else {
            continue;
        };
        seed_block_entry_slots(b_idx, &mut state.slots);
        let BlockState {
            mut slots,
            mut facts,
        } = state;
        let mut stack: Vec<AbsVal> = Vec::new();
        let mut stack_slot_origin: Vec<Option<i8>> = Vec::new();
        // Lowest stack height carried across a mid-block branch so immediate extract/replace
        // rewrites never strand un-cancellable `pop`s across a branch.
        let mut min_local_height: usize = 0;
        // Earliest instruction index in `b_idx` after which `base` sits at TOS.
        let mut tos_anchor: HashMap<BaseRef, usize> = HashMap::new();
        // Track recent length-equality or bitlen-bound facts for non-base fallback refinement.
        let mut last_len_eq_fact: Option<(i8, usize)> = None;
        let mut last_len_eq_stack_top: Option<usize> = None;
        let mut last_bitlen_le_stack_top: Option<u64> = None;

        let real: Vec<usize> = func.blocks[b_idx]
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| !matches!(inst.op, TealOp::Comment(_)))
            .map(|(i, _)| i)
            .collect();

        // Precompute backward min-length trap subsumption per straight-line segment in `b_idx`:
        // `suffix_min_len[k]` maps `base -> M` where some later instruction `j >= k` in the same
        // branchless, side-effect-free segment unconditionally traps if `len(base) < M`.
        let suffix_min_len = compute_suffix_min_len(
            func,
            b_idx,
            &real,
            &slots,
            &facts,
            &mut interner,
            ipce,
            &mut memo,
        );

        let mut rewrite: Option<Rewrite> = None;
        let mut safe_one_in_insts: HashSet<usize> = HashSet::new();

        for (rpos, &i_idx) in real.iter().enumerate() {
            let op = func.blocks[b_idx].insts[i_idx].op.clone();
            let next_real_idx = real.get(rpos + 1).copied();
            let next_op = next_real_idx.map(|j| &func.blocks[b_idx].insts[j].op);

            // 1. Constant-condition `Assert` / `BranchZero` / `BranchNonZero`.
            match &op {
                TealOp::Assert => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    if let AbsVal::Int(v) = cond {
                        if v != 0 {
                            rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                        } else {
                            rewrite = Some(Rewrite::ReplaceAndTruncate(
                                i_idx,
                                vec![TealOp::Pop, TealOp::Err],
                            ));
                        }
                        break;
                    }
                    apply_assert_fact(&cond, &mut stack, &mut slots, &mut facts);
                    if let Some((slot_s, k)) = last_len_eq_fact.take()
                        && matches!(slots.get(&slot_s), None | Some(AbsVal::Unknown))
                    {
                        slots.insert(slot_s, AbsVal::KnownLen(k));
                    }
                    if let Some(k) = last_len_eq_stack_top.take()
                        && matches!(stack.last(), Some(AbsVal::Unknown))
                    {
                        *stack.last_mut().unwrap() = AbsVal::KnownLen(k);
                    }
                    if let Some(max_bits) = last_bitlen_le_stack_top.take()
                        && let Some(AbsVal::MaxVal(old_m)) = stack.last_mut()
                    {
                        let bound = if max_bits == 0 {
                            0
                        } else if max_bits >= 64 {
                            u64::MAX
                        } else {
                            (1u64 << max_bits) - 1
                        };
                        *old_m = (*old_m).min(bound);
                    }
                    if let Some(top) = stack.last()
                        && let Some(base) = top.is_full_base(&facts)
                        && !matches!(base, BaseRef::Synthetic(_))
                    {
                        tos_anchor.entry(base).or_insert(i_idx);
                    }
                    continue;
                }
                TealOp::BranchZero(lbl) => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    last_len_eq_fact = None;
                    last_len_eq_stack_top = None;
                    last_bitlen_le_stack_top = None;
                    if let AbsVal::Int(v) = cond {
                        if v == 0 {
                            rewrite = Some(Rewrite::ReplaceAndTruncate(
                                i_idx,
                                vec![TealOp::Pop, TealOp::Branch(lbl.clone())],
                            ));
                        } else {
                            rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                        }
                        break;
                    }
                    min_local_height = stack.len();
                    if let Some(top) = stack.last()
                        && let Some(base) = top.is_full_base(&facts)
                        && !matches!(base, BaseRef::Synthetic(_))
                    {
                        tos_anchor.entry(base).or_insert(i_idx);
                    }
                    continue;
                }
                TealOp::BranchNonZero(lbl) => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    last_len_eq_fact = None;
                    last_len_eq_stack_top = None;
                    last_bitlen_le_stack_top = None;
                    if let AbsVal::Int(v) = cond {
                        if v != 0 {
                            rewrite = Some(Rewrite::ReplaceAndTruncate(
                                i_idx,
                                vec![TealOp::Pop, TealOp::Branch(lbl.clone())],
                            ));
                        } else {
                            rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                        }
                        break;
                    }
                    min_local_height = stack.len();
                    if let Some(top) = stack.last()
                        && let Some(base) = top.is_full_base(&facts)
                        && !matches!(base, BaseRef::Synthetic(_))
                    {
                        tos_anchor.entry(base).or_insert(i_idx);
                    }
                    continue;
                }
                TealOp::Switch(lbls) => {
                    let idx_val = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    if let AbsVal::Int(v) = idx_val {
                        if let Ok(u) = usize::try_from(v)
                            && let Some(target) = lbls.get(u)
                        {
                            rewrite = Some(Rewrite::ReplaceAndTruncate(
                                i_idx,
                                vec![TealOp::Pop, TealOp::Branch(target.clone())],
                            ));
                        } else {
                            rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                        }
                    }
                    break;
                }
                TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err => break,
                TealOp::Match(_) => break,
                _ => {}
            }

            // Check pattern for `len(slot_s) == K` or `dup; len; K; ==; assert` or
            // `dup; bitlen; K; <=; assert` right before `Assert`:
            last_len_eq_fact = None;
            last_len_eq_stack_top = None;
            last_bitlen_le_stack_top = None;
            if matches!(op, TealOp::Eq) && matches!(next_op, Some(TealOp::Assert)) && rpos >= 3 {
                let op_m1 = &func.blocks[b_idx].insts[real[rpos - 1]].op;
                let op_m2 = &func.blocks[b_idx].insts[real[rpos - 2]].op;
                let op_m3 = &func.blocks[b_idx].insts[real[rpos - 3]].op;
                if let (TealOp::PushInt(k), TealOp::Len) = (op_m1, op_m2) {
                    match op_m3 {
                        TealOp::FrameDig(s) | TealOp::FrameBury(s) => {
                            last_len_eq_fact = Some((*s, *k as usize));
                        }
                        TealOp::Dup => {
                            last_len_eq_stack_top = Some(*k as usize);
                        }
                        _ => {}
                    }
                }
            } else if matches!(op, TealOp::Le)
                && matches!(next_op, Some(TealOp::Assert))
                && rpos >= 3
            {
                let op_m1 = &func.blocks[b_idx].insts[real[rpos - 1]].op;
                let op_m2 = &func.blocks[b_idx].insts[real[rpos - 2]].op;
                let op_m3 = &func.blocks[b_idx].insts[real[rpos - 3]].op;
                if let (TealOp::PushInt(k), TealOp::BitLen, TealOp::Dup) = (op_m1, op_m2, op_m3)
                    && *k <= 64
                {
                    last_bitlen_le_stack_top = Some(*k);
                }
            }

            // 2. Round-trip algebraic identities on the stack:
            //    - `Itob; Btoi` -> no-op (exact for every u64!)
            //    - `Btoi; Itob` when input to `Btoi` has `KnownLen(8)` -> no-op!
            //    - `Btoi; BitLen` when input to `Btoi` has `KnownLen(k)` (`k <= 8`) -> `BitLen`!
            //    - `Btoi; Itob; Extract(8 - k, k)` when input to `Btoi` has `KnownLen(k)` (k in 1..=7) -> no-op!
            //    - `bzero(M); b|` (in either order) when other operand has `KnownLen(N)` with `M <= N <= 64` -> no-op!
            //    - `"" || x` and `x || ""` -> no-op!
            //    - `x; PushInt(M); BitwiseAnd` when `x.known_max() <= Some(M)` and `M` is a low-bits mask -> no-op!
            if matches!(op, TealOp::Btoi)
                && rpos >= 1
                && matches!(func.blocks[b_idx].insts[real[rpos - 1]].op, TealOp::Itob)
            {
                let prev_i = real[rpos - 1];
                rewrite = Some(Rewrite::RemovePair(prev_i, i_idx));
                break;
            }
            if matches!(op, TealOp::Btoi)
                && let Some(top_len) = stack.last().and_then(AbsVal::known_len)
            {
                if top_len <= 8 && matches!(next_op, Some(TealOp::BitLen)) {
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![]));
                    break;
                }
                if top_len == 8 && matches!(next_op, Some(TealOp::Itob)) {
                    rewrite = Some(Rewrite::RemovePair(i_idx, next_real_idx.unwrap()));
                    break;
                }
                // `btoi; dup; bitlen; pushint K; <=; assert; itob` on `KnownLen(8)`
                // -> `dup; bitlen; pushint K; <=; assert` (since `bitlen(btoi(x)) == bitlen(x)`).
                if top_len == 8
                    && rpos + 6 < real.len()
                    && matches!(func.blocks[b_idx].insts[real[rpos + 1]].op, TealOp::Dup)
                    && matches!(func.blocks[b_idx].insts[real[rpos + 2]].op, TealOp::BitLen)
                    && matches!(
                        func.blocks[b_idx].insts[real[rpos + 3]].op,
                        TealOp::PushInt(_)
                    )
                    && matches!(func.blocks[b_idx].insts[real[rpos + 4]].op, TealOp::Le)
                    && matches!(func.blocks[b_idx].insts[real[rpos + 5]].op, TealOp::Assert)
                    && matches!(func.blocks[b_idx].insts[real[rpos + 6]].op, TealOp::Itob)
                {
                    rewrite = Some(Rewrite::RemovePair(i_idx, real[rpos + 6]));
                    break;
                }
                if (1..=7).contains(&top_len)
                    && matches!(next_op, Some(TealOp::Itob))
                    && let Some(&i_ext) = real.get(rpos + 2)
                    && let TealOp::Extract(start, len) = func.blocks[b_idx].insts[i_ext].op
                    && usize::from(len) == top_len
                    && u16::from(start) + u16::from(len) == 8
                {
                    rewrite = Some(Rewrite::RemoveTriple(i_idx, next_real_idx.unwrap(), i_ext));
                    break;
                }
            }
            if matches!(op, TealOp::BOr) && stack.len() >= 2 {
                let a = &stack[stack.len() - 2];
                let b = &stack[stack.len() - 1];
                if let Some(m) = b.is_all_zero_bytes()
                    && a.known_len().is_some_and(|n| m <= n && n <= 64)
                {
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                    break;
                }
                if let Some(m) = a.is_all_zero_bytes()
                    && b.known_len().is_some_and(|n| m <= n && n <= 64)
                {
                    rewrite = Some(Rewrite::ReplaceRange(
                        i_idx..=i_idx,
                        vec![TealOp::Swap, TealOp::Pop],
                    ));
                    break;
                }
            }
            if matches!(op, TealOp::Concat) && stack.len() >= 2 {
                let a = &stack[stack.len() - 2];
                let b = &stack[stack.len() - 1];
                if matches!(b, AbsVal::Bytes { data, .. } if data.is_empty()) {
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![TealOp::Pop]));
                    break;
                }
                if matches!(a, AbsVal::Bytes { data, .. } if data.is_empty()) {
                    rewrite = Some(Rewrite::ReplaceRange(
                        i_idx..=i_idx,
                        vec![TealOp::Swap, TealOp::Pop],
                    ));
                    break;
                }
            }
            if matches!(op, TealOp::BitwiseAnd)
                && rpos >= 1
                && let TealOp::PushInt(mask) = func.blocks[b_idx].insts[real[rpos - 1]].op
                && (mask == u64::MAX || (mask < u64::MAX && (mask + 1).is_power_of_two()))
                && stack.len() >= 2
                && stack[stack.len() - 2]
                    .known_max_with_facts(&facts)
                    .is_some_and(|m| m <= mask)
            {
                let prev_i = real[rpos - 1];
                rewrite = Some(Rewrite::RemovePair(prev_i, i_idx));
                break;
            }

            // 2b. ARC-4 canonical bool round-trip folding:
            //     - `pushint 0; getbit; pushbytes 0x00; pushint 0; uncover 2; setbit`
            //       on a canonical 1-byte bool (`0x00`/`0x80`) -> no-op!
            //     - `pushbytes 0x00; pushint 0; uncover 2; setbit; pushint 0; getbit`
            //       on a `0|1` uint64 (`known_max <= 1`) -> no-op!
            if matches!(op, TealOp::SetBit)
                && rpos >= 5
                && stack.len() >= 3
                && matches!(&stack[stack.len() - 3], AbsVal::Bytes { data, .. } if data.as_slice() == [0u8])
                && matches!(stack[stack.len() - 2], AbsVal::Int(0))
                && let AbsVal::BitZeroOf(src) = stack[stack.len() - 1]
                && facts.canonical_bool.contains(&src)
                && matches!(
                    (
                        &func.blocks[b_idx].insts[real[rpos - 5]].op,
                        &func.blocks[b_idx].insts[real[rpos - 4]].op,
                        &func.blocks[b_idx].insts[real[rpos - 3]].op,
                        &func.blocks[b_idx].insts[real[rpos - 2]].op,
                        &func.blocks[b_idx].insts[real[rpos - 1]].op,
                    ),
                    (
                        TealOp::PushInt(0),
                        TealOp::GetBit,
                        TealOp::PushBytes(b),
                        TealOp::PushInt(0),
                        TealOp::Uncover(2),
                    ) if b.as_slice() == [0u8]
                )
            {
                let start_idx = real[rpos - 5];
                rewrite = Some(Rewrite::ReplaceRange(start_idx..=i_idx, vec![]));
                break;
            }
            if matches!(op, TealOp::GetBit)
                && rpos >= 5
                && stack.len() >= 2
                && matches!(stack[stack.len() - 1], AbsVal::Int(0))
                && let Some(base) = stack[stack.len() - 2].is_full_base(&facts)
                && facts.canonical_bool.contains(&base)
                && matches!(
                    (
                        &func.blocks[b_idx].insts[real[rpos - 5]].op,
                        &func.blocks[b_idx].insts[real[rpos - 4]].op,
                        &func.blocks[b_idx].insts[real[rpos - 3]].op,
                        &func.blocks[b_idx].insts[real[rpos - 2]].op,
                        &func.blocks[b_idx].insts[real[rpos - 1]].op,
                    ),
                    (
                        TealOp::PushBytes(b),
                        TealOp::PushInt(0),
                        TealOp::Uncover(2),
                        TealOp::SetBit,
                        TealOp::PushInt(0),
                    ) if b.as_slice() == [0u8]
                )
            {
                // Ensure the `setbit` itself cannot trap: only safe if `setbit` produced `base`
                // from a `0|1` value. Check via `canonical_bool` produced cleanly (non-trapping):
                // Wait — `setbit` traps if input > 1, so only fold if `setbit` was proven safe!
                // We check that the `setbit` input was `<= 1` by verifying `base` is in `canonical_bool`
                // ONLY when `setbit` had `b.known_max() <= Some(1)` (tracked below).
                let start_idx = real[rpos - 5];
                rewrite = Some(Rewrite::ReplaceRange(start_idx..=i_idx, vec![]));
                break;
            }

            // Record operand count & pre-stack before stepping `op`.
            let pre_stack_len = stack.len();
            // Opt 2: Non-adjacent constant `extract3` / `substring3` / `replace3` -> immediate forms.
            // Never fold `extract3` with `len == 0` because immediate `extract S 0` extracts to end!
            let imm_extract_rewrite: Option<Vec<TealOp>> = match &op {
                TealOp::Extract3
                    if pre_stack_len >= 3 && pre_stack_len - 2 >= min_local_height =>
                {
                    match (&stack[pre_stack_len - 2], &stack[pre_stack_len - 1]) {
                        (AbsVal::Int(si), AbsVal::Int(li))
                            if *si <= 255 && *li >= 1 && *li <= 255 =>
                        {
                            Some(vec![
                                TealOp::Pop,
                                TealOp::Pop,
                                TealOp::Extract(*si as u8, *li as u8),
                            ])
                        }
                        _ => None,
                    }
                }
                TealOp::Substring3
                    if pre_stack_len >= 3 && pre_stack_len - 2 >= min_local_height =>
                {
                    match (&stack[pre_stack_len - 2], &stack[pre_stack_len - 1]) {
                        (AbsVal::Int(si), AbsVal::Int(ei))
                            if *si <= 255 && *ei <= 255 && si <= ei =>
                        {
                            Some(vec![
                                TealOp::Pop,
                                TealOp::Pop,
                                TealOp::Substring(*si as u8, *ei as u8),
                            ])
                        }
                        _ => None,
                    }
                }
                TealOp::Replace3
                    if pre_stack_len >= 3 && pre_stack_len - 2 >= min_local_height =>
                {
                    match &stack[pre_stack_len - 2] {
                        AbsVal::Int(si) if *si <= 255 => Some(vec![
                            TealOp::Swap,
                            TealOp::Pop,
                            TealOp::Replace2(*si as u8),
                        ]),
                        _ => None,
                    }
                }
                _ => None,
            };
            let inline_min_len_req = extract_min_len_req(&op, &stack);
            let mut call_min_len_trap: Option<(BaseRef, usize)> = None;
            let mut op_outcome = step_op(
                &op,
                Some((b_idx, i_idx)),
                &mut stack,
                &mut stack_slot_origin,
                &mut slots,
                &mut facts,
                &mut interner,
                ipce,
                &mut memo,
                0,
                Some(&mut call_min_len_trap),
            );
            min_local_height = min_local_height.min(stack.len());

            // Forward min-length trap subsumption: if an extract op's ONLY trap is
            // `len(base) < req` and a strictly later instruction in the same straight-line
            // segment already traps whenever `len(base) < req`, the trap is subsumed.
            if !op_outcome.pure_and_non_trapping
                && let Some((base, req)) = inline_min_len_req
                && suffix_min_len[rpos + 1]
                    .get(&base)
                    .is_some_and(|&later_req| later_req >= req)
            {
                op_outcome.pure_and_non_trapping = true;
            }

            if op_outcome.pure_and_non_trapping
                && op_outcome.pops == 1
                && op_outcome.pushes == 1
                && !matches!(
                    op,
                    TealOp::Dup
                        | TealOp::Swap
                        | TealOp::Dig(_)
                        | TealOp::Bury(_)
                        | TealOp::Cover(_)
                        | TealOp::Uncover(_)
                )
            {
                safe_one_in_insts.insert(i_idx);
            }

            // Dead-output pure `CallSub` whose ONLY trap is `len(base) < req`, followed
            // immediately by `returns` consecutive `Pop`s and subsumed by a later extract
            // requiring `len(base) >= req` in the same straight-line segment -> `[Pop; args]`.
            if matches!(op, TealOp::CallSub(_))
                && op_outcome.pushes > 0
                && let Some((base, req)) = call_min_len_trap
                && rpos + op_outcome.pushes < real.len()
                && (1..=op_outcome.pushes).all(|off| {
                    matches!(func.blocks[b_idx].insts[real[rpos + off]].op, TealOp::Pop)
                })
                && suffix_min_len[rpos + 1 + op_outcome.pushes]
                    .get(&base)
                    .is_some_and(|&later_req| later_req >= req)
            {
                let end_idx = real[rpos + op_outcome.pushes];
                let pops = vec![TealOp::Pop; op_outcome.pops];
                rewrite = Some(Rewrite::ReplaceRange(i_idx..=end_idx, pops));
                break;
            }

            // 3b. Pure void `CallSub` proven non-trapping by IPCE (`returns == 0`) -> `[Pop; args]`.
            if matches!(op, TealOp::CallSub(_))
                && op_outcome.pure_and_non_trapping
                && op_outcome.pushes == 0
            {
                let pops = vec![TealOp::Pop; op_outcome.pops];
                rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, pops));
                break;
            }

            // 3c. Pure multi-return `CallSub` (`returns >= 2`) proven constant by IPCE.
            if matches!(op, TealOp::CallSub(_))
                && op_outcome.pure_and_non_trapping
                && op_outcome.pushes >= 2
                && pre_stack_len >= op_outcome.pops
                && stack.len() == pre_stack_len - op_outcome.pops + op_outcome.pushes
            {
                let ret_slice = &stack[stack.len() - op_outcome.pushes..];
                let mut push_ops = Vec::with_capacity(op_outcome.pushes);
                let mut all_ok = true;
                for v in ret_slice {
                    match v {
                        AbsVal::Int(n) => push_ops.push(TealOp::PushInt(*n)),
                        AbsVal::Bytes {
                            data,
                            origin: CompactOrigin::Literal,
                        } if data.len() <= 64 => push_ops.push(TealOp::PushBytes(data.clone())),
                        _ => {
                            all_ok = false;
                            break;
                        }
                    }
                }
                if all_ok {
                    let mut repl = vec![TealOp::Pop; op_outcome.pops];
                    repl.extend(push_ops);
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl));
                    break;
                }
            }

            // 4. Dead pure non-trapping op followed immediately by `Pop`:
            //    Replace `(op, Pop)` with `[Pop; pops]` so `Pop` cascades cleanly through
            //    folded pure expressions without ever removing trapping or side-effecting ops!
            if let Some(pop_idx) = next_real_idx
                && matches!(func.blocks[b_idx].insts[pop_idx].op, TealOp::Pop)
                && op_outcome.pure_and_non_trapping
                && op_outcome.pushes == 1
                && !matches!(
                    op,
                    TealOp::PushInt(_)
                        | TealOp::PushBytes(_)
                        | TealOp::IntC(_)
                        | TealOp::ByteC(_)
                        | TealOp::FrameDig(_)
                        | TealOp::Dup
                )
            {
                let pops = vec![TealOp::Pop; op_outcome.pops];
                rewrite = Some(Rewrite::ReplaceTwo(i_idx, pop_idx, pops));
                break;
            }

            // 5. Constant folding rewrite: if a non-constant, non-trivial op produced a known
            //    constant without trapping, replace it with `[Pop; pops] + [PushConst]`.
            if op_outcome.pure_and_non_trapping
                && op_outcome.pushes == 1
                && pre_stack_len >= op_outcome.pops
                && stack.len() == pre_stack_len - op_outcome.pops + 1
                && !matches!(
                    op,
                    TealOp::PushInt(_)
                        | TealOp::PushBytes(_)
                        | TealOp::IntC(_)
                        | TealOp::ByteC(_)
                        | TealOp::Dup
                        | TealOp::Swap
                        | TealOp::Dig(_)
                        | TealOp::Bury(_)
                        | TealOp::Cover(_)
                        | TealOp::Uncover(_)
                        | TealOp::FrameDig(_)
                )
            {
                let top = stack.last().unwrap();
                let materialized: Option<TealOp> = match top {
                    AbsVal::Int(v) => Some(TealOp::PushInt(*v)),
                    AbsVal::Bytes {
                        data,
                        origin: CompactOrigin::Literal,
                    } if should_materialize_bytes(&op, data) => Some(TealOp::PushBytes(data.clone())),
                    _ => None,
                };
                if let Some(const_op) = materialized {
                    let mut repl = vec![TealOp::Pop; op_outcome.pops];
                    repl.push(const_op);
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl));
                    break;
                }
            }

            // 5b. Symbolic byte-slice reconstruction (`arc4_decode -> arc4_encode` fusion):
            //     If `CallSub`, `Concat`, `SetBit`, or `Itob` reconstructed a validated full `base`
            //     (or `CallSub`/`Concat` reconstructed a contiguous sub-slice `base[s..e]`),
            //     replace it with `[Pop; pops]` + load of `base` (+ optional `Extract(s, l)`).
            let eligible_for_slice_mat =
                matches!(op, TealOp::CallSub(_) | TealOp::Concat | TealOp::SetBit)
                    || (matches!(op, TealOp::Itob)
                        && rpos >= 1
                        && matches!(
                            func.blocks[b_idx].insts[real[rpos - 1]].op,
                            TealOp::ExtractUint64 | TealOp::Btoi
                        ));
            if op_outcome.pure_and_non_trapping
                && op_outcome.pushes == 1
                && pre_stack_len >= op_outcome.pops
                && stack.len() == pre_stack_len - op_outcome.pops + 1
                && eligible_for_slice_mat
            {
                let top = stack.last().unwrap();
                let target_slice: Option<(BaseRef, Option<(u8, u8)>)> =
                    if let Some(base) = top.is_full_base(&facts) {
                        if !matches!(base, BaseRef::Synthetic(_)) {
                            Some((base, None))
                        } else {
                            None
                        }
                    } else if matches!(op, TealOp::CallSub(_) | TealOp::Concat)
                        && let AbsVal::Slice {
                            base,
                            start: SymPos::Const(s),
                            end: SymPos::Const(e),
                            ..
                        } = *top
                        && !matches!(base, BaseRef::Synthetic(_))
                        && s <= 255
                        && e > s
                        && e - s <= 255
                    {
                        Some((base, Some((s as u8, (e - s) as u8))))
                    } else {
                        None
                    };

                if let Some((base, sub_ext)) = target_slice {
                    let rem_stack = pre_stack_len - op_outcome.pops;
                    // Materialization priority:
                    // (1) Already in a live frame slot `s`
                    // (2) Already sitting on the stack below the popped operands
                    // (3) Save via `Dup; FrameBury(tmp)` at its intra-block `tos_anchor`
                    // (4) Pure transaction-constant re-materialization (`TxnA`/`Txn`/`Global`)
                    let live_slot = slots
                        .iter()
                        .find(|(_, v)| v.is_full_base(&facts) == Some(base))
                        .map(|(&s, _)| s);
                    let stack_depth = (0..rem_stack)
                        .rev()
                        .find(|&k| stack[k].is_full_base(&facts) == Some(base))
                        .map(|k| rem_stack - 1 - k)
                        .filter(|&d| d <= 255);

                    let mut repl = vec![TealOp::Pop; op_outcome.pops];
                    let maybe_rw = if let Some(s) = live_slot {
                        repl.push(TealOp::FrameDig(s));
                        if let Some((es, el)) = sub_ext {
                            repl.push(TealOp::Extract(es, el));
                        }
                        Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl))
                    } else if let Some(d) = stack_depth {
                        repl.push(if d == 0 {
                            TealOp::Dup
                        } else {
                            TealOp::Dig(d as u8)
                        });
                        if let Some((es, el)) = sub_ext {
                            repl.push(TealOp::Extract(es, el));
                        }
                        Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl))
                    } else if let Some(&anchor_idx) = tos_anchor.get(&base)
                        && anchor_idx < i_idx
                        && func.locals < 127
                    {
                        let tmp = func.locals as i8;
                        func.locals += 1;
                        repl.push(TealOp::FrameDig(tmp));
                        if let Some((es, el)) = sub_ext {
                            repl.push(TealOp::Extract(es, el));
                        }
                        Some(Rewrite::ReplaceAndSaveBase {
                            anchor_idx,
                            tmp_slot: tmp,
                            replace_idx: i_idx,
                            ops: repl,
                        })
                    } else if let Some(remat) = rematerializable_op(func, base) {
                        repl.push(remat);
                        if let Some((es, el)) = sub_ext {
                            repl.push(TealOp::Extract(es, el));
                        }
                        Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl))
                    } else {
                        None
                    };

                    if let Some(rw) = maybe_rw {
                        rewrite = Some(rw);
                        break;
                    }
                }
            }

            // 5c. Fold non-adjacent constant `extract3`/`substring3`/`replace3` to immediate form.
            if let Some(repl) = imm_extract_rewrite {
                rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, repl));
                break;
            }

            // Record TOS anchor for any newly produced/exposed full base in this block.
            if let Some(top) = stack.last()
                && let Some(base) = top.is_full_base(&facts)
                && !matches!(base, BaseRef::Synthetic(_))
            {
                tos_anchor.entry(base).or_insert(i_idx);
            }

            // 6. Constant replacement for `FrameDig(s)` when `slots[s]` is a known
            //    small int (`< 128`, 2 B == `frame_dig`), empty/1-byte literal, single-use
            //    byte literal, or an already-repeated byte literal (will pool to <= 2 B).
            if let TealOp::FrameDig(s) = op
                && let Some(val) = slots.get(&s)
            {
                let digs = slot_dig_counts.get(&s).copied().unwrap_or(0);
                let repl_op = match val {
                    AbsVal::Int(v) if *v < 128 => Some(TealOp::PushInt(*v)),
                    AbsVal::Bytes {
                        data,
                        origin: CompactOrigin::Literal,
                    } if data.is_empty()
                        || (data.len() == 1 && digs <= 4)
                        || (data.len() <= 64
                            && (digs == 1
                                || bytes_counts.get(data.as_slice()).copied().unwrap_or(0)
                                    >= 2)) =>
                    {
                        Some(TealOp::PushBytes(data.clone()))
                    }
                    _ => None,
                };
                if let Some(new_op) = repl_op {
                    rewrite = Some(Rewrite::ReplaceRange(i_idx..=i_idx, vec![new_op]));
                    break;
                }
            }
        }

        if let Some(rw) = rewrite {
            apply_rewrite(&mut func.blocks[b_idx].insts, rw);
            // Re-run from scratch on next outer iteration so CFG & liveness stay in sync.
            return true;
        }

        if !safe_one_in_insts.is_empty() {
            safe_one_in_cands.push((b_idx, safe_one_in_insts));
        }
    }

    drop(bytes_counts);

    // If no local SCCP rewrite fired, eliminate any dead SCCP-proven non-trapping 1-in 1-out op
    // (such as subsumed `extract 0 8` / `extract 8 8` whose result was only permuted via
    // `cover`/`uncover` and later popped).
    if !safe_one_in_cands.is_empty() {
        let sigs: HashMap<String, (u8, u8)> = ipce
            .map(|c| {
                c.fns
                    .iter()
                    .map(|(&name, f)| (name.to_string(), (f.args, f.returns)))
                    .collect()
            })
            .unwrap_or_default();
        for (b_idx, safe_set) in safe_one_in_cands {
            if crate::opt::eliminate_dead_permuted_stack_slots_block(
                &mut func.blocks[b_idx],
                &sigs,
                Some(&safe_set),
            ) {
                return true;
            }
        }
    }

    false
}

enum Rewrite {
    ReplaceRange(std::ops::RangeInclusive<usize>, Vec<TealOp>),
    ReplaceAndTruncate(usize, Vec<TealOp>),
    RemovePair(usize, usize),
    RemoveTriple(usize, usize, usize),
    ReplaceTwo(usize, usize, Vec<TealOp>),
    ReplaceAndSaveBase {
        anchor_idx: usize,
        tmp_slot: i8,
        replace_idx: usize,
        ops: Vec<TealOp>,
    },
}

fn apply_rewrite(insts: &mut Vec<TealInst>, rw: Rewrite) {
    match rw {
        Rewrite::ReplaceRange(range, ops) => {
            let start = *range.start();
            let span = insts[start].span.clone();
            let repl: Vec<TealInst> = ops
                .into_iter()
                .map(|op| TealInst {
                    op,
                    span: span.clone(),
                    comment: None,
                })
                .collect();
            insts.splice(range, repl);
        }
        Rewrite::ReplaceAndTruncate(start, ops) => {
            let span = insts[start].span.clone();
            insts.truncate(start);
            for op in ops {
                insts.push(TealInst {
                    op,
                    span: span.clone(),
                    comment: None,
                });
            }
        }
        Rewrite::RemovePair(i0, i1) => {
            insts.remove(i1);
            insts.remove(i0);
        }
        Rewrite::RemoveTriple(i0, i1, i2) => {
            insts.remove(i2);
            insts.remove(i1);
            insts.remove(i0);
        }
        Rewrite::ReplaceTwo(i0, i1, ops) => {
            let span = insts[i0].span.clone();
            let repl: Vec<TealInst> = ops
                .into_iter()
                .map(|op| TealInst {
                    op,
                    span: span.clone(),
                    comment: None,
                })
                .collect();
            // Remove `i1` first (leaving comments between `i0` and `i1` intact), then replace `i0`.
            insts.remove(i1);
            insts.splice(i0..=i0, repl);
        }
        Rewrite::ReplaceAndSaveBase {
            anchor_idx,
            tmp_slot,
            replace_idx,
            ops,
        } => {
            debug_assert!(anchor_idx < replace_idx);
            let repl_span = insts[replace_idx].span.clone();
            let repl: Vec<TealInst> = ops
                .into_iter()
                .map(|op| TealInst {
                    op,
                    span: repl_span.clone(),
                    comment: None,
                })
                .collect();
            insts.splice(replace_idx..=replace_idx, repl);

            let anchor_span = insts[anchor_idx].span.clone();
            let save_ops = [TealOp::Dup, TealOp::FrameBury(tmp_slot)]
                .into_iter()
                .map(|op| TealInst {
                    op,
                    span: anchor_span.clone(),
                    comment: None,
                });
            insts.splice((anchor_idx + 1)..(anchor_idx + 1), save_ops);
        }
    }
}

fn should_materialize_bytes(op: &TealOp, data: &[u8]) -> bool {
    if data.len() > 4096 {
        return false;
    }
    match op {
        // Never materialize standalone `Itob` or `BZero` into wide byte literals.
        TealOp::Itob | TealOp::BZero => false,
        // Compact slices / small arithmetic / bitwise results (<= 8 bytes) are strictly smaller
        // or equal to recomputing them.
        TealOp::Extract(_, _)
        | TealOp::Extract3
        | TealOp::Substring(_, _)
        | TealOp::Substring3
        | TealOp::Replace2(_)
        | TealOp::Replace3
        | TealOp::SetByte
        | TealOp::SetBit => data.len() <= 16,
        TealOp::Concat => data.len() <= 4096,
        TealOp::BAdd
        | TealOp::BSub
        | TealOp::BMul
        | TealOp::BDiv
        | TealOp::BMod
        | TealOp::BSqrt
        | TealOp::BAnd
        | TealOp::BOr
        | TealOp::BXor
        | TealOp::BNot => data.len() <= 8,
        TealOp::Sha256 | TealOp::Sha512_256 | TealOp::Sha3_256 | TealOp::Keccak256 => {
            data.len() <= 32
        }
        TealOp::CallSub(_) => data.len() <= 64,
        _ => false,
    }
}

fn meet_slot_maps(
    dst: &mut BTreeMap<i8, AbsVal>,
    src: &BTreeMap<i8, AbsVal>,
    widen_maxval: bool,
    widen_all: bool,
) -> bool {
    let mut changed = false;
    let keys: Vec<i8> = dst
        .keys()
        .chain(src.keys())
        .copied()
        .collect::<std::collections::BTreeSet<i8>>()
        .into_iter()
        .collect();
    for k in keys {
        let a = dst.get(&k).cloned().unwrap_or(AbsVal::Unknown);
        let b = src.get(&k).cloned().unwrap_or(AbsVal::Unknown);
        let mut m = a.meet(&b);
        if dst.get(&k) != Some(&m) {
            if widen_all || (widen_maxval && matches!(m, AbsVal::MaxVal(_))) {
                m = AbsVal::Unknown;
            }
            if dst.get(&k) != Some(&m) {
                dst.insert(k, m);
                changed = true;
            }
        }
    }
    changed
}

fn meet_block_state(
    dst: &mut BlockState,
    src: &BlockState,
    widen_maxval: bool,
    widen_all: bool,
) -> bool {
    let mut changed = meet_slot_maps(&mut dst.slots, &src.slots, widen_maxval, widen_all);
    changed |= dst.facts.meet(&src.facts);
    changed
}

struct StepOutcome {
    pops: usize,
    pushes: usize,
    pure_and_non_trapping: bool,
}

fn pop_val(stack: &mut Vec<AbsVal>, origins: &mut Vec<Option<i8>>) -> (AbsVal, Option<i8>) {
    let v = stack.pop().unwrap_or(AbsVal::Unknown);
    let o = origins.pop().unwrap_or(None);
    (v, o)
}

fn push_val(stack: &mut Vec<AbsVal>, origins: &mut Vec<Option<i8>>, v: AbsVal, o: Option<i8>) {
    stack.push(v);
    origins.push(o);
}

const MAX_SYM_CALLEE_DEPTH: usize = 8;

#[allow(clippy::too_many_arguments)]
fn step_op(
    op: &TealOp,
    inst_loc: Option<(usize, usize)>,
    stack: &mut Vec<AbsVal>,
    origins: &mut Vec<Option<i8>>,
    slots: &mut BTreeMap<i8, AbsVal>,
    facts: &mut SymFacts,
    interner: &mut SliceInterner,
    ipce: Option<&IpceContext<'_>>,
    memo: &mut IpceMemo,
    sym_depth: usize,
    call_min_len_trap: Option<&mut Option<(BaseRef, usize)>>,
) -> StepOutcome {
    let fresh_base = |known_len: Option<usize>| -> AbsVal {
        if let Some((block, inst)) = inst_loc {
            AbsVal::full_base(BaseRef::Inst { block, inst }, known_len)
        } else {
            known_len.map_or(AbsVal::Unknown, AbsVal::KnownLen)
        }
    };

    match op {
        TealOp::PushInt(v) => {
            push_val(stack, origins, AbsVal::Int(*v), None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::PushBytes(b) => {
            push_val(stack, origins, AbsVal::lit_bytes(b.clone()), None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::PushInts(vs) => {
            for &v in vs {
                push_val(stack, origins, AbsVal::Int(v), None);
            }
            StepOutcome {
                pops: 0,
                pushes: vs.len(),
                pure_and_non_trapping: true,
            }
        }
        TealOp::PushBytess(bs) => {
            for b in bs {
                push_val(stack, origins, AbsVal::lit_bytes(b.clone()), None);
            }
            StepOutcome {
                pops: 0,
                pushes: bs.len(),
                pure_and_non_trapping: true,
            }
        }
        TealOp::FrameDig(s) => {
            let v = slots.get(s).cloned().unwrap_or(AbsVal::Unknown);
            push_val(stack, origins, v, Some(*s));
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::FrameBury(s) => {
            let (v, _) = pop_val(stack, origins);
            slots.insert(*s, v);
            StepOutcome {
                pops: 1,
                pushes: 0,
                pure_and_non_trapping: false,
            }
        }
        TealOp::Pop => {
            pop_val(stack, origins);
            StepOutcome {
                pops: 1,
                pushes: 0,
                pure_and_non_trapping: false,
            }
        }
        TealOp::PopN(n) => {
            for _ in 0..*n {
                pop_val(stack, origins);
            }
            StepOutcome {
                pops: usize::from(*n),
                pushes: 0,
                pure_and_non_trapping: false,
            }
        }
        TealOp::Dup => {
            let v = stack.last().cloned().unwrap_or(AbsVal::Unknown);
            let o = origins.last().copied().flatten();
            push_val(stack, origins, v, o);
            StepOutcome {
                pops: 1,
                pushes: 2,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Dup2 => {
            let len = stack.len();
            let v0 = if len >= 2 {
                stack[len - 2].clone()
            } else {
                AbsVal::Unknown
            };
            let o0 = if len >= 2 { origins[len - 2] } else { None };
            let v1 = stack.last().cloned().unwrap_or(AbsVal::Unknown);
            let o1 = origins.last().copied().flatten();
            push_val(stack, origins, v0, o0);
            push_val(stack, origins, v1, o1);
            StepOutcome {
                pops: 2,
                pushes: 4,
                pure_and_non_trapping: true,
            }
        }
        TealOp::DupN(n) => {
            let v = stack.last().cloned().unwrap_or(AbsVal::Unknown);
            let o = origins.last().copied().flatten();
            for _ in 0..*n {
                push_val(stack, origins, v.clone(), o);
            }
            StepOutcome {
                pops: 1,
                pushes: 1 + usize::from(*n),
                pure_and_non_trapping: true,
            }
        }
        TealOp::Swap => {
            let len = stack.len();
            if len >= 2 {
                stack.swap(len - 1, len - 2);
                origins.swap(len - 1, len - 2);
            }
            StepOutcome {
                pops: 2,
                pushes: 2,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Dig(n) => {
            let d = usize::from(*n);
            let (v, o) = if stack.len() > d {
                let idx = stack.len() - 1 - d;
                (stack[idx].clone(), origins[idx])
            } else {
                (AbsVal::Unknown, None)
            };
            push_val(stack, origins, v, o);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Uncover(n) => {
            let d = usize::from(*n);
            if stack.len() > d {
                let idx = stack.len() - 1 - d;
                let v = stack.remove(idx);
                let o = origins.remove(idx);
                stack.push(v);
                origins.push(o);
            }
            StepOutcome {
                pops: d + 1,
                pushes: d + 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Cover(n) => {
            let d = usize::from(*n);
            if stack.len() > d {
                let v = stack.pop().unwrap();
                let o = origins.pop().unwrap();
                let idx = stack.len() - d;
                stack.insert(idx, v);
                origins.insert(idx, o);
            }
            StepOutcome {
                pops: d + 1,
                pushes: d + 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Bury(n) => {
            let d = usize::from(*n);
            if d >= 1 && stack.len() > d {
                let v = stack.pop().unwrap();
                let o = origins.pop().unwrap();
                let idx = stack.len() - d;
                stack[idx] = v;
                origins[idx] = o;
            } else if d == 0 && !stack.is_empty() {
                let _ = stack.pop();
                let _ = origins.pop();
            }
            StepOutcome {
                pops: d + 1,
                pushes: d,
                pure_and_non_trapping: true,
            }
        }

        // --- Known-length & bounded transaction & global fields ---
        TealOp::Txn(f) => {
            let v = match f.as_str() {
                "Sender" | "Receiver" | "RekeyTo" | "CloseRemainderTo" | "AssetSender"
                | "AssetReceiver" | "AssetCloseTo" | "FreezeAssetAccount" | "TxID" => {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, 32);
                        AbsVal::full_base(base, Some(32))
                    } else {
                        AbsVal::KnownLen(32)
                    }
                }
                "Note" | "Lease" | "ApprovalProgram" | "ClearStateProgram" => fresh_base(None),
                "NumAppArgs" | "NumAccounts" | "NumAssets" | "NumApplications" | "NumLogs"
                | "GroupIndex" => AbsVal::MaxVal(65535),
                _ => AbsVal::Unknown,
            };
            push_val(stack, origins, v, None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Arg(_) => {
            push_val(stack, origins, fresh_base(None), None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }
        TealOp::Txna(f, _) => {
            let v = match f.as_str() {
                "ApplicationArgs" | "Logs" => fresh_base(None),
                "Accounts" => {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, 32);
                        AbsVal::full_base(base, Some(32))
                    } else {
                        AbsVal::KnownLen(32)
                    }
                }
                _ => AbsVal::Unknown,
            };
            push_val(stack, origins, v, None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }
        TealOp::Global(f) => {
            let v = match f.as_str() {
                "ZeroAddress" | "CurrentApplicationAddress" | "CreatorAddress" | "GroupID" => {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, 32);
                        AbsVal::full_base(base, Some(32))
                    } else {
                        AbsVal::KnownLen(32)
                    }
                }
                "GroupSize" => AbsVal::MaxVal(65535),
                _ => AbsVal::Unknown,
            };
            push_val(stack, origins, v, None);
            StepOutcome {
                pops: 0,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }

        // --- Storage reads that produce fresh Bytes bases ---
        TealOp::AppGlobalGet => {
            pop_val(stack, origins);
            push_val(stack, origins, fresh_base(None), None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }
        TealOp::AppLocalGet => {
            pop_val(stack, origins);
            pop_val(stack, origins);
            push_val(stack, origins, fresh_base(None), None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }
        TealOp::BoxGet => {
            pop_val(stack, origins);
            push_val(stack, origins, fresh_base(None), None);
            push_val(stack, origins, AbsVal::MaxVal(1), None);
            StepOutcome {
                pops: 1,
                pushes: 2,
                pure_and_non_trapping: false,
            }
        }
        TealOp::AppGlobalGetEx => {
            pop_val(stack, origins);
            pop_val(stack, origins);
            push_val(stack, origins, fresh_base(None), None);
            push_val(stack, origins, AbsVal::MaxVal(1), None);
            StepOutcome {
                pops: 2,
                pushes: 2,
                pure_and_non_trapping: false,
            }
        }
        TealOp::AppLocalGetEx => {
            pop_val(stack, origins);
            pop_val(stack, origins);
            pop_val(stack, origins);
            push_val(stack, origins, fresh_base(None), None);
            push_val(stack, origins, AbsVal::MaxVal(1), None);
            StepOutcome {
                pops: 3,
                pushes: 2,
                pure_and_non_trapping: false,
            }
        }

        // --- Uint64 unary ops ---
        TealOp::LogicalNot => {
            let (a, _) = pop_val(stack, origins);
            let res = match a {
                AbsVal::Int(v) => AbsVal::Int(u64::from(v == 0)),
                _ => AbsVal::MaxVal(1),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::BitwiseNot => {
            let (a, _) = pop_val(stack, origins);
            let res = match a {
                AbsVal::Int(v) => AbsVal::Int(!v),
                _ => AbsVal::Unknown,
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Sqrt => {
            let (a, _) = pop_val(stack, origins);
            let res = match a {
                AbsVal::Int(v) => AbsVal::Int(isqrt_u64(v)),
                _ => AbsVal::MaxVal(u64::from(u32::MAX)),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }

        // --- Uint64 binary ops ---
        TealOp::Add
        | TealOp::Sub
        | TealOp::Mul
        | TealOp::Div
        | TealOp::Mod
        | TealOp::Exp
        | TealOp::Shl
        | TealOp::Shr
        | TealOp::BitwiseAnd
        | TealOp::BitwiseOr
        | TealOp::BitwiseXor
        | TealOp::Eq
        | TealOp::Ne
        | TealOp::Lt
        | TealOp::Le
        | TealOp::Gt
        | TealOp::Ge
        | TealOp::LogicalAnd
        | TealOp::LogicalOr => {
            let (b, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = eval_uint_or_eq_binop(op, &a, &b, facts);
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }

        // --- Select ---
        TealOp::Select => {
            let (c, _) = pop_val(stack, origins);
            let (b, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let res = match c {
                AbsVal::Int(v) => {
                    if v != 0 {
                        b
                    } else {
                        a
                    }
                }
                _ => a.meet(&b),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }

        // --- Byte conversions & queries ---
        TealOp::Len => {
            let (a, _) = pop_val(stack, origins);
            let res = if let Some(n) = a.known_len() {
                AbsVal::Int(n as u64)
            } else if let AbsVal::Slice {
                base,
                start,
                end,
                known_len: None,
            } = a
            {
                if start == SymPos::Const(2)
                    && end == SymPos::BaseLen
                    && facts.arc4_byte_arrays.contains(&base)
                {
                    AbsVal::ExtractInt {
                        base,
                        off: 0,
                        width: 2,
                    }
                } else {
                    AbsVal::SliceLen { base, start, end }
                }
            } else {
                AbsVal::MaxVal(4096)
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::BitLen => {
            let (a, _) = pop_val(stack, origins);
            let res = match a {
                AbsVal::Int(v) => AbsVal::Int(u64::from(64 - v.leading_zeros())),
                AbsVal::Bytes { ref data, .. } => AbsVal::Int(bytes_bitlen(data) as u64),
                AbsVal::MaxVal(m) => AbsVal::MaxVal(u64::from(64 - m.leading_zeros())),
                AbsVal::KnownLen(n) => AbsVal::MaxVal((n * 8) as u64),
                AbsVal::ZeroPadded { payload_len, .. } => AbsVal::MaxVal((payload_len * 8) as u64),
                AbsVal::ZeroPaddedExtract { width, .. } => AbsVal::MaxVal(u64::from(width) * 8),
                AbsVal::Slice {
                    base, known_len, ..
                } if a.is_full_base(facts) == Some(base) => {
                    let from_len = known_len.map(|n| (n * 8) as u64);
                    let from_fact = facts.max_bitlen.get(&base).copied();
                    let max_val = match (from_len, from_fact) {
                        (Some(x), Some(y)) => Some(x.min(y)),
                        (Some(x), None) | (None, Some(x)) => Some(x),
                        (None, None) => None,
                    };
                    AbsVal::BitLenOf { base, max_val }
                }
                AbsVal::Slice {
                    known_len: Some(n), ..
                } => AbsVal::MaxVal((n * 8) as u64),
                AbsVal::ExtractInt {
                    base,
                    off: 0,
                    width,
                } if facts.known_len.get(&base) == Some(&(usize::from(width))) => {
                    let from_w = u64::from(width) * 8;
                    let max_val = facts
                        .max_bitlen
                        .get(&base)
                        .copied()
                        .map_or(from_w, |f| f.min(from_w));
                    AbsVal::BitLenOf {
                        base,
                        max_val: Some(max_val),
                    }
                }
                AbsVal::ExtractInt { width, .. } => AbsVal::MaxVal(u64::from(width) * 8),
                _ => AbsVal::Unknown,
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Itob => {
            let (a, _) = pop_val(stack, origins);
            let res = match a {
                AbsVal::Int(v) => AbsVal::Bytes {
                    data: v.to_be_bytes().to_vec(),
                    origin: CompactOrigin::Itob(v),
                },
                AbsVal::ExtractInt {
                    base,
                    off,
                    width: 8,
                } => try_lift_slice(
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(off),
                        end: SymPos::Const(off + 8),
                        known_len: Some(8),
                    },
                    facts,
                    interner,
                ),
                AbsVal::ExtractInt { base, off, width } if (1..=7).contains(&width) => {
                    AbsVal::ZeroPaddedExtract { base, off, width }
                }
                _ => AbsVal::KnownLen(8),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Btoi => {
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match a {
                AbsVal::Bytes { ref data, .. } if data.len() <= 8 => {
                    let mut v = 0u64;
                    for &byte in data {
                        v = (v << 8) | u64::from(byte);
                    }
                    (AbsVal::Int(v), true)
                }
                AbsVal::Slice {
                    known_len: Some(0), ..
                } => (AbsVal::Int(0), true),
                AbsVal::Slice {
                    base,
                    start: SymPos::Const(s0),
                    known_len: Some(w),
                    ..
                } if (1..=8).contains(&w) => (
                    AbsVal::ExtractInt {
                        base,
                        off: s0,
                        width: w as u8,
                    },
                    true,
                ),
                AbsVal::KnownLen(0) => (AbsVal::Int(0), true),
                AbsVal::KnownLen(n) if n <= 8 => {
                    let max_v = if n == 8 {
                        u64::MAX
                    } else {
                        (1u64 << (n * 8)) - 1
                    };
                    (AbsVal::MaxVal(max_v), true)
                }
                AbsVal::ZeroPadded {
                    prefix,
                    payload_len,
                    ..
                } if prefix + payload_len <= 8 => {
                    let max_v = if payload_len >= 8 {
                        u64::MAX
                    } else if payload_len == 0 {
                        0
                    } else {
                        (1u64 << (payload_len * 8)) - 1
                    };
                    (AbsVal::MaxVal(max_v), true)
                }
                AbsVal::ZeroPaddedExtract { base, off, width } => (
                    AbsVal::ExtractInt { base, off, width },
                    true,
                ),
                _ => (AbsVal::Unknown, false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::BZero => {
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match a {
                AbsVal::Int(n) if n <= 4096 => (
                    AbsVal::Bytes {
                        data: vec![0u8; n as usize],
                        origin: CompactOrigin::BZero(n as usize),
                    },
                    true,
                ),
                _ => (AbsVal::Unknown, false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Concat => {
            let (b_raw, _) = pop_val(stack, origins);
            let (a_raw, _) = pop_val(stack, origins);
            let a = try_lift_slice(a_raw, facts, interner);
            let b = try_lift_slice(b_raw, facts, interner);
            let (res, safe) = eval_concat(&a, &b, facts, interner);
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Extract(s, l) => {
            let (a, _) = pop_val(stack, origins);
            let s = usize::from(*s);
            let l = usize::from(*l);
            let (res, safe) = match a {
                AbsVal::Bytes { ref data, .. } => {
                    if l == 0 && s <= data.len() {
                        (AbsVal::lit_bytes(data[s..].to_vec()), true)
                    } else if l > 0 && s + l <= data.len() {
                        (AbsVal::lit_bytes(data[s..s + l].to_vec()), true)
                    } else {
                        (AbsVal::Unknown, false)
                    }
                }
                AbsVal::ZeroPaddedExtract { base, off, width }
                    if s == 8 - usize::from(width) && (l == 0 || l == usize::from(width)) =>
                {
                    let w = usize::from(width);
                    let sl = try_lift_slice(
                        AbsVal::Slice {
                            base,
                            start: SymPos::Const(off),
                            end: SymPos::Const(off + w),
                            known_len: Some(w),
                        },
                        facts,
                        interner,
                    );
                    (sl, true)
                }
                AbsVal::Slice {
                    base,
                    start: SymPos::Const(s0),
                    end,
                    known_len,
                } => {
                    if l == 0 {
                        match end {
                            SymPos::BaseLen => {
                                let new_len = known_len.and_then(|n| n.checked_sub(s));
                                let safe = known_len.is_some_and(|n| s <= n)
                                    || (s == 2 && s0 == 0 && facts.arc4_byte_arrays.contains(&base));
                                (
                                    AbsVal::Slice {
                                        base,
                                        start: SymPos::Const(s0 + s),
                                        end: SymPos::BaseLen,
                                        known_len: new_len,
                                    },
                                    safe,
                                )
                            }
                            SymPos::Const(e0) if s0 + s <= e0 => (
                                try_lift_slice(
                                    AbsVal::Slice {
                                        base,
                                        start: SymPos::Const(s0 + s),
                                        end: SymPos::Const(e0),
                                        known_len: Some(e0 - s0 - s),
                                    },
                                    facts,
                                    interner,
                                ),
                                true,
                            ),
                            _ => (fresh_base(None), false),
                        }
                    } else {
                        let safe = known_len.is_some_and(|n| s + l <= n);
                        (
                            try_lift_slice(
                                AbsVal::Slice {
                                    base,
                                    start: SymPos::Const(s0 + s),
                                    end: SymPos::Const(s0 + s + l),
                                    known_len: Some(l),
                                },
                                facts,
                                interner,
                            ),
                            safe,
                        )
                    }
                }
                _ => {
                    if let Some(n) = a.known_len() {
                        if l > 0 && s + l <= n {
                            (fresh_base(Some(l)), true)
                        } else if l == 0 && s <= n {
                            (fresh_base(Some(n - s)), true)
                        } else if l > 0 {
                            (fresh_base(Some(l)), false)
                        } else {
                            (fresh_base(None), false)
                        }
                    } else if l > 0 {
                        // AVM `extract s l` with l > 0 returns exact length `l` or traps.
                        (fresh_base(Some(l)), false)
                    } else {
                        (fresh_base(None), false)
                    }
                }
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Extract3 => {
            let (l, _) = pop_val(stack, origins);
            let (s, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, s, l) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(si), AbsVal::Int(li)) => {
                    if let (Ok(su), Ok(lu)) = (usize::try_from(si), usize::try_from(li))
                        && su.checked_add(lu).is_some_and(|end| end <= data.len())
                    {
                        (AbsVal::lit_bytes(data[su..su + lu].to_vec()), true)
                    } else {
                        (AbsVal::Unknown, false)
                    }
                }
                (
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len,
                        ..
                    },
                    AbsVal::Int(si),
                    AbsVal::Int(li),
                ) if usize::try_from(si).is_ok() && li <= 4096 => {
                    let su = si as usize;
                    let lu = li as usize;
                    let safe = known_len.is_some_and(|n| su.checked_add(lu).is_some_and(|e| e <= n));
                    let sl = try_lift_slice(
                        AbsVal::Slice {
                            base: *base,
                            start: SymPos::Const(s0 + su),
                            end: SymPos::Const(s0 + su + lu),
                            known_len: Some(lu),
                        },
                        facts,
                        interner,
                    );
                    (sl, safe)
                }
                (_, AbsVal::Int(si), AbsVal::Int(li)) => {
                    if let Some(n) = a.known_len()
                        && let (Ok(su), Ok(lu)) = (usize::try_from(si), usize::try_from(li))
                        && su.checked_add(lu).is_some_and(|end| end <= n)
                    {
                        (fresh_base(Some(lu)), true)
                    } else if li <= 4096 {
                        if let Some((block, inst)) = inst_loc {
                            let base = BaseRef::Inst { block, inst };
                            facts.known_len.insert(base, li as usize);
                            (AbsVal::full_base(base, Some(li as usize)), false)
                        } else {
                            (AbsVal::KnownLen(li as usize), false)
                        }
                    } else {
                        (fresh_base(None), false)
                    }
                }
                (_, _, AbsVal::Int(li)) if li <= 4096 => {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, li as usize);
                        (AbsVal::full_base(base, Some(li as usize)), false)
                    } else {
                        (AbsVal::KnownLen(li as usize), false)
                    }
                }
                _ => (fresh_base(None), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Substring(s, e) => {
            let (a, _) = pop_val(stack, origins);
            let s = usize::from(*s);
            let e = usize::from(*e);
            let (res, safe) = match a {
                AbsVal::Bytes { ref data, .. } if s <= e && e <= data.len() => {
                    (AbsVal::lit_bytes(data[s..e].to_vec()), true)
                }
                AbsVal::Slice {
                    base,
                    start: SymPos::Const(s0),
                    known_len,
                    ..
                } if s <= e => {
                    let safe = known_len.is_some_and(|n| e <= n);
                    if s == e && safe {
                        (AbsVal::lit_bytes(Vec::new()), true)
                    } else {
                        (
                            try_lift_slice(
                                AbsVal::Slice {
                                    base,
                                    start: SymPos::Const(s0 + s),
                                    end: SymPos::Const(s0 + e),
                                    known_len: Some(e - s),
                                },
                                facts,
                                interner,
                            ),
                            safe,
                        )
                    }
                }
                _ if s <= e => {
                    let safe = a.known_len().is_some_and(|n| e <= n);
                    if s == e && safe {
                        (AbsVal::lit_bytes(Vec::new()), true)
                    } else {
                        (fresh_base(Some(e - s)), safe)
                    }
                }
                _ => (fresh_base(None), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Substring3 => {
            let (e, _) = pop_val(stack, origins);
            let (s, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, &s, &e) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(si), AbsVal::Int(ei)) => {
                    if let (Ok(su), Ok(eu)) = (usize::try_from(*si), usize::try_from(*ei))
                        && su <= eu
                        && eu <= data.len()
                    {
                        (AbsVal::lit_bytes(data[su..eu].to_vec()), true)
                    } else {
                        (AbsVal::Unknown, false)
                    }
                }
                _ => {
                    if let Some(base) = a.is_full_base(facts)
                        && let (Some(sp), Some(ep)) = (
                            resolve_sym_pos(&s, base, facts),
                            resolve_sym_pos(&e, base, facts),
                        )
                    {
                        let kl = compute_slice_len(base, sp, ep, facts);
                        let safe = matches!(
                            (sp, ep, a.known_len()),
                            (SymPos::Const(cs), SymPos::Const(ce), Some(n))
                                if cs <= ce && ce <= n
                        );
                        if kl == Some(0) && safe {
                            (AbsVal::lit_bytes(Vec::new()), true)
                        } else {
                            (
                                try_lift_slice(
                                    AbsVal::Slice {
                                        base,
                                        start: sp,
                                        end: ep,
                                        known_len: kl,
                                    },
                                    facts,
                                    interner,
                                ),
                                safe,
                            )
                        }
                    } else if let (AbsVal::Int(si), AbsVal::Int(ei)) = (&s, &e)
                        && si <= ei
                        && ei - si <= 4096
                    {
                        let len = (ei - si) as usize;
                        let safe = a
                            .known_len()
                            .is_some_and(|n| usize::try_from(*ei).is_ok_and(|eu| eu <= n));
                        if let Some((block, inst)) = inst_loc {
                            let base = BaseRef::Inst { block, inst };
                            facts.known_len.insert(base, len);
                            (AbsVal::full_base(base, Some(len)), safe)
                        } else {
                            (AbsVal::KnownLen(len), safe)
                        }
                    } else {
                        (fresh_base(None), false)
                    }
                }
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Replace2(s) => {
            let (r, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let s = usize::from(*s);
            let (res, safe) = match (&a, &r) {
                (AbsVal::Bytes { data: da, .. }, AbsVal::Bytes { data: dr, .. })
                    if s + dr.len() <= da.len() =>
                {
                    let mut out = da.clone();
                    out[s..s + dr.len()].copy_from_slice(dr);
                    (AbsVal::lit_bytes(out), true)
                }
                _ => match a.known_len() {
                    Some(n) => {
                        let safe = r.known_len().is_some_and(|rl| s + rl <= n);
                        (AbsVal::KnownLen(n), safe)
                    }
                    None => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::Replace3 => {
            let (r, _) = pop_val(stack, origins);
            let (s, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, s, &r) {
                (AbsVal::Bytes { data: da, .. }, AbsVal::Int(si), AbsVal::Bytes { data: dr, .. }) => {
                    if let Ok(su) = usize::try_from(si)
                        && su.checked_add(dr.len()).is_some_and(|end| end <= da.len())
                    {
                        let mut out = da.clone();
                        out[su..su + dr.len()].copy_from_slice(dr);
                        (AbsVal::lit_bytes(out), true)
                    } else {
                        (AbsVal::Unknown, false)
                    }
                }
                (_, sv, _) => match a.known_len() {
                    Some(n) => {
                        let safe = matches!(
                            (sv, r.known_len()),
                            (AbsVal::Int(si), Some(rl))
                                if usize::try_from(si)
                                    .ok()
                                    .and_then(|su| su.checked_add(rl))
                                    .is_some_and(|end| end <= n)
                        );
                        (AbsVal::KnownLen(n), safe)
                    }
                    None => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::BoxExtract => {
            let (l, _) = pop_val(stack, origins);
            pop_val(stack, origins); // start
            pop_val(stack, origins); // key
            let res = match l {
                AbsVal::Int(li) if li <= 4096 => {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, li as usize);
                        AbsVal::full_base(base, Some(li as usize))
                    } else {
                        AbsVal::KnownLen(li as usize)
                    }
                }
                _ => fresh_base(None),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }
        TealOp::GetByte => {
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i))
                    if usize::try_from(i).is_ok_and(|u| u < data.len()) =>
                {
                    (AbsVal::Int(u64::from(data[i as usize])), true)
                }
                (
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len,
                        ..
                    },
                    AbsVal::Int(i),
                ) if usize::try_from(i).is_ok() => {
                    let u = i as usize;
                    let safe = known_len.is_some_and(|n| u < n);
                    (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: s0 + u,
                            width: 1,
                        },
                        safe,
                    )
                }
                _ => (AbsVal::MaxVal(255), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::SetByte => {
            let (val, _) = pop_val(stack, origins);
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx, val) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i), AbsVal::Int(v))
                    if v <= 255 && usize::try_from(i).is_ok_and(|u| u < data.len()) =>
                {
                    let mut out = data.clone();
                    out[i as usize] = v as u8;
                    (AbsVal::lit_bytes(out), true)
                }
                _ => match a.known_len() {
                    Some(n) => (AbsVal::KnownLen(n), false),
                    None => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::GetBit => {
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx) {
                (AbsVal::Int(v), AbsVal::Int(i)) if i < 64 => {
                    (AbsVal::Int((v >> i) & 1), true)
                }
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i))
                    if usize::try_from(i).is_ok_and(|u| u < data.len() * 8) =>
                {
                    let u = i as usize;
                    let bit = (data[u / 8] >> (7 - (u % 8))) & 1;
                    (AbsVal::Int(u64::from(bit)), true)
                }
                (_, AbsVal::Int(0))
                    if a.is_full_base(facts)
                        .is_some_and(|base| facts.canonical_bool.contains(&base)) =>
                {
                    let base = a.is_full_base(facts).unwrap();
                    (AbsVal::BitZeroOf(base), true)
                }
                _ => (AbsVal::MaxVal(1), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::SetBit => {
            let (val, _) = pop_val(stack, origins);
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx, val) {
                (AbsVal::Int(v), AbsVal::Int(i), AbsVal::Int(b)) if i < 64 && b <= 1 => {
                    let nv = if b == 1 { v | (1u64 << i) } else { v & !(1u64 << i) };
                    (AbsVal::Int(nv), true)
                }
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i), AbsVal::Int(b))
                    if b <= 1 && usize::try_from(i).is_ok_and(|u| u < data.len() * 8) =>
                {
                    let u = i as usize;
                    let mut out = data.clone();
                    let mask = 1u8 << (7 - (u % 8));
                    if b == 1 {
                        out[u / 8] |= mask;
                    } else {
                        out[u / 8] &= !mask;
                    }
                    (AbsVal::lit_bytes(out), true)
                }
                (AbsVal::Bytes { data, .. }, AbsVal::Int(0), AbsVal::BitZeroOf(src))
                    if data.as_slice() == [0u8] && facts.canonical_bool.contains(&src) =>
                {
                    (AbsVal::full_base(src, Some(1)), true)
                }
                (AbsVal::Bytes { data, .. }, AbsVal::Int(0), b)
                    if data.as_slice() == [0u8]
                        && b.known_max_with_facts(facts).is_some_and(|m| m <= 1) =>
                {
                    if let Some((block, inst)) = inst_loc {
                        let base = BaseRef::Inst { block, inst };
                        facts.known_len.insert(base, 1);
                        facts.canonical_bool.insert(base);
                        (AbsVal::full_base(base, Some(1)), true)
                    } else {
                        (AbsVal::KnownLen(1), true)
                    }
                }
                _ => match a.known_len() {
                    Some(n) => (AbsVal::KnownLen(n), false),
                    None => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 3,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::ExtractUint16 => {
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i))
                    if usize::try_from(i).is_ok_and(|u| u + 2 <= data.len()) =>
                {
                    let u = i as usize;
                    let v = u16::from_be_bytes([data[u], data[u + 1]]);
                    (AbsVal::Int(u64::from(v)), true)
                }
                (
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len,
                        ..
                    },
                    AbsVal::Int(i),
                ) if usize::try_from(i).is_ok() => {
                    let u = i as usize;
                    let safe = known_len.is_some_and(|n| u + 2 <= n);
                    (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: s0 + u,
                            width: 2,
                        },
                        safe,
                    )
                }
                _ => (AbsVal::MaxVal(65535), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::ExtractUint32 => {
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i))
                    if usize::try_from(i).is_ok_and(|u| u + 4 <= data.len()) =>
                {
                    let u = i as usize;
                    let v = u32::from_be_bytes([data[u], data[u + 1], data[u + 2], data[u + 3]]);
                    (AbsVal::Int(u64::from(v)), true)
                }
                (
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len,
                        ..
                    },
                    AbsVal::Int(i),
                ) if usize::try_from(i).is_ok() => {
                    let u = i as usize;
                    let safe = known_len.is_some_and(|n| u + 4 <= n);
                    (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: s0 + u,
                            width: 4,
                        },
                        safe,
                    )
                }
                _ => (AbsVal::MaxVal(u64::from(u32::MAX)), false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::ExtractUint64 => {
            let (idx, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, idx) {
                (AbsVal::Bytes { data, .. }, AbsVal::Int(i))
                    if usize::try_from(i).is_ok_and(|u| u + 8 <= data.len()) =>
                {
                    let u = i as usize;
                    let v = u64::from_be_bytes([
                        data[u],
                        data[u + 1],
                        data[u + 2],
                        data[u + 3],
                        data[u + 4],
                        data[u + 5],
                        data[u + 6],
                        data[u + 7],
                    ]);
                    (AbsVal::Int(v), true)
                }
                (
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len,
                        ..
                    },
                    AbsVal::Int(i),
                ) if usize::try_from(i).is_ok() => {
                    let u = i as usize;
                    let safe = known_len.is_some_and(|n| u + 8 <= n);
                    (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: s0 + u,
                            width: 8,
                        },
                        safe,
                    )
                }
                (
                    AbsVal::ZeroPadded {
                        prefix,
                        payload_len,
                        payload_slice: Some((base, s0)),
                    },
                    AbsVal::Int(i),
                ) if usize::try_from(i)
                    .ok()
                    .and_then(|u| u.checked_sub(*prefix))
                    .is_some_and(|rel| rel + 8 <= *payload_len) =>
                {
                    let rel = (i as usize) - *prefix;
                    (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: s0 + rel,
                            width: 8,
                        },
                        true,
                    )
                }
                _ => (AbsVal::Unknown, false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }

        // --- BigUInt & byte-wise ops ---
        TealOp::BNot => {
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match a {
                AbsVal::Bytes { data, origin } if data.len() <= 64 => {
                    let out: Vec<u8> = data.into_iter().map(|b| !b).collect();
                    let new_origin = if origin == CompactOrigin::Literal || out.len() <= 8 {
                        CompactOrigin::Literal
                    } else {
                        origin
                    };
                    (
                        AbsVal::Bytes {
                            data: out,
                            origin: new_origin,
                        },
                        true,
                    )
                }
                _ => match a.known_len() {
                    Some(n) if n <= 64 => (AbsVal::KnownLen(n), true),
                    _ => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::BSqrt => {
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match a {
                AbsVal::Bytes { ref data, .. } if data.len() <= 64 => {
                    let u = U512::from_be_bytes(data);
                    (AbsVal::lit_bytes(u.isqrt().to_minimal_be_bytes()), true)
                }
                _ => (AbsVal::Unknown, false),
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::BAnd | TealOp::BOr | TealOp::BXor => {
            let (b, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = match (&a, &b) {
                (AbsVal::Bytes { data: da, .. }, AbsVal::Bytes { data: db, .. })
                    if da.len() <= 64 && db.len() <= 64 =>
                {
                    let len = da.len().max(db.len());
                    let mut out = vec![0u8; len];
                    let off_a = len - da.len();
                    let off_b = len - db.len();
                    for (i, slot) in out.iter_mut().enumerate() {
                        let ba = if i >= off_a { da[i - off_a] } else { 0 };
                        let bb = if i >= off_b { db[i - off_b] } else { 0 };
                        *slot = match op {
                            TealOp::BAnd => ba & bb,
                            TealOp::BOr => ba | bb,
                            TealOp::BXor => ba ^ bb,
                            _ => unreachable!(),
                        };
                    }
                    (AbsVal::lit_bytes(out), true)
                }
                // `x b| bzero(m)` -> `x` when `m <= len(x) <= 64` (preserves Slice provenance!).
                _ if matches!(op, TealOp::BOr)
                    && b.is_all_zero_bytes()
                        .is_some_and(|m| a.known_len().is_some_and(|n| m <= n && n <= 64)) =>
                {
                    (a, true)
                }
                _ if matches!(op, TealOp::BOr)
                    && a.is_all_zero_bytes()
                        .is_some_and(|m| b.known_len().is_some_and(|n| m <= n && n <= 64)) =>
                {
                    (b, true)
                }
                _ => match (a.known_len(), b.known_len()) {
                    (Some(la), Some(lb)) if la <= 64 && lb <= 64 => {
                        (AbsVal::KnownLen(la.max(lb)), true)
                    }
                    _ => (AbsVal::Unknown, false),
                },
            };
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }
        TealOp::BAdd
        | TealOp::BSub
        | TealOp::BMul
        | TealOp::BDiv
        | TealOp::BMod
        | TealOp::BLt
        | TealOp::BLe
        | TealOp::BGt
        | TealOp::BGe
        | TealOp::BEq
        | TealOp::BNe => {
            let (b, _) = pop_val(stack, origins);
            let (a, _) = pop_val(stack, origins);
            let (res, safe) = eval_biguint_binop(op, &a, &b);
            push_val(stack, origins, res, None);
            StepOutcome {
                pops: 2,
                pushes: 1,
                pure_and_non_trapping: safe,
            }
        }

        // --- Hash ops (constant-folded on literal inputs; fixed output lengths otherwise) ---
        TealOp::Sha256 | TealOp::Sha512_256 | TealOp::Sha3_256 | TealOp::Keccak256 | TealOp::Sha512 => {
            let (arg, _) = pop_val(stack, origins);
            let out_len = if matches!(op, TealOp::Sha512) { 64 } else { 32 };
            let v = if let AbsVal::Bytes { data, .. } = arg {
                let digest: Vec<u8> = match op {
                    TealOp::Sha256 => crate::crypto_fold::sha256(&data).to_vec(),
                    TealOp::Sha512_256 => crate::crypto_fold::sha512_256(&data).to_vec(),
                    TealOp::Sha3_256 => crate::crypto_fold::sha3_256(&data).to_vec(),
                    TealOp::Keccak256 => crate::crypto_fold::keccak256(&data).to_vec(),
                    TealOp::Sha512 => crate::crypto_fold::sha512(&data).to_vec(),
                    _ => unreachable!(),
                };
                AbsVal::lit_bytes(digest)
            } else if let Some((block, inst)) = inst_loc {
                let base = BaseRef::Inst { block, inst };
                facts.known_len.insert(base, out_len);
                AbsVal::full_base(base, Some(out_len))
            } else {
                AbsVal::KnownLen(out_len)
            };
            push_val(stack, origins, v, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: true,
            }
        }
        TealOp::Poseidon2(_) | TealOp::Mimc(_) => {
            pop_val(stack, origins);
            let v = if let Some((block, inst)) = inst_loc {
                let base = BaseRef::Inst { block, inst };
                facts.known_len.insert(base, 32);
                AbsVal::full_base(base, Some(32))
            } else {
                AbsVal::KnownLen(32)
            };
            push_val(stack, origins, v, None);
            StepOutcome {
                pops: 1,
                pushes: 1,
                pure_and_non_trapping: false,
            }
        }

        // --- Subroutine calls (IPCE for concrete args + symbolic eval for single-block pure callees) ---
        TealOp::CallSub(target) => {
            if let Some(ctx) = ipce
                && let Some(&callee) = ctx.fns.get(target.as_str())
            {
                let args = usize::from(callee.args);
                let returns = usize::from(callee.returns);
                let mut arg_vals = Vec::with_capacity(args);
                for _ in 0..args {
                    let (v, _) = pop_val(stack, origins);
                    arg_vals.push(v);
                }
                arg_vals.reverse();

                if ctx.pure_fns.contains(target.as_str())
                    && let Some(const_args) = abs_vals_to_consts(&arg_vals)
                {
                    let key = (target.clone(), const_args);
                    let eval_res = if let Some(cached) = memo.get(&key) {
                        cached.clone()
                    } else {
                        let mut fuel = MAX_IPCE_FUEL;
                        let res = eval_pure_call(ctx, &key.0, &key.1, &mut fuel, 0);
                        memo.insert(key, res.clone());
                        res
                    };
                    if let Some(ret_vals) = eval_res
                        && ret_vals.len() == returns
                    {
                        for rv in ret_vals {
                            let av = match rv {
                                ConstVal::Int(n) => AbsVal::Int(n),
                                ConstVal::Bytes(b) => AbsVal::lit_bytes(b),
                            };
                            push_val(stack, origins, av, None);
                        }
                        return StepOutcome {
                            pops: args,
                            pushes: returns,
                            pure_and_non_trapping: true,
                        };
                    }
                }

                // Symbolic evaluation for straight-line single-block pure callees
                // (ARC-4 decoders/encoders, unpackers, etc.).
                if ctx.pure_fns.contains(target.as_str())
                    && sym_depth < MAX_SYM_CALLEE_DEPTH
                    && let Some(sym_res) = eval_symbolic_callee(
                        callee,
                        &arg_vals,
                        facts,
                        interner,
                        ctx,
                        memo,
                        sym_depth + 1,
                    )
                    && sym_res.returns.len() == returns
                {
                    facts.merge_from_callee(&sym_res.facts);
                    for rv in sym_res.returns {
                        let lifted = try_lift_slice(rv, facts, interner);
                        push_val(stack, origins, lifted, None);
                    }
                    if let Some(slot) = call_min_len_trap {
                        *slot = sym_res.min_len_trap_only;
                    }
                    return StepOutcome {
                        pops: args,
                        pushes: returns,
                        pure_and_non_trapping: sym_res.pure_and_non_trapping,
                    };
                }

                if returns == 1 {
                    push_val(stack, origins, fresh_base(None), None);
                } else {
                    for _ in 0..returns {
                        push_val(stack, origins, AbsVal::Unknown, None);
                    }
                }
                StepOutcome {
                    pops: args,
                    pushes: returns,
                    pure_and_non_trapping: false,
                }
            } else {
                stack.clear();
                origins.clear();
                StepOutcome {
                    pops: 0,
                    pushes: 0,
                    pure_and_non_trapping: false,
                }
            }
        }

        // --- All other ops (conservative stack effect; never marked pure/non-trapping) ---
        other => match other.stack_effect(|_| None) {
            StackEffect::Normal { pops, pushes, .. } => {
                for _ in 0..pops {
                    pop_val(stack, origins);
                }
                for _ in 0..pushes {
                    push_val(stack, origins, AbsVal::Unknown, None);
                }
                StepOutcome {
                    pops,
                    pushes,
                    pure_and_non_trapping: false,
                }
            }
            StackEffect::ControlFlow => {
                // Unknown callsub / control boundary: clear abstract stack conservatively.
                stack.clear();
                origins.clear();
                StepOutcome {
                    pops: 0,
                    pushes: 0,
                    pure_and_non_trapping: false,
                }
            }
        },
    }
}

fn eval_concat(
    a: &AbsVal,
    b: &AbsVal,
    facts: &SymFacts,
    interner: &SliceInterner,
) -> (AbsVal, bool) {
    // Empty-bytes identities (preserve Slice provenance inside symbolic callee eval!).
    if matches!(b, AbsVal::Bytes { data, .. } if data.is_empty()) {
        return (a.clone(), true);
    }
    if matches!(a, AbsVal::Bytes { data, .. } if data.is_empty()) {
        return (b.clone(), true);
    }

    // Concrete byte-literal concatenation.
    if let (
        AbsVal::Bytes {
            data: da,
            origin: oa,
        },
        AbsVal::Bytes {
            data: db,
            origin: ob,
        },
    ) = (a, b)
        && da.len() + db.len() <= 4096
    {
        let mut out = Vec::with_capacity(da.len() + db.len());
        out.extend_from_slice(da);
        out.extend_from_slice(db);
        let origin = if (*oa == CompactOrigin::Literal && *ob == CompactOrigin::Literal)
            || out.len() <= 8
        {
            CompactOrigin::Literal
        } else {
            CompactOrigin::BZero(out.len())
        };
        return (AbsVal::Bytes { data: out, origin }, true);
    }

    // 1. Adjacent slices of the same base: `base[s1..m] || base[m..e2]` -> `base[s1..e2]`.
    if let (
        AbsVal::Slice {
            base: b1,
            start: s1,
            end: e1,
            ..
        },
        AbsVal::Slice {
            base: b2,
            start: s2,
            end: e2,
            ..
        },
    ) = (a, b)
        && b1 == b2
        && e1 == s2
    {
        let kl = compute_slice_len(*b1, *s1, *e2, facts);
        let merged = try_lift_slice(
            AbsVal::Slice {
                base: *b1,
                start: *s1,
                end: *e2,
                known_len: kl,
            },
            facts,
            interner,
        );
        return (merged, true);
    }

    // 2. Left 2-byte constant matching proven `const_u16[(base, s2 - 2)]`.
    if let (
        AbsVal::Bytes { data, .. },
        AbsVal::Slice {
            base,
            start: SymPos::Const(s2),
            end: e2,
            ..
        },
    ) = (a, b)
        && data.len() == 2
        && *s2 >= 2
        && facts.const_u16.get(&(*base, s2 - 2)) == Some(&u16::from_be_bytes([data[0], data[1]]))
    {
        let new_start = SymPos::Const(s2 - 2);
        let kl = compute_slice_len(*base, new_start, *e2, facts);
        let merged = try_lift_slice(
            AbsVal::Slice {
                base: *base,
                start: new_start,
                end: *e2,
                known_len: kl,
            },
            facts,
            interner,
        );
        return (merged, true);
    }

    // 3. Right 2-byte constant matching proven `const_u16[(base, e1)]`.
    if let (
        AbsVal::Slice {
            base,
            start: s1,
            end: SymPos::Const(e1),
            ..
        },
        AbsVal::Bytes { data, .. },
    ) = (a, b)
        && data.len() == 2
        && facts.const_u16.get(&(*base, *e1)) == Some(&u16::from_be_bytes([data[0], data[1]]))
    {
        let new_end = SymPos::Const(e1 + 2);
        let kl = compute_slice_len(*base, *s1, new_end, facts);
        let merged = try_lift_slice(
            AbsVal::Slice {
                base: *base,
                start: *s1,
                end: new_end,
                known_len: kl,
            },
            facts,
            interner,
        );
        return (merged, true);
    }

    // 4. Left all-zero prefix matching proven `max_bitlen[base]` (e.g. `bzero(8) || base[8..16]`
    //    when `len(base) == 16 && bitlen(base) <= 64`).
    if let (
        Some(z),
        AbsVal::Slice {
            base,
            start: SymPos::Const(s2),
            end: e2,
            ..
        },
    ) = (a.is_all_zero_bytes(), b)
        && z == *s2
        && let (Some(&total_len), Some(&max_bits)) =
            (facts.known_len.get(base), facts.max_bitlen.get(base))
        && *s2 + (max_bits as usize).div_ceil(8) <= total_len
    {
        let kl = compute_slice_len(*base, SymPos::Const(0), *e2, facts);
        let merged = try_lift_slice(
            AbsVal::Slice {
                base: *base,
                start: SymPos::Const(0),
                end: *e2,
                known_len: kl,
            },
            facts,
            interner,
        );
        return (merged, true);
    }

    // Fallback: known-length / zero-padded tracking.
    match (a.known_len(), b.known_len()) {
        (Some(la), Some(lb)) if la + lb <= 4096 => {
            if let Some(z_prefix) = a.is_all_zero_bytes() {
                match b {
                    AbsVal::ZeroPadded {
                        prefix,
                        payload_len,
                        payload_slice,
                    } => (
                        AbsVal::ZeroPadded {
                            prefix: z_prefix + prefix,
                            payload_len: *payload_len,
                            payload_slice: *payload_slice,
                        },
                        true,
                    ),
                    AbsVal::Slice {
                        base,
                        start: SymPos::Const(s0),
                        known_len: Some(pl),
                        ..
                    } => (
                        AbsVal::ZeroPadded {
                            prefix: z_prefix,
                            payload_len: *pl,
                            payload_slice: Some((*base, *s0)),
                        },
                        true,
                    ),
                    _ => (
                        AbsVal::ZeroPadded {
                            prefix: z_prefix,
                            payload_len: lb,
                            payload_slice: None,
                        },
                        true,
                    ),
                }
            } else {
                (AbsVal::KnownLen(la + lb), true)
            }
        }
        _ => (AbsVal::Unknown, false),
    }
}

struct SymCallResult {
    returns: Vec<AbsVal>,
    pure_and_non_trapping: bool,
    min_len_trap_only: Option<(BaseRef, usize)>,
    facts: SymFacts,
}

/// If `op` is a pure byte/int extraction whose ONLY possible trap is `len(base) < req`,
/// returns `Some((base, req))` given the abstract stack BEFORE `op` executes.
fn extract_min_len_req(op: &TealOp, pre_stack: &[AbsVal]) -> Option<(BaseRef, usize)> {
    let n = pre_stack.len();
    match *op {
        TealOp::Extract(s, l) if l > 0 && n >= 1 => {
            if let AbsVal::Slice {
                base,
                start: SymPos::Const(s0),
                ..
            } = pre_stack[n - 1]
            {
                return Some((base, s0 + usize::from(s) + usize::from(l)));
            }
        }
        TealOp::ExtractUint64 | TealOp::ExtractUint32 | TealOp::ExtractUint16 | TealOp::GetByte
            if n >= 2 =>
        {
            let width = match *op {
                TealOp::ExtractUint64 => 8,
                TealOp::ExtractUint32 => 4,
                TealOp::ExtractUint16 => 2,
                TealOp::GetByte => 1,
                _ => unreachable!(),
            };
            if let (
                AbsVal::Slice {
                    base,
                    start: SymPos::Const(s0),
                    ..
                },
                AbsVal::Int(off),
            ) = (&pre_stack[n - 2], &pre_stack[n - 1])
                && let Ok(ou) = usize::try_from(*off)
                && let Some(req) = s0.checked_add(ou).and_then(|v| v.checked_add(width))
            {
                return Some((*base, req));
            }
        }
        _ => {}
    }
    None
}

fn breaks_trap_subsumption_segment(op: &TealOp, ipce: Option<&IpceContext<'_>>) -> bool {
    match op {
        TealOp::Branch(_)
        | TealOp::BranchZero(_)
        | TealOp::BranchNonZero(_)
        | TealOp::Switch(_)
        | TealOp::Match(_)
        | TealOp::RetSub
        | TealOp::Return
        | TealOp::Err
        | TealOp::Log
        | TealOp::AppGlobalPut
        | TealOp::AppGlobalDel
        | TealOp::AppLocalPut
        | TealOp::AppLocalDel
        | TealOp::BoxPut
        | TealOp::BoxDel
        | TealOp::BoxReplace
        | TealOp::BoxCreate
        | TealOp::BoxResize
        | TealOp::BoxSplice
        | TealOp::AppBoxCreate
        | TealOp::AppBoxDel
        | TealOp::AppBoxPut
        | TealOp::AppBoxReplace
        | TealOp::AppBoxResize
        | TealOp::AppBoxSplice
        | TealOp::AppParamsSet(_)
        | TealOp::Store(_)
        | TealOp::Stores
        | TealOp::ItxnBegin
        | TealOp::ItxnNext
        | TealOp::ItxnField(_)
        | TealOp::ItxnSubmit => true,
        TealOp::CallSub(target) => !ipce.is_some_and(|ctx| ctx.pure_fns.contains(target.as_str())),
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_suffix_min_len(
    func: &TealFn,
    b_idx: usize,
    real: &[usize],
    init_slots: &BTreeMap<i8, AbsVal>,
    init_facts: &SymFacts,
    interner: &mut SliceInterner,
    ipce: Option<&IpceContext<'_>>,
    memo: &mut IpceMemo,
) -> Vec<HashMap<BaseRef, usize>> {
    let m = real.len();
    let mut slots = init_slots.clone();
    let mut facts = init_facts.clone();
    let mut stack: Vec<AbsVal> = Vec::new();
    let mut origins: Vec<Option<i8>> = Vec::new();

    let mut req_at: Vec<Option<(BaseRef, usize)>> = vec![None; m];
    let mut breaks: Vec<bool> = vec![false; m];

    for (rpos, &i_idx) in real.iter().enumerate() {
        let op = &func.blocks[b_idx].insts[i_idx].op;
        if breaks_trap_subsumption_segment(op, ipce) {
            breaks[rpos] = true;
            match op {
                TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err => break,
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Switch(_) => {
                    stack.pop();
                    origins.pop();
                    continue;
                }
                TealOp::Match(lbls) => {
                    for _ in 0..(lbls.len() + 1) {
                        stack.pop();
                        origins.pop();
                    }
                    continue;
                }
                _ => {}
            }
        }
        if matches!(op, TealOp::Assert) {
            let cond = stack.pop().unwrap_or(AbsVal::Unknown);
            origins.pop();
            apply_assert_fact(&cond, &mut stack, &mut slots, &mut facts);
            continue;
        }
        let inline_req = extract_min_len_req(op, &stack);
        let mut call_req: Option<(BaseRef, usize)> = None;
        let _ = step_op(
            op,
            Some((b_idx, i_idx)),
            &mut stack,
            &mut origins,
            &mut slots,
            &mut facts,
            interner,
            ipce,
            memo,
            0,
            Some(&mut call_req),
        );
        req_at[rpos] = inline_req.or(call_req);
    }

    let mut suffix: Vec<HashMap<BaseRef, usize>> = vec![HashMap::new(); m + 1];
    let mut cur: HashMap<BaseRef, usize> = HashMap::new();
    for rpos in (0..m).rev() {
        if breaks[rpos] {
            cur.clear();
        } else if let Some((base, req)) = req_at[rpos] {
            cur.entry(base)
                .and_modify(|v| *v = (*v).max(req))
                .or_insert(req);
        }
        suffix[rpos] = cur.clone();
    }
    suffix
}

fn callee_decodes_bytes_arg(callee: &TealFn, ctx: &IpceContext<'_>, depth: usize) -> bool {
    if callee.args != 1 || depth >= MAX_SYM_CALLEE_DEPTH {
        return false;
    }
    for block in &callee.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::ExtractUint16
                | TealOp::ExtractUint32
                | TealOp::ExtractUint64
                | TealOp::Substring3
                | TealOp::Substring(_, _)
                | TealOp::Extract(2, 0)
                | TealOp::GetByte
                | TealOp::GetBit => return true,
                TealOp::CallSub(target) => {
                    if let Some(&nested) = ctx.fns.get(target.as_str())
                        && callee_decodes_bytes_arg(nested, ctx, depth + 1)
                    {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// Symbolically evaluates a loop-free pure callee (`1..=8` blocks, forward-acyclic CFG)
/// to propagate `Slice`, `ExtractInt`, `SymFacts`, and non-trapping guarantees across
/// `CallSub` boundaries (including dynamic ARC-4 struct/array decoders with validation diamonds).
fn eval_symbolic_callee(
    callee: &TealFn,
    arg_vals: &[AbsVal],
    caller_facts: &SymFacts,
    interner: &mut SliceInterner,
    ctx: &IpceContext<'_>,
    memo: &mut IpceMemo,
    sym_depth: usize,
) -> Option<SymCallResult> {
    let num_blocks = callee.blocks.len();
    if num_blocks == 0 || num_blocks > 8 || arg_vals.len() != usize::from(callee.args) {
        return None;
    }

    let label_to_idx: HashMap<&str, usize> = callee
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    // Verify strictly forward-acyclic CFG (no loops / back-edges, no `Return`).
    let mut has_retsub = false;
    for (bi, block) in callee.blocks.iter().enumerate() {
        for inst in &block.insts {
            match &inst.op {
                TealOp::Return => return None,
                TealOp::RetSub => has_retsub = true,
                TealOp::Branch(lbl) | TealOp::BranchZero(lbl) | TealOp::BranchNonZero(lbl) => {
                    let &ti = label_to_idx.get(lbl.as_str())?;
                    if ti <= bi {
                        return None;
                    }
                }
                TealOp::Switch(lbls) | TealOp::Match(lbls) => {
                    for lbl in lbls {
                        let &ti = label_to_idx.get(lbl.as_str())?;
                        if ti <= bi {
                            return None;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if !has_retsub {
        return None;
    }

    let mut init_slots: BTreeMap<i8, AbsVal> = BTreeMap::new();
    let mut init_facts = caller_facts.clone();
    let should_intern_arg0 = callee_decodes_bytes_arg(callee, ctx, 0);

    for (k, arg) in arg_vals.iter().enumerate() {
        let slot = -(callee.args as i8) + (k as i8);
        // Only intern a proper sub-slice as a 0-based `Synthetic` base when the callee
        // is a single-arg bytes decoder (so internal offsets & assertions stay relative
        // to the sub-slice and lift back to the parent upon re-encoding). Encoders
        // receive `Slice` args directly so `Arc4ByteArray` bodies & parent slices stay visible!
        let bound_val = if should_intern_arg0
            && k == 0
            && arg.is_full_base(&init_facts).is_none()
            && let AbsVal::Slice {
                base,
                start,
                end,
                known_len,
            } = *arg
        {
            let sub = interner.intern(base, start, end);
            if let Some(l) = known_len {
                init_facts.known_len.insert(sub, l);
            }
            AbsVal::full_base(sub, known_len)
        } else {
            arg.clone()
        };
        init_slots.insert(slot, bound_val);
    }
    for s in 0..callee.locals {
        init_slots.insert(s as i8, AbsVal::Int(0));
    }

    let arg0_base = if callee.args == 1 {
        arg_vals[0].is_full_base(&init_facts)
    } else {
        None
    };

    #[derive(Clone)]
    struct DagState {
        slots: BTreeMap<i8, AbsVal>,
        facts: SymFacts,
        stack: Vec<AbsVal>,
    }

    let merge_into = |dst: &mut Option<DagState>, src: DagState| -> bool {
        match dst {
            None => {
                *dst = Some(src);
                true
            }
            Some(ex) => {
                if ex.stack.len() != src.stack.len() {
                    return false;
                }
                meet_slot_maps(&mut ex.slots, &src.slots, false, false);
                ex.facts.meet(&src.facts);
                for (a, b) in ex.stack.iter_mut().zip(src.stack.iter()) {
                    *a = a.meet(b);
                }
                true
            }
        }
    };

    let mut block_in: Vec<Option<DagState>> = vec![None; num_blocks];
    block_in[0] = Some(DagState {
        slots: init_slots,
        facts: init_facts,
        stack: Vec::new(),
    });

    let mut can_trap = false;
    let mut other_trap = false;
    let mut max_arg0_min_len: usize = 0;
    let mut ret_vals_acc: Option<Vec<AbsVal>> = None;
    let mut ret_facts_acc: Option<SymFacts> = None;

    for bi in 0..num_blocks {
        let Some(DagState {
            mut slots,
            mut facts,
            mut stack,
        }) = block_in[bi].take()
        else {
            continue;
        };
        let mut origins: Vec<Option<i8>> = vec![None; stack.len()];
        let mut falls_through = true;

        for inst in &callee.blocks[bi].insts {
            match &inst.op {
                TealOp::Comment(_) => continue,
                TealOp::Assert => {
                    let (cond, _) = pop_val(&mut stack, &mut origins);
                    match cond {
                        AbsVal::Int(v) if v != 0 => {}
                        AbsVal::Int(0) => {
                            can_trap = true;
                            other_trap = true;
                            falls_through = false;
                            break;
                        }
                        _ => {
                            can_trap = true;
                            other_trap = true;
                            apply_assert_fact(&cond, &mut stack, &mut slots, &mut facts);
                        }
                    }
                }
                TealOp::Err => {
                    can_trap = true;
                    other_trap = true;
                    falls_through = false;
                    break;
                }
                TealOp::Branch(lbl) => {
                    let ti = label_to_idx[lbl.as_str()];
                    if !merge_into(
                        &mut block_in[ti],
                        DagState {
                            slots: slots.clone(),
                            facts: facts.clone(),
                            stack: stack.clone(),
                        },
                    ) {
                        return None;
                    }
                    falls_through = false;
                    break;
                }
                TealOp::BranchZero(lbl) => {
                    let (cond, _) = pop_val(&mut stack, &mut origins);
                    let ti = label_to_idx[lbl.as_str()];
                    match cond {
                        AbsVal::Int(0) => {
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                            falls_through = false;
                            break;
                        }
                        AbsVal::Int(_) => {}
                        _ => {
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                        }
                    }
                }
                TealOp::BranchNonZero(lbl) => {
                    let (cond, _) = pop_val(&mut stack, &mut origins);
                    let ti = label_to_idx[lbl.as_str()];
                    match cond {
                        AbsVal::Int(v) if v != 0 => {
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                            falls_through = false;
                            break;
                        }
                        AbsVal::Int(0) => {}
                        _ => {
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                        }
                    }
                }
                TealOp::Switch(lbls) => {
                    let (idx_val, _) = pop_val(&mut stack, &mut origins);
                    if let AbsVal::Int(v) = idx_val {
                        if let Ok(u) = usize::try_from(v)
                            && let Some(lbl) = lbls.get(u)
                        {
                            let ti = label_to_idx[lbl.as_str()];
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                            falls_through = false;
                            break;
                        }
                    } else {
                        for lbl in lbls {
                            let ti = label_to_idx[lbl.as_str()];
                            if !merge_into(
                                &mut block_in[ti],
                                DagState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                    stack: stack.clone(),
                                },
                            ) {
                                return None;
                            }
                        }
                    }
                }
                TealOp::Match(lbls) => {
                    for _ in 0..(lbls.len() + 1) {
                        pop_val(&mut stack, &mut origins);
                    }
                    for lbl in lbls {
                        let ti = label_to_idx[lbl.as_str()];
                        if !merge_into(
                            &mut block_in[ti],
                            DagState {
                                slots: slots.clone(),
                                facts: facts.clone(),
                                stack: stack.clone(),
                            },
                        ) {
                            return None;
                        }
                    }
                }
                TealOp::RetSub => {
                    let r = usize::from(callee.returns);
                    if stack.len() < r {
                        return None;
                    }
                    let rets = stack.split_off(stack.len() - r);
                    match &mut ret_vals_acc {
                        None => {
                            ret_vals_acc = Some(rets);
                            ret_facts_acc = Some(facts.clone());
                        }
                        Some(acc) => {
                            for (a, b) in acc.iter_mut().zip(rets.iter()) {
                                *a = a.meet(b);
                            }
                            if let Some(rf) = ret_facts_acc.as_mut() {
                                rf.meet(&facts);
                            }
                        }
                    }
                    falls_through = false;
                    break;
                }
                op => {
                    let inline_req = extract_min_len_req(op, &stack);
                    let mut nested_req: Option<(BaseRef, usize)> = None;
                    let outcome = step_op(
                        op,
                        None,
                        &mut stack,
                        &mut origins,
                        &mut slots,
                        &mut facts,
                        interner,
                        Some(ctx),
                        memo,
                        sym_depth,
                        Some(&mut nested_req),
                    );
                    if !outcome.pure_and_non_trapping
                        && !matches!(op, TealOp::FrameBury(_) | TealOp::Pop | TealOp::PopN(_))
                    {
                        can_trap = true;
                        if num_blocks == 1
                            && let Some((b, r)) = inline_req.or(nested_req)
                            && arg0_base == Some(b)
                        {
                            max_arg0_min_len = max_arg0_min_len.max(r);
                        } else {
                            other_trap = true;
                        }
                    }
                }
            }
        }

        if falls_through
            && bi + 1 < num_blocks
            && !merge_into(
                &mut block_in[bi + 1],
                DagState {
                    slots,
                    facts,
                    stack,
                },
            )
        {
            return None;
        }
    }

    let returns = ret_vals_acc?;
    let facts = ret_facts_acc?;
    let min_len_trap_only = if can_trap && !other_trap && max_arg0_min_len > 0 {
        arg0_base.map(|b| (b, max_arg0_min_len))
    } else {
        None
    };
    Some(SymCallResult {
        returns,
        pure_and_non_trapping: !can_trap,
        min_len_trap_only,
        facts,
    })
}

fn eval_uint_or_eq_binop(
    op: &TealOp,
    a: &AbsVal,
    b: &AbsVal,
    facts: &SymFacts,
) -> (AbsVal, bool) {
    match (a, b) {
        (AbsVal::Int(x), AbsVal::Int(y)) => match op {
            TealOp::Add => match x.checked_add(*y) {
                Some(r) => (AbsVal::Int(r), true),
                None => (AbsVal::Unknown, false),
            },
            TealOp::Sub => match x.checked_sub(*y) {
                Some(r) => (AbsVal::Int(r), true),
                None => (AbsVal::Unknown, false),
            },
            TealOp::Mul => match x.checked_mul(*y) {
                Some(r) => (AbsVal::Int(r), true),
                None => (AbsVal::Unknown, false),
            },
            TealOp::Div => match x.checked_div(*y) {
                Some(r) => (AbsVal::Int(r), true),
                None => (AbsVal::Unknown, false),
            },
            TealOp::Mod => match x.checked_rem(*y) {
                Some(r) => (AbsVal::Int(r), true),
                None => (AbsVal::Unknown, false),
            },
            TealOp::Exp => {
                if *x == 0 && *y == 0 {
                    (AbsVal::Unknown, false)
                } else if let Ok(p) = u32::try_from(*y)
                    && let Some(r) = x.checked_pow(p)
                {
                    (AbsVal::Int(r), true)
                } else {
                    (AbsVal::Unknown, false)
                }
            }
            TealOp::Shl => {
                if *y <= 63 {
                    (AbsVal::Int(x.wrapping_shl(*y as u32)), true)
                } else {
                    (AbsVal::Unknown, false)
                }
            }
            TealOp::Shr => {
                if *y <= 63 {
                    (AbsVal::Int(x >> *y), true)
                } else {
                    (AbsVal::Unknown, false)
                }
            }
            TealOp::BitwiseAnd => (AbsVal::Int(x & y), true),
            TealOp::BitwiseOr => (AbsVal::Int(x | y), true),
            TealOp::BitwiseXor => (AbsVal::Int(x ^ y), true),
            TealOp::Eq => (AbsVal::Int(u64::from(x == y)), true),
            TealOp::Ne => (AbsVal::Int(u64::from(x != y)), true),
            TealOp::Lt => (AbsVal::Int(u64::from(x < y)), true),
            TealOp::Le => (AbsVal::Int(u64::from(x <= y)), true),
            TealOp::Gt => (AbsVal::Int(u64::from(x > y)), true),
            TealOp::Ge => (AbsVal::Int(u64::from(x >= y)), true),
            TealOp::LogicalAnd => (AbsVal::Int(u64::from(*x != 0 && *y != 0)), true),
            TealOp::LogicalOr => (AbsVal::Int(u64::from(*x != 0 || *y != 0)), true),
            _ => (AbsVal::Unknown, false),
        },
        (AbsVal::Bytes { data: da, .. }, AbsVal::Bytes { data: db, .. }) => match op {
            TealOp::Eq => (AbsVal::Int(u64::from(da == db)), true),
            TealOp::Ne => (AbsVal::Int(u64::from(da != db)), true),
            _ => (AbsVal::Unknown, false),
        },
        _ => {
            // Symbolic ARC-4 offset & assertion-fact propagation:
            match (op, a, b) {
                // `s + len(base[s..DynOff16(h)])` -> `ExtractInt(base, h, 2)`
                (
                    TealOp::Add,
                    AbsVal::Int(c),
                    AbsVal::SliceLen {
                        base,
                        start: SymPos::Const(s),
                        end: SymPos::DynOff16(h),
                    },
                )
                | (
                    TealOp::Add,
                    AbsVal::SliceLen {
                        base,
                        start: SymPos::Const(s),
                        end: SymPos::DynOff16(h),
                    },
                    AbsVal::Int(c),
                ) if usize::try_from(*c) == Ok(*s) => {
                    return (
                        AbsVal::ExtractInt {
                            base: *base,
                            off: *h,
                            width: 2,
                        },
                        true,
                    );
                }
                // `DynOff16(h1) + len(base[DynOff16(h1)..DynOff16(h2)])` -> `ExtractInt(base, h2, 2)`
                (
                    TealOp::Add,
                    AbsVal::ExtractInt {
                        base: b1,
                        off: h1,
                        width: 2,
                    },
                    AbsVal::SliceLen {
                        base: b2,
                        start: SymPos::DynOff16(s_h),
                        end: SymPos::DynOff16(e_h),
                    },
                )
                | (
                    TealOp::Add,
                    AbsVal::SliceLen {
                        base: b2,
                        start: SymPos::DynOff16(s_h),
                        end: SymPos::DynOff16(e_h),
                    },
                    AbsVal::ExtractInt {
                        base: b1,
                        off: h1,
                        width: 2,
                    },
                ) if b1 == b2 && h1 == s_h => {
                    return (
                        AbsVal::ExtractInt {
                            base: *b1,
                            off: *e_h,
                            width: 2,
                        },
                        true,
                    );
                }
                // `extract_uint16(base, off) + k` -> `ExtractIntPlus` (for `declared + 2 == len(base)`)
                (
                    TealOp::Add,
                    AbsVal::ExtractInt {
                        base,
                        off,
                        width: 2,
                    },
                    AbsVal::Int(add),
                )
                | (
                    TealOp::Add,
                    AbsVal::Int(add),
                    AbsVal::ExtractInt {
                        base,
                        off,
                        width: 2,
                    },
                ) if *add <= 4096 => {
                    return (
                        AbsVal::ExtractIntPlus {
                            base: *base,
                            off: *off,
                            width: 2,
                            add: *add as usize,
                        },
                        true,
                    );
                }
                // `len(base) == K` -> `CondFact(LenEq)`
                (
                    TealOp::Eq,
                    AbsVal::SliceLen {
                        base,
                        start: SymPos::Const(0),
                        end: SymPos::BaseLen,
                    },
                    AbsVal::Int(k),
                )
                | (
                    TealOp::Eq,
                    AbsVal::Int(k),
                    AbsVal::SliceLen {
                        base,
                        start: SymPos::Const(0),
                        end: SymPos::BaseLen,
                    },
                ) if *k <= 4096 => {
                    return (
                        AbsVal::CondFact(SymCond::LenEq {
                            base: *base,
                            len: *k as usize,
                        }),
                        true,
                    );
                }
                // `extract_uint16(base, off) == V` -> `CondFact(ConstU16At)`
                (
                    TealOp::Eq,
                    AbsVal::ExtractInt {
                        base,
                        off,
                        width: 2,
                    },
                    AbsVal::Int(v),
                )
                | (
                    TealOp::Eq,
                    AbsVal::Int(v),
                    AbsVal::ExtractInt {
                        base,
                        off,
                        width: 2,
                    },
                ) if *v <= 65535 => {
                    return (
                        AbsVal::CondFact(SymCond::ConstU16At {
                            base: *base,
                            off: *off,
                            val: *v as u16,
                        }),
                        true,
                    );
                }
                // `extract_uint16(base, 0) + 2 == len(base)` -> `CondFact(Arc4ByteArray)`
                (
                    TealOp::Eq,
                    AbsVal::ExtractIntPlus {
                        base: b1,
                        off: 0,
                        width: 2,
                        add: 2,
                    },
                    AbsVal::SliceLen {
                        base: b2,
                        start: SymPos::Const(0),
                        end: SymPos::BaseLen,
                    },
                )
                | (
                    TealOp::Eq,
                    AbsVal::SliceLen {
                        base: b2,
                        start: SymPos::Const(0),
                        end: SymPos::BaseLen,
                    },
                    AbsVal::ExtractIntPlus {
                        base: b1,
                        off: 0,
                        width: 2,
                        add: 2,
                    },
                ) if b1 == b2 => {
                    return (
                        AbsVal::CondFact(SymCond::Arc4ByteArray { base: *b1 }),
                        true,
                    );
                }
                _ => {}
            }

            // Non-constant upper-bound facts:
            if let (Some(max_val), AbsVal::Int(limit)) = (a.known_max_with_facts(facts), b) {
                match op {
                    TealOp::Le if max_val <= *limit => return (AbsVal::Int(1), true),
                    TealOp::Lt if max_val < *limit => return (AbsVal::Int(1), true),
                    TealOp::Gt if max_val <= *limit => return (AbsVal::Int(0), true),
                    TealOp::Ge if max_val < *limit => return (AbsVal::Int(0), true),
                    _ => {}
                }
            }
            // `bitlen(base) <= K` (when not already folded to 1 above) -> `CondFact(BitLenLe)`
            if matches!(op, TealOp::Le)
                && let (AbsVal::BitLenOf { base, .. }, AbsVal::Int(limit)) = (a, b)
                && *limit <= 512
            {
                return (
                    AbsVal::CondFact(SymCond::BitLenLe {
                        base: *base,
                        max_bits: *limit,
                    }),
                    true,
                );
            }
            // Overflow-free bounded arithmetic (`MaxVal` + `MaxVal` or `MaxVal` * `MaxVal`).
            if let (Some(m1), Some(m2)) = (a.known_max(), b.known_max()) {
                match op {
                    TealOp::Add => {
                        if let Some(sum) = m1.checked_add(m2) {
                            return (AbsVal::MaxVal(sum), true);
                        }
                    }
                    TealOp::Mul => {
                        if let Some(prod) = m1.checked_mul(m2) {
                            return (AbsVal::MaxVal(prod), true);
                        }
                    }
                    _ => {}
                }
            }
            let safe = matches!(
                op,
                TealOp::BitwiseAnd
                    | TealOp::BitwiseOr
                    | TealOp::BitwiseXor
                    | TealOp::Eq
                    | TealOp::Ne
                    | TealOp::Lt
                    | TealOp::Le
                    | TealOp::Gt
                    | TealOp::Ge
                    | TealOp::LogicalAnd
                    | TealOp::LogicalOr
            );
            let res = match op {
                TealOp::Eq
                | TealOp::Ne
                | TealOp::Lt
                | TealOp::Le
                | TealOp::Gt
                | TealOp::Ge
                | TealOp::LogicalAnd
                | TealOp::LogicalOr => AbsVal::MaxVal(1),
                TealOp::BitwiseAnd => {
                    if let AbsVal::Int(m) = b {
                        AbsVal::MaxVal(*m)
                    } else if let AbsVal::Int(m) = a {
                        AbsVal::MaxVal(*m)
                    } else {
                        AbsVal::Unknown
                    }
                }
                _ => AbsVal::Unknown,
            };
            (res, safe)
        }
    }
}

fn eval_biguint_binop(op: &TealOp, a: &AbsVal, b: &AbsVal) -> (AbsVal, bool) {
    let (AbsVal::Bytes { data: da, .. }, AbsVal::Bytes { data: db, .. }) = (a, b) else {
        let res = match op {
            TealOp::BLt | TealOp::BLe | TealOp::BGt | TealOp::BGe | TealOp::BEq | TealOp::BNe => {
                AbsVal::MaxVal(1)
            }
            _ => AbsVal::Unknown,
        };
        return (res, false);
    };
    if da.len() > 64 || db.len() > 64 {
        return (AbsVal::Unknown, false);
    }
    let ua = U512::from_be_bytes(da);
    let ub = U512::from_be_bytes(db);
    match op {
        TealOp::BAdd => match ua.checked_add(ub) {
            Some(r) => (AbsVal::lit_bytes(r.to_minimal_be_bytes()), true),
            None => (AbsVal::Unknown, false),
        },
        TealOp::BSub => match ua.checked_sub(ub) {
            Some(r) => (AbsVal::lit_bytes(r.to_minimal_be_bytes()), true),
            None => (AbsVal::Unknown, false),
        },
        TealOp::BMul => match ua.checked_mul(ub) {
            Some(r) => (AbsVal::lit_bytes(r.to_minimal_be_bytes()), true),
            None => (AbsVal::Unknown, false),
        },
        TealOp::BDiv => match ua.checked_div_rem(ub) {
            Some((q, _)) => (AbsVal::lit_bytes(q.to_minimal_be_bytes()), true),
            None => (AbsVal::Unknown, false),
        },
        TealOp::BMod => match ua.checked_div_rem(ub) {
            Some((_, r)) => (AbsVal::lit_bytes(r.to_minimal_be_bytes()), true),
            None => (AbsVal::Unknown, false),
        },
        TealOp::BLt => (AbsVal::Int(u64::from(ua < ub)), true),
        TealOp::BLe => (AbsVal::Int(u64::from(ua <= ub)), true),
        TealOp::BGt => (AbsVal::Int(u64::from(ua > ub)), true),
        TealOp::BGe => (AbsVal::Int(u64::from(ua >= ub)), true),
        TealOp::BEq => (AbsVal::Int(u64::from(ua == ub)), true),
        TealOp::BNe => (AbsVal::Int(u64::from(ua != ub)), true),
        _ => (AbsVal::Unknown, false),
    }
}

fn bytes_bitlen(data: &[u8]) -> usize {
    for (i, &b) in data.iter().enumerate() {
        if b != 0 {
            let rem_bytes = data.len() - 1 - i;
            return rem_bytes * 8 + (8 - b.leading_zeros() as usize);
        }
    }
    0
}

fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << ((64 - n.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Exact 512-bit unsigned integer (8 × 64-bit limbs, little-endian limb order) for sound
/// AVM BigUInt (`b+`, `b-`, `b*`, `b/`, `b%`, `bsqrt`, comparisons) constant evaluation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct U512([u64; 8]);

impl Ord for U512 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        for i in (0..8).rev() {
            match self.0[i].cmp(&other.0[i]) {
                std::cmp::Ordering::Equal => continue,
                ord => return ord,
            }
        }
        std::cmp::Ordering::Equal
    }
}

impl PartialOrd for U512 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl U512 {
    const ZERO: Self = Self([0; 8]);

    fn from_be_bytes(bytes: &[u8]) -> Self {
        debug_assert!(bytes.len() <= 64);
        let mut limbs = [0u64; 8];
        let len = bytes.len();
        for (i, &b) in bytes.iter().enumerate() {
            let from_lsb = len - 1 - i;
            let limb = from_lsb / 8;
            let shift = (from_lsb % 8) * 8;
            limbs[limb] |= u64::from(b) << shift;
        }
        Self(limbs)
    }

    fn to_minimal_be_bytes(self) -> Vec<u8> {
        let mut raw = [0u8; 64];
        for limb in 0..8 {
            let be = self.0[7 - limb].to_be_bytes();
            raw[limb * 8..(limb + 1) * 8].copy_from_slice(&be);
        }
        let first_nz = raw.iter().position(|&b| b != 0).unwrap_or(64);
        raw[first_nz..].to_vec()
    }

    fn is_zero(self) -> bool {
        self.0.iter().all(|&l| l == 0)
    }

    fn bit_len(self) -> usize {
        for i in (0..8).rev() {
            if self.0[i] != 0 {
                return i * 64 + (64 - self.0[i].leading_zeros() as usize);
            }
        }
        0
    }

    fn get_bit(self, bit: usize) -> bool {
        if bit >= 512 {
            return false;
        }
        (self.0[bit / 64] >> (bit % 64)) & 1 != 0
    }

    fn set_bit(&mut self, bit: usize) {
        if bit < 512 {
            self.0[bit / 64] |= 1u64 << (bit % 64);
        }
    }

    fn shl1(self) -> (Self, bool) {
        let mut out = [0u64; 8];
        let mut carry = 0u64;
        for i in 0..8 {
            out[i] = (self.0[i] << 1) | carry;
            carry = self.0[i] >> 63;
        }
        (Self(out), carry != 0)
    }

    fn shr1(self) -> Self {
        let mut out = [0u64; 8];
        let mut carry = 0u64;
        for i in (0..8).rev() {
            out[i] = (self.0[i] >> 1) | carry;
            carry = self.0[i] << 63;
        }
        Self(out)
    }

    fn checked_add(self, rhs: Self) -> Option<Self> {
        let mut out = [0u64; 8];
        let mut carry = 0u128;
        for i in 0..8 {
            let sum = u128::from(self.0[i]) + u128::from(rhs.0[i]) + carry;
            out[i] = sum as u64;
            carry = sum >> 64;
        }
        (carry == 0).then_some(Self(out))
    }

    fn checked_sub(self, rhs: Self) -> Option<Self> {
        let mut out = [0u64; 8];
        let mut borrow = 0u128;
        for i in 0..8 {
            let lhs_i = u128::from(self.0[i]);
            let rhs_i = u128::from(rhs.0[i]) + borrow;
            if lhs_i >= rhs_i {
                out[i] = (lhs_i - rhs_i) as u64;
                borrow = 0;
            } else {
                out[i] = ((1u128 << 64) + lhs_i - rhs_i) as u64;
                borrow = 1;
            }
        }
        (borrow == 0).then_some(Self(out))
    }

    fn checked_mul(self, rhs: Self) -> Option<Self> {
        let mut prod = [0u64; 16];
        for i in 0..8 {
            if self.0[i] == 0 {
                continue;
            }
            let mut carry = 0u128;
            for j in 0..8 {
                let acc = u128::from(self.0[i]) * u128::from(rhs.0[j])
                    + u128::from(prod[i + j])
                    + carry;
                prod[i + j] = acc as u64;
                carry = acc >> 64;
            }
            prod[i + 8] = carry as u64;
        }
        if prod[8..].iter().any(|&l| l != 0) {
            return None;
        }
        let mut out = [0u64; 8];
        out.copy_from_slice(&prod[..8]);
        Some(Self(out))
    }

    fn checked_div_rem(self, rhs: Self) -> Option<(Self, Self)> {
        if rhs.is_zero() {
            return None;
        }
        if self < rhs {
            return Some((Self::ZERO, self));
        }
        let mut q = Self::ZERO;
        let mut r = Self::ZERO;
        for bit in (0..self.bit_len()).rev() {
            let (mut r_shifted, overflow) = r.shl1();
            if self.get_bit(bit) {
                r_shifted.0[0] |= 1;
            }
            if overflow || r_shifted >= rhs {
                r = if overflow {
                    // r_shifted + 2^512 - rhs
                    let mut out = [0u64; 8];
                    let mut borrow = 0u128;
                    for i in 0..8 {
                        let a = u128::from(r_shifted.0[i]);
                        let b = u128::from(rhs.0[i]) + borrow;
                        if a >= b {
                            out[i] = (a - b) as u64;
                            borrow = 0;
                        } else {
                            out[i] = ((1u128 << 64) + a - b) as u64;
                            borrow = 1;
                        }
                    }
                    Self(out)
                } else {
                    r_shifted.checked_sub(rhs).unwrap()
                };
                q.set_bit(bit);
            } else {
                r = r_shifted;
            }
        }
        Some((q, r))
    }

    fn isqrt(self) -> Self {
        if self.is_zero() {
            return Self::ZERO;
        }
        let mut x = Self::ZERO;
        let half_bits = self.bit_len().div_ceil(2);
        if half_bits < 512 {
            x.set_bit(half_bits);
        } else {
            // Maximum 512-bit sqrt is < 2^256, so half_bits <= 256 always.
            x.set_bit(256);
        }
        loop {
            let (q, _) = self.checked_div_rem(x).unwrap();
            let next = match x.checked_add(q) {
                Some(sum) => sum.shr1(),
                None => {
                    // (x + q) overflowed 512 bits -> add with carry then shift right 1
                    let mut out = [0u64; 8];
                    let mut carry = 0u128;
                    for i in 0..8 {
                        let s = u128::from(x.0[i]) + u128::from(q.0[i]) + carry;
                        out[i] = s as u64;
                        carry = s >> 64;
                    }
                    let mut res = Self(out).shr1();
                    res.0[7] |= (carry as u64) << 63;
                    res
                }
            };
            if next >= x {
                return x;
            }
            x = next;
        }
    }
}

fn compute_in_states(
    func: &TealFn,
    ipce: Option<&IpceContext<'_>>,
    memo: &mut IpceMemo,
    interner: &mut SliceInterner,
) -> Vec<Option<BlockState>> {
    let n = func.blocks.len();
    let label_to_idx: HashMap<String, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.clone(), i))
        .collect();

    // Forward dataflow over frame slots + symbolic facts: entry starts with local slots
    // 0..locals = Int(0) and argument slots -args..-1 = full_base(ArgSlot(s)).
    let mut entry_slots: BTreeMap<i8, AbsVal> = BTreeMap::new();
    for k in 0..func.args {
        let s = -(func.args as i8) + (k as i8);
        entry_slots.insert(s, AbsVal::full_base(BaseRef::ArgSlot(s), None));
    }
    for s in 0..func.locals {
        entry_slots.insert(s as i8, AbsVal::Int(0));
    }

    let mut in_states: Vec<Option<BlockState>> = vec![None; n];
    in_states[0] = Some(BlockState {
        slots: entry_slots,
        facts: SymFacts::default(),
    });

    let mut worklist: VecDeque<usize> = VecDeque::new();
    worklist.push_back(0);
    let mut in_queue = vec![false; n];
    in_queue[0] = true;

    let mut visits = vec![0usize; n];
    const MAX_VISITS_PER_BLOCK: usize = 16;

    while let Some(b_idx) = worklist.pop_front() {
        in_queue[b_idx] = false;
        if visits[b_idx] >= MAX_VISITS_PER_BLOCK {
            continue;
        }
        visits[b_idx] += 1;

        let Some(mut state) = in_states[b_idx].clone() else {
            continue;
        };
        seed_block_entry_slots(b_idx, &mut state.slots);
        let BlockState {
            mut slots,
            mut facts,
        } = state;
        let mut stack: Vec<AbsVal> = Vec::new();
        let mut stack_slot_origin: Vec<Option<i8>> = Vec::new();
        let mut falls_through = true;

        let block = &func.blocks[b_idx];
        let mut edge_targets: Vec<(usize, BlockState)> = Vec::new();

        for (i_idx, inst) in block.insts.iter().enumerate() {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            match &inst.op {
                TealOp::Assert => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    if matches!(cond, AbsVal::Int(0)) {
                        falls_through = false;
                        break;
                    }
                    apply_assert_fact(&cond, &mut stack, &mut slots, &mut facts);
                }
                TealOp::Branch(lbl) => {
                    if let Some(&t) = label_to_idx.get(lbl) {
                        edge_targets.push((
                            t,
                            BlockState {
                                slots: slots.clone(),
                                facts: facts.clone(),
                            },
                        ));
                    }
                    falls_through = false;
                    break;
                }
                TealOp::BranchZero(lbl) => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    match cond {
                        AbsVal::Int(0) => {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                            falls_through = false;
                            break;
                        }
                        AbsVal::Int(_) => {
                            // Never taken; fall through only.
                        }
                        _ => {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                        }
                    }
                }
                TealOp::BranchNonZero(lbl) => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    match cond {
                        AbsVal::Int(v) if v != 0 => {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                            falls_through = false;
                            break;
                        }
                        AbsVal::Int(0) => {
                            // Never taken; fall through only.
                        }
                        _ => {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                        }
                    }
                }
                TealOp::Switch(lbls) => {
                    let idx_val = stack.pop().unwrap_or(AbsVal::Unknown);
                    stack_slot_origin.pop();
                    if let AbsVal::Int(v) = idx_val {
                        if let Ok(u) = usize::try_from(v)
                            && let Some(lbl) = lbls.get(u)
                        {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                            falls_through = false;
                            break;
                        }
                        // Out-of-bounds index: switch falls through only.
                    } else {
                        for lbl in lbls {
                            if let Some(&t) = label_to_idx.get(lbl) {
                                edge_targets.push((
                                    t,
                                    BlockState {
                                        slots: slots.clone(),
                                        facts: facts.clone(),
                                    },
                                ));
                            }
                        }
                    }
                }
                TealOp::Match(lbls) => {
                    let pop_n = lbls.len() + 1;
                    for _ in 0..pop_n {
                        stack.pop();
                        stack_slot_origin.pop();
                    }
                    for lbl in lbls {
                        if let Some(&t) = label_to_idx.get(lbl) {
                            edge_targets.push((
                                t,
                                BlockState {
                                    slots: slots.clone(),
                                    facts: facts.clone(),
                                },
                            ));
                        }
                    }
                }
                TealOp::RetSub | TealOp::Return | TealOp::Err => {
                    falls_through = false;
                    break;
                }
                _ => {
                    let _ = step_op(
                        &inst.op,
                        Some((b_idx, i_idx)),
                        &mut stack,
                        &mut stack_slot_origin,
                        &mut slots,
                        &mut facts,
                        interner,
                        ipce,
                        memo,
                        0,
                        None,
                    );
                }
            }
        }

        if falls_through && b_idx + 1 < n {
            edge_targets.push((b_idx + 1, BlockState { slots, facts }));
        }

        for (t, out_state) in edge_targets {
            let widen_maxval = visits[t] >= 2;
            let widen_all = visits[t] >= 6;
            let changed = match &mut in_states[t] {
                None => {
                    in_states[t] = Some(out_state);
                    true
                }
                Some(existing) => meet_block_state(existing, &out_state, widen_maxval, widen_all),
            };
            if changed && !in_queue[t] {
                worklist.push_back(t);
                in_queue[t] = true;
            }
        }
    }

    in_states
}

/// Invariant callsite argument value discovered by SCCP for IPCP/DAE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CallsiteArgVal {
    Const(ConstVal),
    /// Immutable, non-trapping transaction field (`txn <Field>`).
    Txn(String),
    /// Immutable, non-trapping global field (`global <Field>`, excluding `OpcodeBudget`).
    Global(String),
}

impl CallsiteArgVal {
    pub(crate) fn to_push_op(&self) -> TealOp {
        match self {
            CallsiteArgVal::Const(c) => c.to_push_op(),
            CallsiteArgVal::Txn(f) => TealOp::Txn(f.clone()),
            CallsiteArgVal::Global(f) => TealOp::Global(f.clone()),
        }
    }
}

/// Callsite constant-argument summary produced by SCCP dataflow for IPCP.
pub(crate) struct CallsiteArgs {
    pub block_idx: usize,
    pub inst_idx: usize,
    pub target: String,
    pub args: Vec<Option<CallsiteArgVal>>,
}

fn abs_val_to_callsite_arg(v: &AbsVal, func: &TealFn) -> Option<CallsiteArgVal> {
    if let Some(c) = abs_val_to_const(v) {
        return Some(CallsiteArgVal::Const(c));
    }
    if let AbsVal::Slice {
        base,
        start: SymPos::Const(0),
        end: SymPos::BaseLen,
        ..
    } = *v
        && let BaseRef::Inst { block, inst } = base
        && let Some(op) = func.blocks.get(block).and_then(|b| b.insts.get(inst)).map(|i| &i.op)
    {
        match op {
            TealOp::Txn(f) => return Some(CallsiteArgVal::Txn(f.clone())),
            TealOp::Global(f) if f != "OpcodeBudget" => {
                return Some(CallsiteArgVal::Global(f.clone()));
            }
            _ => {}
        }
    }
    None
}

/// Runs SCCP dataflow on `func` and returns the abstract constant argument vector
/// (bottom-to-top) observed at every reachable `CallSub` in `func`.
pub(crate) fn analyze_callsite_args(func: &TealFn, ipce: &IpceContext<'_>) -> Vec<CallsiteArgs> {
    if func.blocks.is_empty() {
        return Vec::new();
    }
    let mut memo: IpceMemo = HashMap::new();
    let mut interner = SliceInterner::default();
    let in_states = compute_in_states(func, Some(ipce), &mut memo, &mut interner);
    let mut out = Vec::new();

    for (b_idx, block) in func.blocks.iter().enumerate() {
        let Some(mut state) = in_states[b_idx].clone() else {
            continue;
        };
        seed_block_entry_slots(b_idx, &mut state.slots);
        let BlockState {
            mut slots,
            mut facts,
        } = state;
        let mut stack: Vec<AbsVal> = Vec::new();
        let mut origins: Vec<Option<i8>> = Vec::new();

        for (inst_idx, inst) in block.insts.iter().enumerate() {
            if matches!(inst.op, TealOp::Comment(_)) {
                continue;
            }
            match &inst.op {
                TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err => break,
                TealOp::Assert => {
                    let cond = stack.pop().unwrap_or(AbsVal::Unknown);
                    origins.pop();
                    if matches!(cond, AbsVal::Int(0)) {
                        break;
                    }
                    apply_assert_fact(&cond, &mut stack, &mut slots, &mut facts);
                }
                TealOp::BranchZero(_) | TealOp::BranchNonZero(_) | TealOp::Switch(_) => {
                    stack.pop();
                    origins.pop();
                }
                TealOp::Match(lbls) => {
                    for _ in 0..(lbls.len() + 1) {
                        stack.pop();
                        origins.pop();
                    }
                }
                TealOp::CallSub(target) => {
                    if let Some(&callee) = ipce.fns.get(target.as_str()) {
                        let a = usize::from(callee.args);
                        let mut arg_consts = vec![None; a];
                        for (k, slot) in arg_consts.iter_mut().enumerate().take(a) {
                            let depth_from_top = a - 1 - k;
                            if stack.len() > depth_from_top {
                                let v = &stack[stack.len() - 1 - depth_from_top];
                                *slot = abs_val_to_callsite_arg(v, func);
                            }
                        }
                        out.push(CallsiteArgs {
                            block_idx: b_idx,
                            inst_idx,
                            target: target.clone(),
                            args: arg_consts,
                        });
                    }
                    let _ = step_op(
                        &inst.op,
                        Some((b_idx, inst_idx)),
                        &mut stack,
                        &mut origins,
                        &mut slots,
                        &mut facts,
                        &mut interner,
                        Some(ipce),
                        &mut memo,
                        0,
                        None,
                    );
                }
                _ => {
                    let _ = step_op(
                        &inst.op,
                        Some((b_idx, inst_idx)),
                        &mut stack,
                        &mut origins,
                        &mut slots,
                        &mut facts,
                        &mut interner,
                        Some(ipce),
                        &mut memo,
                        0,
                        None,
                    );
                }
            }
        }
    }

    out
}

fn abs_val_to_const(v: &AbsVal) -> Option<ConstVal> {
    match v {
        AbsVal::Int(n) => Some(ConstVal::Int(*n)),
        AbsVal::Bytes { data, .. } => Some(ConstVal::Bytes(data.clone())),
        _ => None,
    }
}

fn abs_vals_to_consts(vals: &[AbsVal]) -> Option<Vec<ConstVal>> {
    let mut out = Vec::with_capacity(vals.len());
    for v in vals {
        out.push(abs_val_to_const(v)?);
    }
    Some(out)
}

const MAX_IPCE_FUEL: usize = 4096;
const MAX_IPCE_DEPTH: usize = 16;

/// Bounded concrete AVM interpreter for pure subroutines.
///
/// Strictly enforces all AVM v11 trapping semantics (overflow/underflow, div-by-zero,
/// shift > 63, >4096-byte concat/bzero, >64-byte BigUInt, OOB byte/bit/slice indexing,
/// failed `assert`, `err`, type mismatches). Returns `Some(returns)` ONLY if the call
/// terminates cleanly at `retsub` within fuel & recursion bounds.
fn eval_pure_call(
    ctx: &IpceContext<'_>,
    target: &str,
    args: &[ConstVal],
    fuel: &mut usize,
    depth: usize,
) -> Option<Vec<ConstVal>> {
    if depth >= MAX_IPCE_DEPTH {
        return None;
    }
    let callee = *ctx.fns.get(target)?;
    if !ctx.pure_fns.contains(target)
        || args.len() != usize::from(callee.args)
        || callee.blocks.is_empty()
    {
        return None;
    }

    let label_to_idx: HashMap<&str, usize> = callee
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let mut slots: BTreeMap<i8, ConstVal> = BTreeMap::new();
    for (i, arg) in args.iter().enumerate() {
        let slot = -(callee.args as i8) + (i as i8);
        slots.insert(slot, arg.clone());
    }
    for s in 0..callee.locals {
        slots.insert(s as i8, ConstVal::Int(0));
    }

    let mut stack: Vec<ConstVal> = Vec::new();
    let mut b_idx: usize = 0;
    let mut i_idx: usize = 0;

    let pop_int = |st: &mut Vec<ConstVal>| -> Option<u64> {
        match st.pop()? {
            ConstVal::Int(v) => Some(v),
            ConstVal::Bytes(_) => None,
        }
    };
    let pop_bytes = |st: &mut Vec<ConstVal>| -> Option<Vec<u8>> {
        match st.pop()? {
            ConstVal::Bytes(b) => Some(b),
            ConstVal::Int(_) => None,
        }
    };

    loop {
        if b_idx >= callee.blocks.len() {
            return None;
        }
        let block = &callee.blocks[b_idx];
        if i_idx >= block.insts.len() {
            b_idx += 1;
            i_idx = 0;
            continue;
        }
        let op = &block.insts[i_idx].op;
        i_idx += 1;

        if matches!(op, TealOp::Comment(_)) {
            continue;
        }

        if *fuel == 0 {
            return None;
        }
        *fuel -= 1;

        match op {
            TealOp::PushInt(v) => stack.push(ConstVal::Int(*v)),
            TealOp::PushInts(vs) => {
                for &v in vs {
                    stack.push(ConstVal::Int(v));
                }
            }
            TealOp::PushBytes(b) => stack.push(ConstVal::Bytes(b.clone())),
            TealOp::PushBytess(bs) => {
                for b in bs {
                    stack.push(ConstVal::Bytes(b.clone()));
                }
            }
            TealOp::FrameDig(s) => {
                stack.push(slots.get(s)?.clone());
            }
            TealOp::FrameBury(s) => {
                let v = stack.pop()?;
                slots.insert(*s, v);
            }
            TealOp::Pop => {
                stack.pop()?;
            }
            TealOp::PopN(n) => {
                for _ in 0..*n {
                    stack.pop()?;
                }
            }
            TealOp::Dup => {
                let v = stack.last()?.clone();
                stack.push(v);
            }
            TealOp::Dup2 => {
                if stack.len() < 2 {
                    return None;
                }
                let a = stack[stack.len() - 2].clone();
                let b = stack[stack.len() - 1].clone();
                stack.push(a);
                stack.push(b);
            }
            TealOp::DupN(n) => {
                let v = stack.last()?.clone();
                for _ in 0..*n {
                    stack.push(v.clone());
                }
            }
            TealOp::Swap => {
                let len = stack.len();
                if len < 2 {
                    return None;
                }
                stack.swap(len - 1, len - 2);
            }
            TealOp::Dig(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return None;
                }
                let idx = stack.len() - 1 - d;
                let v = stack[idx].clone();
                stack.push(v);
            }
            TealOp::Uncover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return None;
                }
                let idx = stack.len() - 1 - d;
                let v = stack.remove(idx);
                stack.push(v);
            }
            TealOp::Cover(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return None;
                }
                let v = stack.pop()?;
                let idx = stack.len() - d;
                stack.insert(idx, v);
            }
            TealOp::Bury(n) => {
                let d = usize::from(*n);
                if stack.len() <= d {
                    return None;
                }
                let v = stack.pop()?;
                if d >= 1 {
                    let idx = stack.len() - d;
                    stack[idx] = v;
                }
            }

            // Uint64 unary
            TealOp::LogicalNot => {
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a == 0)));
            }
            TealOp::BitwiseNot => {
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(!a));
            }
            TealOp::Sqrt => {
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(isqrt_u64(a)));
            }
            TealOp::Addw => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                let sum = u128::from(a) + u128::from(b);
                stack.push(ConstVal::Int((sum >> 64) as u64));
                stack.push(ConstVal::Int(sum as u64));
            }
            TealOp::Mulw => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                let prod = u128::from(a) * u128::from(b);
                stack.push(ConstVal::Int((prod >> 64) as u64));
                stack.push(ConstVal::Int(prod as u64));
            }
            TealOp::Expw => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                if a == 0 && b == 0 {
                    return None;
                }
                let exp = u32::try_from(b).ok()?;
                let res = u128::from(a).checked_pow(exp)?;
                stack.push(ConstVal::Int((res >> 64) as u64));
                stack.push(ConstVal::Int(res as u64));
            }
            TealOp::Divmodw => {
                let b_lo = pop_int(&mut stack)?;
                let b_hi = pop_int(&mut stack)?;
                let a_lo = pop_int(&mut stack)?;
                let a_hi = pop_int(&mut stack)?;
                let b = (u128::from(b_hi) << 64) | u128::from(b_lo);
                if b == 0 {
                    return None;
                }
                let a = (u128::from(a_hi) << 64) | u128::from(a_lo);
                let q = a / b;
                let r = a % b;
                stack.push(ConstVal::Int((q >> 64) as u64));
                stack.push(ConstVal::Int(q as u64));
                stack.push(ConstVal::Int((r >> 64) as u64));
                stack.push(ConstVal::Int(r as u64));
            }

            // Uint64 binary & polymorphic Eq/Ne
            TealOp::Add => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a.checked_add(b)?));
            }
            TealOp::Sub => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a.checked_sub(b)?));
            }
            TealOp::Mul => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a.checked_mul(b)?));
            }
            TealOp::Div => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a.checked_div(b)?));
            }
            TealOp::Mod => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a.checked_rem(b)?));
            }
            TealOp::Exp => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                if a == 0 && b == 0 {
                    return None;
                }
                let p = u32::try_from(b).ok()?;
                stack.push(ConstVal::Int(a.checked_pow(p)?));
            }
            TealOp::Shl => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                if b > 63 {
                    return None;
                }
                stack.push(ConstVal::Int(a.wrapping_shl(b as u32)));
            }
            TealOp::Shr => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                if b > 63 {
                    return None;
                }
                stack.push(ConstVal::Int(a >> b));
            }
            TealOp::BitwiseAnd => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a & b));
            }
            TealOp::BitwiseOr => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a | b));
            }
            TealOp::BitwiseXor => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(a ^ b));
            }
            TealOp::Eq | TealOp::Ne => {
                let b = stack.pop()?;
                let a = stack.pop()?;
                let eq = match (&a, &b) {
                    (ConstVal::Int(x), ConstVal::Int(y)) => x == y,
                    (ConstVal::Bytes(x), ConstVal::Bytes(y)) => x == y,
                    _ => return None,
                };
                let res = if matches!(op, TealOp::Eq) { eq } else { !eq };
                stack.push(ConstVal::Int(u64::from(res)));
            }
            TealOp::Lt => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a < b)));
            }
            TealOp::Le => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a <= b)));
            }
            TealOp::Gt => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a > b)));
            }
            TealOp::Ge => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a >= b)));
            }
            TealOp::LogicalAnd => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a != 0 && b != 0)));
            }
            TealOp::LogicalOr => {
                let b = pop_int(&mut stack)?;
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Int(u64::from(a != 0 || b != 0)));
            }
            TealOp::Select => {
                let c = pop_int(&mut stack)?;
                let b = stack.pop()?;
                let a = stack.pop()?;
                stack.push(if c != 0 { b } else { a });
            }

            // Byte ops
            TealOp::Len => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Int(a.len() as u64));
            }
            TealOp::BitLen => {
                let v = stack.pop()?;
                let bits = match v {
                    ConstVal::Int(n) => u64::from(64 - n.leading_zeros()),
                    ConstVal::Bytes(b) => bytes_bitlen(&b) as u64,
                };
                stack.push(ConstVal::Int(bits));
            }
            TealOp::Itob => {
                let a = pop_int(&mut stack)?;
                stack.push(ConstVal::Bytes(a.to_be_bytes().to_vec()));
            }
            TealOp::Btoi => {
                let a = pop_bytes(&mut stack)?;
                if a.len() > 8 {
                    return None;
                }
                let mut v = 0u64;
                for byte in a {
                    v = (v << 8) | u64::from(byte);
                }
                stack.push(ConstVal::Int(v));
            }
            TealOp::BZero => {
                let n = pop_int(&mut stack)?;
                if n > 4096 {
                    return None;
                }
                stack.push(ConstVal::Bytes(vec![0u8; n as usize]));
            }
            TealOp::Concat => {
                let b = pop_bytes(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                if a.len() + b.len() > 4096 {
                    return None;
                }
                let mut out = Vec::with_capacity(a.len() + b.len());
                out.extend_from_slice(&a);
                out.extend_from_slice(&b);
                stack.push(ConstVal::Bytes(out));
            }
            TealOp::Extract(s, l) => {
                let a = pop_bytes(&mut stack)?;
                let s = usize::from(*s);
                let l = usize::from(*l);
                let slice = if l == 0 {
                    if s > a.len() {
                        return None;
                    }
                    a[s..].to_vec()
                } else {
                    if s + l > a.len() {
                        return None;
                    }
                    a[s..s + l].to_vec()
                };
                stack.push(ConstVal::Bytes(slice));
            }
            TealOp::Extract3 => {
                let l = pop_int(&mut stack)?;
                let s = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let su = usize::try_from(s).ok()?;
                let lu = usize::try_from(l).ok()?;
                let end = su.checked_add(lu)?;
                if end > a.len() {
                    return None;
                }
                stack.push(ConstVal::Bytes(a[su..end].to_vec()));
            }
            TealOp::Substring(s, e) => {
                let a = pop_bytes(&mut stack)?;
                let s = usize::from(*s);
                let e = usize::from(*e);
                if s > e || e > a.len() {
                    return None;
                }
                stack.push(ConstVal::Bytes(a[s..e].to_vec()));
            }
            TealOp::Substring3 => {
                let e = pop_int(&mut stack)?;
                let s = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let su = usize::try_from(s).ok()?;
                let eu = usize::try_from(e).ok()?;
                if su > eu || eu > a.len() {
                    return None;
                }
                stack.push(ConstVal::Bytes(a[su..eu].to_vec()));
            }
            TealOp::Replace2(s) => {
                let r = pop_bytes(&mut stack)?;
                let mut a = pop_bytes(&mut stack)?;
                let s = usize::from(*s);
                if s + r.len() > a.len() {
                    return None;
                }
                a[s..s + r.len()].copy_from_slice(&r);
                stack.push(ConstVal::Bytes(a));
            }
            TealOp::Replace3 => {
                let r = pop_bytes(&mut stack)?;
                let s = pop_int(&mut stack)?;
                let mut a = pop_bytes(&mut stack)?;
                let su = usize::try_from(s).ok()?;
                let end = su.checked_add(r.len())?;
                if end > a.len() {
                    return None;
                }
                a[su..end].copy_from_slice(&r);
                stack.push(ConstVal::Bytes(a));
            }
            TealOp::GetByte => {
                let i = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let u = usize::try_from(i).ok()?;
                if u >= a.len() {
                    return None;
                }
                stack.push(ConstVal::Int(u64::from(a[u])));
            }
            TealOp::Sha256 => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Bytes(crate::crypto_fold::sha256(&a).to_vec()));
            }
            TealOp::Sha512_256 => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Bytes(crate::crypto_fold::sha512_256(&a).to_vec()));
            }
            TealOp::Sha3_256 => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Bytes(crate::crypto_fold::sha3_256(&a).to_vec()));
            }
            TealOp::Keccak256 => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Bytes(crate::crypto_fold::keccak256(&a).to_vec()));
            }
            TealOp::Sha512 => {
                let a = pop_bytes(&mut stack)?;
                stack.push(ConstVal::Bytes(crate::crypto_fold::sha512(&a).to_vec()));
            }
            TealOp::SetByte => {
                let v = pop_int(&mut stack)?;
                let i = pop_int(&mut stack)?;
                let mut a = pop_bytes(&mut stack)?;
                let u = usize::try_from(i).ok()?;
                if v > 255 || u >= a.len() {
                    return None;
                }
                a[u] = v as u8;
                stack.push(ConstVal::Bytes(a));
            }
            TealOp::GetBit => {
                let i = pop_int(&mut stack)?;
                match stack.pop()? {
                    ConstVal::Int(v) => {
                        if i >= 64 {
                            return None;
                        }
                        stack.push(ConstVal::Int((v >> i) & 1));
                    }
                    ConstVal::Bytes(a) => {
                        let u = usize::try_from(i).ok()?;
                        if u >= a.len() * 8 {
                            return None;
                        }
                        let bit = (a[u / 8] >> (7 - (u % 8))) & 1;
                        stack.push(ConstVal::Int(u64::from(bit)));
                    }
                }
            }
            TealOp::SetBit => {
                let b = pop_int(&mut stack)?;
                let i = pop_int(&mut stack)?;
                if b > 1 {
                    return None;
                }
                match stack.pop()? {
                    ConstVal::Int(v) => {
                        if i >= 64 {
                            return None;
                        }
                        let nv = if b == 1 { v | (1u64 << i) } else { v & !(1u64 << i) };
                        stack.push(ConstVal::Int(nv));
                    }
                    ConstVal::Bytes(mut a) => {
                        let u = usize::try_from(i).ok()?;
                        if u >= a.len() * 8 {
                            return None;
                        }
                        let mask = 1u8 << (7 - (u % 8));
                        if b == 1 {
                            a[u / 8] |= mask;
                        } else {
                            a[u / 8] &= !mask;
                        }
                        stack.push(ConstVal::Bytes(a));
                    }
                }
            }
            TealOp::ExtractUint16 => {
                let i = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let u = usize::try_from(i).ok()?;
                if u.checked_add(2)? > a.len() {
                    return None;
                }
                let v = u16::from_be_bytes([a[u], a[u + 1]]);
                stack.push(ConstVal::Int(u64::from(v)));
            }
            TealOp::ExtractUint32 => {
                let i = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let u = usize::try_from(i).ok()?;
                if u.checked_add(4)? > a.len() {
                    return None;
                }
                let v = u32::from_be_bytes([a[u], a[u + 1], a[u + 2], a[u + 3]]);
                stack.push(ConstVal::Int(u64::from(v)));
            }
            TealOp::ExtractUint64 => {
                let i = pop_int(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                let u = usize::try_from(i).ok()?;
                if u.checked_add(8)? > a.len() {
                    return None;
                }
                let v = u64::from_be_bytes([
                    a[u],
                    a[u + 1],
                    a[u + 2],
                    a[u + 3],
                    a[u + 4],
                    a[u + 5],
                    a[u + 6],
                    a[u + 7],
                ]);
                stack.push(ConstVal::Int(v));
            }

            // BigUInt & byte-wise ops (<= 64 bytes)
            TealOp::BNot => {
                let a = pop_bytes(&mut stack)?;
                if a.len() > 64 {
                    return None;
                }
                stack.push(ConstVal::Bytes(a.into_iter().map(|b| !b).collect()));
            }
            TealOp::BSqrt => {
                let a = pop_bytes(&mut stack)?;
                if a.len() > 64 {
                    return None;
                }
                stack.push(ConstVal::Bytes(
                    U512::from_be_bytes(&a).isqrt().to_minimal_be_bytes(),
                ));
            }
            TealOp::BAnd | TealOp::BOr | TealOp::BXor => {
                let b = pop_bytes(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                if a.len() > 64 || b.len() > 64 {
                    return None;
                }
                let len = a.len().max(b.len());
                let mut out = vec![0u8; len];
                let off_a = len - a.len();
                let off_b = len - b.len();
                for (i, slot) in out.iter_mut().enumerate() {
                    let ba = if i >= off_a { a[i - off_a] } else { 0 };
                    let bb = if i >= off_b { b[i - off_b] } else { 0 };
                    *slot = match op {
                        TealOp::BAnd => ba & bb,
                        TealOp::BOr => ba | bb,
                        TealOp::BXor => ba ^ bb,
                        _ => unreachable!(),
                    };
                }
                stack.push(ConstVal::Bytes(out));
            }
            TealOp::BAdd
            | TealOp::BSub
            | TealOp::BMul
            | TealOp::BDiv
            | TealOp::BMod
            | TealOp::BLt
            | TealOp::BLe
            | TealOp::BGt
            | TealOp::BGe
            | TealOp::BEq
            | TealOp::BNe => {
                let b = pop_bytes(&mut stack)?;
                let a = pop_bytes(&mut stack)?;
                if a.len() > 64 || b.len() > 64 {
                    return None;
                }
                let ua = U512::from_be_bytes(&a);
                let ub = U512::from_be_bytes(&b);
                let res = match op {
                    TealOp::BAdd => ConstVal::Bytes(ua.checked_add(ub)?.to_minimal_be_bytes()),
                    TealOp::BSub => ConstVal::Bytes(ua.checked_sub(ub)?.to_minimal_be_bytes()),
                    TealOp::BMul => ConstVal::Bytes(ua.checked_mul(ub)?.to_minimal_be_bytes()),
                    TealOp::BDiv => ConstVal::Bytes(ua.checked_div_rem(ub)?.0.to_minimal_be_bytes()),
                    TealOp::BMod => ConstVal::Bytes(ua.checked_div_rem(ub)?.1.to_minimal_be_bytes()),
                    TealOp::BLt => ConstVal::Int(u64::from(ua < ub)),
                    TealOp::BLe => ConstVal::Int(u64::from(ua <= ub)),
                    TealOp::BGt => ConstVal::Int(u64::from(ua > ub)),
                    TealOp::BGe => ConstVal::Int(u64::from(ua >= ub)),
                    TealOp::BEq => ConstVal::Int(u64::from(ua == ub)),
                    TealOp::BNe => ConstVal::Int(u64::from(ua != ub)),
                    _ => unreachable!(),
                };
                stack.push(res);
            }

            // Control flow
            TealOp::Assert => {
                let cond = pop_int(&mut stack)?;
                if cond == 0 {
                    return None;
                }
            }
            TealOp::Err => return None,
            TealOp::Branch(lbl) => {
                b_idx = *label_to_idx.get(lbl.as_str())?;
                i_idx = 0;
            }
            TealOp::BranchZero(lbl) => {
                let cond = pop_int(&mut stack)?;
                if cond == 0 {
                    b_idx = *label_to_idx.get(lbl.as_str())?;
                    i_idx = 0;
                }
            }
            TealOp::BranchNonZero(lbl) => {
                let cond = pop_int(&mut stack)?;
                if cond != 0 {
                    b_idx = *label_to_idx.get(lbl.as_str())?;
                    i_idx = 0;
                }
            }
            TealOp::Switch(lbls) => {
                let idx = pop_int(&mut stack)?;
                if let Ok(u) = usize::try_from(idx)
                    && u < lbls.len()
                {
                    b_idx = *label_to_idx.get(lbls[u].as_str())?;
                    i_idx = 0;
                }
            }
            TealOp::Match(lbls) => {
                let scrutinee = stack.pop()?;
                let k = lbls.len();
                if stack.len() < k {
                    return None;
                }
                let start = stack.len() - k;
                let mut matched = None;
                for (j, cand) in stack[start..].iter().enumerate() {
                    if *cand == scrutinee {
                        matched = Some(j);
                        break;
                    }
                }
                stack.truncate(start);
                if let Some(j) = matched {
                    b_idx = *label_to_idx.get(lbls[j].as_str())?;
                    i_idx = 0;
                }
            }
            TealOp::CallSub(nested) => {
                let nested_fn = *ctx.fns.get(nested.as_str())?;
                let a = usize::from(nested_fn.args);
                if stack.len() < a {
                    return None;
                }
                let nested_args: Vec<ConstVal> = stack.drain(stack.len() - a..).collect();
                let nested_rets = eval_pure_call(ctx, nested, &nested_args, fuel, depth + 1)?;
                stack.extend(nested_rets);
            }
            TealOp::RetSub => {
                let r = usize::from(callee.returns);
                if stack.len() < r {
                    return None;
                }
                return Some(stack.split_off(stack.len() - r));
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;
    use crate::opt::optimize_fn;

    #[test]
    fn folds_koopman_through_dup_and_frame_slots() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushInt(152));
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 2,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        assert_eq!(func.locals, 0);
        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(ops, vec![TealOp::PushInt(309), TealOp::RetSub]);
    }

    #[test]
    fn folds_biguint_identities_and_preserves_divzero_and_overflow() {
        let mut bb0 = TealBlock::new("f_bb0");
        // (5 * 2) == 10 via itob + b* + b== + assert -> folds completely away!
        bb0.push(TealOp::PushInt(5));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::BMul);
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::BEq);
        bb0.push(TealOp::Assert);
        // 1 b/ 0 must stay (traps on AVM!)
        bb0.push(TealOp::PushBytes(vec![1]));
        bb0.push(TealOp::PushBytes(vec![]));
        bb0.push(TealOp::BDiv);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "f".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::PushBytes(vec![1]),
                TealOp::PushBytes(vec![]),
                TealOp::BDiv,
                TealOp::Pop,
                TealOp::PushInt(1),
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn ipce_folds_pure_callee_and_preserves_trapping_or_no_inline_calls() {
        // Pure helper: returns `a + b` if `b > 0`, else traps via `assert`.
        let mut pure_bb = TealBlock::new("checked_add_bb0");
        pure_bb.push(TealOp::FrameDig(-1));
        pure_bb.push(TealOp::PushInt(0));
        pure_bb.push(TealOp::Gt);
        pure_bb.push(TealOp::Assert);
        pure_bb.push(TealOp::FrameDig(-2));
        pure_bb.push(TealOp::FrameDig(-1));
        pure_bb.push(TealOp::Add);
        pure_bb.push(TealOp::RetSub);

        let mut pinned_bb = TealBlock::new("pinned_bb0");
        pinned_bb.push(TealOp::FrameDig(-1));
        pinned_bb.push(TealOp::PushInt(1));
        pinned_bb.push(TealOp::Add);
        pinned_bb.push(TealOp::RetSub);

        let mut entry_bb = TealBlock::new("approval_bb0");
        // Constant non-trapping call -> folds to 15!
        entry_bb.push(TealOp::PushInt(10));
        entry_bb.push(TealOp::PushInt(5));
        entry_bb.push(TealOp::CallSub("checked_add".to_string()));
        entry_bb.push(TealOp::PushInt(15));
        entry_bb.push(TealOp::Eq);
        entry_bb.push(TealOp::Assert);
        // Constant trapping call (b == 0) -> must NOT fold!
        entry_bb.push(TealOp::PushInt(10));
        entry_bb.push(TealOp::PushInt(0));
        entry_bb.push(TealOp::CallSub("checked_add".to_string()));
        entry_bb.push(TealOp::Pop);
        // Pinned `#[inline(never)]` call -> must NOT fold!
        entry_bb.push(TealOp::PushInt(41));
        entry_bb.push(TealOp::CallSub("pinned".to_string()));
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
                TealFn {
                    name: "checked_add".to_string(),
                    args: 2,
                    returns: 1,
                    locals: 0,
                    blocks: vec![pure_bb],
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

        // First test `sccp_fn_with_ipce` directly: only the valid constant call folds!
        let snapshot = prog.clone();
        let ipce = IpceContext::from_program(&snapshot);
        while sccp_fn_with_ipce(&mut prog.functions[0], Some(&ipce)) {}

        let ops_after_ipce: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        // Valid call folded to 15 and `15 == 15; assert` folded away; trapping call & pinned call remain!
        assert!(!ops_after_ipce.contains(&&TealOp::Eq));
        assert!(!ops_after_ipce.contains(&&TealOp::Assert));
        assert_eq!(
            ops_after_ipce
                .iter()
                .filter(|o| matches!(o, TealOp::CallSub(t) if t == "checked_add"))
                .count(),
            1
        );
        assert!(ops_after_ipce.contains(&&TealOp::CallSub("pinned".to_string())));

        // Running full `optimize_program` inlines the remaining single-use trapping call
        // and collapses it to `Err` (preserving the trap!), while never folding `pinned`.
        crate::opt::optimize_program(&mut prog);
        let ops_final: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        assert!(ops_final.contains(&&TealOp::Err));
    }

    #[test]
    fn folds_known_len_box_extract_round_trips_and_zero_padded_bitlen() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // box_extract(key, 0, 8) -> KnownLen(8), so `dup; len; 8; ==; assert` and `btoi; itob` fold away!
        bb0.push(TealOp::PushBytes(b"k".to_vec()));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BoxExtract);
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::Len);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::Eq);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::Btoi);
        bb0.push(TealOp::Itob);
        // `bzero(8); b|` on KnownLen(8) folds away!
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BZero);
        bb0.push(TealOp::BOr);
        // `"" || x` folds away!
        bb0.push(TealOp::PushBytes(vec![]));
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);
        // `bzero(8) || itob(x)` -> bitlen <= 64 folds away, and extract_uint64(8) folds back to x!
        bb0.push(TealOp::Txn("Round".to_string()));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BZero);
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::BitLen);
        bb0.push(TealOp::PushInt(64));
        bb0.push(TealOp::Le);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::ExtractUint64);
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                TealOp::PushBytes(b"k".to_vec()),
                TealOp::PushInt(0),
                TealOp::PushInt(8),
                TealOp::BoxExtract,
                TealOp::Log,
                TealOp::Txn("Round".to_string()),
                TealOp::RetSub,
            ]
        );
    }

    #[test]
    fn folds_constant_switch_in_bounds_and_oob_fallthrough() {
        let mut bb0 = TealBlock::new("entry");
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Switch(vec!["arm0".to_string(), "arm1".to_string()]));
        bb0.push(TealOp::PushInt(99));
        bb0.push(TealOp::RetSub);

        let mut arm0 = TealBlock::new("arm0");
        arm0.push(TealOp::PushInt(10));
        arm0.push(TealOp::RetSub);

        let mut arm1 = TealBlock::new("arm1");
        arm1.push(TealOp::PushInt(5));
        arm1.push(TealOp::Switch(vec!["dead0".to_string(), "dead1".to_string()]));
        arm1.push(TealOp::PushInt(42));
        arm1.push(TealOp::RetSub);

        let mut dead0 = TealBlock::new("dead0");
        dead0.push(TealOp::PushInt(100));
        dead0.push(TealOp::RetSub);

        let mut dead1 = TealBlock::new("dead1");
        dead1.push(TealOp::PushInt(200));
        dead1.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0, arm0, arm1, dead0, dead1],
        };

        optimize_fn(&mut func);

        // First switch jumps straight to arm1; second switch (5 >= 2) falls through to 42;
        // dead arms are pruned and `entry` + `arm1` merge into a single block returning 42.
        assert!(
            !func
                .blocks
                .iter()
                .flat_map(|b| &b.insts)
                .any(|i| matches!(i.op, TealOp::Switch(_)))
        );
        let all_ops: Vec<TealOp> = func
            .blocks
            .iter()
            .flat_map(|b| b.insts.iter().map(|i| i.op.clone()))
            .collect();
        assert_eq!(all_ops, vec![TealOp::PushInt(42), TealOp::RetSub]);
    }

    #[test]
    fn fuses_static_and_subslice_arc4_decode_encode_and_subsumes_min_len_traps() {
        // `decode_pair`: proto 1 2 -> extract_uint64(0), extract_uint64(8) (only traps if len < 16).
        let mut dec_bb = TealBlock::new("decode_pair_bb0");
        dec_bb.push(TealOp::FrameDig(-1));
        dec_bb.push(TealOp::PushInt(0));
        dec_bb.push(TealOp::ExtractUint64);
        dec_bb.push(TealOp::FrameDig(-1));
        dec_bb.push(TealOp::PushInt(8));
        dec_bb.push(TealOp::ExtractUint64);
        dec_bb.push(TealOp::RetSub);

        // `encode_pair`: proto 2 1 -> itob(-2) || itob(-1).
        let mut enc_bb = TealBlock::new("encode_pair_bb0");
        enc_bb.push(TealOp::FrameDig(-2));
        enc_bb.push(TealOp::Itob);
        enc_bb.push(TealOp::FrameDig(-1));
        enc_bb.push(TealOp::Itob);
        enc_bb.push(TealOp::Concat);
        enc_bb.push(TealOp::RetSub);

        // `approval`:
        // 1. Reads 16-byte `box_extract` -> decodes & re-encodes -> collapses to `box_extract` directly!
        // 2. Reads unknown-length `app_global_get` -> decodes & re-encodes -> collapses to `extract 0 16`
        //    and subsumes the dead `decode_pair` trap (since `extract 0 16` also requires len >= 16)!
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushBytes(b"k".to_vec()));
        entry_bb.push(TealOp::PushInt(0));
        entry_bb.push(TealOp::PushInt(16));
        entry_bb.push(TealOp::BoxExtract);
        entry_bb.push(TealOp::CallSub("decode_pair".to_string()));
        entry_bb.push(TealOp::CallSub("encode_pair".to_string()));
        entry_bb.push(TealOp::Log);

        entry_bb.push(TealOp::PushBytes(b"g".to_vec()));
        entry_bb.push(TealOp::AppGlobalGet);
        entry_bb.push(TealOp::CallSub("decode_pair".to_string()));
        entry_bb.push(TealOp::CallSub("encode_pair".to_string()));
        entry_bb.push(TealOp::Log);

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
                TealFn {
                    name: "decode_pair".to_string(),
                    args: 1,
                    returns: 2,
                    locals: 0,
                    blocks: vec![dec_bb],
                },
                TealFn {
                    name: "encode_pair".to_string(),
                    args: 2,
                    returns: 1,
                    locals: 0,
                    blocks: vec![enc_bb],
                },
            ],
        );

        crate::opt::optimize_program(&mut prog);

        // Both helper subroutines should be completely eliminated!
        assert_eq!(prog.functions.len(), 1);
        let ops: Vec<&TealOp> = prog.functions[0].blocks[0]
            .insts
            .iter()
            .map(|i| &i.op)
            .collect();
        assert!(!ops.iter().any(|o| matches!(o, TealOp::ExtractUint64 | TealOp::Itob | TealOp::Concat)));
        assert!(ops.contains(&&TealOp::BoxExtract));
        assert!(ops.contains(&&TealOp::Extract(0, 16)));
    }

    #[test]
    fn fuses_dynamic_arc4_tuple_decode_encode_and_shrinks_decoder_via_dre() {
        // `decode_str`: validates `extract_uint16(0) + 2 == len`, returns `extract 2 0`.
        let mut dec_str = TealBlock::new("decode_str_bb0");
        dec_str.push(TealOp::FrameDig(-1));
        dec_str.push(TealOp::PushInt(0));
        dec_str.push(TealOp::ExtractUint16);
        dec_str.push(TealOp::PushInt(2));
        dec_str.push(TealOp::Add);
        dec_str.push(TealOp::FrameDig(-1));
        dec_str.push(TealOp::Len);
        dec_str.push(TealOp::Eq);
        dec_str.push(TealOp::Assert);
        dec_str.push(TealOp::FrameDig(-1));
        dec_str.push(TealOp::Extract(2, 0));
        dec_str.push(TealOp::RetSub);

        // `decode_data`: decodes `(u64, string)` with head pointer `10` at offset 8.
        let mut dec_data = TealBlock::new("decode_data_bb0");
        dec_data.push(TealOp::FrameDig(-1));
        dec_data.push(TealOp::PushInt(0));
        dec_data.push(TealOp::ExtractUint64);
        dec_data.push(TealOp::FrameDig(-1));
        dec_data.push(TealOp::PushInt(8));
        dec_data.push(TealOp::ExtractUint16);
        dec_data.push(TealOp::Dup);
        dec_data.push(TealOp::PushInt(10));
        dec_data.push(TealOp::Eq);
        dec_data.push(TealOp::Assert);
        dec_data.push(TealOp::FrameDig(-1));
        dec_data.push(TealOp::Swap);
        dec_data.push(TealOp::FrameDig(-1));
        dec_data.push(TealOp::Len);
        dec_data.push(TealOp::Substring3);
        dec_data.push(TealOp::CallSub("decode_str".to_string()));
        dec_data.push(TealOp::RetSub);

        // `encode_data`: encodes `(u64, string)` as `itob(f0) || 0x000a || u16(len(s)) || s`.
        let mut enc_data = TealBlock::new("encode_data_bb0");
        enc_data.push(TealOp::FrameDig(-2));
        enc_data.push(TealOp::Itob);
        enc_data.push(TealOp::PushBytes(vec![0x00, 0x0a]));
        enc_data.push(TealOp::Concat);
        enc_data.push(TealOp::FrameDig(-1));
        enc_data.push(TealOp::Dup);
        enc_data.push(TealOp::Len);
        enc_data.push(TealOp::Itob);
        enc_data.push(TealOp::Extract(6, 2));
        enc_data.push(TealOp::Swap);
        enc_data.push(TealOp::Concat);
        enc_data.push(TealOp::Concat);
        enc_data.push(TealOp::RetSub);

        // Two callsites in `approval` so `decode_data` remains out-of-line and gets DRE'd to `proto 1 0`.
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        entry_bb.push(TealOp::CallSub("decode_data".to_string()));
        entry_bb.push(TealOp::CallSub("encode_data".to_string()));
        entry_bb.push(TealOp::Log);
        entry_bb.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        entry_bb.push(TealOp::CallSub("decode_data".to_string()));
        entry_bb.push(TealOp::CallSub("encode_data".to_string()));
        entry_bb.push(TealOp::Log);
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
                TealFn {
                    name: "decode_str".to_string(),
                    args: 1,
                    returns: 1,
                    locals: 0,
                    blocks: vec![dec_str],
                },
                TealFn {
                    name: "decode_data".to_string(),
                    args: 1,
                    returns: 2,
                    locals: 0,
                    blocks: vec![dec_data],
                },
                TealFn {
                    name: "encode_data".to_string(),
                    args: 2,
                    returns: 1,
                    locals: 0,
                    blocks: vec![enc_data],
                },
            ],
        );

        crate::opt::optimize_program(&mut prog);

        // `encode_data` must be completely eliminated!
        assert!(
            !prog.functions.iter().any(|f| f.name == "encode_data"),
            "encode_data should be dead after dynamic SliceOf fusion"
        );
        // `decode_data` must keep validation asserts while DRE drops its returns to 0.
        let dec = prog
            .functions
            .iter()
            .find(|f| f.name == "decode_data")
            .expect("decode_data validator should stay shared across both callsites");
        assert_eq!(dec.returns, 0);
        assert!(
            dec.blocks
                .iter()
                .flat_map(|b| &b.insts)
                .any(|i| matches!(i.op, TealOp::Assert))
        );
    }

    #[test]
    fn folds_bitlen_zero_padded_uint128_and_btoi_bitlen_round_trips() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Route 1: 16-byte uint128 validated `bitlen <= 64`, extracted low u64, re-padded with `bzero(8)`.
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::Len);
        bb0.push(TealOp::PushInt(16));
        bb0.push(TealOp::Eq);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::BitLen);
        bb0.push(TealOp::PushInt(64));
        bb0.push(TealOp::Le);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::ExtractUint64);
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::BZero);
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Log);

        // Route 2: 8-byte uint64 `btoi; dup; bitlen <= 32; assert; & 0xffffffff; itob`
        // -> eliminates `& 0xffffffff`, `btoi`, and `itob` while keeping both asserts!
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::Len);
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::Eq);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::Btoi);
        bb0.push(TealOp::Dup);
        bb0.push(TealOp::BitLen);
        bb0.push(TealOp::PushInt(32));
        bb0.push(TealOp::Le);
        bb0.push(TealOp::Assert);
        bb0.push(TealOp::PushInt(0xffff_ffff));
        bb0.push(TealOp::BitwiseAnd);
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::Log);

        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        optimize_fn(&mut func);

        let ops: Vec<&TealOp> = func.blocks[0].insts.iter().map(|i| &i.op).collect();
        assert!(!ops.contains(&&TealOp::ExtractUint64));
        assert!(!ops.contains(&&TealOp::BZero));
        assert!(!ops.contains(&&TealOp::Concat));
        assert!(!ops.contains(&&TealOp::BitwiseAnd));
        assert!(!ops.contains(&&TealOp::Itob));
        assert!(!ops.contains(&&TealOp::Btoi));
        assert_eq!(
            ops.iter().filter(|o| matches!(o, TealOp::Assert)).count(),
            4
        );
    }

    #[test]
    fn widens_loop_induction_maxval_and_preserves_exit_branch() {
        let mut bb0 = TealBlock::new("bb0");
        bb0.push(TealOp::PushInt(200));
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::Branch("loop_hdr".to_string()));

        let mut loop_hdr = TealBlock::new("loop_hdr");
        loop_hdr.push(TealOp::FrameDig(0));
        loop_hdr.push(TealOp::PushInt(256));
        loop_hdr.push(TealOp::Lt);
        loop_hdr.push(TealOp::BranchZero("exit".to_string()));
        loop_hdr.push(TealOp::FrameDig(0));
        loop_hdr.push(TealOp::PushInt(42));
        loop_hdr.push(TealOp::Stores);
        loop_hdr.push(TealOp::FrameDig(0));
        loop_hdr.push(TealOp::PushInt(1));
        loop_hdr.push(TealOp::Add);
        loop_hdr.push(TealOp::FrameBury(0));
        loop_hdr.push(TealOp::Branch("loop_hdr".to_string()));

        let mut exit = TealBlock::new("exit");
        exit.push(TealOp::Load(200));
        exit.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "echo".to_string(),
            args: 0,
            returns: 1,
            locals: 1,
            blocks: vec![bb0, loop_hdr, exit],
        };

        let _ = sccp_fn(&mut func);

        let all_ops: Vec<&TealOp> = func
            .blocks
            .iter()
            .flat_map(|b| b.insts.iter().map(|i| &i.op))
            .collect();
        assert!(
            all_ops.iter().any(|op| matches!(op, TealOp::BranchZero(_))),
            "SCCP must not fold away loop exit branch: {all_ops:?}"
        );
        assert!(
            all_ops.contains(&&TealOp::Load(200)),
            "exit block must remain reachable: {all_ops:?}"
        );
    }

    #[test]
    fn folds_non_adjacent_extract3_substring3_replace3_and_preserves_len_zero_extract3() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        // Non-adjacent `extract3`: `pushint 16; dig 1; swap; pushint 24; extract3` -> `dup; extract 16 24`
        bb0.push(TealOp::PushInt(16));
        bb0.push(TealOp::Dig(1));
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::PushInt(24));
        bb0.push(TealOp::Extract3);
        bb0.push(TealOp::Log);
        // `len == 0` MUST NOT fold to `extract 4 0` (which extracts to end of slice!).
        bb0.push(TealOp::PushInt(4));
        bb0.push(TealOp::Dig(1));
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Extract3);
        bb0.push(TealOp::Log);
        // Non-adjacent `substring3` -> `substring 2 10`
        bb0.push(TealOp::PushInt(2));
        bb0.push(TealOp::Dig(1));
        bb0.push(TealOp::Swap);
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::Substring3);
        bb0.push(TealOp::Log);
        // Non-adjacent `replace3` -> `replace2 8`
        bb0.push(TealOp::PushInt(8));
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 2));
        bb0.push(TealOp::Replace3);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        crate::opt::optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert!(ops.contains(&TealOp::Extract(16, 24)), "{ops:?}");
        assert!(ops.contains(&TealOp::Substring(2, 10)), "{ops:?}");
        assert!(ops.contains(&TealOp::Replace2(8)), "{ops:?}");
        assert!(
            !ops.contains(&TealOp::Extract(4, 0)),
            "extract3 with len == 0 must never fold to extract 4 0: {ops:?}"
        );
        assert!(ops.contains(&TealOp::Extract3), "{ops:?}");
    }

    #[test]
    fn folds_canonical_arc4_bool_setbit_getbit_round_trips() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Produce canonical ARC-4 bool via `getbit` -> `setbit(0x00, 0, bit)`
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 1));
        bb0.push(TealOp::PushInt(336));
        bb0.push(TealOp::GetBit);
        bb0.push(TealOp::PushBytes(vec![0x00]));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Uncover(2));
        bb0.push(TealOp::SetBit);
        // Immediately re-decode and re-encode via `getbit 0; setbit(0x00, 0, bit)` -> elided!
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::GetBit);
        bb0.push(TealOp::PushBytes(vec![0x00]));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Uncover(2));
        bb0.push(TealOp::SetBit);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        crate::opt::optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        let setbit_count = ops.iter().filter(|op| matches!(op, TealOp::SetBit)).count();
        let getbit_count = ops.iter().filter(|op| matches!(op, TealOp::GetBit)).count();
        assert_eq!(setbit_count, 1, "redundant setbit should fold away: {ops:?}");
        assert_eq!(getbit_count, 1, "redundant getbit should fold away: {ops:?}");
    }

    #[test]
    fn folds_constant_hashes_and_selects_immediate_vs_stack_op_variants() {
        let mut bb0 = TealBlock::new("approval_bb0");
        // Constant hash folding
        bb0.push(TealOp::PushBytes(b"Hello World".to_vec()));
        bb0.push(TealOp::Sha256);
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushBytes(b"Hello World".to_vec()));
        bb0.push(TealOp::Keccak256);
        bb0.push(TealOp::Log);
        // Immediate vs stack op variant selection
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Gtxnsas("ApplicationArgs".to_string()));
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(256));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Gtxnsas("ApplicationArgs".to_string()));
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::PushInt(256));
        bb0.push(TealOp::Gtxnsas("ApplicationArgs".to_string()));
        bb0.push(TealOp::Log);
        bb0.push(TealOp::PushInt(256));
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::Gloadss);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(0));
        bb0.push(TealOp::PushInt(256));
        bb0.push(TealOp::Gloadss);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(3));
        bb0.push(TealOp::Gaids);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(256));
        bb0.push(TealOp::Gaids);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let mut func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        crate::opt::optimize_fn(&mut func);

        let ops: Vec<TealOp> = func.blocks[0].insts.iter().map(|i| i.op.clone()).collect();
        assert!(!ops.contains(&TealOp::Sha256), "sha256 on literal should fold: {ops:?}");
        assert!(!ops.contains(&TealOp::Keccak256), "keccak256 on literal should fold: {ops:?}");
        assert!(ops.contains(&TealOp::PushBytes(crate::crypto_fold::sha256(b"Hello World").to_vec())));
        assert!(ops.contains(&TealOp::Gtxna(0, "ApplicationArgs".to_string(), 1)), "{ops:?}");
        assert!(ops.contains(&TealOp::Gtxnsa("ApplicationArgs".to_string(), 0)), "{ops:?}");
        assert!(ops.contains(&TealOp::Gtxnas(0, "ApplicationArgs".to_string())), "{ops:?}");
        assert!(ops.contains(&TealOp::Gloads(0)), "{ops:?}");
        assert!(ops.contains(&TealOp::Gloadss), "{ops:?}");
        assert!(ops.contains(&TealOp::Gaid(3)), "{ops:?}");
        assert!(ops.contains(&TealOp::Gaids), "{ops:?}");
    }
}
