#![no_std]

use puya_sdk::{BigUInt, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let b = false;
    let u = 3u64;
    let big = BigUInt::from_u64(5);

    // bool -> u64 -> BigUInt upcasts across multiplication matrix
    assert((b as u64) * 2 == 0);
    assert((b as u64) * u == 0);
    assert(BigUInt::from_bool(b) * big == BigUInt::zero());
    assert(2u64 * u == 6);
    assert(BigUInt::from_u64(2) * big == BigUInt::from_u64(10));
    assert(BigUInt::from_u64(u) * big == BigUInt::from_u64(15));
    assert(big * BigUInt::from_u64(u) == BigUInt::from_u64(15));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
