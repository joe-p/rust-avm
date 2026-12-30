#![no_std]

use puya_sdk::{approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let mut a = 75u64;
    let mut c = 77u64;
    let b = a + c;
    a = b + 5;
    c = b + a;
    c
}

#[clear]
pub fn clear() -> u64 {
    1
}
