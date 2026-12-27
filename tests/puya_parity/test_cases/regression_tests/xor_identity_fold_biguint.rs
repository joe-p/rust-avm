#![no_std]

use avm_sdk::{Bytes, UInt512, approval, assert, clear, hex};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn self_xor(x: UInt512) -> UInt512 {
    x ^ x
}

#[approval]
pub fn approval() -> bool {
    let x = UInt512::from_slice(hex!("ffffffff"));
    let result = self_xor(x);
    assert(result.as_bytes() == Bytes::bzero(x.as_bytes().len()));
    assert(result.as_bytes().len() == x.as_bytes().len());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
