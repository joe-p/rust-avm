#![no_std]

use puya_sdk::arc4::Address;
use puya_sdk::{approval, assert, clear, tx};

#[approval]
pub fn approval() -> u64 {
    let a = tx::sender();
    let b = Address::from_bytes(tx::sender().as_bytes());
    let c = Address::from_bytes_unchecked(tx::sender().as_bytes());
    assert(a == b);
    assert(b == c);
    assert(
        Address::default()
            == puya_sdk::address!("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ"),
    );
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
