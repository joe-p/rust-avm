#![no_std]

//! Trait-state side of the trait-vs-direct-field equivalence pair. Must produce identical ARC-56,
//! approval/clear TEAL, and assembled bytecode to `trait_state_equiv_direct.rs`.

use avm_sdk::{
    Address,
    Box,
    BoxMap,
    BoxRef,
    BoxVec,
    Bytes,
    GlobalMap,
    GlobalState,
    LocalState,
    contract,
    tx,
};

#[contract]
pub trait EquivBaseState {
    #[state(key = "version")]
    fn version(&self) -> GlobalState<u64>;
    #[state(key = "admin")]
    fn admin(&self) -> GlobalState<Address>;
    #[state(key = "owner")]
    fn owner(&self) -> LocalState<u64>;
    #[state(key = "flags")]
    fn flags(&self) -> LocalState<Bytes>;
    #[state(key_prefix = "gm:")]
    fn gmap(&self) -> GlobalMap<u64, u64>;
    #[state(key_prefix = "bm:")]
    fn bmap(&self) -> BoxMap<Address, u64>;
    #[state(key = "stash")]
    fn stash(&self) -> Box<u64>;
    #[state(key = "rawbox")]
    fn rawbox(&self) -> BoxRef;
    #[state(key = "vec")]
    fn vec(&self) -> BoxVec<u64>;
    #[state(key = "mid_counter")]
    fn mid_counter(&self) -> GlobalState<u64>;
}

#[contract(name = "InheritanceEquiv")]
pub struct InheritanceEquiv {
    #[state(key = "derived_counter")]
    pub derived_counter: GlobalState<u64>,
}

impl EquivBaseState for InheritanceEquiv {}

#[contract(name = "InheritanceEquiv")]
impl InheritanceEquiv {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version().set(1);
        self.counter_seed();
    }

    fn counter_seed(&mut self) {
        self.mid_counter().set(0);
        self.derived_counter.set(0);
    }

    #[method]
    pub fn bump(&mut self, delta: u64) -> u64 {
        let next = self.version().get() + delta;
        self.version().set(next);
        self.mid_counter().set(self.mid_counter().get() + 1);
        self.derived_counter.set(self.derived_counter.get() + 1);
        next
    }

    #[method(readonly)]
    pub fn get(&self) -> u64 {
        self.version().get() + self.mid_counter().get() + self.derived_counter.get()
    }

    #[method]
    pub fn set_admin(&mut self, admin: Address) {
        self.admin().set(admin);
    }

    #[method]
    pub fn touch_storage(&mut self, value: u64, data: Bytes) {
        let sender = tx::sender();
        self.owner().set(sender, value);
        self.flags().set(sender, data);
        self.gmap().set(value, value);
        self.bmap().set(sender, value);
        let _ = self.stash().create(8);
        self.stash().set(value);
        self.rawbox().put(data);
        self.vec().push(value);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
