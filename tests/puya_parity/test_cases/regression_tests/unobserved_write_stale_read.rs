#![no_std]

use puya_sdk::{GlobalState, assert};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct UnobservedWriteStaleRead {
    stored: GlobalState<u64>,
}

#[puya_sdk::contract]
impl UnobservedWriteStaleRead {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.stored.set(0);
    }

    #[puya_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        self.stored.set(33);
        self.stored.set(22);
        self.stored.set(11);
        assert(self.stored.value() == 11);
        true
    }

    #[puya_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
