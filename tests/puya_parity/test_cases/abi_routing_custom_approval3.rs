#![no_std]

use puya_sdk::{contract, method};

#[contract]
pub struct CustomApproval3;

#[contract]
impl CustomApproval3 {
    pub fn approval_program(&mut self) -> bool {
        false
    }

    #[method]
    pub fn unused(&self) {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
