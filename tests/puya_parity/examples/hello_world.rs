#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let name = tx::app_arg(0);
    log(Bytes::from_slice(b"Hello, ") + name);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
