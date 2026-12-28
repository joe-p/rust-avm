#![no_std]

use avm_sdk::arc4::{Address, UInt8};
use avm_sdk::{Bytes, String, UInt512 as BigUInt, contract, method};

#[contract]
pub struct TestContract;

#[contract]
impl TestContract {
    #[method(allow_actions = ["NoOp"], create = "require")]
    #[allow(clippy::type_complexity)]
    pub fn create(
        &self,
        bool_param: bool,
        uint64_param: u64,
        bytes_param: Bytes,
        biguint_param: BigUInt,
        string_param: String,
        tuple_param: (bool, u64, Bytes, BigUInt, String),
    ) -> (bool, u64, Bytes, BigUInt, String) {
        avm_sdk::assert(
            (
                bool_param,
                uint64_param,
                bytes_param,
                biguint_param,
                string_param,
            ) == tuple_param,
        );
        tuple_param
    }

    #[method]
    pub fn tuple_of_arc4(&self, args: (UInt8, Address)) -> (UInt8, Address) {
        avm_sdk::assert(args.0.len() == 1);
        avm_sdk::assert(args.1.len() == 32);
        args
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
