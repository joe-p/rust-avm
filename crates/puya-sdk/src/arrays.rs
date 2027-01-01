//! Native AVM array containers (`FixedArray`, `ImmutableFixedArray`, `Array`,
//! `ImmutableArray`, `ReferenceArray`) with ARC-4 encoding (static, bit-packed `bool`,
//! and dynamic head/tail elements) and zero-reference iterators.

use core::marker::PhantomData;
use core::ops::Add;

use crate::arc4::Arc4Codec;
use crate::intrinsics;
use crate::storage::{LocalAccount, Packable, StateValue};
use crate::types::{AvmSize, Bytes, ToLogBytes};

// ============================================================================
// Low-level ARC-4 array byte helpers
// ============================================================================

#[inline(always)]
const fn bool_packed_len(count: u64) -> u64 {
    count.div_ceil(8)
}

#[inline(always)]
fn u16_be(v: u64) -> Bytes {
    Bytes::from_u64(v).extract(6, 2)
}

/// Reads dynamic element `idx` from an ARC-4 head+tail byte slice (`count` elements).
#[inline(always)]
fn dyn_body_get(body: Bytes, count: u64, idx: u64) -> Bytes {
    intrinsics::assert(idx < count);
    let start = body.extract_u16(idx * 2) as u64;
    let next_idx = idx + 1;
    // Every dynamic ARC-4 element encodes to >= 2 bytes, so `body.len() >= count * 2 + 2`
    // whenever `count >= 1` (guaranteed by `idx < count`). Thus `extract_u16(next_idx * 2)`
    // is always in-bounds even when `next_idx == count`, enabling branchless `select`.
    let end = intrinsics::select_u64(
        body.len(),
        body.extract_u16(next_idx * 2) as u64,
        next_idx < count,
    );
    body.substring(start, end)
}

/// Replaces dynamic element `idx` in an ARC-4 head+tail byte slice (`count` elements).
fn dyn_body_set(body: Bytes, count: u64, idx: u64, new_elem: Bytes) -> Bytes {
    intrinsics::assert(idx < count);
    let start = body.extract_u16(idx * 2) as u64;
    let next_idx = idx + 1;
    let end = intrinsics::select_u64(
        body.len(),
        body.extract_u16(next_idx * 2) as u64,
        next_idx < count,
    );
    let old_len = end - start;
    let new_len = new_elem.len();

    let mut updated = body
        .substring(0, start)
        .concat(new_elem)
        .concat(body.extract_from(end));

    // Branchless offset update: `cur_off >= end >= old_len` and `cur_off + new_len <= 8192`,
    // so `(cur_off + new_len) - old_len` never overflows or underflows in AVM `uint64`.
    let head_end = count * 2;
    let mut off_pos = next_idx * 2;
    while off_pos < head_end {
        let cur_off = updated.extract_u16(off_pos) as u64;
        let next_off = (cur_off + new_len) - old_len;
        updated = updated.replace(off_pos, u16_be(next_off));
        off_pos += 2;
    }
    updated
}

/// Appends one encoded dynamic element to an ARC-4 head+tail byte slice (`cur_count` elements).
fn dyn_body_push(body: Bytes, cur_count: u64, new_elem: Bytes) -> Bytes {
    let head_end = cur_count * 2;
    let mut new_head = Bytes::empty();
    let mut off_pos = 0u64;
    while off_pos < head_end {
        let old_off = body.extract_u16(off_pos) as u64;
        new_head = new_head.concat(u16_be(old_off + 2));
        off_pos += 2;
    }
    let new_tail_off = body.len() + 2;
    new_head = new_head.concat(u16_be(new_tail_off));
    let old_tail = body.extract_from(head_end);
    new_head.concat(old_tail).concat(new_elem)
}

/// Pops the last dynamic element from an ARC-4 head+tail byte slice, returning `(new_body, popped)`.
fn dyn_body_pop(body: Bytes, cur_count: u64) -> (Bytes, Bytes) {
    intrinsics::assert(cur_count > 0);
    let new_head_end = (cur_count - 1) * 2;
    let last_start = body.extract_u16(new_head_end) as u64;
    let popped = body.extract_from(last_start);
    if new_head_end == 0 {
        return (Bytes::empty(), popped);
    }
    let mut new_head = Bytes::empty();
    let mut off_pos = 0u64;
    while off_pos < new_head_end {
        let old_off = body.extract_u16(off_pos) as u64;
        new_head = new_head.concat(u16_be(old_off - 2));
        off_pos += 2;
    }
    let kept_tail = body.substring(cur_count * 2, last_start);
    (new_head.concat(kept_tail), popped)
}

/// Concatenates two ARC-4 dynamic head+tail byte slices (`count1` + `count2` elements).
fn dyn_body_concat(body1: Bytes, count1: u64, body2: Bytes, count2: u64) -> Bytes {
    if count2 == 0 {
        return body1;
    }
    if count1 == 0 {
        return body2;
    }
    let head1_end = count1 * 2;
    let head2_end = count2 * 2;
    let shift2 = body1.len();
    let mut head = Bytes::empty();
    let mut off_pos = 0u64;
    while off_pos < head1_end {
        let o = body1.extract_u16(off_pos) as u64;
        head = head.concat(u16_be(o + head2_end));
        off_pos += 2;
    }
    off_pos = 0;
    while off_pos < head2_end {
        let o = body2.extract_u16(off_pos) as u64;
        head = head.concat(u16_be(o + shift2));
        off_pos += 2;
    }
    let tail1 = body1.extract_from(head1_end);
    let tail2 = body2.extract_from(head2_end);
    head.concat(tail1).concat(tail2)
}

