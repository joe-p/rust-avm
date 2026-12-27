#![no_std]

use avm_sdk::{Bytes, approval, assert, base32, base64, clear, hex, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn one_to_seven() -> Bytes {
    log(Bytes::from_slice(b"eval"));
    Bytes::from_slice(b"1234567")
}

#[approval]
pub fn approval() -> u64 {
    let b64 = Bytes::from_slice(base64!("SGVsbG8="));
    let b32 = Bytes::from_slice(base32!("MZXW6YTBOI======"));
    let b16 = Bytes::from_slice(hex!("deadbeef"));
    assert(b64.to_bool() && b32.to_bool() && b16.to_bool());
    assert(!Bytes::empty().to_bool());

    let mut x = b64 + b32;
    x += b16;
    assert(x.get_byte(0) == b'H');

    // Clamped & negative-index slicing (single evaluation of side-effecting source)
    let s = one_to_seven();
    assert(s.slice_from_end(10, 10) == Bytes::from_slice(b"1234567"));
    assert(s.slice_clamped(10, 1) == Bytes::empty());
    assert(s.slice_both_from_end(10, 12) == Bytes::empty());
    let ten = 10u64;
    let one = 1u64;
    assert(s.slice_clamped(ten, one) == Bytes::empty());

    // Bitwise ops & augmented assignments
    let mut m = Bytes::from_slice(hex!("ff00"));
    let n = Bytes::from_slice(hex!("0f0f"));
    assert((m & n) == Bytes::from_slice(hex!("0f00")));
    assert((m | n) == Bytes::from_slice(hex!("ff0f")));
    assert((m ^ n) == Bytes::from_slice(hex!("f00f")));
    m &= n;
    m |= n;
    m ^= n;
    assert(m == Bytes::from_slice(hex!("0000")));

    let cond = if tx::num_app_args() != 0 { b64 } else { b32 };
    assert(cond.to_bool());
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
