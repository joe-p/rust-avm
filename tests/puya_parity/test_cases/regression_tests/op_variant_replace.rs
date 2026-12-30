#![no_std]

use puya_sdk::{Bytes, approval, assert, clear};

#[approval]
pub fn approval() -> u64 {
    let base = Bytes::from_slice(&[0x01; 259]);
    let expected = Bytes::from_slice(&[0x01; 256]).concat(Bytes::from_str("abc"));
    assert(base.replace(256, Bytes::from_str("abc")) == expected);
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
