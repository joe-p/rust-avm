#![no_std]

use puya_sdk::{approval, assert, clear, ops};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    assert(!ops::getbit_u64(0, 64));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
