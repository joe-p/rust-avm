#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn add_u8(a: u8, b: u8) -> u8 {
    a + b
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    add_u8(20, 22) as u64
}

#[puya_macros::clear]
pub fn clear() {}
