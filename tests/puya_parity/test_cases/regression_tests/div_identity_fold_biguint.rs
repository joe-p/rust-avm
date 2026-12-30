#![no_std]

use puya_sdk::{BigUInt, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn self_div(x: BigUInt) -> BigUInt {
    x / x
}

#[approval]
pub fn approval() -> bool {
    assert(self_div(BigUInt::from_u64(5)) == BigUInt::from_u64(1));
    assert(self_div(BigUInt::zero()) == BigUInt::from_u64(1));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
