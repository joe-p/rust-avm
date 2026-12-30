#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let n = tx::num_app_args();
    let a = tx::app_arg(0);
    let b = tx::app_arg(1);
    log(Bytes::from_u64(n).concat(a).concat(b));
    if n > 1 {
        log(Bytes::from_u64(n + 1).concat(b).concat(a));
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
