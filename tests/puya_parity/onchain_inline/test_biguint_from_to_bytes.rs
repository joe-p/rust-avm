#![no_std]

use puya_sdk::{BigUInt, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let v = BigUInt::from_bytes(tx::app_arg(0));
    let incremented = v + BigUInt::from_u64(1);
    log(incremented.as_bytes());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
