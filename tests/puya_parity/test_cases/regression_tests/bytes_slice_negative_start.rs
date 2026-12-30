#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let b = tx::sender().as_bytes();
    assert(b.slice_from_end(3, 0) == Bytes::empty());
    assert(b.slice_from_end(3, tx::num_app_args()) == Bytes::empty());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