/// Strictly validates ARC-4 dynamic head/tail invariants and recursively validates every element.
/// Kept out-of-line so Puya does not duplicate the nested validation loop when multiple
/// dynamic fields/elements share a monomorphization after unchecked storage decode
/// stopped routing through strict validation.
#[inline(never)]
fn dyn_body_validate_elem<T: Arc4Codec>(body: Bytes, count: u64) {
    if count == 0 {
        intrinsics::assert(body.is_empty());
        return;
    }
    let head_len = count * 2;
    let total_len = body.len();
    intrinsics::assert(total_len >= head_len);
    let mut expected_tail = head_len;
    let mut head_off = 0u64;
    let mut remaining = count;
    while remaining > 0 {
        let start = body.extract_u16(head_off) as u64;
        intrinsics::assert(start == expected_tail);
        let next_off = head_off + 2;
        // Valid dynamic ARC-4 elements encode to >= 2 bytes, so the next head
        // entry is in bounds whenever `count >= 1`; use a branchless select as
        // in `dyn_body_get` to avoid a loop-carried branch block.
        let end = intrinsics::select_u64(
            total_len,
            body.extract_u16(next_off) as u64,
            remaining > 1,
        );
        T::arc4_validate(body.substring(start, end));
        expected_tail = end;
        head_off = next_off;
        remaining -= 1;
    }
}

/// Strict validation loop for dynamic arrays whose element encoding is a 2-byte
/// length-prefixed byte sequence (`Bytes`, `String`, `DynamicBytes`, `u8[]`, ...).
/// Non-generic so byte/string/u8 array element monomorphizations share one subroutine.
#[inline(never)]
fn dyn_body_validate_byte_seq(body: Bytes, count: u64) {
    if count == 0 {
        intrinsics::assert(body.is_empty());
        return;
    }
    let head_len = count * 2;
    let total_len = body.len();
    intrinsics::assert(total_len >= head_len);
    let mut expected_tail = head_len;
    let mut head_off = 0u64;
    let mut remaining = count;
    while remaining > 0 {
        let start = body.extract_u16(head_off) as u64;
        intrinsics::assert(start == expected_tail);
        let next_off = head_off + 2;
        let end = intrinsics::select_u64(
            total_len,
            body.extract_u16(next_off) as u64,
            remaining > 1,
        );
        let elem = body.substring(start, end);
        let declared = elem.extract_u16(0) as u64;
        intrinsics::assert(declared + 2 == elem.len());
        expected_tail = end;
        head_off = next_off;
        remaining -= 1;
    }
}

#[inline(always)]
fn dyn_body_validate_typed<T: Arc4Codec>(body: Bytes, count: u64) {
    if T::IS_ARC4_BYTE_SEQ {
        dyn_body_validate_byte_seq(body, count);
    } else {
        dyn_body_validate_elem::<T>(body, count);
    }
}

// ============================================================================
// Shared non-generic ARC-4 `Array<T>` helpers (prevent per-type duplication)
// ============================================================================

fn static_array_validate(bytes: Bytes, elem_len: u64) {
    let count = bytes.extract_u16(0) as u64;
    intrinsics::assert(count * elem_len + 2 == bytes.len());
}

fn bool_array_validate(bytes: Bytes) {
    let count = bytes.extract_u16(0) as u64;
    intrinsics::assert(bool_packed_len(count) + 2 == bytes.len());
}

#[inline(always)]
fn dyn_array_validate_elem<T: Arc4Codec>(bytes: Bytes) {
    let count = bytes.extract_u16(0) as u64;
    dyn_body_validate_typed::<T>(bytes.extract_from(2), count);
}

fn bool_array_push(data: Bytes, val: bool) -> Bytes {
    let count = data.extract_u16(0) as u64;
    let grown = if count % 8 == 0 {
        data.concat(Bytes::from_slice(&[0u8]))
    } else {
        data
    };
    grown
        .set_bit(16 + count, val)
        .replace(0, u16_be(count + 1))
}

fn bool_array_pop(data: Bytes) -> (Bytes, bool) {
    let count = data.extract_u16(0) as u64;
    intrinsics::assert(count > 0);
    let new_count = count - 1;
    let popped = data.get_bit(16 + new_count);
    let shrunk = if new_count % 8 == 0 {
        data.extract(0, data.len() - 1)
    } else {
        data.set_bit(16 + new_count, false)
    };
    (shrunk.replace(0, u16_be(new_count)), popped)
}

fn bool_array_concat(a: Bytes, b: Bytes) -> Bytes {
    let mut count = a.extract_u16(0) as u64;
    let c2 = b.extract_u16(0) as u64;
    let mut out = a;
    let mut i = 0u64;
    while i < c2 {
        if count % 8 == 0 {
            out = out.concat(Bytes::from_slice(&[0u8]));
        }
        out = out.set_bit(16 + count, b.get_bit(16 + i));
        count += 1;
        i += 1;
    }
    out.replace(0, u16_be(count))
}

#[inline(never)]
fn dyn_array_get(data: Bytes, idx: u64) -> Bytes {
    let count = data.extract_u16(0) as u64;
    dyn_body_get(data.extract_from(2), count, idx)
}

fn dyn_array_set(data: Bytes, idx: u64, new_elem: Bytes) -> Bytes {
    let count = data.extract_u16(0) as u64;
    let body = dyn_body_set(data.extract_from(2), count, idx, new_elem);
    u16_be(count).concat(body)
}

fn dyn_array_push(data: Bytes, new_elem: Bytes) -> Bytes {
    let count = data.extract_u16(0) as u64;
    let body = dyn_body_push(data.extract_from(2), count, new_elem);
    u16_be(count + 1).concat(body)
}

fn dyn_array_pop(data: Bytes) -> (Bytes, Bytes) {
    let count = data.extract_u16(0) as u64;
    let (body, popped) = dyn_body_pop(data.extract_from(2), count);
    (u16_be(count - 1).concat(body), popped)
}

fn dyn_array_concat(a: Bytes, b: Bytes) -> Bytes {
    let c1 = a.extract_u16(0) as u64;
    let c2 = b.extract_u16(0) as u64;
    let body = dyn_body_concat(a.extract_from(2), c1, b.extract_from(2), c2);
    u16_be(c1 + c2).concat(body)
}

