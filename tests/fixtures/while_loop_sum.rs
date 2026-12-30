#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn sum_to(n: u64) -> u64 {
    let mut acc = 0u64;
    let mut i = 1u64;
    while i <= n {
        acc += i;
        i += 1;
    }
    acc
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    sum_to(10)
}
