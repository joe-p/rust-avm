#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn swap_and_concat(mut a: Bytes, mut b: Bytes) -> Bytes {
    if tx::num_app_args() > 2 {
        a = b;
        b = tx::app_arg(2);
    }
    a.concat(b).concat(a)
}

#[approval]
pub fn approval() -> bool {
    log(swap_and_concat(tx::app_arg(0), tx::app_arg(1)));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
