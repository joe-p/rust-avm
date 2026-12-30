#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, assert, clear, hex};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn check_invert(i: u64) {
    assert(!(u64::MAX - i) == i);
}

#[approval]
pub fn approval() -> bool {
    let zero_u64 = 0u64;
    assert(zero_u64 == 0);
    check_invert(1);
    check_invert(2);
    check_invert(150);
    check_invert(u64::MAX);

    let zero_big = BigUInt::zero();
    assert(!zero_big.to_bool());

    let empty = Bytes::empty();
    assert(!empty.to_bool());

    let ff = Bytes::from_slice(hex!("FF"));
    assert(!ff == Bytes::from_slice(hex!("00")));
    let zeros = Bytes::from_slice(hex!("0000"));
    assert(!zeros == Bytes::from_slice(hex!("FFFF")));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
