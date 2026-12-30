#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    assert(!Bytes::from_slice(&[0xff]).get_bit(8));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
