#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, assert, clear, hex};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn self_xor(x: BigUInt) -> BigUInt {
    x ^ x
}

#[approval]
pub fn approval() -> bool {
    let x = BigUInt::from_slice(hex!("ffffffff"));
    let result = self_xor(x);
    assert(result.as_bytes() == Bytes::bzero(x.as_bytes().len()));
    assert(result.as_bytes().len() == x.as_bytes().len());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