// ============================================================================
// FixedArray<T, N> & ImmutableFixedArray<T, N>
// ============================================================================

/// Mutable fixed-length native AVM array backed by ARC-4 `T[N]` byte encoding.
pub struct FixedArray<T, const N: usize> {
    data: Bytes,
    _marker: PhantomData<T>,
}

impl<T, const N: usize> Copy for FixedArray<T, N> {}
impl<T, const N: usize> Clone for FixedArray<T, N> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

/// Immutable value-semantic fixed-length native AVM array backed by ARC-4 `T[N]` byte encoding.
pub struct ImmutableFixedArray<T, const N: usize> {
    data: Bytes,
    _marker: PhantomData<T>,
}

impl<T, const N: usize> Copy for ImmutableFixedArray<T, N> {}
impl<T, const N: usize> Clone for ImmutableFixedArray<T, N> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

/// Alias for [`FixedArray`] matching ARC-4 `StaticArray<T, N>`.
pub type StaticArray<T, const N: usize> = FixedArray<T, N>;

impl<T: Arc4Codec, const N: usize> FixedArray<T, N> {
    pub const LEN: u64 = N as u64;
    pub const BYTE_LEN: u64 = if N == 0 || T::IS_DYNAMIC {
        0
    } else if T::IS_BOOL {
        bool_packed_len(N as u64)
    } else {
        (N as u64) * T::FIXED_LEN
    };

    /// Creates a zero-initialized `FixedArray<T, N>` (1-op `bzero` for static types).
    pub fn zeroed() -> Self {
        if N > 0 && T::IS_DYNAMIC {
            Self::full(T::arc4_default())
        } else {
            Self {
                data: Bytes::bzero(Self::BYTE_LEN),
                _marker: PhantomData,
            }
        }
    }

    /// Creates a `FixedArray<T, N>` filled with `N` copies of `val`.
    /// Unrolled for small `N <= 4` (and single-byte `N <= 8` bool arrays) to avoid runtime
    /// loop overhead and frame spills.
    pub fn full(val: T) -> Self {
        if N == 0 {
            return Self {
                data: Bytes::empty(),
                _marker: PhantomData,
            };
        }
        if T::IS_BOOL {
            let b = val.arc4_to_bool();
            if N <= 8 {
                let true_byte: u8 = const {
                    if N >= 8 {
                        0xffu8
                    } else {
                        0xffu8 << (8 - N)
                    }
                };
                return Self {
                    data: intrinsics::select_bytes(
                        Bytes::bzero(1),
                        Bytes::from_slice(&[true_byte]),
                        b,
                    ),
                    _marker: PhantomData,
                };
            }
            let mut body = Bytes::bzero(Self::BYTE_LEN);
            if b {
                let mut i = 0u64;
                while i < N as u64 {
                    body = body.set_bit(i, true);
                    i += 1;
                }
            }
            Self {
                data: body,
                _marker: PhantomData,
            }
        } else if T::IS_DYNAMIC {
            let enc = val.arc4_encode();
            let data = match N {
                1 => Bytes::from_slice(&[0u8, 2]).concat(enc),
                2 => {
                    let l = enc.len();
                    Bytes::from_slice(&[0u8, 4])
                        .concat(u16_be(4 + l))
                        .concat(enc)
                        .concat(enc)
                }
                3 => {
                    let l = enc.len();
                    let off1 = 6 + l;
                    let off2 = off1 + l;
                    Bytes::from_slice(&[0u8, 6])
                        .concat(u16_be(off1))
                        .concat(u16_be(off2))
                        .concat(enc)
                        .concat(enc)
                        .concat(enc)
                }
                4 => {
                    let l = enc.len();
                    let off1 = 8 + l;
                    let off2 = off1 + l;
                    let off3 = off2 + l;
                    Bytes::from_slice(&[0u8, 8])
                        .concat(u16_be(off1))
                        .concat(u16_be(off2))
                        .concat(u16_be(off3))
                        .concat(enc)
                        .concat(enc)
                        .concat(enc)
                        .concat(enc)
                }
                _ => {
                    let enc_len = enc.len();
                    let mut head = Bytes::empty();
                    let mut tail = Bytes::empty();
                    let mut off = (N as u64) * 2;
                    let mut i = 0u64;
                    while i < N as u64 {
                        head = head.concat(u16_be(off));
                        tail = tail.concat(enc);
                        off += enc_len;
                        i += 1;
                    }
                    head.concat(tail)
                }
            };
            Self {
                data,
                _marker: PhantomData,
            }
        } else {
            let enc = val.arc4_encode();
            let data = match N {
                1 => enc,
                2 => enc.concat(enc),
                3 => enc.concat(enc).concat(enc),
                4 => {
                    let pair = enc.concat(enc);
                    pair.concat(pair)
                }
                _ => {
                    let mut out = Bytes::empty();
                    let mut i = 0u64;
                    while i < N as u64 {
                        out = out.concat(enc);
                        i += 1;
                    }
                    out
                }
            };
            Self {
                data,
                _marker: PhantomData,
            }
        }
    }

