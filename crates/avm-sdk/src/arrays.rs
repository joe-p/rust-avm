//! Native AVM array containers (`FixedArray`, `ImmutableFixedArray`, `Array`,
//! `ImmutableArray`, `ReferenceArray`) with ARC-4 encoding (static, bit-packed `bool`,
//! and dynamic head/tail elements) and zero-reference iterators.

use core::marker::PhantomData;
use core::ops::Add;

use crate::arc4::Arc4Codec;
use crate::intrinsics;
use crate::storage::{Packable, StateValue};
use crate::types::{Address, AvmSize, Bytes, ToLogBytes};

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
    let end = if next_idx < count {
        body.extract_u16(next_idx * 2) as u64
    } else {
        body.len()
    };
    body.substring(start, end)
}

/// Replaces dynamic element `idx` in an ARC-4 head+tail byte slice (`count` elements).
fn dyn_body_set(body: Bytes, count: u64, idx: u64, new_elem: Bytes) -> Bytes {
    intrinsics::assert(idx < count);
    let start = body.extract_u16(idx * 2) as u64;
    let next_idx = idx + 1;
    let end = if next_idx < count {
        body.extract_u16(next_idx * 2) as u64
    } else {
        body.len()
    };
    let old_len = end - start;
    let new_len = new_elem.len();

    let mut updated = body
        .substring(0, start)
        .concat(new_elem)
        .concat(body.extract_from(end));

    if new_len != old_len {
        let mut j = next_idx;
        while j < count {
            let off_pos = j * 2;
            let cur_off = updated.extract_u16(off_pos) as u64;
            let next_off = if new_len > old_len {
                cur_off + (new_len - old_len)
            } else {
                cur_off - (old_len - new_len)
            };
            updated = updated.replace(off_pos, u16_be(next_off));
            j += 1;
        }
    }
    updated
}

/// Appends one encoded dynamic element to an ARC-4 head+tail byte slice (`cur_count` elements).
fn dyn_body_push(body: Bytes, cur_count: u64, new_elem: Bytes) -> Bytes {
    let mut new_head = Bytes::empty();
    let mut j = 0u64;
    while j < cur_count {
        let old_off = body.extract_u16(j * 2) as u64;
        new_head = new_head.concat(u16_be(old_off + 2));
        j += 1;
    }
    let new_tail_off = body.len() + 2;
    new_head = new_head.concat(u16_be(new_tail_off));
    let old_tail = body.extract_from(cur_count * 2);
    new_head.concat(old_tail).concat(new_elem)
}

