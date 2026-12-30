#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn dispatch_op(op: u64, x: u64) -> u64 {
    match op {
        0 => x + 1,
        1 => x * 2,
        2 => x + 10,
        3 => x * x,
        _ => 0,
    }
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    dispatch_op(2, 7)
}
