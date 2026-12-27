#![no_std]

use avm_sdk::{AvmString, Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn unary_str() {
    assert(!AvmString::empty().to_bool());
    assert(AvmString::from_str("hello").to_bool());
}

#[inline(never)]
fn compare_str() {
    let b = AvmString::from_str("b");
    assert(AvmString::from_str("a") != b);
    assert(!b.contains(AvmString::from_str("a")));
    assert(AvmString::from_str("abc").contains(AvmString::from_str("a")));
}

#[inline(never)]
fn binary_op_str() {
    assert(AvmString::from_str("a") + AvmString::from_str("b") == AvmString::from_str("ab"));
}

#[inline(never)]
fn unary_bytes() {
    assert(!Bytes::empty().to_bool());
    assert(Bytes::from_slice(b"abc").to_bool());
}

#[inline(never)]
fn unary_int() {
    const NEG_ONE: i64 = -1;
    const POS_ONE: i64 = -NEG_ONE;
    assert(POS_ONE == 1);
    assert(!0u64 == u64::MAX);
}

#[inline(never)]
fn compare_int() {
    let one = 1u64;
    assert(one > 0);
    assert(one >= 1);
    assert(one != 0);
    assert(0u64 < one);
}

#[inline(never)]
fn unary_bool() {
    assert(!false);
    assert(!!true);
}

#[inline(never)]
fn tuples() {
    let t1 = (1u64, 2u64, 3u64);
    assert(t1.0 == 1 && t1.1 == 2 && t1.2 == 3);
    let b = Bytes::from_slice(b"abc");
    assert(b.get_byte(0) == b'a' && b.get_byte(1) == b'b' && b.get_byte(2) == b'c');
}

#[approval]
pub fn approval() -> bool {
    unary_str();
    compare_str();
    binary_op_str();
    unary_bytes();
    unary_int();
    compare_int();
    unary_bool();
    tuples();
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