/// Pops the last dynamic element from an ARC-4 head+tail byte slice, returning `(new_body, popped)`.
fn dyn_body_pop(body: Bytes, cur_count: u64) -> (Bytes, Bytes) {
    intrinsics::assert(cur_count > 0);
    let new_count = cur_count - 1;
    let last_start = body.extract_u16(new_count * 2) as u64;
    let popped = body.extract_from(last_start);
    if new_count == 0 {
        return (Bytes::empty(), popped);
    }
    let mut new_head = Bytes::empty();
    let mut j = 0u64;
    while j < new_count {
        let old_off = body.extract_u16(j * 2) as u64;
        new_head = new_head.concat(u16_be(old_off - 2));
        j += 1;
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
    let shift1 = count2 * 2;
    let shift2 = body1.len();
    let mut head = Bytes::empty();
    let mut j = 0u64;
    while j < count1 {
        let o = body1.extract_u16(j * 2) as u64;
        head = head.concat(u16_be(o + shift1));
        j += 1;
    }
    let mut k = 0u64;
    while k < count2 {
        let o = body2.extract_u16(k * 2) as u64;
        head = head.concat(u16_be(o + shift2));
        k += 1;
    }
    let tail1 = body1.extract_from(count1 * 2);
    let tail2 = body2.extract_from(count2 * 2);
    head.concat(tail1).concat(tail2)
}

/// Validates basic ARC-4 dynamic head/tail invariants for `count` elements.
fn dyn_body_validate(body: Bytes, count: u64) {
    if count == 0 {
        intrinsics::assert(body.is_empty());
        return;
    }
    let head_len = count * 2;
    let total_len = body.len();
    intrinsics::assert(total_len >= head_len);
    let first = body.extract_u16(0) as u64;
    intrinsics::assert(first == head_len);
}

/// Appends one bit to a bit-packed bool payload (`cur_count` bits).
#[inline(always)]
fn bool_body_push(body: Bytes, cur_count: u64, val: bool) -> Bytes {
    let grown = if cur_count % 8 == 0 {
        body.concat(Bytes::from_slice(&[0u8]))
    } else {
        body
    };
    grown.set_bit(cur_count, val)
}

/// Pops one bit from a bit-packed bool payload (`cur_count` bits), returning `(new_body, popped)`.
#[inline(always)]
fn bool_body_pop(body: Bytes, cur_count: u64) -> (Bytes, bool) {
    intrinsics::assert(cur_count > 0);
    let new_count = cur_count - 1;
    let popped = body.get_bit(new_count);
    let shrunk = if new_count % 8 == 0 {
        body.extract(0, body.len() - 1)
    } else {
        body.set_bit(new_count, false)
    };
    (shrunk, popped)
}

/// Appends `count2` bit-packed booleans from `body2` onto `body1` (`count1` bits).
fn bool_body_concat(mut body1: Bytes, mut count1: u64, body2: Bytes, count2: u64) -> Bytes {
    let mut i = 0u64;
    while i < count2 {
        body1 = bool_body_push(body1, count1, body2.get_bit(i));
        count1 += 1;
        i += 1;
    }
    body1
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
    pub const BYTE_LEN: u64 = if T::IS_DYNAMIC {
        0
    } else if T::IS_BOOL {
        bool_packed_len(N as u64)
    } else {
        (N as u64) * T::FIXED_LEN
    };

    /// Creates a zero-initialized `FixedArray<T, N>` (1-op `bzero` for static types).
    #[inline(always)]
    pub fn zeroed() -> Self {
        if T::IS_DYNAMIC {
            Self::full(T::arc4_default())
        } else {
            Self {
                data: Bytes::bzero(Self::BYTE_LEN),
                _marker: PhantomData,
            }
        }
    }

    /// Creates a `FixedArray<T, N>` filled with `N` copies of `val`.
    #[inline(always)]
    pub fn full(val: T) -> Self {
        if T::IS_BOOL {
            let b = val.arc4_to_bool();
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
            Self {
                data: head.concat(tail),
                _marker: PhantomData,
            }
        } else {
            let enc = val.arc4_encode();
            let mut out = Bytes::empty();
            let mut i = 0u64;
            while i < N as u64 {
                out = out.concat(enc);
                i += 1;
            }
            Self {
                data: out,
                _marker: PhantomData,
            }
        }
    }

    #[inline(always)]
    pub fn from_bytes(bytes: Bytes) -> Self {
        if T::IS_DYNAMIC {
            dyn_body_validate(bytes, N as u64);
        } else {
            intrinsics::assert(bytes.len() == Self::BYTE_LEN);
        }
        Self {
            data: bytes,
            _marker: PhantomData,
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
        intrinsics::assert(idx < N as u64);
        if T::IS_BOOL {
            T::arc4_from_bool(self.data.get_bit(idx))
        } else if T::IS_DYNAMIC {
            T::arc4_decode(dyn_body_get(self.data, N as u64, idx))
        } else {
            let off = idx * T::FIXED_LEN;
            T::arc4_decode_at(self.data, off)
        }
    }

    #[inline(always)]
    pub fn set(&mut self, idx: u64, val: T) {
        intrinsics::assert(idx < N as u64);
        if T::IS_BOOL {
            self.data = self.data.set_bit(idx, val.arc4_to_bool());
        } else if T::IS_DYNAMIC {
            self.data = dyn_body_set(self.data, N as u64, idx, val.arc4_encode());
        } else {
            let off = idx * T::FIXED_LEN;
            self.data = T::arc4_replace_at(self.data, off, val);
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
    const IS_DYNAMIC: bool = T::IS_DYNAMIC;
    const FIXED_LEN: u64 = Self::BYTE_LEN;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zeroed()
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
}

impl<T: Arc4Codec, const N: usize> StateValue for FixedArray<T, N> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.data);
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

    #[inline(always)]
    pub fn from_bytes(bytes: Bytes) -> Self {
        FixedArray::<T, N>::from_bytes(bytes).freeze()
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

    #[inline(always)]
    pub fn get(&self, idx: u64) -> T {
        self.to_mutable().get(idx)
    }

    #[inline(always)]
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
    const IS_DYNAMIC: bool = T::IS_DYNAMIC;
    const FIXED_LEN: u64 = Self::BYTE_LEN;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zeroed()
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
}

impl<T: Arc4Codec, const N: usize> StateValue for ImmutableFixedArray<T, N> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::zeroed(), false)
        }
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.data);
    }
}

impl<T: Arc4Codec, const N: usize> AvmSize for ImmutableFixedArray<T, N> {
    const SIZE: u64 = Self::BYTE_LEN;
}

