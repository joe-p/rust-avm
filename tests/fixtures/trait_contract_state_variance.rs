#![no_std]

//! Generic contract-trait variance fixture: a generic state getter instantiated with `AppId` (varying
//! the storage value type from `u64`) alongside a `BoxRef` getter in the same trait.

use puya_sdk::{AppId, BoxRef, Bytes, GlobalState, contract};

#[contract]
pub trait GenericAppState<T> {
    fn app(&self) -> GlobalState<T>;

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
    puya_sdk::abort()
}
