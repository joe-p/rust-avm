#![no_std]

use puya_sdk::{Bytes, approval, assert, base32, base64, clear, hex, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn one_to_seven() -> Bytes {
    log(Bytes::from_slice(b"one_to_seven called"));
    Bytes::from_slice(b"1234567")
}

fn check_slicing_with_uint64(abc: Bytes) {
    let one = 1u64;
    let ten = 10u64;
    assert(abc.slice_clamped(one, abc.len()) == Bytes::from_slice(b"bc"));
    assert(abc.slice_clamped(one, one) == Bytes::empty());
    assert(abc.slice_clamped(0, one) == Bytes::from_slice(b"a"));
    let s = one_to_seven();
    assert(s.slice_clamped(one, s.len() - 1) == Bytes::from_slice(b"23456"));
    assert(abc.slice_clamped(0, ten) == Bytes::from_slice(b"abc"));
}

fn check_end_before_start_slicing(abc: Bytes) {
    assert(abc.slice_clamped(10, 1) == Bytes::empty());
    assert(abc.slice_both_from_end(10, 12) == Bytes::empty());
    let one = 1u64;
    let ten = 10u64;
    assert(abc.slice_clamped(ten, one) == Bytes::empty());
}

#[approval]
pub fn approval() -> u64 {
    let base_64 = Bytes::from_slice(base64!("QmFzZSA2NCBlbmNvZGVk"));
    assert(base_64 == Bytes::from_slice(b"Base 64 encoded"));
    let base_32 = Bytes::from_slice(base32!("IJQXGZJAGMZCAZLOMNXWIZLE"));
    assert(base_32 == Bytes::from_slice(b"Base 32 encoded"));
    let base_16 = Bytes::from_slice(hex!("4261736520313620656E636F646564"));
    assert(base_16 == Bytes::from_slice(b"Base 16 encoded"));

    let empty = Bytes::empty();
    assert(base_64.to_bool());
    assert(!empty.to_bool());

    assert(Bytes::from_slice(b"a") + Bytes::from_slice(b"b") == Bytes::from_slice(b"ab"));

    let mut c = Bytes::from_slice(b"c");
    c += Bytes::from_slice(b"d");
    assert(c == Bytes::from_slice(b"cd"));

    let abc = Bytes::from_slice(b"abc");
    assert(abc.extract(0, 1) == Bytes::from_slice(b"a"));
    assert(abc.slice_clamped(1, 3) == Bytes::from_slice(b"bc"));
    assert(abc.slice_clamped(1, 1) == Bytes::empty());
    assert(abc.slice_clamped(0, 1) == Bytes::from_slice(b"a"));
    assert(abc.slice_clamped(0, 2) == Bytes::from_slice(b"ab"));
    assert(abc.slice_from_end(2, 3) == Bytes::from_slice(b"bc"));
    assert(abc.slice_both_from_end(2, 1) == Bytes::from_slice(b"b"));
    assert(Bytes::from_slice(b"1234567").slice_clamped(1, 6) == Bytes::from_slice(b"23456"));
    assert(abc.slice_from_end(10, 10) == Bytes::from_slice(b"abc"));

    let a = Bytes::from_slice(hex!("00"));
    let b = Bytes::from_slice(hex!("0F"));
    let c2 = Bytes::from_slice(hex!("F0"));
    let d = Bytes::from_slice(hex!("FF"));

    assert((a & b) == a);
    assert((b | c2) == d);
    assert((b ^ d) == c2);

    let mut y = a;
    y &= d;
    assert(y == a);
    y |= d;
    assert(y == d);
    y ^= c2;
    assert(y == b);

    check_slicing_with_uint64(abc);
    check_end_before_start_slicing(abc);

    let cond = if tx::num_app_args() != 0 {
        Bytes::from_slice(b"args")
    } else {
        Bytes::from_slice(b"no args")
    };
    assert(cond == Bytes::from_slice(b"no args"));
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
