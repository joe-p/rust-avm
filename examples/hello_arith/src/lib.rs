//! Phase 1 "Hello World" contract: a single `u64` arithmetic approval program.
#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn compute(a: u64, b: u64) -> u64 {
    (a + b) * 2 - 42
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    compute(10, 32)
}
