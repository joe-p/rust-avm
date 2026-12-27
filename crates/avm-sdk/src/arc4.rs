//! ARC-4 ABI encoding, decoding, and return-value logging (`0x151f7c75` prefix).

use crate::intrinsics;
use crate::storage::{AvmVec, Packable};
use crate::types::{Address, AppId, Arc4UInt128, AssetId, Bytes, FixedBytes, String, UInt512};

/// ARC-4 ABI codec trait implemented for built-in types and `#[avm_macros::packed]` structs.
pub trait Arc4Codec: Sized {
    fn arc4_decode(bytes: Bytes) -> Self;
    fn arc4_encode(self) -> Bytes;
}

impl Arc4Codec for () {
    #[inline(always)]
    fn arc4_decode(_bytes: Bytes) -> Self {}

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::empty()
    }
}

impl Arc4Codec for u64 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 8);
        bytes.as_u64()
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self)
    }
}

impl Arc4Codec for u32 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 4);
        bytes.as_u64() as u32
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(4, 4)
    }
}

impl Arc4Codec for u16 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 2);
        bytes.as_u64() as u16
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(6, 2)
    }
}

impl Arc4Codec for u8 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 1);
        bytes.get_byte(0)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(7, 1)
    }
}

impl Arc4Codec for bool {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 1);
        bytes.get_byte(0) != 0
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        // ARC-4 standalone bool: 0x80 for true, 0x00 for false.
        if self {
            Bytes::from_slice(&[0x80])
        } else {
            Bytes::from_slice(&[0x00])
        }
    }
}

impl Arc4Codec for AppId {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        AppId(u64::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0.arc4_encode()
    }
}

impl Arc4Codec for AssetId {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        AssetId(u64::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0.arc4_encode()
    }
}

impl Arc4Codec for Address {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Address::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }
}

impl Arc4Codec for Bytes {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        // ARC-4 `byte[]`: 2-byte big-endian length prefix followed by raw bytes.
        let total = bytes.len();
        intrinsics::assert(total >= 2);
        let declared = bytes.extract_u16(0) as u64;
        intrinsics::assert(declared + 2 == total);
        bytes.extract(2, declared)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let len_prefix = Bytes::from_u64(self.len()).extract(6, 2);
        len_prefix.concat(self)
    }
}

impl Arc4Codec for String {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::bytes_as_string(Bytes::arc4_decode(bytes))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes().arc4_encode()
    }
}

impl Arc4Codec for UInt512 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == 64);
        UInt512::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let raw = self.as_bytes();
        let len = raw.len();
        intrinsics::assert(len <= 64);
        if len < 64 {
            Bytes::bzero(64 - len).concat(raw)
        } else {
            raw
        }
    }
}

impl Arc4Codec for Arc4UInt128 {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Arc4UInt128::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }
}

impl<const N: usize> Arc4Codec for FixedBytes<N> {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        FixedBytes::from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.as_bytes()
    }
}

impl<const N: usize> Arc4Codec for [u8; N] {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == N as u64);
        intrinsics::unpack_from_bytes(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        intrinsics::pack_to_bytes(self)
    }
}

impl<T: Packable> Arc4Codec for AvmVec<T> {
    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        let total = bytes.len();
        intrinsics::assert(total >= 2);
        let count = bytes.extract_u16(0) as u64;
        let payload_len = count * T::ENCODED_LEN;
        intrinsics::assert(payload_len + 2 == total);
        AvmVec::from_bytes(bytes.extract(2, payload_len))
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let count = self.len();
        let prefix = Bytes::from_u64(count).extract(6, 2);
        prefix.concat(self.as_bytes())
    }
}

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
