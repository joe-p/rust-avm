//! ARC-4 ABI encoding, decoding, full ARC-4 type system (`UInt<BITS>`, `UFixed<BITS, M>`,
//! `Bool`, `String`, `Address`, `DynamicBytes`), tuple codecs (1..=12), ARC-28 events,
//! and return-value logging (`0x151f7c75` prefix).

use core::cmp::Ordering;
use core::ops::{Add, AddAssign};

use crate::intrinsics;

pub use crate::compiled::{Arc4Create, arc4_create, arc4_create_app, arc4_create_ret};
pub use crate::match_arc65_error;
use crate::storage::{AvmVec, LocalAccount, Packable, StateValue};
use crate::types::{
    AppId, AssetId, AvmSize, BigUInt, Bytes, FixedBytes, String as NativeString, ToLogBytes,
    TxnType,
};

/// ARC-4 32-byte address (alias for [`crate::types::Address`]).
pub type Address = crate::types::Address;

/// ARC-4 ABI codec trait implemented for built-in types, tuples, native arrays,
/// `#[avm_macros::packed]`, and `#[avm_macros::arc4_struct]` structs.
pub trait Arc4Codec: Sized {
    /// `true` if this type has variable-length ARC-4 encoding (requires head/tail offset table).
    const IS_DYNAMIC: bool = false;
    /// Exact byte length for static types (0 for dynamic types or `()`).
    const FIXED_LEN: u64 = 0;
    /// `true` for `bool` / ARC-4 `Bool` (enables consecutive bit-packing in structs, tuples & arrays).
    const IS_BOOL: bool = false;

    fn arc4_decode(bytes: Bytes) -> Self;
    fn arc4_encode(self) -> Bytes;

    /// Returns a zero/empty default value without trapping (used for `get_ex` / `try_get` misses).
    fn arc4_default() -> Self;

    /// Strictly validates that `bytes` is a well-formed ARC-4 encoding of `Self`.
    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        if !Self::IS_DYNAMIC {
            intrinsics::assert(bytes.len() == Self::FIXED_LEN);
        } else {
            let _ = Self::arc4_decode(bytes);
        }
    }

    /// Extracts boolean value when `Self::IS_BOOL == true`.
    #[inline(always)]
    fn arc4_to_bool(self) -> bool {
        false
    }

    /// Constructs boolean value when `Self::IS_BOOL == true`.
    #[inline(always)]
    fn arc4_from_bool(_b: bool) -> Self {
        intrinsics::abort()
    }

    /// Decodes from trusted contract-owned storage without redundant outer length/header checks.
    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::arc4_decode(bytes)
    }

    /// Decodes a static value directly from `bytes` at `offset` (specialized to single-op
    /// `extract_uint64` / `extract_uint32` / `extract_uint16` / `getbyte` for integers).
    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        Self::arc4_decode(bytes.extract(offset, Self::FIXED_LEN))
    }

    /// Decodes a static value at `offset` from trusted contract-owned storage.
    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        Self::arc4_decode_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    /// Overwrites a static value directly inside `bytes` at `offset` (specialized to `setbyte`
    /// for `u8`).
    #[inline(always)]
    fn arc4_replace_at(bytes: Bytes, offset: u64, val: Self) -> Bytes {
        bytes.replace(offset, val.arc4_encode())
    }
}

/// Computes compile-time ARC-4 head layout `([(byte_offset, bit_offset); N], head_len)`
/// given field specs `(is_dynamic, is_bool, fixed_len)`.
///
/// # Const-context requirement
///
/// This function uses interior array indexing (`specs[i]`). Calling it from a regular
/// runtime `let` binding makes `rustc` lower the indexing at runtime, which AVM rejects
/// (no dynamic stack/global index). Always evaluate it in a const context, e.g. an
/// associated `const` (as `#[arc4_struct]` generates) or `const { compute_arc4_head_layout(&specs) }`.
pub const fn compute_arc4_head_layout<const N: usize>(
    specs: &[(bool, bool, u64); N],
) -> ([(u64, u64); N], u64) {
    let mut offsets = [(0u64, 0u64); N];
    let mut byte_off: u64 = 0;
    let mut bit_off: u64 = 0;
    let mut prev_bool = false;
    let mut i = 0;
    while i < N {
        let (is_dyn, is_bool, fixed_len) = specs[i];
        if is_bool {
            if prev_bool && bit_off < 8 {
                offsets[i] = (byte_off - 1, bit_off);
                bit_off += 1;
            } else {
                offsets[i] = (byte_off, 0);
                byte_off += 1;
                bit_off = 1;
            }
            prev_bool = true;
        } else {
            prev_bool = false;
            bit_off = 0;
            offsets[i] = (byte_off, 0);
            byte_off += if is_dyn { 2 } else { fixed_len };
        }
        i += 1;
    }
    (offsets, byte_off)
}

/// For each field `i`, returns the head byte offset of the NEXT dynamic field after `i`,
/// or `u64::MAX` if `i` is the last dynamic field.
pub const fn compute_arc4_next_dyn<const N: usize>(
    specs: &[(bool, bool, u64); N],
    layout: &[(u64, u64); N],
) -> [u64; N] {
    let mut next_dyn = [u64::MAX; N];
    let mut i = 0;
    while i < N {
        if specs[i].0 {
            let mut j = i + 1;
            while j < N {
                if specs[j].0 {
                    next_dyn[i] = layout[j].0;
                    break;
                }
                j += 1;
            }
        }
        i += 1;
    }
    next_dyn
}

/// For each field `i`, returns `true` iff `i` is the first dynamic field in the struct
/// (meaning its tail always begins directly at `HEAD_LEN` with no head pointer indirection).
pub const fn compute_arc4_is_first_dyn<const N: usize>(
    specs: &[(bool, bool, u64); N],
) -> [bool; N] {
    let mut is_first = [false; N];
    let mut i = 0;
    while i < N {
        if specs[i].0 {
            is_first[i] = true;
            break;
        }
        i += 1;
    }
    is_first
}

impl Arc4Codec for () {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 0;

    #[inline(always)]
    fn arc4_decode(_bytes: Bytes) -> Self {}

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::empty()
    }

    #[inline(always)]
    fn arc4_default() -> Self {}
}

impl Arc4Codec for u64 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 8;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 8);
        bytes.as_u64()
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.as_u64()
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        0
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u64(offset)
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u64(offset)
    }
}

impl Arc4Codec for u32 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 4;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 4);
        bytes.as_u64() as u32
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.as_u64() as u32
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(4, 4)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        0
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u32(offset)
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u32(offset)
    }
}

impl Arc4Codec for u16 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 2;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 2);
        bytes.as_u64() as u16
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.as_u64() as u16
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(6, 2)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        0
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u16(offset)
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        bytes.extract_u16(offset)
    }
}

impl Arc4Codec for u8 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 1;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 1);
        bytes.get_byte(0)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.get_byte(0)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(7, 1)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        0
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        bytes.get_byte(offset)
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        bytes.get_byte(offset)
    }

    #[inline(always)]
    fn arc4_replace_at(bytes: Bytes, offset: u64, val: Self) -> Bytes {
        bytes.set_byte(offset, val)
    }
}

