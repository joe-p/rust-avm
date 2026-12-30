#![no_std]

use puya_sdk::{assert, contract, method, tx};

#[contract(avm_version = 12)]
pub struct ContractV1;

#[contract]
impl ContractV1 {
    #[method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {
        assert(tx::reject_version() == 2);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
