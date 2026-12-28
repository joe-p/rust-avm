#![no_std]

use avm_sdk::GlobalState;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

trait ParentInit {
    fn init_parent(&mut self);
}

trait OrphanInit: ParentInit {
    fn init_orphan(&mut self) {
        self.init_parent();
    }
}

#[avm_sdk::contract]
pub struct Child {
    is_initialised: GlobalState<bool>,
}

impl ParentInit for Child {
    fn init_parent(&mut self) {
        self.is_initialised.set(false);
    }
}

impl OrphanInit for Child {}

#[avm_sdk::contract]
impl Child {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.init_orphan();
    }
}
