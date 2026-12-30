#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn chain(mut a: Bytes, b: Bytes) -> Bytes {
    a = a.concat(b);
    b.concat(a)
}

#[approval]
pub fn approval() -> bool {
    log(chain(tx::app_arg(0), tx::app_arg(1)));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
