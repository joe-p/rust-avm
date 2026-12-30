#![no_std]

use puya_sdk::{approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn one_hundred(c: u64) -> u64 {
    let mut a = 25u64;
    let mut b = 2u64;
    if a < c {
        b = 1;
        a = 100;
    }
    b *= b;
    a * b
}

#[approval]
pub fn approval() -> u64 {
    let mut a = 1u64 + 2;
    let mut b = 4u64 * 5;

    let mut i = 0u64;
    while i < 5 {
        b = b + a;
        a = a + i;
        i += 1;
    }
    a + b
}

#[clear]
pub fn clear() -> u64 {
    one_hundred(40)
}
