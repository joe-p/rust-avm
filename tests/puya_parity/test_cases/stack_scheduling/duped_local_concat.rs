#![no_std]

use puya_sdk::{approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let x = tx::app_arg(0);
    let y = tx::app_arg(1);
    log(x.concat(y).concat(x).concat(y));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
