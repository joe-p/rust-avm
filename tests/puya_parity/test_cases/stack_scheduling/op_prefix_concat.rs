#![no_std]

use avm_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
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