impl Arc4Codec for bool {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 1;
    const IS_BOOL: bool = true;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 1);
        bytes.get_byte(0) != 0
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.get_byte(0) != 0
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        bytes.get_byte(offset) != 0
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        bytes.get_byte(offset) != 0
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        // ARC-4 standalone bool: 0x80 for true, 0x00 for false (branchless via MSB bit 0).
        Bytes::from_slice(&[0x00]).set_bit(0, self)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        false
    }

    #[inline(always)]
    fn arc4_to_bool(self) -> bool {
        self
    }

    #[inline(always)]
    fn arc4_from_bool(b: bool) -> Self {
        b
    }
}

impl Arc4Codec for AppId {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 8;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        AppId(u64::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        AppId(bytes.as_u64())
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0.arc4_encode()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        AppId(0)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        AppId(bytes.extract_u64(offset))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        AppId(bytes.extract_u64(offset))
    }
}

impl Arc4Codec for AssetId {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 8;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        AssetId(u64::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        AssetId(bytes.as_u64())
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0.arc4_encode()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        AssetId(0)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        AssetId(bytes.extract_u64(offset))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        AssetId(bytes.extract_u64(offset))
    }
}

impl Arc4Codec for Address {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 32;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Address::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_address(bytes)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        intrinsics::bytes_as_address(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        intrinsics::bytes_as_address(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        intrinsics::global_zero_address()
    }
}

impl Arc4Codec for Bytes {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        // ARC-4 `byte[]`: 2-byte big-endian length prefix followed by raw bytes.
        // `extract_uint16` traps automatically if `bytes.len() < 2`.
        let declared = bytes.extract_u16(0) as u64;
        intrinsics::assert(declared + 2 == bytes.len());
        bytes.extract_from(2)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        bytes.extract_from(2)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let len_prefix = Bytes::from_u64(self.len()).extract(6, 2);
        len_prefix.concat(self)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Bytes::empty()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        let declared = bytes.extract_u16(0) as u64;
        intrinsics::assert(declared + 2 == bytes.len());
    }
}

impl Arc4Codec for NativeString {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::bytes_as_string(Bytes::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_string(bytes.extract_from(2))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes().arc4_encode()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        NativeString::empty()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        Bytes::arc4_validate(bytes);
    }
}

impl Arc4Codec for BigUInt {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 64;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 64);
        BigUInt::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        BigUInt::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        BigUInt::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        BigUInt::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let raw = self.as_bytes();
        intrinsics::assert(raw.len() <= 64);
        intrinsics::b_or(Bytes::bzero(64), raw)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        BigUInt::zero()
    }
}

impl<const N: usize> Arc4Codec for FixedBytes<N> {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = N as u64;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        FixedBytes::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_fixed(bytes)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        intrinsics::bytes_as_fixed(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        intrinsics::bytes_as_fixed(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        FixedBytes::zero()
    }
}

impl<const N: usize> Arc4Codec for [u8; N] {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = N as u64;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == N as u64);
        intrinsics::unpack_from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::unpack_from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        intrinsics::unpack_from_bytes(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        intrinsics::unpack_from_bytes(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        intrinsics::pack_to_bytes(self)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        intrinsics::unpack_from_bytes(Bytes::bzero(N as u64))
    }
}

impl<T: Packable> Arc4Codec for AvmVec<T> {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        let count = bytes.extract_u16(0) as u64;
        intrinsics::assert(count * T::ENCODED_LEN + 2 == bytes.len());
        AvmVec::from_bytes(bytes.extract_from(2))
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        AvmVec::from_bytes(bytes.extract_from(2))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let count = self.len();
        let prefix = Bytes::from_u64(count).extract(6, 2);
        prefix.concat(self.as_bytes())
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        AvmVec::empty()
    }
}

/// ARC-4 `byte[]` wrapper storing the 2-byte big-endian length prefix followed by payload bytes.
#[derive(Copy, Clone)]
pub struct DynamicBytes {
    data: Bytes,
}

impl DynamicBytes {
    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            data: Bytes::from_slice(&[0, 0]),
        }
    }

    #[inline(always)]
    pub fn new(payload: Bytes) -> Self {
        let len_prefix = Bytes::from_u64(payload.len()).extract(6, 2);
        Self {
            data: len_prefix.concat(payload),
        }
    }

    #[inline(always)]
    pub fn from_slice(s: &[u8]) -> Self {
        Self::new(Bytes::from_slice(s))
    }

    #[inline(always)]
    pub fn from_arc4_bytes(bytes: Bytes) -> Self {
        let declared = bytes.extract_u16(0) as u64;
        intrinsics::assert(declared + 2 == bytes.len());
        Self { data: bytes }
    }

    #[inline(always)]
    pub fn from_arc4_bytes_unchecked(bytes: Bytes) -> Self {
        Self { data: bytes }
    }

    #[inline(always)]
    pub fn from_bytes(bytes: Bytes) -> Self {
        Self::from_arc4_bytes(bytes)
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(bytes)
    }

    #[inline(always)]
    pub fn validate(&self) {
        Bytes::arc4_validate(self.data);
    }

    /// Raw ARC-4 encoded bytes (including 2-byte length header).
    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    /// Payload bytes without the 2-byte length header.
    #[inline(always)]
    pub fn payload(&self) -> Bytes {
        self.data.extract_from(2)
    }

    /// Native unprefixed `Bytes` payload (alias for [`Self::payload`]).
    #[inline(always)]
    pub fn native(&self) -> Bytes {
        self.payload()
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
    pub fn copy(&self) -> Self {
        *self
    }

    #[inline(always)]
    pub fn get(&self, idx: u64) -> UInt8 {
        intrinsics::assert(idx < self.len());
        UInt8::from_bytes_unchecked(self.data.extract(2 + idx, 1))
    }

    #[inline(always)]
    pub fn set(&mut self, idx: u64, val: UInt8) {
        intrinsics::assert(idx < self.len());
        self.data = self.data.set_byte(2 + idx, val.as_u64() as u8);
    }

    #[inline(always)]
    pub fn push(&mut self, val: UInt8) {
        let new_len = self.len() + 1;
        let prefix = Bytes::from_u64(new_len).extract(6, 2);
        self.data = self.data.replace(0, prefix).concat(val.as_bytes());
    }

    #[inline(always)]
    pub fn append(&mut self, val: UInt8) {
        self.push(val);
    }

    #[inline(always)]
    pub fn pop(&mut self) -> UInt8 {
        let len = self.len();
        intrinsics::assert(len > 0);
        let new_len = len - 1;
        let popped = UInt8::from_bytes_unchecked(self.data.extract(2 + new_len, 1));
        let prefix = Bytes::from_u64(new_len).extract(6, 2);
        self.data = self.data.replace(0, prefix).extract(0, 2 + new_len);
        popped
    }

    #[inline(always)]
    pub fn extend(&mut self, other: DynamicBytes) {
        let new_len = self.len() + other.len();
        let prefix = Bytes::from_u64(new_len).extract(6, 2);
        self.data = prefix.concat(self.payload()).concat(other.payload());
    }
}

