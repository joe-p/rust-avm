#![no_std]

use avm_sdk::{UInt512, approval, assert, clear, ops, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let a = UInt512::from_u64(10);
    let b = UInt512::from_u64(20);
    assert(a < b);
    assert(a <= b);
    assert(b > a);
    assert(b >= a);
    assert(a != b);
    assert(a == UInt512::from_u64(10));

    // Cross-width comparisons via from_u64
    let u = 15u64;
    assert(a < UInt512::from_u64(u));
    assert(UInt512::from_u64(u) < b);

    // Conditional constructor & bsqrt
    let cond_val = if tx::num_app_args() != 0 {
        UInt512::from_u64(100)
    } else {
        UInt512::from_u64(81)
    };
    let root = ops::bsqrt(cond_val);
    assert(root == UInt512::from_u64(9) || root == UInt512::from_u64(10));
    true
}

#[clear]
pub fn clear() -> bool {
    assert(UInt512::zero() == UInt512::from_u64(0));
    true
}
