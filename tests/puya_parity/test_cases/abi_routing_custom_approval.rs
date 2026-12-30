#![no_std]

use puya_sdk::{Bytes, assert, contract, init, method, tx};

#[contract]
pub struct CustomApproval;

#[contract]
impl CustomApproval {
    #[init]
    pub fn init(&mut self) {
        assert(tx::application_id() == 0);
    }

    pub fn approval_program(&mut self) -> bool {
        if tx::num_app_args() == 2 && tx::app_arg(1) == Bytes::from_u64(42) {
            puya_sdk::log(Bytes::from_str("🎉🎉🎉"));
        }
        let result = self.__puya_abi_router();
        if !result {
            puya_sdk::log(Bytes::from_str("fallback"));
        }
        result
    }

    #[method]
    pub fn add_one(&self, x: u64) -> u64 {
        x + 1
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