impl Default for DynamicBytes {
    #[inline(always)]
    fn default() -> Self {
        Self::empty()
    }
}

pub struct DynamicBytesIter {
    bytes: DynamicBytes,
    idx: u64,
    len: u64,
}

impl Copy for DynamicBytesIter {}
impl Clone for DynamicBytesIter {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl Iterator for DynamicBytesIter {
    type Item = UInt8;

    #[inline(always)]
    fn next(&mut self) -> Option<UInt8> {
        if self.idx < self.len {
            let item = self.bytes.get(self.idx);
            self.idx += 1;
            Some(item)
        } else {
            None
        }
    }
}

impl IntoIterator for DynamicBytes {
    type Item = UInt8;
    type IntoIter = DynamicBytesIter;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        let len = self.len();
        DynamicBytesIter {
            bytes: self,
            idx: 0,
            len,
        }
    }
}

impl PartialEq for DynamicBytes {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl Eq for DynamicBytes {}

impl Arc4Codec for DynamicBytes {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_arc4_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::empty()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        Bytes::arc4_validate(bytes);
    }
}

impl Packable for DynamicBytes {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Self::from_arc4_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(bytes)
    }
}

impl StateValue for DynamicBytes {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_arc4_bytes_unchecked(raw), true)
        } else {
            (Self::empty(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.data);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (Self::from_arc4_bytes_unchecked(raw), true)
        } else {
            (Self::empty(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl ToLogBytes for DynamicBytes {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

// ============================================================================
// Complete ARC-4 Type System: UInt<BITS>, UFixed<BITS, M>, Bool, String
// ============================================================================

/// ARC-4 fixed-width unsigned integer (`uint<BITS>`, where `BITS` is a multiple of 8 in `8..=512`).
#[derive(Copy, Clone)]
pub struct UInt<const BITS: usize> {
    data: Bytes,
}

/// Alias for 8-bit ARC-4 byte (`byte` / `uint8`).
pub type Byte = UInt<8>;
pub type UInt8 = UInt<8>;
pub type UInt16 = UInt<16>;
pub type UInt24 = UInt<24>;
pub type UInt32 = UInt<32>;
pub type UInt48 = UInt<48>;
pub type UInt64 = UInt<64>;
pub type UInt128 = UInt<128>;
pub type UInt256 = UInt<256>;
pub type UInt512 = UInt<512>;
pub type BigUIntN<const BITS: usize> = UInt<BITS>;

impl<const BITS: usize> UInt<BITS> {
    pub const BYTES: u64 = (BITS / 8) as u64;
    pub const BITS_U64: u64 = BITS as u64;

    #[inline(always)]
    pub fn zero() -> Self {
        Self {
            data: Bytes::bzero(Self::BYTES),
        }
    }

    #[inline(always)]
    pub fn from_u64(v: u64) -> Self {
        if BITS < 64 {
            intrinsics::assert(intrinsics::bitlen_u64(v) <= Self::BITS_U64);
            Self {
                data: Bytes::from_u64(v).extract(8 - Self::BYTES, Self::BYTES),
            }
        } else if BITS == 64 {
            Self {
                data: Bytes::from_u64(v),
            }
        } else {
            Self {
                data: Bytes::bzero(Self::BYTES - 8).concat(Bytes::from_u64(v)),
            }
        }
    }

    #[inline(always)]
    pub fn from_biguint(v: BigUInt) -> Self {
        let raw = v.as_bytes();
        intrinsics::assert(intrinsics::bitlen_bytes(raw) <= Self::BITS_U64);
        let len = raw.len();
        let data = if len > Self::BYTES {
            raw.extract(len - Self::BYTES, Self::BYTES)
        } else {
            intrinsics::b_or(Bytes::bzero(Self::BYTES), raw)
        };
        Self { data }
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == Self::BYTES);
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_const_bytes(s: &[u8]) -> Self {
        let b = Bytes::from_slice(s);
        intrinsics::assert(b.len() == Self::BYTES);
        Self { data: b }
    }

    #[inline(always)]
    pub fn validate(&self) {
        intrinsics::assert(self.data.len() == Self::BYTES);
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub const fn len(&self) -> u64 {
        Self::BYTES
    }

    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        Self::BYTES == 0
    }

    #[inline(always)]
    pub fn as_u64(self) -> u64 {
        if BITS <= 64 {
            self.data.as_u64()
        } else {
            BigUInt::from_bytes_unchecked(self.data).to_u64()
        }
    }

    #[inline(always)]
    pub fn as_biguint(self) -> BigUInt {
        BigUInt::from_bytes_unchecked(self.data)
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        intrinsics::bitlen_bytes(self.data) != 0
    }

    #[inline(always)]
    pub fn eq_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_eq(self, rhs)
    }

    #[inline(always)]
    pub fn ne_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_ne(self, rhs)
    }

    #[inline(always)]
    pub fn lt_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_lt(self, rhs)
    }

    #[inline(always)]
    pub fn le_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_le(self, rhs)
    }

    #[inline(always)]
    pub fn gt_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_gt(self, rhs)
    }

    #[inline(always)]
    pub fn ge_num<R: Arc4Numeric>(self, rhs: R) -> bool {
        num_ge(self, rhs)
    }
}

impl<const BITS: usize> Default for UInt<BITS> {
    #[inline(always)]
    fn default() -> Self {
        Self::zero()
    }
}

impl<const BITS: usize> PartialEq for UInt<BITS> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.data, other.data)
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.data, other.data)
    }
}

impl<const BITS: usize> Eq for UInt<BITS> {}

impl<const BITS: usize> PartialOrd for UInt<BITS> {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }

    #[inline(always)]
    fn lt(&self, other: &Self) -> bool {
        if BITS <= 64 {
            self.as_u64() < other.as_u64()
        } else {
            intrinsics::b_lt(self.data, other.data)
        }
    }

    #[inline(always)]
    fn le(&self, other: &Self) -> bool {
        if BITS <= 64 {
            self.as_u64() <= other.as_u64()
        } else {
            intrinsics::b_le(self.data, other.data)
        }
    }

    #[inline(always)]
    fn gt(&self, other: &Self) -> bool {
        if BITS <= 64 {
            self.as_u64() > other.as_u64()
        } else {
            intrinsics::b_gt(self.data, other.data)
        }
    }

    #[inline(always)]
    fn ge(&self, other: &Self) -> bool {
        if BITS <= 64 {
            self.as_u64() >= other.as_u64()
        } else {
            intrinsics::b_ge(self.data, other.data)
        }
    }
}

