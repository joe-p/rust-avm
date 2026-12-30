#![no_std]

use puya_sdk::{approval, assert, clear, ops, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let mut a = 10u64;
    let b = 3u64;
    assert(a > b && b < a && a >= 10 && b <= 3);
    a += b;
    assert(a == 13);
    a -= b;
    assert(a == 10);
    a /= 2;
    assert(a == 5);
    a *= 4;
    assert(a == 20);
    assert(ops::exp(2, 10) == 1024);
    assert(ops::exp(a, 2) == 400);
    assert(ops::sqrt(81) == 9);

    let mut s = 1u64;
    s <<= 4;
    assert(s == 16);
    s >>= 2;
    assert(s == 4);
    assert(!0u64 == u64::MAX);

    let mut bits = 0b1100u64;
    bits &= 0b1010;
    assert(bits == 0b1000);
    bits |= 0b0011;
    assert(bits == 0b1011);
    bits ^= 0b1111;
    assert(bits == 0b0100);

    let cond = if tx::num_app_args() != 0 { 1u64 } else { 2u64 };
    assert(cond != 0);
    1
}

#[clear]
pub fn clear() -> bool {
    assert(0u64 == 0);
    assert((false as u64) == 0);
    true
}
