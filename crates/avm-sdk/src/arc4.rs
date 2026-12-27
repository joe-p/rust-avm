//! ARC-4 ABI encoding, decoding, tuple codecs, dynamic bytes, events, and return-value logging
//! (`0x151f7c75` prefix).

use crate::intrinsics;
use crate::storage::{AvmVec, Packable, StateValue};
use crate::types::{
    Address, AppId, Arc4UInt128, AssetId, Bytes, FixedBytes, String, ToLogBytes, TxnType, UInt512,
};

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
}

impl Arc4Codec for String {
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
        String::empty()
    }
}

impl Arc4Codec for UInt512 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 64;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 64);
        UInt512::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        UInt512::from_bytes_unchecked(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let raw = self.as_bytes();
        intrinsics::assert(raw.len() <= 64);
        intrinsics::b_or(Bytes::bzero(64), raw)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        UInt512::zero()
    }
}

impl Arc4Codec for Arc4UInt128 {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 16;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Arc4UInt128::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_arc4_u128(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Arc4UInt128::from_bytes(Bytes::bzero(16))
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
    pub fn extend(&mut self, other: DynamicBytes) {
        let new_len = self.len() + other.len();
        let prefix = Bytes::from_u64(new_len).extract(6, 2);
        self.data = prefix.concat(self.payload()).concat(other.payload());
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
    fn local_get(account: Address, key: Bytes) -> Self {
        Self::from_arc4_bytes_unchecked(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        if ok {
            (Self::from_arc4_bytes_unchecked(raw), true)
        } else {
            (Self::empty(), false)
        }
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.data);
    }
}

impl ToLogBytes for DynamicBytes {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.data
    }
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
            #[allow(unused_assignments)]
            fn arc4_encode(self) -> Bytes {
                let layout = const {
                    let specs: [(bool, bool, u64); $n] =
                        [$( ($T::IS_DYNAMIC, $T::IS_BOOL, $T::FIXED_LEN) ),+];
                    compute_arc4_head_layout(&specs)
                };
                let mut head = Bytes::empty();
                #[allow(unused_mut, unused_variables)]
                let mut tail = Bytes::empty();
                #[allow(unused_mut, unused_variables, unused_assignments)]
                let mut tail_off: u64 = layout.1;
                let mut bool_byte = Bytes::empty();
                let mut has_bool_byte = false;
                $(
                    if $T::IS_BOOL {
                        let bit_off = layout.0[$idx].1;
                        if bit_off == 0 {
                            if has_bool_byte {
                                head = head.concat(bool_byte);
                            }
                            bool_byte = Bytes::from_slice(&[0u8]);
                            has_bool_byte = true;
                        }
                        bool_byte = bool_byte.set_bit(bit_off, $T::arc4_to_bool(self.$idx));
                    } else {
                        if has_bool_byte {
                            head = head.concat(bool_byte);
                            has_bool_byte = false;
                        }
                        if $T::IS_DYNAMIC {
                            let enc = $T::arc4_encode(self.$idx);
                            head = head.concat(Bytes::from_u64(tail_off).extract(6, 2));
                            tail_off += enc.len();
                            tail = tail.concat(enc);
                        } else {
                            head = head.concat($T::arc4_encode(self.$idx));
                        }
                    }
                )+
                if has_bool_byte {
                    head = head.concat(bool_byte);
                }
                if Self::IS_DYNAMIC {
                    head.concat(tail)
                } else {
                    head
                }
            }

            #[inline(always)]
            #[allow(unused_assignments)]
            fn arc4_decode(bytes: Bytes) -> Self {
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
                }
                #[allow(unused_mut, unused_variables, unused_assignments)]
                let mut expected_tail: u64 = layout.1;
                $(
                    let $var: $T = if $T::IS_BOOL {
                        let byte_off = layout.0[$idx].0;
                        let bit_off = layout.0[$idx].1;
                        $T::arc4_from_bool(bytes.get_bit(byte_off * 8 + bit_off))
                    } else if $T::IS_DYNAMIC {
                        let head_off = layout.0[$idx].0;
                        let start = bytes.extract_u16(head_off) as u64;
                        intrinsics::assert(start == expected_tail);
                        let nd = next_dyn[$idx];
                        let end = if nd == u64::MAX {
                            intrinsics::assert(start <= total_len);
                            total_len
                        } else {
                            let e = bytes.extract_u16(nd) as u64;
                            intrinsics::assert(e >= start && e <= total_len);
                            e
                        };
                        expected_tail = end;
                        $T::arc4_decode(bytes.substring(start, end))
                    } else {
                        let byte_off = layout.0[$idx].0;
                        $T::arc4_decode_at(bytes, byte_off)
                    };
                )+
                ($($var,)+)
            }

