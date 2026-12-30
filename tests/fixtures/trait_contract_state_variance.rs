#![no_std]

//! Generic contract-trait variance fixture: a generic state getter instantiated with `AppId` (varying
//! the storage value type from `u64`) alongside a `BoxRef` getter in the same trait.

use avm_sdk::{AppId, BoxRef, Bytes, GlobalState, contract};

#[contract]
pub trait GenericAppState<T> {
    #[state(key = "app")]
    fn app(&self) -> GlobalState<T>;

    #[state(key = "raw_ref")]
    fn raw_ref(&self) -> BoxRef;
}

#[contract]
pub trait GenericAppOps: GenericAppState<AppId> {
    #[method]
    fn set_app(&mut self, app: AppId) {
        self.app().set(app);
    }

    #[method(readonly)]
    fn get_app(&self) -> AppId {
        self.app().get()
    }

    #[method]
    fn raw_put(&mut self, data: Bytes) {
        self.raw_ref().put(data);
    }
}

#[contract(name = "TraitStateVariance")]
pub struct TraitStateVariance {
    #[state(key = "own")]
    pub own: GlobalState<u64>,
}

impl GenericAppState<AppId> for TraitStateVariance {}

#[contract(name = "TraitStateVariance")]
impl TraitStateVariance {
    #[method(readonly)]
    pub fn own_get(&self) -> u64 {
        self.own.get()
    }
}

impl GenericAppOps for TraitStateVariance {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
