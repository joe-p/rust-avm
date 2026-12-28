#![no_std]

use avm_sdk::arc4::{
    self, Address, BigUFixed, BigUIntN, Bool, UFixed, UInt, UInt8, UInt16, UInt32, UInt64,
    UInt128, UInt256, UInt512,
};
use avm_sdk::{DynamicArray, approval, clear, tx};

#[approval]
pub fn approval() -> u64 {
    avm_sdk::assert(!Bool::new(false).to_bool());
    avm_sdk::assert(Bool::new(true).to_bool());
    avm_sdk::assert(Bool::default() == Bool::new(false));

    avm_sdk::assert(!arc4::String::from_str("").to_bool());
    avm_sdk::assert(arc4::String::from_str(".").to_bool());

    avm_sdk::assert(!Address::default().to_bool());
    avm_sdk::assert(tx::sender().to_bool());

    avm_sdk::assert(!UInt8::zero().to_bool());
    avm_sdk::assert(UInt8::from_u64(1).to_bool());
    avm_sdk::assert(!UInt16::zero().to_bool());
    avm_sdk::assert(UInt16::from_u64(1).to_bool());
    avm_sdk::assert(!UInt32::zero().to_bool());
    avm_sdk::assert(UInt32::from_u64(1).to_bool());
    avm_sdk::assert(!UInt64::zero().to_bool());
    avm_sdk::assert(UInt64::from_u64(1).to_bool());
    avm_sdk::assert(!UInt128::zero().to_bool());
    avm_sdk::assert(UInt128::from_u64(1).to_bool());
    avm_sdk::assert(!UInt256::zero().to_bool());
    avm_sdk::assert(UInt256::from_u64(1).to_bool());
    avm_sdk::assert(!UInt512::zero().to_bool());
    avm_sdk::assert(UInt512::from_u64(1).to_bool());

    avm_sdk::assert(!UInt::<24>::zero().to_bool());
    avm_sdk::assert(UInt::<24>::from_u64(1).to_bool());
    avm_sdk::assert(!BigUIntN::<504>::zero().to_bool());
    avm_sdk::assert(BigUIntN::<504>::from_u64(1).to_bool());

    avm_sdk::assert(!UFixed::<48, 10>::zero().to_bool());
    avm_sdk::assert(avm_sdk::ufixed!("1.0", 48, 10).to_bool());
    avm_sdk::assert(!BigUFixed::<496, 10>::zero().to_bool());
    avm_sdk::assert(avm_sdk::ufixed!("0.01", 496, 10).to_bool());

    let mut arr = DynamicArray::<UInt64>::new();
    avm_sdk::assert(!arr.to_bool());
    arr.append(UInt64::zero());
    avm_sdk::assert(arr.to_bool());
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
