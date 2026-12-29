#![no_std]

use avm_sdk::{GlobalState, assert};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct UnobservedWriteStaleRead {
    stored: GlobalState<u64>,
}

#[avm_sdk::contract]
impl UnobservedWriteStaleRead {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.stored.set(0);
    }

    #[avm_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        self.stored.set(33);
        self.stored.set(22);
        self.stored.set(11);
        assert(self.stored.value() == 11);
        true
    }

    #[avm_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
