#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn self_div(x: u64) -> u64 {
    x / x
}

#[approval]
pub fn approval() -> bool {
    assert(self_div(5) == 1);
    assert(self_div(0) == 1);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
