#![no_std]

use puya_sdk::{Address, Bytes, approval, assert, clear, global, tx};

#[approval]
pub fn approval() -> u64 {
    let a = tx::sender();
    let b = Address::from_bytes(global::zero_address().as_bytes());
    let c = puya_sdk::address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");

    assert(a.len() == 32);
    assert(a.native() == tx::sender());
    assert(b.as_bytes() == global::zero_address().as_bytes());
    assert(a != b);
    assert(
        c == Address::from_const_bytes(puya_sdk::address_bytes!(
            "VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA"
        )),
    );
    let c_copy = c;
    assert(c_copy == c);
    let _ = Bytes::empty();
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
