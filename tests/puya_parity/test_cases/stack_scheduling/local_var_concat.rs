#![no_std]

use puya_sdk::{approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let x = tx::app_arg(0);
    let a = tx::app_arg(1);
    let b = tx::app_arg(2);
    log(x.concat(a.concat(b)));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
