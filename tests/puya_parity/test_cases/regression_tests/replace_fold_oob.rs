#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let res = Bytes::empty().replace(0, Bytes::from_slice(b"abc"));
    assert(res == Bytes::from_slice(b"abc"));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
