#![no_std]

use avm_sdk::{approval, assert, clear, ops, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn add_overflow(a: u64, b: u64) -> u64 {
    a + b
}

#[inline(never)]
fn mul_overflow(a: u64, b: u64) -> u64 {
    a * b
}

#[approval]
pub fn approval() -> bool {
    let mode = tx::num_app_args();
    if mode == 0 {
        assert(add_overflow(u64::MAX, 1) == 0);
    } else if mode == 1 {
        assert(mul_overflow(1u64 << 32, 1u64 << 33) == 0);
    } else {
        assert(ops::exp(2, 64) == 0);
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
