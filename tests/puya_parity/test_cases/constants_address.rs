#![no_std]

use puya_sdk::{Address, address, approval, assert, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let mut some_address = Address::zero();
    assert(some_address == Address::zero());
    some_address = address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");
    assert(some_address != Address::zero());
    some_address = Address::from_bytes_unchecked(some_address.as_bytes());
    some_address = Address::from_bytes(some_address.as_bytes());

    let sender = tx::sender();
    log(sender.as_bytes());
    let is_some_address = tx::sender() == some_address;
    !is_some_address
}

#[clear]
pub fn clear() -> bool {
    true
}
