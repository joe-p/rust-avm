#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn exclaim(mut value: Bytes) -> Bytes {
    value += Bytes::from_slice(b"!");
    value
}

#[approval]
pub fn approval() -> bool {
    assert(tx::num_app_args() == 1);
    let out = exclaim(tx::app_arg(0));
    log(out);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
