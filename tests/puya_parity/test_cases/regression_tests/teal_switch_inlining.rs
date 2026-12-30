#![no_std]

use puya_sdk::{approval, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    match tx::num_app_args() {
        0 => true,
        1 => false,
        _ => true,
    }
}

#[clear]
pub fn clear() -> bool {
    true
}
