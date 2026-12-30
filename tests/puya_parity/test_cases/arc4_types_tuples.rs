#![no_std]

use puya_sdk::arc4::{self, Bool, Byte, DynamicBytes, UInt8};
use puya_sdk::{Bytes, approval, assert, clear};

type TestTuple = (UInt8, UInt8, arc4::String, arc4::String, UInt8);
type TestBooleanPacking = (
    UInt8,
    Bool,
    Bool,
    Bool,
    Bool,
    Bool,
    Bool,
    Bool,
    Bool,
    Bool,
    UInt8,
);

#[approval]
pub fn approval() -> u64 {
    let t: TestTuple = (
        UInt8::from_u64(1),
        UInt8::from_u64(2),
        arc4::String::from_str("hello"),
        arc4::String::from_str("world"),
        UInt8::from_u64(255),
    );
    let expected_hex = Bytes::from_slice(puya_sdk::hex!("01020007000eff000568656c6c6f0005776f726c64"));
    let encoded = arc4::encode(t);
    assert(encoded == expected_hex);
    let decoded: TestTuple = arc4::decode(encoded);
    assert(decoded == t);

    let packed_bools: TestBooleanPacking = (
        UInt8::from_u64(4),
        Bool::new(true),
        Bool::new(false),
        Bool::new(true),
        Bool::new(true),
        Bool::new(true),
        Bool::new(true),
        Bool::new(false),
        Bool::new(true),
        Bool::new(true),
        UInt8::from_u64(16),
    );
    let packed_enc = arc4::encode(packed_bools);
    assert(packed_enc == Bytes::from_slice(puya_sdk::hex!("04bd8010")));
    let unpacked: TestBooleanPacking = arc4::decode(packed_enc);
    assert(unpacked.0 == UInt8::from_u64(4));
    assert(unpacked.10 == UInt8::from_u64(16));
    assert(unpacked.9 == true);
    assert(unpacked == packed_bools);

    let mut tup = (UInt8::default(), DynamicBytes::empty());
    tup.1.append(Byte::default());
    let tup2 = tup;
    tup.1.set(0, Byte::from_u64(1));
    assert(tup.1 != tup2.1);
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
