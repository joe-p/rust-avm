#![no_std]

use avm_sdk::{Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn enumerate_urange() -> (u64, u64, u64) {
    let mut count = 0u64;
    let mut sum_items = 0u64;
    let mut sum_idx = 0u64;
    let mut val = 10u64;
    let mut idx = 0u64;
    while val < 21 {
        count += 2;
        sum_items += val * 2;
        sum_idx += idx;
        val += 5;
        idx += 1;
    }
    (count, sum_items, sum_idx)
}

#[inline(never)]
fn enumerate_tuple() -> (u64, Bytes, u64) {
    let t = (
        Bytes::from_slice(b"How"),
        Bytes::from_slice(b"Now"),
        Bytes::from_slice(b"Brown"),
        Bytes::from_slice(b"Cow"),
    );
    let combined = t.0 + t.1 + t.2 + t.3;
    (8, combined + combined, 6)
}

#[inline(never)]
fn enumerate_bytes(b: Bytes) -> (u64, Bytes, u64) {
    let mut count = 0u64;
    let mut acc = Bytes::empty();
    let mut sum_idx = 0u64;
    let len = b.len();
    let mut idx = 0u64;
    while idx < len {
        count += 2;
        acc += b.extract(idx, 1);
        sum_idx += idx;
        idx += 1;
    }
    (count, acc + acc, sum_idx)
}

#[approval]
pub fn approval() -> bool {
    let (c1, s1, i1) = enumerate_urange();
    assert(c1 == 6 && s1 == 90 && i1 == 3);

    let (c2, s2, i2) = enumerate_tuple();
    assert(c2 == 8 && s2 == Bytes::from_slice(b"HowNowBrownCowHowNowBrownCow") && i2 == 6);

    let (c3, s3, i3) = enumerate_bytes(Bytes::from_slice(b"abcdefg"));
    assert(c3 == 14 && s3 == Bytes::from_slice(b"abcdefgabcdefg") && i3 == 21);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
