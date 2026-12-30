#![no_std]

use puya_sdk::{BigUInt, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let res = BigUInt::from_u64(3) / BigUInt::zero();
    assert(res == BigUInt::from_u64(1));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
