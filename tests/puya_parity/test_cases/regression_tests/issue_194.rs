#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    assert((1u64 != 0) == (2u64 != 0));
    let two = 2u64;
    match two != 0 {
        true => true,
        false => false,
    }
}

#[clear]
pub fn clear() -> bool {
    true
}
