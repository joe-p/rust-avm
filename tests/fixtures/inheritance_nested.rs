#![no_std]

//! Fixture for a nested `#[contract_state]` flatten chain:
//! `NestedContract -> NestedMidState -> NestedBaseState`, verifying transitive auto-deref
//! field access and recursive ARC-56 storage/schema collection.

use avm_sdk::{BoxMap, GlobalState, contract, contract_state};

#[contract_state]
pub struct NestedBaseState {
    #[state(key = "base_u")]
    pub base_u: GlobalState<u64>,
    #[state(key_prefix = "nb:")]
    pub base_map: BoxMap<u64, u64>,
}

#[contract_state]
pub struct NestedMidState {
    #[flatten]
    pub base: NestedBaseState,
    #[state(key = "mid_u")]
    pub mid_u: GlobalState<u64>,
}

#[contract(name = "NestedInheritance")]
pub struct NestedContract {
    #[flatten]
    pub mid: NestedMidState,
    #[state(key = "own_u")]
    pub own_u: GlobalState<u64>,
}

#[contract(name = "NestedInheritance")]
impl NestedContract {
    #[method]
    pub fn inc(&mut self) -> u64 {
        let next = self.base_u.get() + 1;
        self.base_u.set(next);
        self.mid_u.set(next);
        self.own_u.set(next);
        self.base_map.set(next, next);
        next
    }

    #[method(readonly)]
    pub fn read(&self) -> u64 {
        self.base_u.get() + self.mid_u.get() + self.own_u.get()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
