#![no_std]

//! Contract trait with ordinary ABI methods and no create-mode methods: backend discovery must
//! report `has_create = false` so the shell's default bare-create branch (NoOp create with no
//! app args) remains available alongside trait dispatch. `#[init]` seeds the storage key.

use avm_sdk::{GlobalState, contract};

#[contract]
pub trait DefaultCreateOps {
    #[state(key = "value")]
    fn value(&self) -> GlobalState<u64>;

    #[method]
    fn set_value(&mut self, value: u64) {
        self.value().set(value);
    }
}

#[contract(name = "DefaultBareCreate")]
pub struct DefaultBareCreate;

impl DefaultCreateOps for DefaultBareCreate {}

#[contract(name = "DefaultBareCreate")]
impl DefaultBareCreate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.value().set(7);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
