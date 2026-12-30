#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let a = tx::num_app_args();
    let b = tx::app_arg(0);
    let c = Bytes::from_u64(a).concat(b);
    log(c);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
