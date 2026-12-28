#![no_std]

use avm_sdk::arc4::{UInt8, UInt16, UInt32, UInt128};
use avm_sdk::{UInt512 as BigUInt, contract, method, tx};

#[contract]
pub struct UIntOverflow;

#[contract]
impl UIntOverflow {
    #[method]
    pub fn test_uint8(&self) {
        let _ = UInt8::from_u64(tx::num_app_args() + 256);
    }

    #[method]
    pub fn test_uint16(&self) {
        let _ = UInt16::from_u64(tx::num_app_args() + 65536);
    }

    #[method]
    pub fn test_uint32(&self) {
        let _ = UInt32::from_u64(tx::num_app_args() + 4_294_967_296);
    }

    #[method]
    pub fn test_as_uint64(&self) {
        let two_64 = BigUInt::from_slice(avm_sdk::hex!("010000000000000000"));
        let val = UInt128::from_biguint(two_64 + BigUInt::from_u64(tx::num_app_args()));
        let _ = val.as_u64();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
