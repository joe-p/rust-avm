#![no_std]

use avm_sdk::{
    AvmString, Bytes, OnCompletion, TxnType, approval, assert, clear, global, log, ops,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn log_and_return(msg: Bytes, val: bool) -> bool {
    log(msg);
    val
}

#[approval]
pub fn approval() -> bool {
    // Truth tables + short-circuit verification via log side effects.
    assert(log_and_return(Bytes::from_slice(b"a"), true) || log_and_return(Bytes::from_slice(b"b"), false));
    assert(!(log_and_return(Bytes::from_slice(b"c"), false) && log_and_return(Bytes::from_slice(b"d"), true)));
    assert(log_and_return(Bytes::from_slice(b"e"), false) || log_and_return(Bytes::from_slice(b"f"), true));
    assert(log_and_return(Bytes::from_slice(b"g"), true) && log_and_return(Bytes::from_slice(b"h"), true));

    // Truthy/falsy coercions across primitives & enums.
    let oc = OnCompletion::OptIn as u64;
    let tt = TxnType::ApplicationCall as u64;
    assert(oc != 0 && tt != 0);

    let s = AvmString::from_str("hello world");
    assert(s.starts_with(AvmString::from_str("hello")));
    assert(s.contains(AvmString::from_str("world")));

    let b = Bytes::from_slice(b"abc");
    assert(b.get_byte(1) == b'b');
    assert(b.substring(0, 2) == Bytes::from_slice(b"ab"));
    assert(ops::bitlen_u64(8) == 4);
    assert(ops::bitlen_bytes(Bytes::from_slice(&[0x0f])) == 4);

    // Comparisons with bools and global round.
    let t_u64 = true as u64;
    let f_u64 = false as u64;
    assert(t_u64 == 1 && f_u64 == 0 && f_u64 <= t_u64 && t_u64 >= f_u64);
    let r = global::round();
    assert((r != 0) || (r == 0));
    true
}

#[clear]
pub fn clear() -> bool {
    assert(!false);
    true
}
