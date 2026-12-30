#![no_std]

use puya_sdk::{contract, method};

#[contract]
pub struct RouterOverrideNonNoOpOCA;

#[contract]
impl RouterOverrideNonNoOpOCA {
    pub fn approval_program(&mut self) -> bool {
        self.__puya_abi_router()
    }

    #[method]
    pub fn noop_method(&self) {}

    #[method]
    pub fn another_noop_method(&self, val: u64) -> u64 {
        val
    }

    #[method(allow_actions = ["UpdateApplication"])]
    pub fn update_application(&self) {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
