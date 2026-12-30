#![no_std]

use puya_sdk::{abort, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(always)]
fn zero() -> u64 {
    0
}

#[inline(always)]
fn one() -> u64 {
    zero() + 1
}

#[inline(always)]
fn never_returns() -> ! {
    abort()
}

#[approval]
pub fn approval() -> bool {
    let z = zero();
    let a = one();
    let b = one();
    assert(z + a + b == 2);
    never_returns()
}

#[clear]
pub fn clear() -> bool {
    true
}
