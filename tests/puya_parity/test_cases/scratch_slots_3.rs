#![no_std]

use puya_sdk::contract;

#[contract(scratch_slots = "")]
pub struct MyOtherContract;

#[contract]
impl MyOtherContract {
    pub fn approval_program(&mut self) -> bool {
        true
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
