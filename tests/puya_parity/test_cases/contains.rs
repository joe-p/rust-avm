#![no_std]

use avm_sdk::{AppId, AvmString, Bytes, UInt512, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn one_u64() -> u64 {
    1
}

#[inline(never)]
fn two_u8() -> u8 {
    2
}

#[inline(never)]
fn three_u512() -> UInt512 {
    UInt512::from_u64(3)
}

#[inline(never)]
fn foo_string() -> AvmString {
    AvmString::from_str("foo")
}

#[inline(never)]
fn is_in_u64_tuple(x: u64, t: (u64, u64, u64)) -> bool {
    x == t.0 || x == t.1 || x == t.2
}

#[inline(never)]
fn test_string_types() {
    let f = foo_string();
    assert(f == AvmString::from_str("foo") || f == AvmString::from_str("bar"));
    assert(f.as_bytes() == Bytes::from_slice(b"foo"));
}

#[inline(never)]
fn test_numeric_types() {
    let t = (one_u64(), two_u8() as u64, 4u64);
    assert(is_in_u64_tuple(1, t));
    assert(is_in_u64_tuple(2, t));
    assert(!is_in_u64_tuple(5, t));

    assert(UInt512::from_u64(3) == three_u512());
    assert(AppId(1) == AppId(one_u64()));
}

#[approval]
pub fn approval() -> u64 {
    test_string_types();
    test_numeric_types();
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
