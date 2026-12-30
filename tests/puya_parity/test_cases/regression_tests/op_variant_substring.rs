#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[approval]
pub fn approval() -> u64 {
    assert(Bytes::from_slice(&[0xab; 300]).substring(0, 300) == Bytes::from_slice(&[0xab; 300]));
    assert(
        Bytes::from_slice(&[0xcd; 260]).substring(256, 259)
            == Bytes::from_slice(&[0xcd, 0xcd, 0xcd]),
    );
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
