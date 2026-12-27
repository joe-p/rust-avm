#![no_std]

use avm_sdk::{Bytes, UInt512, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    // 2^512 - 1 = 64 bytes of 0xff
    let max512 = UInt512::from_bytes(!Bytes::bzero(64));
    let big = max512 + UInt512::from_u64(1);
    let bigger = big + UInt512::from_u64(1);
    assert(bigger.as_bytes().len() != 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
