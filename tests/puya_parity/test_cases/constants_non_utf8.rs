#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// Non-UTF-8 raw byte constant (ISO-8859-7 OMEGA = 0xd9).
pub const OMEGA: &[u8] = b"\xd9";

#[approval]
pub fn approval() -> bool {
    let b = Bytes::from_slice(OMEGA);
    assert(b.len() == 1);
    assert(b.get_byte(0) == 0xd9);
    log(b);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
