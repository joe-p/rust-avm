#![no_std]

use avm_sdk::{contract, init, tx};

#[contract]
pub struct CustomApproval2;

#[contract]
impl CustomApproval2 {
    #[init]
    pub fn init(&mut self) {
        avm_sdk::assert(tx::application_id() == 0);
    }

    pub fn approval_program(&mut self) -> bool {
        false
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