impl<const BITS: usize> Ord for UInt<BITS> {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> Ordering {
        if self < other {
            Ordering::Less
        } else if self > other {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

impl<const BITS: usize> Arc4Codec for UInt<BITS> {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = Self::BYTES;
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
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zero()
    }

    #[inline(always)]
    fn arc4_replace_at(bytes: Bytes, offset: u64, val: Self) -> Bytes {
        if BITS == 8 {
            bytes.set_byte(offset, val.as_u64() as u8)
        } else {
            bytes.replace(offset, val.data)
        }
    }
}

impl<const BITS: usize> Packable for UInt<BITS> {
    const ENCODED_LEN: u64 = Self::BYTES;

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

impl<const BITS: usize> StateValue for UInt<BITS> {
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
            (Self::zero(), false)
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
            (Self::zero(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<const BITS: usize> AvmSize for UInt<BITS> {
    const SIZE: u64 = Self::BYTES;
}

impl<const BITS: usize> ToLogBytes for UInt<BITS> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

/// Cross-width numeric comparison trait unifying `arc4::UInt<BITS>`, `u64`, and `BigUInt`.
pub trait Arc4Numeric: Copy {
    const FITS_U64: bool;
    fn to_cmp_u64(self) -> u64;
    fn to_cmp_bytes(self) -> Bytes;
}

impl<const BITS: usize> Arc4Numeric for UInt<BITS> {
    const FITS_U64: bool = BITS <= 64;

    #[inline(always)]
    fn to_cmp_u64(self) -> u64 {
        self.as_u64()
    }

    #[inline(always)]
    fn to_cmp_bytes(self) -> Bytes {
        self.data
    }
}

impl Arc4Numeric for u64 {
    const FITS_U64: bool = true;

    #[inline(always)]
    fn to_cmp_u64(self) -> u64 {
        self
    }

    #[inline(always)]
    fn to_cmp_bytes(self) -> Bytes {
        Bytes::from_u64(self)
    }
}

impl Arc4Numeric for BigUInt {
    const FITS_U64: bool = false;

    #[inline(always)]
    fn to_cmp_u64(self) -> u64 {
        self.to_u64()
    }

    #[inline(always)]
    fn to_cmp_bytes(self) -> Bytes {
        self.as_bytes()
    }
}

#[inline(always)]
pub fn num_eq<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() == b.to_cmp_u64()
    } else {
        intrinsics::b_eq(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

#[inline(always)]
pub fn num_ne<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() != b.to_cmp_u64()
    } else {
        intrinsics::b_ne(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

#[inline(always)]
pub fn num_lt<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() < b.to_cmp_u64()
    } else {
        intrinsics::b_lt(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

#[inline(always)]
pub fn num_le<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() <= b.to_cmp_u64()
    } else {
        intrinsics::b_le(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

#[inline(always)]
pub fn num_gt<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() > b.to_cmp_u64()
    } else {
        intrinsics::b_gt(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

#[inline(always)]
pub fn num_ge<A: Arc4Numeric, B: Arc4Numeric>(a: A, b: B) -> bool {
    if A::FITS_U64 && B::FITS_U64 {
        a.to_cmp_u64() >= b.to_cmp_u64()
    } else {
        intrinsics::b_ge(a.to_cmp_bytes(), b.to_cmp_bytes())
    }
}

/// ARC-4 fixed-point unsigned decimal (`ufixed<BITS>x<M>`).
#[derive(Copy, Clone)]
pub struct UFixed<const BITS: usize, const M: usize> {
    data: Bytes,
}

/// Alias for wide ARC-4 fixed-point unsigned decimal (`ufixed<BITS>x<M>`).
pub type BigUFixed<const BITS: usize, const M: usize> = UFixed<BITS, M>;

impl<const BITS: usize, const M: usize> UFixed<BITS, M> {
    pub const BYTES: u64 = (BITS / 8) as u64;

    #[inline(always)]
    pub fn zero() -> Self {
        Self {
            data: Bytes::bzero(Self::BYTES),
        }
    }

    #[inline(always)]
    pub fn from_raw_u64(v: u64) -> Self {
        Self {
            data: UInt::<BITS>::from_u64(v).as_bytes(),
        }
    }

    #[inline(always)]
    pub fn from_raw_biguint(v: BigUInt) -> Self {
        Self {
            data: UInt::<BITS>::from_biguint(v).as_bytes(),
        }
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == Self::BYTES);
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_const_bytes(s: &[u8]) -> Self {
        let b = Bytes::from_slice(s);
        intrinsics::assert(b.len() == Self::BYTES);
        Self { data: b }
    }

    #[inline(always)]
    pub fn validate(&self) {
        intrinsics::assert(self.data.len() == Self::BYTES);
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub const fn len(&self) -> u64 {
        Self::BYTES
    }

    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        Self::BYTES == 0
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        intrinsics::bitlen_bytes(self.data) != 0
    }
}

impl<const BITS: usize, const M: usize> Default for UFixed<BITS, M> {
    #[inline(always)]
    fn default() -> Self {
        Self::zero()
    }
}

impl<const BITS: usize, const M: usize> PartialEq for UFixed<BITS, M> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.data, other.data)
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.data, other.data)
    }
}

impl<const BITS: usize, const M: usize> Eq for UFixed<BITS, M> {}

impl<const BITS: usize, const M: usize> Arc4Codec for UFixed<BITS, M> {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = Self::BYTES;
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
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zero()
    }
}

impl<const BITS: usize, const M: usize> Packable for UFixed<BITS, M> {
    const ENCODED_LEN: u64 = Self::BYTES;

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

impl<const BITS: usize, const M: usize> StateValue for UFixed<BITS, M> {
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
            (Self::zero(), false)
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
            (Self::zero(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl<const BITS: usize, const M: usize> AvmSize for UFixed<BITS, M> {
    const SIZE: u64 = Self::BYTES;
}

impl<const BITS: usize, const M: usize> ToLogBytes for UFixed<BITS, M> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

/// ARC-4 boolean (`0x80` = true, `0x00` = false) with automatic consecutive bit-packing inside
/// ARC-4 structs, tuples, `StaticArray`, and `DynamicArray`.
#[derive(Copy, Clone)]
pub struct Bool {
    data: Bytes,
}

impl Bool {
    #[inline(always)]
    pub fn new(v: bool) -> Self {
        Self {
            data: Bytes::from_slice(&[0x00]).set_bit(0, v),
        }
    }

    #[inline(always)]
    pub fn zero() -> Self {
        Self {
            data: Bytes::from_slice(&[0x00]),
        }
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == 1);
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        Self { data: b }
    }

    #[inline(always)]
    pub fn validate(&self) {
        intrinsics::assert(self.data.len() == 1);
    }

    #[inline(always)]
    pub fn native(self) -> bool {
        self.data.get_bit(0)
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        self.native()
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }
}

impl Default for Bool {
    #[inline(always)]
    fn default() -> Self {
        Self::zero()
    }
}

impl PartialEq for Bool {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.native() == other.native()
    }
}

impl Eq for Bool {}

impl PartialEq<bool> for Bool {
    #[inline(always)]
    fn eq(&self, other: &bool) -> bool {
        self.native() == *other
    }
}

impl PartialEq<Bool> for bool {
    #[inline(always)]
    fn eq(&self, other: &Bool) -> bool {
        *self == other.native()
    }
}

impl Arc4Codec for Bool {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 1;
    const IS_BOOL: bool = true;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_decode_at(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_decode_at_unchecked(bytes: Bytes, offset: u64) -> Self {
        Self::from_bytes_unchecked(bytes.extract(offset, Self::FIXED_LEN))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.data
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self::zero()
    }

    #[inline(always)]
    fn arc4_to_bool(self) -> bool {
        self.native()
    }

    #[inline(always)]
    fn arc4_from_bool(b: bool) -> Self {
        Self::new(b)
    }
}

impl Packable for Bool {
    const ENCODED_LEN: u64 = 1;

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

impl StateValue for Bool {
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
            (Self::zero(), false)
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
            (Self::zero(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl AvmSize for Bool {
    const SIZE: u64 = 1;
}

impl ToLogBytes for Bool {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

/// ARC-4 UTF-8 string (`string`: 2-byte big-endian byte length prefix followed by UTF-8 bytes).
#[derive(Copy, Clone)]
pub struct String {
    data: Bytes,
}

impl String {
    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            data: Bytes::from_slice(&[0, 0]),
        }
    }

    #[inline(always)]
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        Self::from_native(NativeString::from_str(s))
    }

    #[inline(always)]
    pub fn from_native(s: NativeString) -> Self {
        Self {
            data: s.arc4_encode(),
        }
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        Bytes::arc4_validate(b);
        Self { data: b }
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        Self { data: b }
    }

    #[inline(always)]
    pub fn validate(&self) {
        Bytes::arc4_validate(self.data);
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn native(&self) -> NativeString {
        intrinsics::bytes_as_string(self.data.extract_from(2))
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
    pub fn concat(self, other: Self) -> Self {
        let new_len = self.len() + other.len();
        let prefix = Bytes::from_u64(new_len).extract(6, 2);
        Self {
            data: prefix
                .concat(self.data.extract_from(2))
                .concat(other.data.extract_from(2)),
        }
    }

    #[inline(always)]
    pub fn concat_str(self, other: &str) -> Self {
        self.concat(Self::from_str(other))
    }
}

impl Default for String {
    #[inline(always)]
    fn default() -> Self {
        Self::empty()
    }
}

impl Add for String {
    type Output = Self;

    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        self.concat(rhs)
    }
}

impl AddAssign for String {
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        *self = self.concat(rhs);
    }
}

impl PartialEq for String {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl Eq for String {}

impl PartialEq<NativeString> for String {
    #[inline(always)]
    fn eq(&self, other: &NativeString) -> bool {
        self.native() == *other
    }
}

impl PartialEq<String> for NativeString {
    #[inline(always)]
    fn eq(&self, other: &String) -> bool {
        *self == other.native()
    }
}

impl Arc4Codec for String {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;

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
        Self::empty()
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        Bytes::arc4_validate(bytes);
    }
}

impl Packable for String {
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

impl StateValue for String {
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
            (Self::empty(), false)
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
            (Self::empty(), false)
        }
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.data);
    }
}

impl ToLogBytes for String {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
}

/// Encodes any [`Arc4Codec`] value into its ARC-4 byte representation.
#[inline(always)]
pub fn encode<T: Arc4Codec>(val: T) -> Bytes {
    val.arc4_encode()
}

/// Strictly decodes an ARC-4 encoded byte slice into `T` (validating lengths and tail pointers).
#[inline(always)]
pub fn decode<T: Arc4Codec>(bytes: Bytes) -> T {
    T::arc4_decode(bytes)
}

/// Decodes an ARC-4 encoded byte slice into `T` without validation checks.
#[inline(always)]
pub fn decode_unchecked<T: Arc4Codec>(bytes: Bytes) -> T {
    T::arc4_decode_unchecked(bytes)
}

/// Validates that `bytes` is a well-formed ARC-4 encoding of `T`.
#[inline(always)]
pub fn validate_bytes<T: Arc4Codec>(bytes: Bytes) {
    T::arc4_validate(bytes);
}

/// Returns the 4-byte ARC-4 method selector (`SHA-512/256(sig)[..4]`) for a contract
/// method item (e.g. `arc4::method_selector(MyContract::my_method)`), inferred at
/// compile time from its Rust signature.
#[inline(always)]
pub fn method_selector<F>(method: F) -> Bytes {
    intrinsics::arc4_method_selector(method)
}

/// Trait implemented by `#[avm_macros::event]` structs for ARC-28 structured event logging.
pub trait Arc28Event: Arc4Codec {
    const EVENT_NAME: &'static str;

    /// Returns the 4-byte `SHA-512/256` ARC-28 event selector (`EventName(t1,t2,...)`).
    #[inline(always)]
    fn event_selector() -> Bytes {
        intrinsics::arc28_event_selector::<Self>()
    }
}

/// Logs an ARC-28 event struct prefixed with its 4-byte `SHA-512/256` event selector.
#[inline(always)]
pub fn emit<E: Arc28Event>(event: E) {
    E::event_selector().concat(event.arc4_encode()).log();
}

// --- ARC-4 Tuple Codecs: (T0,), (T0, T1), (T0, T1, T2), (T0, T1, T2, T3) ---

macro_rules! impl_arc4_tuple {
    ($n:literal; $( ($idx:tt, $T:ident, $var:ident) ),+ ) => {
        impl<$($T: Arc4Codec),+> Arc4Codec for ($($T,)+) {
            const IS_DYNAMIC: bool = false $( || $T::IS_DYNAMIC )+;
            const FIXED_LEN: u64 = if Self::IS_DYNAMIC {
                0
            } else {
                compute_arc4_head_layout(&[$( ($T::IS_DYNAMIC, $T::IS_BOOL, $T::FIXED_LEN) ),+]).1
            };
            const IS_BOOL: bool = false;

            #[inline(always)]
            fn arc4_encode(self) -> Bytes {
                intrinsics::arc4_encode_bridge(self)
            }

            #[inline(always)]
            #[allow(unused_assignments)]
            fn arc4_decode(bytes: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_validate(bytes);
                <Self as Arc4Codec>::arc4_decode_unchecked(bytes)
            }

            #[inline(always)]
            #[allow(unused_assignments)]
            fn arc4_decode_unchecked(bytes: Bytes) -> Self {
                intrinsics::arc4_decode_bridge::<Self>(bytes)
            }

            #[inline(always)]
            fn arc4_default() -> Self {
                ($($T::arc4_default(),)+)
            }

            #[inline(always)]
            #[allow(unused_assignments)]
            fn arc4_validate(bytes: Bytes) {
                let layout = const {
                    let specs: [(bool, bool, u64); $n] =
                        [$( ($T::IS_DYNAMIC, $T::IS_BOOL, $T::FIXED_LEN) ),+];
                    compute_arc4_head_layout(&specs)
                };
                let next_dyn = const {
                    let specs: [(bool, bool, u64); $n] =
                        [$( ($T::IS_DYNAMIC, $T::IS_BOOL, $T::FIXED_LEN) ),+];
                    let l = compute_arc4_head_layout(&specs);
                    compute_arc4_next_dyn(&specs, &l.0)
                };
                let total_len = bytes.len();
                if !Self::IS_DYNAMIC {
                    intrinsics::assert(total_len == layout.1);
                    return;
                }
                intrinsics::assert(total_len >= layout.1);
                #[allow(unused_mut, unused_variables, unused_assignments)]
                let mut expected_tail: u64 = layout.1;
                $(
                    if $T::IS_DYNAMIC {
                        let head_off = layout.0[$idx].0;
                        let start = bytes.extract_u16(head_off) as u64;
                        intrinsics::assert(start == expected_tail);
                        let nd = next_dyn[$idx];
                        let end = if nd == u64::MAX {
                            total_len
                        } else {
                            bytes.extract_u16(nd) as u64
                        };
                        expected_tail = end;
                        $T::arc4_validate(bytes.substring(start, end));
                    }
                )+
            }
        }

        impl<$($T: Arc4Codec),+> Packable for ($($T,)+) {
            const ENCODED_LEN: u64 = <Self as Arc4Codec>::FIXED_LEN;

            #[inline(always)]
            fn to_bytes(self) -> Bytes {
                <Self as Arc4Codec>::arc4_encode(self)
            }

            #[inline(always)]
            fn from_bytes(bytes: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_decode(bytes)
            }

            #[inline(always)]
            fn from_bytes_unchecked(bytes: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_decode_unchecked(bytes)
            }
        }

        impl<$($T: Arc4Codec),+> StateValue for ($($T,)+) {
            #[inline(always)]
            fn global_get(key: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_decode_unchecked(intrinsics::app_global_get_bytes(key))
            }

            #[inline(always)]
            fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
                let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
                if ok {
                    (<Self as Arc4Codec>::arc4_decode_unchecked(raw), true)
                } else {
                    (<Self as Arc4Codec>::arc4_default(), false)
                }
            }

            #[inline(always)]
            fn global_put(key: Bytes, val: Self) {
                intrinsics::app_global_put_bytes(key, <Self as Arc4Codec>::arc4_encode(val));
            }

            #[inline(always)]
            fn global_get_checked(key: Bytes) -> Self {
                let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
                intrinsics::assert(exists);
                <Self as Arc4Codec>::arc4_decode_unchecked(raw)
            }

            #[inline(always)]
            fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
                let (raw, exists) = account.local_get_ex_bytes(0, key);
                intrinsics::assert(exists);
                <Self as Arc4Codec>::arc4_decode_unchecked(raw)
            }

            #[inline(always)]
            fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_decode_unchecked(account.local_get_bytes(key))
            }

            #[inline(always)]
            fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
                let (raw, ok) = account.local_get_ex_bytes(app_id, key);
                if ok {
                    (<Self as Arc4Codec>::arc4_decode_unchecked(raw), true)
                } else {
                    (<Self as Arc4Codec>::arc4_default(), false)
                }
            }

            #[inline(always)]
            fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
                account.local_put_bytes(key, <Self as Arc4Codec>::arc4_encode(val));
            }
        }
    };
}

impl_arc4_tuple!(1; (0, T0, v0));
impl_arc4_tuple!(2; (0, T0, v0), (1, T1, v1));
impl_arc4_tuple!(3; (0, T0, v0), (1, T1, v1), (2, T2, v2));
impl_arc4_tuple!(4; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3));
impl_arc4_tuple!(5; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4));
impl_arc4_tuple!(6; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5));
impl_arc4_tuple!(7; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6));
impl_arc4_tuple!(8; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6), (7, T7, v7));
impl_arc4_tuple!(9; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6), (7, T7, v7), (8, T8, v8));
impl_arc4_tuple!(10; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6), (7, T7, v7), (8, T8, v8), (9, T9, v9));
impl_arc4_tuple!(11; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6), (7, T7, v7), (8, T8, v8), (9, T9, v9), (10, T10, v10));
impl_arc4_tuple!(12; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3), (4, T4, v4), (5, T5, v5), (6, T6, v6), (7, T7, v7), (8, T8, v8), (9, T9, v9), (10, T10, v10), (11, T11, v11));

