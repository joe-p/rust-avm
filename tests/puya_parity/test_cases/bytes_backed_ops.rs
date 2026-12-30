#![no_std]

use puya_sdk::{
    Address, AvmString, Bytes, FixedBytes, BigUInt, approval, assert, clear, crypto, intrinsics,
    ops, packed, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[packed]
#[derive(Copy, Clone)]
pub struct MyStruct {
    pub a: u64,
    pub b: bool,
}

#[approval]
pub fn approval() -> bool {
    let fb = FixedBytes::<4>::from_slice(b"abcd");
    let s = AvmString::from_str("hello");
    let addr = Address::zero();
    let big = BigUInt::from_u64(12345);
    let st = MyStruct { a: 42, b: true };

    // Hashing ops across bytes-backed types
    assert(crypto::sha256(fb.as_bytes()).len() == 32);
    assert(crypto::keccak256(s.as_bytes()).len() == 32);
    assert(crypto::sha512_256(addr.as_bytes()).len() == 32);
    assert(crypto::sha3_256(big.as_bytes()).len() == 32);

    // Byte ops on packed struct / FixedBytes / String
    let st_bytes = puya_sdk::Packable::to_bytes(st);
    assert(st_bytes.len() == 9);
    assert(st_bytes.extract_u64(0) == 42);
    assert(fb.as_bytes().extract_u32(0) != 0);
    assert(fb.as_bytes().extract_u16(0) != 0);
    assert(fb.get_byte(0) == b'a');
    let fb2 = fb.set_byte(0, b'z');
    assert(fb2.get_byte(0) == b'z');
    assert(fb.extract(1, 2) == Bytes::from_slice(b"bc"));
    assert(fb.substring(1, 3) == Bytes::from_slice(b"bc"));
    assert(fb.as_bytes().replace(1, Bytes::from_slice(b"XY")) == Bytes::from_slice(b"aXYd"));

    // Conversions & base64_decode
    assert(Bytes::from_slice(b"SGVsbG8=").base64_decode_std() == Bytes::from_slice(b"Hello"));
    assert(big.as_bytes().as_u64() == 12345);

    // Bitwise ops: bitlen, getbit, setbit
    assert(ops::bitlen_bytes(fb.as_bytes()) > 0);
    let b0 = fb.get_bit(0);
    let fb3 = fb.set_bit(0, !b0);
    assert(fb3.get_bit(0) == !b0);

    // State delete ops using FixedBytes key
    intrinsics::app_global_del(fb.as_bytes());
    intrinsics::app_local_del(tx::sender(), fb.as_bytes());
    let _ = intrinsics::box_del(fb.as_bytes());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