// Tuple constructors for FixedArray / ImmutableFixedArray (1..=4 elements)
impl<T: Arc4Codec> From<(T,)> for FixedArray<T, 1> {
    #[inline(always)]
    fn from(v: (T,)) -> Self {
        if !T::IS_DYNAMIC && !T::IS_BOOL {
            Self::from_bytes_unchecked(v.0.arc4_encode())
        } else {
            let mut a = Array::<T>::new();
            a.push(v.0);
            Self::from_bytes_unchecked(a.data.extract_from(2))
        }
    }
}

impl<T: Arc4Codec> From<(T, T)> for FixedArray<T, 2> {
    #[inline(always)]
    fn from(v: (T, T)) -> Self {
        if !T::IS_DYNAMIC && !T::IS_BOOL {
            Self::from_bytes_unchecked(v.0.arc4_encode().concat(v.1.arc4_encode()))
        } else {
            let mut a = Array::<T>::new();
            a.push(v.0);
            a.push(v.1);
            Self::from_bytes_unchecked(a.data.extract_from(2))
        }
    }
}

impl<T: Arc4Codec> From<(T, T, T)> for FixedArray<T, 3> {
    #[inline(always)]
    fn from(v: (T, T, T)) -> Self {
        if !T::IS_DYNAMIC && !T::IS_BOOL {
            Self::from_bytes_unchecked(
                v.0.arc4_encode()
                    .concat(v.1.arc4_encode())
                    .concat(v.2.arc4_encode()),
            )
        } else {
            let mut a = Array::<T>::new();
            a.push(v.0);
            a.push(v.1);
            a.push(v.2);
            Self::from_bytes_unchecked(a.data.extract_from(2))
        }
    }
}

impl<T: Arc4Codec> From<(T, T, T, T)> for FixedArray<T, 4> {
    #[inline(always)]
    fn from(v: (T, T, T, T)) -> Self {
        if !T::IS_DYNAMIC && !T::IS_BOOL {
            Self::from_bytes_unchecked(
                v.0.arc4_encode()
                    .concat(v.1.arc4_encode())
                    .concat(v.2.arc4_encode())
                    .concat(v.3.arc4_encode()),
            )
        } else {
            let mut a = Array::<T>::new();
            a.push(v.0);
            a.push(v.1);
            a.push(v.2);
            a.push(v.3);
            Self::from_bytes_unchecked(a.data.extract_from(2))
        }
    }
}

impl<T: Arc4Codec> From<(T,)> for ImmutableFixedArray<T, 1> {
    #[inline(always)]
    fn from(v: (T,)) -> Self {
        FixedArray::<T, 1>::from(v).freeze()
    }
}

impl<T: Arc4Codec> From<(T, T)> for ImmutableFixedArray<T, 2> {
    #[inline(always)]
    fn from(v: (T, T)) -> Self {
        FixedArray::<T, 2>::from(v).freeze()
    }
}

impl<T: Arc4Codec> From<(T, T, T)> for ImmutableFixedArray<T, 3> {
    #[inline(always)]
    fn from(v: (T, T, T)) -> Self {
        FixedArray::<T, 3>::from(v).freeze()
    }
}

