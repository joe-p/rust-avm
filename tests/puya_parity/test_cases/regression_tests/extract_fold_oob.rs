#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    // Regression: OOB `extract(0, 5)` on a 1-byte slice must trap at runtime, not fold.
    assert(Bytes::from_slice(&[0xab]).extract(0, 5) == Bytes::from_slice(&[0xab]));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
