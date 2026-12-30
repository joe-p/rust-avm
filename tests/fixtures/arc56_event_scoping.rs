#![no_std]

use puya_sdk::{contract, event, method};

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Inferred {
    pub value: u64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ExplicitDeclared {
    pub value: u64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ContractDeclared {
    pub value: u64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Unrelated {
    pub value: u64,
}

#[inline(never)]
fn emit_inferred(value: u64) {
    puya_sdk::arc4::emit(Inferred { value });
}

#[contract(events = ["ContractDeclared"])]
pub struct ScopedEvents;

#[contract]
impl ScopedEvents {
    #[method]
    pub fn inferred_emit(&self, value: u64) {
        emit_inferred(value);
    }

    #[method(events = ["ExplicitDeclared"])]
    pub fn explicit_emit(&self, value: u64) {
        puya_sdk::arc4::emit(Unrelated { value });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
