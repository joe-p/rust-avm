#![no_std]

//! Negative ARC-4 validation fixture exercised by
//! `crates/cargo-puya/tests/arc4_validation.rs`. Mode selects the strict decoder:
//! 0 = fixed struct, 1 = dynamic struct decode, 2 = dynamic struct validate,
//! 3 = dynamic array decode, 4 = fixed array of dynamic elements decode,
//! 5 = static tuple decode, 6 = standalone Bool decode, 7 = struct with Bool field.

use puya_sdk::arc4::{self, Bool, UInt8, UInt64};
use puya_sdk::{
    Arc4Codec, Array, DynamicBytes, FixedArray, String, arc4_struct, logicsig, lsig,
};

#[arc4_struct]
#[derive(Copy, Clone)]
pub struct FixedStruct {
    pub a: UInt64,
    pub b: UInt8,
}

#[arc4_struct]
#[derive(Copy, Clone)]
pub struct DynamicStruct {
    pub a: UInt64,
    pub b: DynamicBytes,
    pub c: UInt8,
    pub d: String,
}

#[arc4_struct]
#[derive(Copy, Clone)]
pub struct FixedBoolStruct {
    pub a: UInt8,
    pub b: Bool,
}

#[logicsig]
pub fn check() -> bool {
    let mode = lsig::arg(0).as_u64();
    let raw = lsig::arg(1);
    if mode == 0 {
        let _ = FixedStruct::from_bytes(raw);
    } else if mode == 1 {
        let _ = DynamicStruct::from_bytes(raw);
    } else if mode == 2 {
        arc4::validate_bytes::<DynamicStruct>(raw);
    } else if mode == 3 {
        let _ = Array::<DynamicBytes>::from_bytes(raw);
    } else if mode == 4 {
        let _ = FixedArray::<String, 2>::from_bytes(raw);
    } else if mode == 5 {
        let _ = <(u64, UInt8)>::arc4_decode(raw);
    } else if mode == 6 {
        let _ = Bool::arc4_decode(raw);
    } else if mode == 7 {
        let _ = FixedBoolStruct::from_bytes(raw);
    }
    true
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
