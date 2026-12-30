#![no_std]

use puya_sdk::{approval, assert, clear, intrinsics};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    // Regression: `shl(1, 64)` traps on AVM (shift > 63) and must not fold.
    assert(intrinsics::shl(1, 64) == 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