impl<T: Arc4Codec> From<(T, T, T, T)> for ImmutableFixedArray<T, 4> {
    #[inline(always)]
    fn from(v: (T, T, T, T)) -> Self {
        FixedArray::<T, 4>::from(v).freeze()
    }
}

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
        let count = bytes.extract_u16(0) as u64;
        if T::IS_BOOL {
            intrinsics::assert(bool_packed_len(count) + 2 == bytes.len());
        } else if T::IS_DYNAMIC {
            dyn_body_validate(bytes.extract_from(2), count);
        } else {
            intrinsics::assert(count * T::FIXED_LEN + 2 == bytes.len());
        }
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
        let count = self.len();
        intrinsics::assert(idx < count);
        if T::IS_BOOL {
            T::arc4_from_bool(self.data.get_bit(16 + idx))
        } else if T::IS_DYNAMIC {
            T::arc4_decode(dyn_body_get(self.data.extract_from(2), count, idx))
        } else {
            let off = 2 + idx * T::FIXED_LEN;
            T::arc4_decode_at(self.data, off)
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
        let count = self.len();
        intrinsics::assert(idx < count);
        if T::IS_BOOL {
            self.data = self.data.set_bit(16 + idx, val.arc4_to_bool());
        } else if T::IS_DYNAMIC {
            let body = dyn_body_set(self.data.extract_from(2), count, idx, val.arc4_encode());
            self.data = u16_be(count).concat(body);
        } else {
            let off = 2 + idx * T::FIXED_LEN;
            self.data = T::arc4_replace_at(self.data, off, val);
        }
    }

    #[inline(always)]
    pub fn push(&mut self, val: T) {
        let count = self.len();
        let new_count = count + 1;
        if T::IS_BOOL {
            let body = bool_body_push(self.data.extract_from(2), count, val.arc4_to_bool());
            self.data = u16_be(new_count).concat(body);
        } else if T::IS_DYNAMIC {
            let body = dyn_body_push(self.data.extract_from(2), count, val.arc4_encode());
            self.data = u16_be(new_count).concat(body);
        } else {
            self.data = self
                .data
                .replace(0, u16_be(new_count))
                .concat(val.arc4_encode());
        }
    }

    #[inline(always)]
    pub fn append(&mut self, val: T) {
        self.push(val);
    }

    #[inline(always)]
    pub fn pop(&mut self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        let new_count = count - 1;
        if T::IS_BOOL {
            let (body, popped) = bool_body_pop(self.data.extract_from(2), count);
            self.data = u16_be(new_count).concat(body);
            T::arc4_from_bool(popped)
        } else if T::IS_DYNAMIC {
            let (body, popped) = dyn_body_pop(self.data.extract_from(2), count);
            self.data = u16_be(new_count).concat(body);
            T::arc4_decode(popped)
        } else {
            let last_off = 2 + new_count * T::FIXED_LEN;
            let popped = T::arc4_decode(self.data.extract(last_off, T::FIXED_LEN));
            self.data = u16_be(new_count).concat(self.data.substring(2, last_off));
            popped
        }
    }

    #[inline(always)]
    pub fn extend(&mut self, other: Array<T>) {
        let c1 = self.len();
        let c2 = other.len();
        let new_count = c1 + c2;
        if T::IS_BOOL {
            let body = bool_body_concat(
                self.data.extract_from(2),
                c1,
                other.data.extract_from(2),
                c2,
            );
            self.data = u16_be(new_count).concat(body);
        } else if T::IS_DYNAMIC {
            let body = dyn_body_concat(
                self.data.extract_from(2),
                c1,
                other.data.extract_from(2),
                c2,
            );
            self.data = u16_be(new_count).concat(body);
        } else {
            self.data = self
                .data
                .replace(0, u16_be(new_count))
                .concat(other.data.extract_from(2));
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

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::new()
    }
}

impl<T: Arc4Codec> StateValue for Array<T> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.data);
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

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::new()
    }
}

impl<T: Arc4Codec> StateValue for ImmutableArray<T> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        Self::from_bytes(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        if ok {
            (Self::from_bytes(raw), true)
        } else {
            (Self::new(), false)
        }
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.data);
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
            fn from(v: ($($T,)+)) -> Self {
                if !T::IS_DYNAMIC && !T::IS_BOOL {
                    let mut data = Bytes::from_slice(&[0u8, $cnt]);
                    $( data = data.concat(v.$idx.arc4_encode()); )+
                    Self {
                        data,
                        _marker: PhantomData,
                    }
                } else {
                    let mut arr = Array::<T>::new();
                    $( arr.push(v.$idx); )+
                    arr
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

    #[inline(always)]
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

    #[inline(always)]
    pub fn from_immutable(imm: ImmutableArray<T>) -> Self {
        let mut out = Self::new();
        out.extend_from_immutable(imm);
        out
    }

    #[inline(always)]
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

    #[inline(always)]
    pub fn get(&self, idx: u64) -> T {
        let count = self.len();
        intrinsics::assert(idx < count);
        let off = idx * T::FIXED_LEN;
        T::arc4_decode_at(self.data, off)
    }

    #[inline(always)]
    pub fn get_last(&self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        self.get(count - 1)
    }

    #[inline(always)]
    pub fn set(&mut self, idx: u64, val: T) {
        let count = self.len();
        intrinsics::assert(idx < count);
        let off = idx * T::FIXED_LEN;
        self.data = T::arc4_replace_at(self.data, off, val);
    }

    #[inline(always)]
    pub fn push(&mut self, val: T) {
        self.data = self.data.concat(val.arc4_encode());
    }

    #[inline(always)]
    pub fn append(&mut self, val: T) {
        self.push(val);
    }

    #[inline(always)]
    pub fn pop(&mut self) -> T {
        let count = self.len();
        intrinsics::assert(count > 0);
        let last_off = (count - 1) * T::FIXED_LEN;
        let popped = T::arc4_decode(self.data.extract(last_off, T::FIXED_LEN));
        self.data = self.data.extract(0, last_off);
        popped
    }

    #[inline(always)]
    pub fn extend(&mut self, other: ReferenceArray<T>) {
        self.data = self.data.concat(other.data);
    }

    #[inline(always)]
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

    #[inline(always)]
    pub fn extend_from_array(&mut self, other: Array<T>) {
        self.extend_from_immutable(other.freeze());
    }

    #[inline(always)]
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
    #[inline(always)]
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
