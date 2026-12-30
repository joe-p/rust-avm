#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, assert, clear, global};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let x = BigUInt::from_u64(global::group_size());
    // 2^511 = 0x80 followed by 63 zero bytes (64 bytes total)
    let p511 = BigUInt::from_bytes(Bytes::from_slice(&[0x80]) + Bytes::bzero(63));
    let sum = (x + p511) + p511;
    assert(sum.as_bytes().len() == 65);

    // 2^264 = 0x01 followed by 33 zero bytes (34 bytes total)
    let p264 = BigUInt::from_bytes(Bytes::from_slice(&[0x01]) + Bytes::bzero(33));
    let prod = (x * p264) * p264;
    assert(prod.as_bytes().len() == 67);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
