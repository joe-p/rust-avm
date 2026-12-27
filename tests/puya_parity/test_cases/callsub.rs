#![no_std]

use avm_sdk::{approval, clear, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn echo(a: u64, b: u64) {
    log_val(a);
    log_val(b);
}

#[approval]
pub fn approval() -> u64 {
    log_val(42u64);
    echo(1, 2);
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
