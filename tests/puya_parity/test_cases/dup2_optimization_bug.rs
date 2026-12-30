#![no_std]

use puya_sdk::{approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let a = tx::app_arg(0);
    let b = tx::app_arg(1);

    assert(a.concat(b).len() > 0);
    b.concat(a).len() > 0
}

#[clear]
pub fn clear() -> bool {
    true
}
