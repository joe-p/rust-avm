#![no_std]

use puya_sdk::{
    Bytes, FixedBytes, LocalState, approval, assert, base32, base64, clear, crypto, hex, intrinsics,
    size_of, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn hash_fixed(b: FixedBytes<4>) -> FixedBytes<32> {
    FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(b.as_bytes()))
}

#[approval]
pub fn approval() -> bool {
    let local = LocalState::<FixedBytes<4>>::new(b"fb_local");
    let box_key = Bytes::from_slice(b"fb_box");

    if tx::num_app_args() > 0 {
        let cmd = tx::app_arg(0);
        if cmd == Bytes::from_slice(b"local") {
            let val = FixedBytes::<4>::from_bytes(tx::app_arg(1));
            local.set(tx::sender(), val);
            assert(local.get(tx::sender()) == val);
            return true;
        }
        if cmd == Bytes::from_slice(b"box") {
            let val = FixedBytes::<5>::from_bytes(tx::app_arg(1));
            intrinsics::box_put(box_key, val.as_bytes());
            let (raw, exists) = intrinsics::box_get(box_key);
            assert(exists);
            assert(FixedBytes::<5>::from_bytes(raw) == val);
            return true;
        }
        if cmd == Bytes::from_slice(b"validate") {
            let unchecked = FixedBytes::<4>::from_bytes_unchecked(tx::app_arg(1));
            unchecked.validate();
            return true;
        }
    }

    // Constructors: hex, base32, base64, zero, slice
    let a = FixedBytes::<4>::from_const_bytes(hex!("01020304"));
    let b = FixedBytes::<4>::from_const_bytes(hex!("f0e0d0c0"));
    let z = FixedBytes::<4>::zero();
    let z0 = FixedBytes::<0>::zero();
    assert(a.len() == 4 && z.as_bytes().len() == 4 && z0.len() == 0);
    assert(size_of::<FixedBytes<4>>() == 4);

    let b64 = FixedBytes::<5>::from_const_bytes(base64!("SGVsbG8="));
    let b32 = FixedBytes::<6>::from_const_bytes(base32!("MZXW6YTBOI======"));
    assert(b64.as_bytes() == Bytes::from_slice(b"Hello"));
    assert(b32.as_bytes() == Bytes::from_slice(b"foobar"));

    // Bitwise ops & augmented assignment
    let mut m = a;
    m |= b;
    assert(m == FixedBytes::<4>::from_const_bytes(hex!("f1e2d3c4")));
    m &= a;
    assert(m == a);
    m ^= b;
    assert(m == FixedBytes::<4>::from_const_bytes(hex!("f1e2d3c4")));
    assert(!FixedBytes::<2>::from_const_bytes(hex!("00ff")) == FixedBytes::<2>::from_const_bytes(hex!("ff00")));

    // Concat, indexing, slicing, substring containment, subroutine pass/return
    assert(a.concat(b) == Bytes::from_slice(hex!("01020304f0e0d0c0")));
    assert(a.get_byte(0) == 1 && a.get_byte(3) == 4);
    assert(a.extract(1, 2) == Bytes::from_slice(hex!("0203")));
    assert(a.as_bytes().slice_from_end(2, 4) == Bytes::from_slice(hex!("0304")));
    assert(a.as_bytes().slice_both_from_end(3, 1) == Bytes::from_slice(hex!("0203")));
    assert(b64.contains(Bytes::from_slice(b"ell")));
    assert(!b64.contains(Bytes::from_slice(b"xyz")));

    let digest = hash_fixed(a);
    assert(digest.len() == 32);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
