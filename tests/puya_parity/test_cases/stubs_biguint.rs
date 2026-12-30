#![no_std]

use puya_sdk::{BigUInt, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn compare_biguints(one: BigUInt, two: BigUInt) {
    assert(one < two);
    assert(one <= two);
    assert(one == one);
    assert(two > one);
    assert(two >= one);
    assert(one != two);
}

#[approval]
pub fn approval() -> bool {
    let one = BigUInt::from_u64(1);
    let two = BigUInt::from_u64(2);
    compare_biguints(one, two);
    compare_biguints(one, BigUInt::from_u64(2));
    compare_biguints(BigUInt::from_u64(1), two);

    let cond = if tx::num_app_args() != 0 {
        BigUInt::from_slice(&[1])
    } else {
        BigUInt::from_slice(&[5])
    };
    assert(cond == BigUInt::from_slice(&[5]));
    assert(BigUInt::from_u64(9).sqrt() == BigUInt::from_u64(10).sqrt());
    true
}

#[clear]
pub fn clear() -> bool {
    assert(BigUInt::zero() == BigUInt::from_u64(0));
    true
}
