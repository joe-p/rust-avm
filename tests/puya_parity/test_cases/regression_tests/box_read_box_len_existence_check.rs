#![no_std]

use avm_sdk::BoxRef;

#[avm_sdk::contract]
pub struct BoxReadBoxLenExistenceCheck {
    #[state(key = "k")]
    box_: BoxRef,
}

#[avm_sdk::contract]
impl BoxReadBoxLenExistenceCheck {
    #[avm_sdk::method]
    pub fn len_via_value(&self) -> u64 {
        self.box_.length()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
