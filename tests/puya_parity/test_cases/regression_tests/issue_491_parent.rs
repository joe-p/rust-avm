#![no_std]

use puya_sdk::GlobalState;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct Parent {
    is_initialised: GlobalState<bool>,
}

#[puya_sdk::contract]
impl Parent {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.is_initialised.set(false);
    }
}