/// Checked narrowing from `u64` to `u32` (asserts `v <= u32::MAX`).
#[inline(always)]
pub fn checked_u64_to_u32(v: u64) -> u32 {
    intrinsics::assert(intrinsics::bitlen_u64(v) <= 32);
    v as u32
}

/// Checked narrowing from `BigUInt` to `u32` (asserts `bitlen <= 32`).
#[inline(always)]
pub fn checked_biguint_to_u32(v: BigUInt) -> u32 {
    intrinsics::assert(v.bit_len() <= 32);
    v.to_u64() as u32
}

/// Checked narrowing from `BigUInt` to `u64` (asserts `bitlen <= 64`).
#[inline(always)]
pub fn checked_biguint_to_u64(v: BigUInt) -> u64 {
    v.to_u64()
}

/// Logs an ARC-4 method return value prefixed with the standard `0x151f7c75` ABI return tag.
#[inline(always)]
pub fn log_return<T: Arc4Codec>(value: T) {
    let prefix = Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]);
    prefix.concat(value.arc4_encode()).log();
}

/// Validates the `0x151f7c75` ARC-4 return prefix on `log` and strictly decodes `T`.
#[inline(always)]
pub fn decode_log<T: Arc4Codec>(log: Bytes) -> T {
    intrinsics::assert(log.extract(0, 4) == Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]));
    T::arc4_decode(log.extract_from(4))
}

