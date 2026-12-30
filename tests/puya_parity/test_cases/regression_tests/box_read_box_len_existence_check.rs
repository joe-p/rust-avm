#![no_std]

use puya_sdk::BoxRef;

#[puya_sdk::contract]
pub struct BoxReadBoxLenExistenceCheck {
    #[state(key = "k")]
    box_: BoxRef,
}

#[puya_sdk::contract]
impl BoxReadBoxLenExistenceCheck {
    #[puya_sdk::method]
    pub fn len_via_value(&self) -> u64 {
        self.box_.length()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
