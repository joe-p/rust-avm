#![no_std]

use avm_sdk::arc4::{self, BigUIntN, Byte, UInt64, UInt256};
use avm_sdk::{UInt512 as BigUInt, approval, clear};

fn check_both_uint_n(one: Byte, two: UInt64) {
    avm_sdk::assert(one.eq_num(1u64));
    avm_sdk::assert(arc4::num_eq(1u64, one));
    avm_sdk::assert(one.ne_num(2u64));
    avm_sdk::assert(arc4::num_ne(2u64, one));
    avm_sdk::assert(one.le_num(1u64) && one.le_num(2u64));
    avm_sdk::assert(one.lt_num(2u64) && !one.lt_num(1u64));
    avm_sdk::assert(one.ge_num(1u64) && !one.ge_num(2u64));
    avm_sdk::assert(!one.gt_num(1u64) && arc4::num_gt(2u64, one));

    avm_sdk::assert(one == one);
    avm_sdk::assert(one.lt_num(two));
    avm_sdk::assert(one.le_num(two));
    avm_sdk::assert(two.gt_num(one));
    avm_sdk::assert(two.ge_num(one));
    avm_sdk::assert(one.ne_num(two));

    avm_sdk::assert(one.eq_num(BigUInt::from_u64(1)));
    avm_sdk::assert(one.lt_num(BigUInt::from_u64(2)));
}

fn check_mixed(one: Byte, two: BigUIntN<264>) {
    avm_sdk::assert(one.eq_num(1u64));
    avm_sdk::assert(one.ne_num(two));
    avm_sdk::assert(one.lt_num(two));
    avm_sdk::assert(one.le_num(two));
    avm_sdk::assert(two.gt_num(one));
    avm_sdk::assert(two.ge_num(one));
    avm_sdk::assert(two.eq_num(2u64));
    avm_sdk::assert(two.eq_num(BigUInt::from_u64(2)));
}

fn check_both_big_uint_n(one: UInt256, two: BigUIntN<264>) {
    avm_sdk::assert(one.eq_num(1u64));
    avm_sdk::assert(one.eq_num(BigUInt::from_u64(1)));
    avm_sdk::assert(one.ne_num(two));
    avm_sdk::assert(one.lt_num(two));
    avm_sdk::assert(one.le_num(two));
    avm_sdk::assert(two.gt_num(one));
    avm_sdk::assert(two.ge_num(one));
    avm_sdk::assert(two.eq_num(BigUInt::from_u64(2)));
}

#[approval]
pub fn approval() -> u64 {
    check_both_uint_n(Byte::from_u64(1), UInt64::from_u64(2));
    check_mixed(Byte::from_u64(1), BigUIntN::<264>::from_u64(2));
    check_both_big_uint_n(UInt256::from_u64(1), BigUIntN::<264>::from_u64(2));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
