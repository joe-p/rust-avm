#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, hex};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let a = Bytes::from_slice(hex!("ff00"));
    let b = Bytes::from_slice(hex!("00ff"));
    assert((a + b) == Bytes::from_slice(hex!("ff0000ff")));
    assert((a | b) == Bytes::from_slice(hex!("ffff")));
    assert((a ^ b) == Bytes::from_slice(hex!("ffff")));
    assert((a & b) == Bytes::from_slice(hex!("0000")));

    let mut x = a;
    x |= b;
    assert(x == Bytes::from_slice(hex!("ffff")));
    x &= a;
    assert(x == Bytes::from_slice(hex!("ff00")));
    x ^= b;
    assert(x == Bytes::from_slice(hex!("ffff")));
    x += b;
    assert(x == Bytes::from_slice(hex!("ffff00ff")));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
