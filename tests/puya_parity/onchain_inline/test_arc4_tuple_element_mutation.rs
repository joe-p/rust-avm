#![no_std]

use puya_sdk::arc4::{DynamicBytes, UInt64};
use puya_sdk::{Bytes, approval, assert, clear};

#[approval]
pub fn approval() -> u64 {
    let mut t = (UInt64::from_u64(1), DynamicBytes::from_slice(b"abc"));
    assert(t.1.as_bytes().extract_from(2) == Bytes::from_str("abc"));
    t.1.extend(DynamicBytes::from_slice(b"def"));
    assert(t.1.as_bytes().extract_from(2) == Bytes::from_str("abcdef"));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
