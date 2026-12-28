#![no_std]

use avm_sdk::{Bytes, UInt512, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

fn test_uint_undefined(x: bool, y: bool) -> u64 {
    let a = if x { Some(7u64) } else { None };
    let b = if x { 11u64 } else { 11u64 };
    if y {
        match a {
            Some(v) => v + 1,
            None => avm_sdk::abort(),
        }
    } else {
        b - 1
    }
}

fn test_bytes_undefined(x: bool, y: bool) -> UInt512 {
    let a = if x { Some(UInt512::from_u64(7)) } else { None };
    let b = if x {
        UInt512::from_u64(11)
    } else {
        UInt512::from_u64(11)
    };
    if y {
        match a {
            Some(v) => v + UInt512::from_u64(1),
            None => avm_sdk::abort(),
        }
    } else {
        b - UInt512::from_u64(1)
    }
}

fn test_mixed_undefined(x: bool, y: bool) -> UInt512 {
    let a = if x { Some(7u64) } else { None };
    let b = if x {
        UInt512::from_u64(11)
    } else {
        UInt512::from_u64(11)
    };
    if y {
        match a {
            Some(v) => UInt512::from_u64(v) + UInt512::from_u64(1),
            None => avm_sdk::abort(),
        }
    } else {
        b - UInt512::from_u64(1)
    }
}

#[approval]
pub fn approval() -> bool {
    let test_case = tx::app_arg(0);
    let invert_second_condition = tx::num_app_args() > 1 && tx::app_arg(1).as_u64() > 0;

    if invert_second_condition {
        if test_case == Bytes::from_slice(b"uint") {
            assert(test_uint_undefined(true, false) == 10);
            assert(test_uint_undefined(false, true) == 8);
        } else if test_case == Bytes::from_slice(b"bytes") {
            assert(test_bytes_undefined(true, false) == UInt512::from_u64(10));
            assert(test_bytes_undefined(false, true) == UInt512::from_u64(8));
        } else {
            assert(test_mixed_undefined(true, false) == UInt512::from_u64(10));
            assert(test_mixed_undefined(false, true) == UInt512::from_u64(8));
        }
    } else if test_case == Bytes::from_slice(b"uint") {
        assert(test_uint_undefined(true, true) == 8);
        assert(test_uint_undefined(false, false) == 10);
    } else if test_case == Bytes::from_slice(b"bytes") {
        assert(test_bytes_undefined(true, true) == UInt512::from_u64(8));
        assert(test_bytes_undefined(false, false) == UInt512::from_u64(10));
    } else {
        assert(test_mixed_undefined(true, true) == UInt512::from_u64(8));
        assert(test_mixed_undefined(false, false) == UInt512::from_u64(10));
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
