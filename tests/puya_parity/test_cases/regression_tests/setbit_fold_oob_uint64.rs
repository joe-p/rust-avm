#![no_std]

use puya_sdk::{approval, assert, clear, ops};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    assert(ops::setbit_u64(0, 64, true) == 0);
    assert(ops::setbit_u64(42, 64, false) == 42);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
