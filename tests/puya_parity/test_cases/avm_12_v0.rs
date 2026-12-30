#![no_std]

use puya_sdk::{assert, contract, method, tx};

#[contract(avm_version = 12)]
pub struct ContractV0;

#[contract]
impl ContractV0 {
    #[method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {
        assert(tx::reject_version() == 1);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
