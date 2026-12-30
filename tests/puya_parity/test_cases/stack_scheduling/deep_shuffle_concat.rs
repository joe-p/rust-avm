#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let a = tx::app_arg(0);
    let b = tx::app_arg(1);
    let c = tx::app_arg(2);
    let d = tx::app_arg(3);
    let prefix = Bytes::from_slice(b"prefix:");
    log(prefix.concat(a.concat(b)).concat(c.concat(d)));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
