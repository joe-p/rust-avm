#![no_std]

use puya_sdk::{assert, contract, init, tx};

#[contract]
pub struct CustomApproval2;

#[contract]
impl CustomApproval2 {
    #[init]
    pub fn init(&mut self) {
        assert(tx::application_id() == 0);
    }

    pub fn approval_program(&mut self) -> bool {
        false
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
