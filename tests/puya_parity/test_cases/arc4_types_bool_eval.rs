#![no_std]

use puya_sdk::arc4::{
    self, Address, BigUFixed, BigUIntN, Bool, UFixed, UInt, UInt8, UInt16, UInt32, UInt64,
    UInt128, UInt256, UInt512,
};
use puya_sdk::{DynamicArray, approval, assert, clear, tx};

#[approval]
pub fn approval() -> u64 {
    assert(!Bool::new(false).to_bool());
    assert(Bool::new(true).to_bool());
    assert(Bool::default() == Bool::new(false));

    assert(!arc4::String::from_str("").to_bool());
    assert(arc4::String::from_str(".").to_bool());

    assert(!Address::default().to_bool());
    assert(tx::sender().to_bool());

    assert(!UInt8::zero().to_bool());
    assert(UInt8::from_u64(1).to_bool());
    assert(!UInt16::zero().to_bool());
    assert(UInt16::from_u64(1).to_bool());
    assert(!UInt32::zero().to_bool());
    assert(UInt32::from_u64(1).to_bool());
    assert(!UInt64::zero().to_bool());
    assert(UInt64::from_u64(1).to_bool());
    assert(!UInt128::zero().to_bool());
    assert(UInt128::from_u64(1).to_bool());
    assert(!UInt256::zero().to_bool());
    assert(UInt256::from_u64(1).to_bool());
    assert(!UInt512::zero().to_bool());
    assert(UInt512::from_u64(1).to_bool());

    assert(!UInt::<24>::zero().to_bool());
    assert(UInt::<24>::from_u64(1).to_bool());
    assert(!BigUIntN::<504>::zero().to_bool());
    assert(BigUIntN::<504>::from_u64(1).to_bool());

    assert(!UFixed::<48, 10>::zero().to_bool());
    assert(puya_sdk::ufixed!("1.0", 48, 10).to_bool());
    assert(!BigUFixed::<496, 10>::zero().to_bool());
    assert(puya_sdk::ufixed!("0.01", 496, 10).to_bool());

    let mut arr = DynamicArray::<UInt64>::new();
    assert(!arr.to_bool());
    arr.append(UInt64::zero());
    assert(arr.to_bool());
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