    pub fn from_bytes(bytes: Bytes) -> Self {
        if N > 0 && T::IS_DYNAMIC {
            dyn_body_validate_typed::<T>(bytes, N as u64);
        } else {
            intrinsics::assert(bytes.len() == Self::BYTE_LEN);
        }
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    pub fn validate(&self) {
        if N > 0 && T::IS_DYNAMIC {
            dyn_body_validate_typed::<T>(self.data, N as u64);
        } else {
            intrinsics::assert(self.data.len() == Self::BYTE_LEN);
        }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_immutable(imm: ImmutableFixedArray<T, N>) -> Self {
        Self {
            data: imm.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_array(arr: Array<T>) -> Self {
        intrinsics::assert(arr.len() == N as u64);
        Self {
            data: arr.data.extract_from(2),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_immutable_array(arr: ImmutableArray<T>) -> Self {
        intrinsics::assert(arr.len() == N as u64);
        Self {
            data: arr.data.extract_from(2),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        N as u64
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        N == 0
    }

    #[inline(always)]
    pub fn to_bool(&self) -> bool {
        N != 0
    }

    #[inline(always)]
    pub fn get_neg(&self, neg_idx: u64) -> T {
        intrinsics::assert(neg_idx >= 1 && neg_idx <= N as u64);
        self.get((N as u64) - neg_idx)
    }

    #[inline(always)]
    pub fn copy(&self) -> Self {
        *self
    }

    #[inline(always)]
    pub fn freeze(&self) -> ImmutableFixedArray<T, N> {
        ImmutableFixedArray {
            data: self.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn get(&self, idx: u64) -> T {
        if T::IS_BOOL {
            intrinsics::assert(idx < N as u64);
            T::arc4_from_bool(intrinsics::arc4_bool_array_extract_bridge::<Self>(
                self.data, idx,
            ))
        } else if N > 0 && T::IS_DYNAMIC {
            T::arc4_decode_unchecked(dyn_body_get(self.data, N as u64, idx))
        } else {
            // `arc4_array_extract_bridge` lowers to `extract3`, which traps on an
            // out-of-bounds element index, so no separate bounds assertion is needed.
            intrinsics::arc4_decode_bridge::<T>(
                intrinsics::arc4_array_extract_bridge::<Self>(self.data, idx),
            )
        }
    }

    #[inline(always)]
    pub fn set(&mut self, idx: u64, val: T) {
        if T::IS_BOOL {
            intrinsics::assert(idx < N as u64);
            self.data = intrinsics::arc4_bool_array_replace_bridge::<Self>(
                self.data,
                idx,
                val.arc4_to_bool(),
            );
        } else if N > 0 && T::IS_DYNAMIC {
            self.data = dyn_body_set(self.data, N as u64, idx, val.arc4_encode());
        } else if T::FIXED_LEN == 1 {
            intrinsics::assert(idx < N as u64);
            self.data = T::arc4_replace_at(self.data, idx, val);
        } else {
            intrinsics::assert(idx < N as u64);
            self.data = intrinsics::arc4_array_replace_bridge::<Self>(
                self.data,
                idx,
                val.arc4_encode(),
            );
        }
    }
}

impl<T: Arc4Codec, const N: usize> PartialEq for FixedArray<T, N> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Arc4Codec, const N: usize> Eq for FixedArray<T, N> {}

impl<T: Arc4Codec, const N: usize> Arc4Codec for FixedArray<T, N> {
    const IS_DYNAMIC: bool = N > 0 && T::IS_DYNAMIC;
    const FIXED_LEN: u64 = Self::BYTE_LEN;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zeroed()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        if N > 0 && T::IS_DYNAMIC {
            dyn_body_validate_typed::<T>(bytes, N as u64);
        } else {
            intrinsics::assert(bytes.len() == Self::BYTE_LEN);
        }
    }
}

impl<T: Arc4Codec, const N: usize> ToLogBytes for FixedArray<T, N> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

impl<T: Arc4Codec, const N: usize> Packable for FixedArray<T, N> {
    const ENCODED_LEN: u64 = Self::BYTE_LEN;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }
}

impl<T: Arc4Codec, const N: usize> StateValue for FixedArray<T, N> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes_unchecked(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        Self::from_bytes_unchecked(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<T: Arc4Codec, const N: usize> AvmSize for FixedArray<T, N> {
    const SIZE: u64 = Self::BYTE_LEN;
}

impl<T: Arc4Codec, const N: usize> ImmutableFixedArray<T, N> {
    pub const LEN: u64 = N as u64;
    pub const BYTE_LEN: u64 = FixedArray::<T, N>::BYTE_LEN;

    #[inline(always)]
    pub fn zeroed() -> Self {
        FixedArray::<T, N>::zeroed().freeze()
    }

    #[inline(always)]
    pub fn full(val: T) -> Self {
        FixedArray::<T, N>::full(val).freeze()
    }

    #[inline(always)]
    pub fn from_fixed(arr: FixedArray<T, N>) -> Self {
        arr.freeze()
    }

    pub fn from_bytes(bytes: Bytes) -> Self {
        FixedArray::<T, N>::from_bytes(bytes).freeze()
    }

    #[inline(always)]
    pub fn validate(&self) {
        self.to_mutable().validate();
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn to_mutable(self) -> FixedArray<T, N> {
        FixedArray {
            data: self.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        N as u64
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        N == 0
    }

    pub fn get(&self, idx: u64) -> T {
        self.to_mutable().get(idx)
    }

    pub fn replace(self, idx: u64, val: T) -> Self {
        let mut m = self.to_mutable();
        m.set(idx, val);
        m.freeze()
    }
}

impl<T: Arc4Codec, const N: usize> PartialEq for ImmutableFixedArray<T, N> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Arc4Codec, const N: usize> Eq for ImmutableFixedArray<T, N> {}

impl<T: Arc4Codec, const N: usize> Arc4Codec for ImmutableFixedArray<T, N> {
    const IS_DYNAMIC: bool = N > 0 && T::IS_DYNAMIC;
    const FIXED_LEN: u64 = Self::BYTE_LEN;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zeroed()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        FixedArray::<T, N>::arc4_validate(bytes);
    }
}

impl<T: Arc4Codec, const N: usize> ToLogBytes for ImmutableFixedArray<T, N> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

impl<T: Arc4Codec, const N: usize> Packable for ImmutableFixedArray<T, N> {
    const ENCODED_LEN: u64 = Self::BYTE_LEN;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }
}

impl<T: Arc4Codec, const N: usize> StateValue for ImmutableFixedArray<T, N> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes_unchecked(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        Self::from_bytes_unchecked(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<T: Arc4Codec, const N: usize> AvmSize for ImmutableFixedArray<T, N> {
    const SIZE: u64 = Self::BYTE_LEN;
}

// Tuple constructors for FixedArray / ImmutableFixedArray (1..=12 elements)
macro_rules! impl_fixed_array_from_tuple {
    ( $cnt:literal; $( ($idx:tt, $T:ty) ),+ ) => {
        impl<T: Arc4Codec> From<($($T,)+)> for FixedArray<T, $cnt> {
            #[inline(always)]
            #[allow(unused_assignments)]
            fn from(v: ($($T,)+)) -> Self {
                if T::IS_BOOL {
                    let mut data = Bytes::bzero(bool_packed_len($cnt));
                    $( data = data.set_bit($idx, v.$idx.arc4_to_bool()); )+
                    Self::from_bytes_unchecked(data)
                } else if T::IS_DYNAMIC {
                    let mut head = Bytes::empty();
                    let mut tail = Bytes::empty();
                    let mut off: u64 = ($cnt as u64) * 2;
                    $(
                        let enc = v.$idx.arc4_encode();
                        head = head.concat(u16_be(off));
                        tail = tail.concat(enc);
                        off += enc.len();
                    )+
                    let _ = off;
                    Self::from_bytes_unchecked(head.concat(tail))
                } else {
                    let mut data = Bytes::empty();
                    $( data = data.concat(v.$idx.arc4_encode()); )+
                    Self::from_bytes_unchecked(data)
                }
            }
        }

        impl<T: Arc4Codec> From<($($T,)+)> for ImmutableFixedArray<T, $cnt> {
            #[inline(always)]
            fn from(v: ($($T,)+)) -> Self {
                FixedArray::<T, $cnt>::from(v).freeze()
            }
        }
    };
}

impl_fixed_array_from_tuple!(1; (0, T));
impl_fixed_array_from_tuple!(2; (0, T), (1, T));
impl_fixed_array_from_tuple!(3; (0, T), (1, T), (2, T));
impl_fixed_array_from_tuple!(4; (0, T), (1, T), (2, T), (3, T));
impl_fixed_array_from_tuple!(5; (0, T), (1, T), (2, T), (3, T), (4, T));
impl_fixed_array_from_tuple!(6; (0, T), (1, T), (2, T), (3, T), (4, T), (5, T));
impl_fixed_array_from_tuple!(8; (0, T), (1, T), (2, T), (3, T), (4, T), (5, T), (6, T), (7, T));
impl_fixed_array_from_tuple!(12; (0, T), (1, T), (2, T), (3, T), (4, T), (5, T), (6, T), (7, T), (8, T), (9, T), (10, T), (11, T));

// Zero-reference value iterator for FixedArray & ImmutableFixedArray
pub struct FixedArrayIter<T, const N: usize> {
    arr: FixedArray<T, N>,
    idx: u64,
}

impl<T, const N: usize> Copy for FixedArrayIter<T, N> {}
impl<T, const N: usize> Clone for FixedArrayIter<T, N> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec, const N: usize> Iterator for FixedArrayIter<T, N> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        if self.idx < N as u64 {
            let item = self.arr.get(self.idx);
            self.idx += 1;
            Some(item)
        } else {
            None
        }
    }
}

impl<T: Arc4Codec, const N: usize> IntoIterator for FixedArray<T, N> {
    type Item = T;
    type IntoIter = FixedArrayIter<T, N>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        FixedArrayIter { arr: self, idx: 0 }
    }
}

impl<T: Arc4Codec, const N: usize> IntoIterator for ImmutableFixedArray<T, N> {
    type Item = T;
    type IntoIter = FixedArrayIter<T, N>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        FixedArrayIter {
            arr: self.to_mutable(),
            idx: 0,
        }
    }
}

// ============================================================================
// Array<T> (ARC-4 DynamicArray<T>) & ImmutableArray<T>
// ============================================================================

/// Mutable dynamic-length native AVM array backed by ARC-4 `T[]` (2-byte big-endian count
/// prefix + static, bit-packed `bool`, or dynamic head/tail elements).
pub struct Array<T> {
    data: Bytes,
    _marker: PhantomData<T>,
}

impl<T> Copy for Array<T> {}
impl<T> Clone for Array<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

/// Alias for [`Array`] matching ARC-4 `DynamicArray<T>`.
pub type DynamicArray<T> = Array<T>;

/// Immutable value-semantic dynamic-length native AVM array backed by ARC-4 `T[]`.
pub struct ImmutableArray<T> {
    data: Bytes,
    _marker: PhantomData<T>,
}

impl<T> Copy for ImmutableArray<T> {}
impl<T> Clone for ImmutableArray<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec> Array<T> {
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            data: Bytes::from_slice(&[0, 0]),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes(bytes: Bytes) -> Self {
        if T::IS_BOOL {
            bool_array_validate(bytes);
        } else if T::IS_DYNAMIC {
            dyn_array_validate_elem::<T>(bytes);
        } else {
            static_array_validate(bytes, T::FIXED_LEN);
        }
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn validate(&self) {
        if T::IS_BOOL {
            bool_array_validate(self.data);
        } else if T::IS_DYNAMIC {
            dyn_array_validate_elem::<T>(self.data);
        } else {
            static_array_validate(self.data, T::FIXED_LEN);
        }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_immutable(imm: ImmutableArray<T>) -> Self {
        Self {
            data: imm.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_fixed<const N: usize>(f: FixedArray<T, N>) -> Self {
        Self {
            data: u16_be(N as u64).concat(f.data),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_immutable_fixed<const N: usize>(f: ImmutableFixedArray<T, N>) -> Self {
        Self {
            data: u16_be(N as u64).concat(f.data),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_ref(r: ReferenceArray<T>) -> Self {
        r.freeze().to_mutable()
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        self.data.extract_u16(0) as u64
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline(always)]
    pub fn to_bool(&self) -> bool {
        !self.is_empty()
    }

    #[inline(always)]
    pub fn get_neg(&self, neg_idx: u64) -> T {
        let count = self.len();
        intrinsics::assert(neg_idx >= 1 && neg_idx <= count);
        self.get(count - neg_idx)
    }

    #[inline(always)]
    pub fn copy(&self) -> Self {
        *self
    }

    #[inline(always)]
    pub fn freeze(&self) -> ImmutableArray<T> {
        ImmutableArray {
            data: self.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn get(&self, idx: u64) -> T {
        if T::IS_BOOL {
            intrinsics::assert(idx < self.len());
            T::arc4_from_bool(intrinsics::arc4_bool_array_extract_bridge::<Self>(
                self.data, idx,
            ))
        } else if T::IS_DYNAMIC {
            T::arc4_decode_unchecked(dyn_array_get(self.data, idx))
        } else {
            // `arc4_array_body_extract_bridge` lowers to `extract3` on the body after
            // the 2-byte length header, which traps on out-of-bounds element indexes
            // and avoids recomputing the `+ 2` header offset at every access.
            intrinsics::arc4_decode_bridge::<T>(
                intrinsics::arc4_array_body_extract_bridge::<Self>(
                    self.data.extract_from(2),
                    idx,
                ),
            )
        }
    }

    #[inline(always)]
    pub fn get_last(&self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        self.get(count - 1)
    }

    #[inline(always)]
    pub fn set(&mut self, idx: u64, val: T) {
        if T::IS_BOOL {
            intrinsics::assert(idx < self.len());
            self.data = intrinsics::arc4_bool_array_replace_bridge::<Self>(
                self.data,
                idx,
                val.arc4_to_bool(),
            );
        } else if T::IS_DYNAMIC {
            self.data = dyn_array_set(self.data, idx, val.arc4_encode());
        } else if T::FIXED_LEN == 1 {
            intrinsics::assert(idx < self.len());
            let off = 2 + idx;
            self.data = T::arc4_replace_at(self.data, off, val);
        } else {
            intrinsics::assert(idx < self.len());
            self.data = intrinsics::arc4_array_replace_bridge::<Self>(
                self.data,
                idx,
                val.arc4_encode(),
            );
        }
    }

    #[inline(always)]
    pub fn push(&mut self, val: T) {
        if T::IS_BOOL {
            self.data = bool_array_push(self.data, val.arc4_to_bool());
        } else if T::IS_DYNAMIC {
            self.data = dyn_array_push(self.data, val.arc4_encode());
        } else {
            self.data = intrinsics::arc4_array_concat_bridge::<Self>(
                self.data,
                val.arc4_encode(),
                1,
            );
        }
    }

    #[inline(always)]
    pub fn append(&mut self, val: T) {
        self.push(val);
    }

    #[inline(always)]
    pub fn pop(&mut self) -> T {
        if T::IS_BOOL {
            let (new_data, popped) = bool_array_pop(self.data);
            self.data = new_data;
            T::arc4_from_bool(popped)
        } else if T::IS_DYNAMIC {
            let (new_data, popped) = dyn_array_pop(self.data);
            self.data = new_data;
            T::arc4_decode_unchecked(popped)
        } else {
            let count = self.len();
            intrinsics::assert(count > 0);
            let idx = count - 1;
            let popped = intrinsics::arc4_decode_bridge::<T>(
                intrinsics::arc4_array_extract_bridge::<Self>(self.data, idx),
            );
            self.data = intrinsics::arc4_array_pop_bridge::<Self>(self.data);
            popped
        }
    }

    #[inline(always)]
    pub fn extend(&mut self, other: Array<T>) {
        if T::IS_BOOL {
            self.data = bool_array_concat(self.data, other.data);
        } else if T::IS_DYNAMIC {
            self.data = dyn_array_concat(self.data, other.data);
        } else {
            self.data =
                intrinsics::arc4_array_extend_bridge::<Self>(self.data, other.data);
        }
    }

    #[inline(always)]
    pub fn extend_from_immutable(&mut self, other: ImmutableArray<T>) {
        self.extend(other.to_mutable());
    }

    #[inline(always)]
    pub fn extend_from_ref(&mut self, other: ReferenceArray<T>) {
        self.extend(other.freeze().to_mutable());
    }

    #[inline(always)]
    pub fn extend_from_fixed<const N: usize>(&mut self, other: FixedArray<T, N>) {
        self.extend(Array::from_fixed(other));
    }
}

impl<T: Arc4Codec> Default for Array<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Arc4Codec> PartialEq for Array<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Arc4Codec> Eq for Array<T> {}

impl<T: Arc4Codec> Add for Array<T> {
    type Output = Array<T>;

    #[inline(always)]
    fn add(mut self, rhs: Array<T>) -> Self::Output {
        self.extend(rhs);
        self
    }
}

impl<T: Arc4Codec> Arc4Codec for Array<T> {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;
    const IS_ARC4_BYTE_SEQ: bool = !T::IS_BOOL && !T::IS_DYNAMIC && T::FIXED_LEN == 1;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::new()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        if T::IS_BOOL {
            bool_array_validate(bytes);
        } else if T::IS_DYNAMIC {
            dyn_array_validate_elem::<T>(bytes);
        } else {
            static_array_validate(bytes, T::FIXED_LEN);
        }
    }
}

impl<T: Arc4Codec> Packable for Array<T> {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }
}

impl<T: Arc4Codec> StateValue for Array<T> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes_unchecked(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        Self::from_bytes_unchecked(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<T: Arc4Codec> ToLogBytes for Array<T> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

impl<T: Arc4Codec> ImmutableArray<T> {
    #[inline(always)]
    pub fn new() -> Self {
        Array::<T>::new().freeze()
    }

    #[inline(always)]
    pub fn from_bytes(bytes: Bytes) -> Self {
        Array::<T>::from_bytes(bytes).freeze()
    }

    #[inline(always)]
    pub fn validate(&self) {
        self.to_mutable().validate();
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self {
            data: bytes,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_array(arr: Array<T>) -> Self {
        arr.freeze()
    }

    #[inline(always)]
    pub fn from_fixed<const N: usize>(f: FixedArray<T, N>) -> Self {
        Array::from_fixed(f).freeze()
    }

    #[inline(always)]
    pub fn from_immutable_fixed<const N: usize>(f: ImmutableFixedArray<T, N>) -> Self {
        Array::from_immutable_fixed(f).freeze()
    }

    #[inline(always)]
    pub fn from_ref(r: ReferenceArray<T>) -> Self {
        r.freeze()
    }

    #[inline(always)]
    pub fn to_mutable(self) -> Array<T> {
        Array {
            data: self.data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        self.data.extract_u16(0) as u64
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline(always)]
    pub fn get(&self, idx: u64) -> T {
        self.to_mutable().get(idx)
    }

    #[inline(always)]
    pub fn get_last(&self) -> T {
        self.to_mutable().get_last()
    }

    #[inline(always)]
    pub fn append(self, val: T) -> Self {
        let mut m = self.to_mutable();
        m.push(val);
        m.freeze()
    }

    #[inline(always)]
    pub fn pop(self) -> Self {
        let mut m = self.to_mutable();
        let _ = m.pop();
        m.freeze()
    }

    #[inline(always)]
    pub fn replace(self, idx: u64, val: T) -> Self {
        let mut m = self.to_mutable();
        m.set(idx, val);
        m.freeze()
    }

    #[inline(always)]
    pub fn concat(self, other: ImmutableArray<T>) -> Self {
        let mut m = self.to_mutable();
        m.extend(other.to_mutable());
        m.freeze()
    }
}

impl<T: Arc4Codec> Default for ImmutableArray<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Arc4Codec> PartialEq for ImmutableArray<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Arc4Codec> Eq for ImmutableArray<T> {}

impl<T: Arc4Codec> Add for ImmutableArray<T> {
    type Output = ImmutableArray<T>;

    #[inline(always)]
    fn add(self, rhs: ImmutableArray<T>) -> Self::Output {
        self.concat(rhs)
    }
}

impl<T: Arc4Codec> Arc4Codec for ImmutableArray<T> {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;
    const IS_ARC4_BYTE_SEQ: bool = !T::IS_BOOL && !T::IS_DYNAMIC && T::FIXED_LEN == 1;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::new()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        Array::<T>::arc4_validate(bytes);
    }
}

impl<T: Arc4Codec> Packable for ImmutableArray<T> {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }
}

impl<T: Arc4Codec> StateValue for ImmutableArray<T> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes_unchecked(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        Self::from_bytes_unchecked(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes_unchecked(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<T: Arc4Codec> ToLogBytes for ImmutableArray<T> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

// Homogeneous tuple constructors for Array & ImmutableArray (1..=5 elements)
macro_rules! impl_dyn_array_from_tuple {
    ( $cnt:literal; $( ($idx:tt, $T:ty) ),+ ) => {
        impl<T: Arc4Codec> From<($($T,)+)> for Array<T> {
            #[inline(always)]
            #[allow(unused_assignments)]
            fn from(v: ($($T,)+)) -> Self {
                if T::IS_BOOL {
                    let mut data = Bytes::from_slice(&[0u8, $cnt, 0u8]);
                    $( data = data.set_bit(16 + $idx, v.$idx.arc4_to_bool()); )+
                    Self {
                        data,
                        _marker: PhantomData,
                    }
                } else if T::IS_DYNAMIC {
                    let mut head = Bytes::from_slice(&[0u8, $cnt]);
                    let mut tail = Bytes::empty();
                    let mut off: u64 = ($cnt as u64) * 2;
                    $(
                        let enc = v.$idx.arc4_encode();
                        head = head.concat(u16_be(off));
                        tail = tail.concat(enc);
                        off += enc.len();
                    )+
                    let _ = off;
                    Self {
                        data: head.concat(tail),
                        _marker: PhantomData,
                    }
                } else {
                    let mut data = Bytes::from_slice(&[0u8, $cnt]);
                    $( data = data.concat(v.$idx.arc4_encode()); )+
                    Self {
                        data,
                        _marker: PhantomData,
                    }
                }
            }
        }

        impl<T: Arc4Codec> From<($($T,)+)> for ImmutableArray<T> {
            #[inline(always)]
            fn from(v: ($($T,)+)) -> Self {
                Array::<T>::from(v).freeze()
            }
        }
    };
}

impl_dyn_array_from_tuple!(1; (0, T));
impl_dyn_array_from_tuple!(2; (0, T), (1, T));
impl_dyn_array_from_tuple!(3; (0, T), (1, T), (2, T));
impl_dyn_array_from_tuple!(4; (0, T), (1, T), (2, T), (3, T));
impl_dyn_array_from_tuple!(5; (0, T), (1, T), (2, T), (3, T), (4, T));

// Zero-reference value iterator for Array & ImmutableArray
pub struct ArrayIter<T> {
    arr: Array<T>,
    idx: u64,
    len: u64,
}

impl<T> Copy for ArrayIter<T> {}
impl<T> Clone for ArrayIter<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec> Iterator for ArrayIter<T> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        if self.idx < self.len {
            let item = self.arr.get(self.idx);
            self.idx += 1;
            Some(item)
        } else {
            None
        }
    }
}

impl<T: Arc4Codec> IntoIterator for Array<T> {
    type Item = T;
    type IntoIter = ArrayIter<T>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        let len = self.len();
        ArrayIter {
            arr: self,
            idx: 0,
            len,
        }
    }
}

impl<T: Arc4Codec> IntoIterator for ImmutableArray<T> {
    type Item = T;
    type IntoIter = ArrayIter<T>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        let arr = self.to_mutable();
        let len = arr.len();
        ArrayIter { arr, idx: 0, len }
    }
}

// ============================================================================
// ReferenceArray<T> (raw packed mutable array without 2-byte prefix)
// ============================================================================

/// Mutable packed dynamic-length array without a 2-byte length header (matching Puya's
/// `ReferenceArray[T]`: up to 4096 B raw element payload, e.g. 512 `u64`s).
pub struct ReferenceArray<T> {
    data: Bytes,
    _marker: PhantomData<T>,
}

impl<T> Copy for ReferenceArray<T> {}
impl<T> Clone for ReferenceArray<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec> ReferenceArray<T> {
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            data: Bytes::empty(),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(data: Bytes) -> Self {
        Self {
            data,
            _marker: PhantomData,
        }
    }

    pub fn from_fixed<const N: usize>(f: FixedArray<T, N>) -> Self {
        if T::IS_BOOL {
            let mut out = Self::new();
            let mut i = 0u64;
            while i < N as u64 {
                out.push(f.get(i));
                i += 1;
            }
            out
        } else {
            Self {
                data: f.data,
                _marker: PhantomData,
            }
        }
    }

    pub fn from_immutable(imm: ImmutableArray<T>) -> Self {
        let mut out = Self::new();
        out.extend_from_immutable(imm);
        out
    }

    pub fn from_array(arr: Array<T>) -> Self {
        Self::from_immutable(arr.freeze())
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        self.data.len() / T::FIXED_LEN
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.data.len() == 0
    }

    #[inline(always)]
    pub fn copy(&self) -> Self {
        *self
    }

    pub fn get(&self, idx: u64) -> T {
        let count = self.len();
        intrinsics::assert(idx < count);
        let off = idx * T::FIXED_LEN;
        T::arc4_decode_at_unchecked(self.data, off)
    }

    pub fn get_last(&self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        self.get(count - 1)
    }

    pub fn set(&mut self, idx: u64, val: T) {
        let count = self.len();
        intrinsics::assert(idx < count);
        let off = idx * T::FIXED_LEN;
        self.data = T::arc4_replace_at(self.data, off, val);
    }

    pub fn push(&mut self, val: T) {
        self.data = self.data.concat(val.arc4_encode());
    }

    #[inline(always)]
    pub fn append(&mut self, val: T) {
        self.push(val);
    }

    pub fn pop(&mut self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        let last_off = (count - 1) * T::FIXED_LEN;
        let popped = T::arc4_decode_at_unchecked(self.data, last_off);
        self.data = self.data.extract(0, last_off);
        popped
    }

    #[inline(always)]
    pub fn extend(&mut self, other: ReferenceArray<T>) {
        self.data = self.data.concat(other.data);
    }

    pub fn extend_from_immutable(&mut self, other: ImmutableArray<T>) {
        if T::IS_BOOL {
            let mut i = 0u64;
            let len = other.len();
            while i < len {
                self.push(other.get(i));
                i += 1;
            }
        } else {
            self.data = self.data.concat(other.data.extract_from(2));
        }
    }

    pub fn extend_from_array(&mut self, other: Array<T>) {
        self.extend_from_immutable(other.freeze());
    }

    pub fn extend_from_fixed<const N: usize>(&mut self, other: FixedArray<T, N>) {
        if T::IS_BOOL {
            let mut i = 0u64;
            while i < N as u64 {
                self.push(other.get(i));
                i += 1;
            }
        } else {
            self.data = self.data.concat(other.data);
        }
    }

    /// Freezes into an ARC-4 `ImmutableArray<T>` (bit-packing `bool`s when `T::IS_BOOL`).
    pub fn freeze(&self) -> ImmutableArray<T> {
        let count = self.len();
        if T::IS_BOOL {
            let mut arr = Array::<T>::new();
            let mut i = 0u64;
            while i < count {
                arr.push(self.get(i));
                i += 1;
            }
            arr.freeze()
        } else {
            ImmutableArray {
                data: u16_be(count).concat(self.data),
                _marker: PhantomData,
            }
        }
    }

    #[inline(always)]
    pub fn rev(self) -> ReferenceArrayRevIter<T> {
        let remaining = self.len();
        ReferenceArrayRevIter {
            arr: self,
            remaining,
        }
    }
}

impl<T: Arc4Codec> Default for ReferenceArray<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Arc4Codec> PartialEq for ReferenceArray<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Arc4Codec> Eq for ReferenceArray<T> {}

impl<T: Arc4Codec> From<(T,)> for ReferenceArray<T> {
    #[inline(always)]
    fn from(v: (T,)) -> Self {
        Self::from_bytes_unchecked(v.0.arc4_encode())
    }
}

impl<T: Arc4Codec> From<(T, T)> for ReferenceArray<T> {
    #[inline(always)]
    fn from(v: (T, T)) -> Self {
        Self::from_bytes_unchecked(v.0.arc4_encode().concat(v.1.arc4_encode()))
    }
}

impl<T: Arc4Codec> From<(T, T, T)> for ReferenceArray<T> {
    #[inline(always)]
    fn from(v: (T, T, T)) -> Self {
        Self::from_bytes_unchecked(
            v.0.arc4_encode()
                .concat(v.1.arc4_encode())
                .concat(v.2.arc4_encode()),
        )
    }
}

pub struct ReferenceArrayIter<T> {
    arr: ReferenceArray<T>,
    idx: u64,
    len: u64,
}

impl<T> Copy for ReferenceArrayIter<T> {}
impl<T> Clone for ReferenceArrayIter<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec> Iterator for ReferenceArrayIter<T> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        if self.idx < self.len {
            let item = self.arr.get(self.idx);
            self.idx += 1;
            Some(item)
        } else {
            None
        }
    }
}

impl<T: Arc4Codec> IntoIterator for ReferenceArray<T> {
    type Item = T;
    type IntoIter = ReferenceArrayIter<T>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        let len = self.len();
        ReferenceArrayIter {
            arr: self,
            idx: 0,
            len,
        }
    }
}

pub struct ReferenceArrayRevIter<T> {
    arr: ReferenceArray<T>,
    remaining: u64,
}

impl<T> Copy for ReferenceArrayRevIter<T> {}
impl<T> Clone for ReferenceArrayRevIter<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Arc4Codec> Iterator for ReferenceArrayRevIter<T> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        if self.remaining > 0 {
            self.remaining -= 1;
            Some(self.arr.get(self.remaining))
        } else {
            None
        }
    }
}
