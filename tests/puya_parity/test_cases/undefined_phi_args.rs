#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn test_uint_undefined(x: bool, y: bool) -> u64 {
    let a = if x { Some(7u64) } else { None };
    let b = if x { 11u64 } else { 11u64 };
    if y {
        match a {
            Some(v) => v + 1,
            None => puya_sdk::abort(),
        }
    } else {
        b - 1
    }
}

fn test_bytes_undefined(x: bool, y: bool) -> BigUInt {
    let a = if x { Some(BigUInt::from_u64(7)) } else { None };
    let b = if x {
        BigUInt::from_u64(11)
    } else {
        BigUInt::from_u64(11)
    };
    if y {
        match a {
            Some(v) => v + BigUInt::from_u64(1),
            None => puya_sdk::abort(),
        }
    } else {
        b - BigUInt::from_u64(1)
    }
}

fn test_mixed_undefined(x: bool, y: bool) -> BigUInt {
    let a = if x { Some(7u64) } else { None };
    let b = if x {
        BigUInt::from_u64(11)
    } else {
        BigUInt::from_u64(11)
    };
    if y {
        match a {
            Some(v) => BigUInt::from_u64(v) + BigUInt::from_u64(1),
            None => puya_sdk::abort(),
        }
    } else {
        b - BigUInt::from_u64(1)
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
            assert(test_bytes_undefined(true, false) == BigUInt::from_u64(10));
            assert(test_bytes_undefined(false, true) == BigUInt::from_u64(8));
        } else {
            assert(test_mixed_undefined(true, false) == BigUInt::from_u64(10));
            assert(test_mixed_undefined(false, true) == BigUInt::from_u64(8));
        }
    } else if test_case == Bytes::from_slice(b"uint") {
        assert(test_uint_undefined(true, true) == 8);
        assert(test_uint_undefined(false, false) == 10);
    } else if test_case == Bytes::from_slice(b"bytes") {
        assert(test_bytes_undefined(true, true) == BigUInt::from_u64(8));
        assert(test_bytes_undefined(false, false) == BigUInt::from_u64(10));
    } else {
        assert(test_mixed_undefined(true, true) == BigUInt::from_u64(8));
        assert(test_mixed_undefined(false, false) == BigUInt::from_u64(10));
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