/// Alias for [`decode_log`] matching Puya's `arc4.<T>.from_log(log)`.
#[inline(always)]
pub fn from_log<T: Arc4Codec>(log: Bytes) -> T {
    decode_log(log)
}

/// Decodes the ABI return value from `itxn LastLog` (validating the `0x151f7c75` prefix).
#[inline(always)]
pub fn abi_return<T: Arc4Codec>() -> T {
    decode_log(intrinsics::itxn_last_log())
}

/// Decodes the ABI return value from `gitxn <group_idx> LastLog`.
#[inline(always)]
pub fn abi_return_at<T: Arc4Codec>(group_idx: u64) -> T {
    decode_log(intrinsics::gitxn_last_log(group_idx))
}

/// Logs an ARC-28 event prefixed with its 4-byte `SHA-512/256("Name(...)")` selector.
#[inline(always)]
pub fn emit_raw<T: Arc4Codec>(selector: &[u8; 4], payload: T) {
    Bytes::from_slice(selector).concat(payload.arc4_encode()).log();
}

/// Fee handling for an inner transaction emitted by [`AbiCall`] / [`AbiPayment`].
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum InnerTxnFee {
    /// Fee `0`, pooled from the outer transaction / group fee credit.
    Pooled,
    /// Explicit fee in microAlgos (`itxn_field Fee`).
    Exact(u64),
}

impl InnerTxnFee {
    /// Returns the `u64` passed to `itxn_field Fee`.
    #[inline(always)]
    pub const fn resolve(self) -> u64 {
        match self {
            InnerTxnFee::Pooled => 0,
            InnerTxnFee::Exact(fee) => fee,
        }
    }

    /// Uses `Global.min_txn_fee` as an explicit fee (paid by the app account).
    #[inline(always)]
    pub fn min_fee() -> Self {
        Self::Exact(crate::global::min_txn_fee())
    }
}

impl From<u64> for InnerTxnFee {
    #[inline(always)]
    fn from(fee: u64) -> Self {
        if fee == 0 {
            InnerTxnFee::Pooled
        } else {
            InnerTxnFee::Exact(fee)
        }
    }
}