            #[inline(always)]
            #[allow(unused_assignments)]
            fn arc4_decode_unchecked(bytes: Bytes) -> Self {
                if Self::IS_DYNAMIC {
                    return Self::arc4_decode(bytes);
                }
                let layout = const {
                    let specs: [(bool, bool, u64); $n] =
                        [$( ($T::IS_DYNAMIC, $T::IS_BOOL, $T::FIXED_LEN) ),+];
                    compute_arc4_head_layout(&specs)
                };
                $(
                    let $var: $T = if $T::IS_BOOL {
                        let byte_off = layout.0[$idx].0;
                        let bit_off = layout.0[$idx].1;
                        $T::arc4_from_bool(bytes.get_bit(byte_off * 8 + bit_off))
                    } else {
                        let byte_off = layout.0[$idx].0;
                        $T::arc4_decode_at_unchecked(bytes, byte_off)
                    };
                )+
                ($($var,)+)
            }

            #[inline(always)]
            fn arc4_default() -> Self {
                ($($T::arc4_default(),)+)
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
            fn local_get(account: Address, key: Bytes) -> Self {
                <Self as Arc4Codec>::arc4_decode_unchecked(intrinsics::app_local_get_bytes(account, key))
            }

            #[inline(always)]
            fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
                let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
                if ok {
                    (<Self as Arc4Codec>::arc4_decode_unchecked(raw), true)
                } else {
                    (<Self as Arc4Codec>::arc4_default(), false)
                }
            }

            #[inline(always)]
            fn local_put(account: Address, key: Bytes, val: Self) {
                intrinsics::app_local_put_bytes(account, key, <Self as Arc4Codec>::arc4_encode(val));
            }
        }
    };
}

impl_arc4_tuple!(1; (0, T0, v0));
impl_arc4_tuple!(2; (0, T0, v0), (1, T1, v1));
impl_arc4_tuple!(3; (0, T0, v0), (1, T1, v1), (2, T2, v2));
impl_arc4_tuple!(4; (0, T0, v0), (1, T1, v1), (2, T2, v2), (3, T3, v3));

/// Checked narrowing from `u64` to `u32` (asserts `v <= u32::MAX`).
#[inline(always)]
pub fn checked_u64_to_u32(v: u64) -> u32 {
    intrinsics::assert(intrinsics::bitlen_u64(v) <= 32);
    v as u32
}

/// Checked narrowing from `UInt512` to `u32` (asserts `bitlen <= 32`).
#[inline(always)]
pub fn checked_uint512_to_u32(v: UInt512) -> u32 {
    intrinsics::assert(v.bit_len() <= 32);
    v.to_u64() as u32
}

/// Checked narrowing from `UInt512` to `u64` (asserts `bitlen <= 64`).
#[inline(always)]
pub fn checked_uint512_to_u64(v: UInt512) -> u64 {
    v.to_u64()
}

/// Logs an ARC-4 method return value prefixed with the standard `0x151f7c75` ABI return tag.
#[inline(always)]
pub fn log_return<T: Arc4Codec>(value: T) {
    let prefix = Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]);
    prefix.concat(value.arc4_encode()).log();
}

/// Logs an ARC-28 event prefixed with its 4-byte `SHA-512/256("Name(...)")` selector.
#[inline(always)]
pub fn emit_raw<T: Arc4Codec>(selector: &[u8; 4], payload: T) {
    Bytes::from_slice(selector).concat(payload.arc4_encode()).log();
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
