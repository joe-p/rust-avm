#![no_std]

use avm_sdk::arc4::Address;
use avm_sdk::{approval, clear, tx};

#[approval]
pub fn approval() -> u64 {
    let a = tx::sender();
    let b = Address::from_bytes(tx::sender().as_bytes());
    let c = Address::from_bytes_unchecked(tx::sender().as_bytes());
    avm_sdk::assert(a == b);
    avm_sdk::assert(b == c);
    avm_sdk::assert(
        Address::default()
            == avm_sdk::address!("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ"),
    );
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
