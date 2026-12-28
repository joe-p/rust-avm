#![no_std]

use avm_sdk::{Address, Bytes, approval, clear, global, tx};

#[approval]
pub fn approval() -> u64 {
    let a = tx::sender();
    let b = Address::from_bytes(global::zero_address().as_bytes());
    let c = avm_sdk::address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");

    avm_sdk::assert(a.len() == 32);
    avm_sdk::assert(a.native() == tx::sender());
    avm_sdk::assert(b.as_bytes() == global::zero_address().as_bytes());
    avm_sdk::assert(a != b);
    avm_sdk::assert(
        c == Address::from_const_bytes(avm_sdk::address_bytes!(
            "VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA"
        )),
    );
    let c_copy = c;
    avm_sdk::assert(c_copy == c);
    let _ = Bytes::empty();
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
