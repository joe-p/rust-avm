#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn checked_half(x: u64) -> u64 {
    if x == 0 {
        panic!("expected non-zero input, got {}", x);
    }
    assert!(x % 2 == 0, "expected even input: {}", x);
    x / 2
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    checked_half(42)
}
