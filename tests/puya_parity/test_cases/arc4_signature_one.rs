#![no_std]

use avm_sdk::{Bytes, contract, method};

#[contract]
pub struct ContractOne;

#[contract]
impl ContractOne {
    #[method]
    pub fn test(&self) {
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!("renamed_some_method()void"))
                == Bytes::from_slice(avm_sdk::selector!("renamed_some_method()void")),
        );
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!(
                "test_tuple((uint64,ufixed64x10,asset[3],uint32[],bool,address,byte[16]))(uint64,ufixed64x10,uint64[3],uint32[],bool,address,byte[16])"
            )) == Bytes::from_slice(avm_sdk::selector!(
                "test_tuple((uint64,ufixed64x10,asset[3],uint32[],bool,address,byte[16]))(uint64,ufixed64x10,uint64[3],uint32[],bool,address,byte[16])"
            )),
        );
    }

    #[method]
    pub fn some_method(&self) -> u64 {
        123
    }

    #[method]
    pub fn test_reference_types(&self) {
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!(
                "reference_types_index(pay,asset,account,application,appl)void"
            )) == Bytes::from_slice(avm_sdk::selector!(
                "reference_types_index(pay,asset,account,application,appl)void"
            )),
        );
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!(
                "reference_types_value(pay,uint64,address,uint64,appl)void"
            )) == Bytes::from_slice(avm_sdk::selector!(
                "reference_types_value(pay,uint64,address,uint64,appl)void"
            )),
        );
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