/// Typed inner payment transaction emitted before an ARC-4 call in the same inner group.
///
/// For an ARC-4 method with `pay` transaction parameters, payments are emitted in argument
/// order before the application call (matching `arc4.abi_call(..., payment)` semantics and the
/// generated ARC-4 router's reverse group-index lookup).
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiPayment {
    pub receiver: Address,
    pub amount: u64,
    pub fee: InnerTxnFee,
}

impl AbiPayment {
    /// Creates a zero-fee (fee-pooled) payment to `receiver` for `amount` microAlgos.
    #[inline(always)]
    pub const fn new(receiver: Address, amount: u64) -> Self {
        Self {
            receiver,
            amount,
            fee: InnerTxnFee::Pooled,
        }
    }

    /// Sets the payment fee source/value.
    #[inline(always)]
    pub fn with_fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit payment fee in microAlgos.
    #[inline(always)]
    pub fn with_exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }
}

/// A typed inner transaction that can precede an ARC-4 application call in an inner group.
pub trait AbiTxnSpec {
    /// Emits this transaction's fields, starting a new inner group when `first` is true.
    #[doc(hidden)]
    fn emit_inner(self, first: bool);
}

impl AbiTxnSpec for AbiPayment {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        if first {
            intrinsics::itxn_begin();
        } else {
            intrinsics::itxn_next();
        }
        intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
        intrinsics::itxn_field_receiver(self.receiver);
        intrinsics::itxn_field_amount(self.amount);
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed tuple of inner transactions emitted before an [`AbiCall`] application call.
pub trait AbiTxnGroup {
    /// Number of transactions in this prefix group (`0` for `()`).
    const LEN: u64;

    #[doc(hidden)]
    fn emit_all(self);
}

impl AbiTxnGroup for () {
    const LEN: u64 = 0;

    #[inline(always)]
    fn emit_all(self) {}
}

macro_rules! impl_abi_txn_group {
    ($n:expr; $(($idx:tt, $T:ident)),+) => {
        impl<$($T: AbiTxnSpec),+> AbiTxnGroup for ($($T,)+) {
            const LEN: u64 = $n;

            #[inline(always)]
            fn emit_all(self) {
                $(
                    self.$idx.emit_inner($idx == 0);
                )+
            }
        }
    };
}

impl_abi_txn_group!(1; (0, T0));
impl_abi_txn_group!(2; (0, T0), (1, T1));
impl_abi_txn_group!(3; (0, T0), (1, T1), (2, T2));
impl_abi_txn_group!(4; (0, T0), (1, T1), (2, T2), (3, T3));
impl_abi_txn_group!(5; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4));
impl_abi_txn_group!(6; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5));
impl_abi_txn_group!(7; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6));
impl_abi_txn_group!(8; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7));

/// Tuple of ARC-4 ABI arguments appended to an inner application call's `ApplicationArgs`.
///
/// Implemented for `()` and tuples of 1..=16 [`Arc4Codec`] values, allowing arbitrary-arity
/// ARC-4 calls via [`abi_call`] / [`AbiCall`].
pub trait AbiCallArgs {
    #[doc(hidden)]
    fn append_arc4_args(self);
}

impl AbiCallArgs for () {
    #[inline(always)]
    fn append_arc4_args(self) {}
}

macro_rules! impl_abi_call_args {
    ($n:expr; $(($idx:tt, $T:ident)),+) => {
        impl<$($T: Arc4Codec),+> AbiCallArgs for ($($T,)+) {
            #[inline(always)]
            fn append_arc4_args(self) {
                $(
                    intrinsics::itxn_field_application_args(self.$idx.arc4_encode());
                )+
            }
        }
    };
}

impl_abi_call_args!(1; (0, T0));
impl_abi_call_args!(2; (0, T0), (1, T1));
impl_abi_call_args!(3; (0, T0), (1, T1), (2, T2));
impl_abi_call_args!(4; (0, T0), (1, T1), (2, T2), (3, T3));
impl_abi_call_args!(5; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4));
impl_abi_call_args!(6; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5));
impl_abi_call_args!(7; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6));
impl_abi_call_args!(8; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7));
impl_abi_call_args!(9; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8));
impl_abi_call_args!(10; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9));
impl_abi_call_args!(11; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10));
impl_abi_call_args!(12; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11));
impl_abi_call_args!(13; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12));
impl_abi_call_args!(14; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13));
impl_abi_call_args!(15; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14));
impl_abi_call_args!(16; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14), (15, T15));

/// Result metadata for a submitted inner ARC-4 call group.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct AbiCallReceipt {
    /// Group index of the application call within the inner group (accompanying txns come first).
    pub app_call_group_index: u64,
    /// Total number of inner transactions in the submitted group.
    pub group_size: u64,
}

impl AbiCallReceipt {
    /// Reads `itxn CreatedApplicationID` (valid after a contract-creation call).
    #[inline(always)]
    pub fn created_application_id(self) -> AppId {
        crate::itxn::created_application_id()
    }

    /// Reads `itxn CreatedAssetID` (valid after an asset-creation call).
    #[inline(always)]
    pub fn created_asset_id(self) -> AssetId {
        crate::itxn::created_asset_id()
    }

    /// Decodes the app call's ARC-4 return value from `itxn LastLog` (the app call is always
    /// the last inner transaction submitted by [`AbiCall`]).
    #[inline(always)]
    pub fn return_value<R: Arc4Codec>(self) -> R {
        abi_return::<R>()
    }
}

/// Builder for typed inner ARC-4 application calls with arbitrary args, accompanying inner
/// transactions/payments, custom fees, and optional return decoding.
///
/// ```ignore
/// let result = AbiCall::new(app_id, selector!("echo(uint64)uint64"))
///     .args((42u64,))
///     .txns((AbiPayment::new(receiver, amount),))
///     .fee(InnerTxnFee::Exact(2_000))
///     .submit_ret::<u64>();
/// ```
#[derive(Copy, Clone)]
pub struct AbiCall<A = (), X = ()> {
    app_id: AppId,
    selector: Bytes,
    args: A,
    txns: X,
    fee: InnerTxnFee,
}

impl AbiCall<(), ()> {
    /// Creates a zero-argument, fee-pooled ARC-4 call builder for `app_id` / `selector`.
    #[inline(always)]
    pub fn new(app_id: AppId, selector: &[u8; 4]) -> Self {
        Self {
            app_id,
            selector: Bytes::from_slice(selector),
            args: (),
            txns: (),
            fee: InnerTxnFee::Pooled,
        }
    }
}

impl<A, X> AbiCall<A, X> {
    /// Sets the ARC-4 arguments (usually a tuple, e.g. `(a, b, c)`; `()` for no arguments).
    #[inline(always)]
    pub fn args<B: AbiCallArgs>(self, args: B) -> AbiCall<B, X> {
        AbiCall {
            app_id: self.app_id,
            selector: self.selector,
            args,
            txns: self.txns,
            fee: self.fee,
        }
    }

    /// Sets typed inner transactions emitted before the app call in the same group.
    #[inline(always)]
    pub fn txns<Y: AbiTxnGroup>(self, txns: Y) -> AbiCall<A, Y> {
        AbiCall {
            app_id: self.app_id,
            selector: self.selector,
            args: self.args,
            txns,
            fee: self.fee,
        }
    }

