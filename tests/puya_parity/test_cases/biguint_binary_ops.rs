#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, assert, clear, hex};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn bitwise_ops(a: BigUInt, b: BigUInt) {
    let mask = BigUInt::from_bytes_unchecked(Bytes::bzero(16) + !Bytes::bzero(16));
    let x = a ^ b;
    let y = (a | b) & mask;
    assert((x & y) == x);
}

#[approval]
pub fn approval() -> bool {
    // 58446744073709552000 = 0x032b1c2c_753a6c00_0000... (exact hex)
    // 18446744073709552000 = 0x01_0000000000000180
    let a = BigUInt::from_slice(hex!("032b00000000000000"));
    let b = BigUInt::from_slice(hex!("010000000000000180"));
    let sum = a + b;
    let diff = sum - b;
    assert(diff == a);
    let prod = a * b;
    assert(prod / b == a);
    assert(prod % b == BigUInt::zero());

    assert(b < a);
    assert(b <= a);
    assert(a > b);
    assert(a >= b);
    assert(a != b);
    assert(a == a);

    let or_val = a | b;
    let and_val = a & b;
    let xor_val = a ^ b;
    assert((and_val | xor_val) == or_val);
    bitwise_ops(a, b);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
