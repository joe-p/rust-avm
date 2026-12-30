#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[approval]
pub fn approval() -> u64 {
    assert(
        Bytes::from_slice(&[0xab; 260]).extract(256, 3) == Bytes::from_slice(&[0xab, 0xab, 0xab]),
    );
    assert(Bytes::from_slice(&[0xcd; 300]).extract(0, 300) == Bytes::from_slice(&[0xcd; 300]));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