    /// Sets the application call fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit application call fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    #[inline(always)]
    fn submit_inner(self) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let fee = self.fee.resolve();
        if X::LEN == 0 {
            intrinsics::itxn_begin();
        } else {
            self.txns.emit_all();
            intrinsics::itxn_next();
        }
        intrinsics::itxn_field_application_id(self.app_id);
        intrinsics::itxn_field_application_args(self.selector);
        self.args.append_arc4_args();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_fee(fee);
        intrinsics::itxn_submit();
        AbiCallReceipt {
            app_call_group_index: X::LEN,
            group_size: X::LEN + 1,
        }
    }

    /// Submits the inner group, discarding any return value/metadata.
    #[inline(always)]
    pub fn submit(self)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let _ = self.submit_inner();
    }

    /// Submits the inner group and decodes its `R` return value from `itxn LastLog`.
    #[inline(always)]
    pub fn submit_ret<R: Arc4Codec>(self) -> R
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.submit();
        abi_return::<R>()
    }

    /// Submits the inner group and returns call metadata (app-call group index/group size).
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.submit_inner()
    }

    /// Submits the inner group, returning its `R` return value and call metadata.
    #[inline(always)]
    pub fn submit_ret_receipt<R: Arc4Codec>(self) -> (R, AbiCallReceipt)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let receipt = self.submit_inner();
        (abi_return::<R>(), receipt)
    }
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and fee pooling.
#[inline(always)]
pub fn abi_call<A: AbiCallArgs>(app_id: AppId, selector: &[u8; 4], args: A) {
    AbiCall::new(app_id, selector).args(args).submit();
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and decodes its `R` return value.
#[inline(always)]
pub fn abi_call_ret<A: AbiCallArgs, R: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    args: A,
) -> R {
    AbiCall::new(app_id, selector).args(args).submit_ret::<R>()
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and an explicit fee mode.
#[inline(always)]
pub fn abi_call_with_fee<A: AbiCallArgs>(
    app_id: AppId,
    selector: &[u8; 4],
    args: A,
    fee: InnerTxnFee,
) {
    AbiCall::new(app_id, selector).args(args).fee(fee).submit();
}

/// Builds an ARC-65 error string (`"ERR:" + msg`) for a `type.Error` return value.
#[inline(always)]
pub fn arc65_error(msg: &str) -> NativeString {
    NativeString::from_str("ERR:").concat(NativeString::from_str(msg))
}

/// Returns `true` if `error` starts with the ARC-65 `"ERR:"` prefix.
#[inline(always)]
pub fn is_arc65_error(error: NativeString) -> bool {
    error.as_bytes().starts_with(Bytes::from_slice(b"ERR:"))
}

/// Strips the leading ARC-65 `"ERR:"` prefix from an error string.
#[inline(always)]
pub fn arc65_error_tail(error: NativeString) -> NativeString {
    NativeString::from_bytes_unchecked(error.as_bytes().extract_from(4))
}

/// Returns `true` if `error` is an ARC-65 error whose message tail equals `msg`.
#[inline(always)]
pub fn is_arc65_error_msg(error: NativeString, msg: &str) -> bool {
    is_arc65_error(error)
        && arc65_error_tail(error).as_bytes() == Bytes::from_slice(msg.as_bytes())
}

/// Issues a zero-argument inner ARC-4 ABI application call with zero fee.
#[inline(always)]
pub fn abi_call_0(app_id: AppId, selector: &[u8; 4]) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

/// Issues a single-argument inner ARC-4 ABI application call with zero fee.
#[inline(always)]
pub fn abi_call_1<A: Arc4Codec>(app_id: AppId, selector: &[u8; 4], arg1: A) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_application_args(arg1.arc4_encode());
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

/// Issues a two-argument inner ARC-4 ABI application call with zero fee.
#[inline(always)]
pub fn abi_call_2<A: Arc4Codec, B: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    arg1: A,
    arg2: B,
) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_application_args(arg1.arc4_encode());
    intrinsics::itxn_field_application_args(arg2.arc4_encode());
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

/// Issues a three-argument inner ARC-4 ABI application call with zero fee.
#[inline(always)]
pub fn abi_call_3<A: Arc4Codec, B: Arc4Codec, C: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    arg1: A,
    arg2: B,
    arg3: C,
) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_application_args(arg1.arc4_encode());
    intrinsics::itxn_field_application_args(arg2.arc4_encode());
    intrinsics::itxn_field_application_args(arg3.arc4_encode());
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

/// Issues a zero-argument inner ARC-4 ABI application call with an explicit fee.
#[inline(always)]
pub fn abi_call_0_with_fee(app_id: AppId, selector: &[u8; 4], fee: u64) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(fee);
    intrinsics::itxn_submit();
}

/// Issues a two-inner-txn group in one `itxn_submit`: a zero-fee payment to `pay_receiver`
/// followed by a zero-fee 1-argument inner ARC-4 ABI application call.
#[inline(always)]
pub fn abi_call_1_payment_arg<A: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    arg1: A,
    pay_receiver: Address,
    pay_amount: u64,
) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
    intrinsics::itxn_field_receiver(pay_receiver);
    intrinsics::itxn_field_amount(pay_amount);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_next();
    intrinsics::itxn_field_application_id(app_id);
    intrinsics::itxn_field_application_args(Bytes::from_slice(selector));
    intrinsics::itxn_field_application_args(arg1.arc4_encode());
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

/// Issues a zero-argument inner ARC-4 ABI call and decodes its `R` return value from `itxn LastLog`.
#[inline(always)]
pub fn abi_call_0_ret<R: Arc4Codec>(app_id: AppId, selector: &[u8; 4]) -> R {
    abi_call_0(app_id, selector);
    abi_return::<R>()
}

/// Issues a 1-argument inner ARC-4 ABI call and decodes its `R` return value from `itxn LastLog`.
#[inline(always)]
pub fn abi_call_1_ret<A: Arc4Codec, R: Arc4Codec>(app_id: AppId, selector: &[u8; 4], arg1: A) -> R {
    abi_call_1(app_id, selector, arg1);
    abi_return::<R>()
}

/// Issues a 2-argument inner ARC-4 ABI call and decodes its `R` return value from `itxn LastLog`.
#[inline(always)]
pub fn abi_call_2_ret<A: Arc4Codec, B: Arc4Codec, R: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    arg1: A,
    arg2: B,
) -> R {
    abi_call_2(app_id, selector, arg1, arg2);
    abi_return::<R>()
}

/// Issues a 3-argument inner ARC-4 ABI call and decodes its `R` return value from `itxn LastLog`.
#[inline(always)]
pub fn abi_call_3_ret<A: Arc4Codec, B: Arc4Codec, C: Arc4Codec, R: Arc4Codec>(
    app_id: AppId,
    selector: &[u8; 4],
    arg1: A,
    arg2: B,
    arg3: C,
) -> R {
    abi_call_3(app_id, selector, arg1, arg2, arg3);
    abi_return::<R>()
}
