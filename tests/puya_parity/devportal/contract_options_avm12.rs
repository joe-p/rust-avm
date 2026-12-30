#![no_std]

use puya_sdk::{contract, method, tx};

#[contract(avm_version = 12)]
pub struct ContractWithAvmVersion;

#[contract]
impl ContractWithAvmVersion {
    #[method]
    pub fn caller_pin(&self) -> u64 {
        tx::reject_version()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
