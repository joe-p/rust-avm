#![no_std]

use avm_sdk::{Bytes, DynamicBytes, approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let mut t = (1u64, DynamicBytes::from_slice(b"abc"));
    avm_sdk::assert(t.1.payload() == Bytes::from_slice(b"abc"));
    t.1.extend(DynamicBytes::from_slice(b"def"));
    avm_sdk::assert(t.1.payload() == Bytes::from_slice(b"abcdef"));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}
