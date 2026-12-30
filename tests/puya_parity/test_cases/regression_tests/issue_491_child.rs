#![no_std]

use puya_sdk::GlobalState;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

trait ParentInit {
    fn init_parent(&mut self);
}

trait OrphanInit: ParentInit {
    fn init_orphan(&mut self) {
        self.init_parent();
    }
}

#[puya_sdk::contract]
pub struct Child {
    is_initialised: GlobalState<bool>,
}

impl ParentInit for Child {
    fn init_parent(&mut self) {
        self.is_initialised.set(false);
    }
}

impl OrphanInit for Child {}

#[puya_sdk::contract]
impl Child {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.init_orphan();
    }
}
