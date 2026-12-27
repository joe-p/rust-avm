//! ARC-4 ABI encoding, decoding, and return-value logging (`0x151f7c75` prefix).

use crate::intrinsics;
use crate::types::{Address, AppId, AssetId, Bytes, String, UInt512};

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
        if len < 64 {
            Bytes::bzero(64 - len).concat(raw)
        } else {
            raw
        }
    }
}

/// Logs an ARC-4 method return value prefixed with the standard `0x151f7c75` ABI return tag.
#[inline(always)]
pub fn log_return<T: Arc4Codec>(value: T) {
    let prefix = Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]);
    prefix.concat(value.arc4_encode()).log();
}
