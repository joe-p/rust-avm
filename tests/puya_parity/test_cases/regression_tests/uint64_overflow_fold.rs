#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
#[allow(arithmetic_overflow)]
pub fn approval() -> bool {
    // Regression: `u64::MAX + 1` must trap on AVM and never fold at compile time.
    let a = u64::MAX;
    let b = 1u64;
    assert(a + b > 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
