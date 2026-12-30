#![no_std]

use puya_sdk::{AvmString, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    assert(!AvmString::empty().to_bool());
    let mut s = AvmString::from_str("hello");
    assert(s.to_bool());
    s += AvmString::from_str(" world");
    assert(s == AvmString::from_str("hello world"));
    assert(s != AvmString::from_str("goodbye"));
    assert(s.contains(AvmString::from_str("lo wo")));
    assert(!s.contains(AvmString::from_str("xyz")));
    assert(s.starts_with(AvmString::from_str("hello")));
    assert(s.ends_with(AvmString::from_str("world")));

    // Join helper pattern
    let sep = AvmString::from_str(",");
    let joined = AvmString::from_str("a") + sep + AvmString::from_str("b") + sep + AvmString::from_str("c");
    assert(joined == AvmString::from_str("a,b,c"));

    let cond = if tx::num_app_args() != 0 {
        AvmString::from_str("yes")
    } else {
        AvmString::from_str("no")
    };
    assert(cond.to_bool());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
