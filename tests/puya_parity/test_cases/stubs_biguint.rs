#![no_std]

use avm_sdk::{UInt512, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn compare_biguints(one: UInt512, two: UInt512) {
    assert(one < two);
    assert(one <= two);
    assert(one == one);
    assert(two > one);
    assert(two >= one);
    assert(one != two);
}

#[approval]
pub fn approval() -> bool {
    let one = UInt512::from_u64(1);
    let two = UInt512::from_u64(2);
    compare_biguints(one, two);
    compare_biguints(one, UInt512::from_u64(2));
    compare_biguints(UInt512::from_u64(1), two);

    let cond = if tx::num_app_args() != 0 {
        UInt512::from_slice(&[1])
    } else {
        UInt512::from_slice(&[5])
    };
    assert(cond == UInt512::from_slice(&[5]));
    assert(UInt512::from_u64(9).sqrt() == UInt512::from_u64(10).sqrt());
    true
}

#[clear]
pub fn clear() -> bool {
    assert(UInt512::zero() == UInt512::from_u64(0));
    true
}
