#![no_std]

use puya_sdk::arc4;
use puya_sdk::{Bytes, String, approval, assert, clear, tx};

#[approval]
pub fn approval() -> u64 {
    let raw = Bytes::from_str("Hello World!");
    let s = arc4::String::from_native(String::from_bytes_unchecked(raw));
    assert(s.native().as_bytes() == raw);
    assert(s.as_bytes() != raw);
    assert(s.as_bytes().extract_from(2) == raw);

    let mut thing = arc4::String::from_str("Hello");
    thing = thing.concat_str(" ");
    thing += arc4::String::from_str("World");
    assert(thing == String::from_str("Hello World"));
    thing += thing;
    assert(thing == String::from_str("Hello WorldHello World"));

    assert(arc4::String::default().native() == String::empty());
    let cond = if tx::num_app_args() > 0 {
        arc4::String::from_str("yes")
    } else {
        arc4::String::from_str("no")
    };
    assert(cond.to_bool());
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
