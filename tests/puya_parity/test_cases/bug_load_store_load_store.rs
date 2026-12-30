#![no_std]

use puya_sdk::{approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(never)]
fn get_bool() -> bool {
    true
}

#[approval]
pub fn approval() -> u64 {
    let mut val = 0u64;
    let mut idx = 0u64;
    while idx < 2 {
        if get_bool() {
            // pass
        } else if get_bool() {
            if !get_bool() {
                val += 123;
            }
        }
        idx += 1;
    }
    val
}

#[clear]
pub fn clear() -> bool {
    true
}
