#![no_std]

use puya_sdk::{approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn silly() -> bool {
    let _ = true;
    true
}

#[approval]
pub fn approval() -> bool {
    let _ = true;
    let _ = silly();
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
