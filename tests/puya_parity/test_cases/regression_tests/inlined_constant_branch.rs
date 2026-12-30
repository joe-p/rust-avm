#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn check(f: bool) -> u64 {
    if f && f {
        return 1;
    }
    0
}

#[approval]
pub fn approval() -> bool {
    assert(check(false) == 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
