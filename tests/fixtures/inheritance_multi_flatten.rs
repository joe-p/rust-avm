#![no_std]

//! Fixture for multiple `#[flatten]` fields (no automatic `Deref` is generated, so state is
//! accessed through explicit field names) and an empty unit `#[contract_state]` embedded as a
//! flattened field.

use avm_sdk::{BoxMap, Bytes, GlobalState, LocalState, contract, contract_state, tx};

#[contract_state]
pub struct AlphaState {
    #[state(key = "alpha_u")]
    pub alpha_u: GlobalState<u64>,
    #[state(key_prefix = "am:")]
    pub alpha_map: BoxMap<u64, u64>,
}

#[contract_state]
pub struct BetaState {
    #[state(key = "beta_s")]
    pub beta_s: GlobalState<Bytes>,
    #[state(key = "beta_l")]
    pub beta_l: LocalState<u64>,
}

#[contract_state]
pub struct EmptyState;

#[contract(name = "MultiFlatten")]
pub struct MultiFlatten {
    #[flatten]
    pub alpha: AlphaState,
    #[flatten]
    pub beta: BetaState,
    #[flatten]
    pub empty: EmptyState,
    #[state(key = "own")]
    pub own: GlobalState<u64>,
}

#[contract(name = "MultiFlatten")]
impl MultiFlatten {
    #[method]
    pub fn touch(&mut self, value: u64) -> u64 {
        self.alpha.alpha_u.set(value);
        self.alpha.alpha_map.set(value, value);
        self.beta.beta_s.set(Bytes::from_u64(value));
        self.beta.beta_l.set(tx::sender(), value);
        self.own.set(value);
        let _ = &self.empty;
        value
    }

    #[method(readonly)]
    pub fn alpha_value(&self) -> u64 {
        self.alpha.alpha_u.get()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
