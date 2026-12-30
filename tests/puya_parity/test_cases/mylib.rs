#![no_std]

use puya_sdk::{Bytes, approval, assert, base64, clear, log, ops};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
pub fn three() -> u64 {
    1 + 2
}

#[inline(never)]
pub fn hello_world() -> Bytes {
    Bytes::from_str("👋") + Bytes::from_slice(base64!("4aCI")) + Bytes::from_slice(b" world")
}

#[inline(never)]
pub fn safe_add(x: u64, y: u64) -> (u64, bool) {
    let (hi, lo) = ops::addw(x, y);
    (lo, hi > 0)
}

#[inline(never)]
pub fn safe_six() -> (u64, bool) {
    safe_add(three(), three())
}

#[inline(never)]
pub fn itoa(i: u64) -> Bytes {
    let digits = Bytes::from_slice(b"0123456789");
    let radix = digits.len();
    if i < radix {
        return digits.extract(i, 1);
    }
    itoa(i / radix) + digits.extract(i % radix, 1)
}

#[inline(never)]
pub fn itoa_loop(mut num: u64) -> Bytes {
    let digits = Bytes::from_slice(b"0123456789");
    if num == 0 {
        return digits.extract(0, 1);
    }
    let mut acc = Bytes::empty();
    while num > 0 {
        let d = num % 10;
        acc = digits.extract(d, 1) + acc;
        num /= 10;
    }
    acc
}

#[inline(never)]
pub fn inefficient_multiply(a: u64, b: u64) -> u64 {
    let (smaller, larger) = if a < b { (a, b) } else { (b, a) };
    let mut acc = 0u64;
    let mut i = 0u64;
    while i < smaller {
        acc += larger;
        i += 1;
    }
    acc
}

#[inline(never)]
pub fn test_and_uint64() -> u64 {
    let a = 1u64;
    if a != 0 { 2 } else { a }
}

#[approval]
pub fn approval() -> bool {
    log(hello_world());
    let (sum, overflow) = safe_six();
    assert(sum == 6 && !overflow);
    let (wrap, ovf) = safe_add(u64::MAX, 1);
    assert(wrap == 0 && ovf);
    assert(itoa(12345) == Bytes::from_slice(b"12345"));
    assert(itoa_loop(12345) == Bytes::from_slice(b"12345"));
    assert(inefficient_multiply(6, 7) == 42);
    assert(test_and_uint64() == 2);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
