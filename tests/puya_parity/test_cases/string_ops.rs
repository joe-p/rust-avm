#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let sentence = Bytes::from_slice(b"the quick brown fox jumped over the lazy dog");
    assert(sentence.contains(Bytes::from_slice(b"brown fox")));
    assert(!sentence.contains(Bytes::from_slice(b"red fox")));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
