#![no_std]

//! Spike fixture for a generic `#[avm_sdk::contract_state]` trait instantiated for a concrete
//! contract (`impl GenericState<u64> for TraitStateGeneric {}`). The backend must instantiate the
//! getter return type with the impl's trait ref args to derive `AVMUint64` for `GlobalState<u64>`.

use avm_sdk::{GlobalState, contract, contract_state, interface, interface_stub_impl};

#[contract_state]
pub trait GenericState<T> {
    #[state(key = "g")]
    fn g(&self) -> GlobalState<T>;
}

#[interface]
pub trait GenericOps: GenericState<u64> {
    #[method]
    fn set_g(&mut self, value: u64) {
        self.g().set(value);
    }

    #[method(readonly)]
    fn get_g(&self) -> u64 {
        self.g().get()
    }
}

#[contract(name = "TraitStateGeneric")]
pub struct TraitStateGeneric {
    #[state(key = "own")]
    pub own: GlobalState<u64>,
}

impl GenericState<u64> for TraitStateGeneric {}

#[contract(name = "TraitStateGeneric", interfaces = [GenericOps])]
impl TraitStateGeneric {
    #[method(readonly)]
    pub fn own_get(&self) -> u64 {
        self.own.get()
    }
}

interface_stub_impl!(GenericOps for TraitStateGeneric);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
