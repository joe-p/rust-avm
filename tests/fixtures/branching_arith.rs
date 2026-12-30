#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn max_or_sum(a: u64, b: u64) -> u64 {
    if a > b {
        a - b
    } else {
        a + b
    }
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    max_or_sum(12, 30)
}
