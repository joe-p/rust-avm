#![no_std]

use avm_sdk::GlobalState;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct Parent {
    is_initialised: GlobalState<bool>,
}

#[avm_sdk::contract]
impl Parent {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.is_initialised.set(false);
    }
}
