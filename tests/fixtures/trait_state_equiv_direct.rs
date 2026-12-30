#![no_std]

//! Direct-field side of the trait-vs-direct-field equivalence pair. Field declaration order
//! matches trait-state collection order (contract direct fields first, then trait getter order)
//! so ARC-56 metadata and TEAL are byte-identical to `trait_state_equiv_trait.rs`.

use puya_sdk::{
    Address, Box, BoxMap, BoxRef, BoxVec, Bytes, GlobalMap, GlobalState, LocalState, contract, tx,
};

#[contract(name = "InheritanceEquiv")]
pub struct InheritanceEquiv {
    pub derived_counter: GlobalState<u64>,
    pub version: GlobalState<u64>,
    pub admin: GlobalState<Address>,
    pub owner: LocalState<u64>,
    pub flags: LocalState<Bytes>,
    #[state(key_prefix = "gm:")]
    pub gmap: GlobalMap<u64, u64>,
    #[state(key_prefix = "bm:")]
    pub bmap: BoxMap<Address, u64>,
    pub stash: Box<u64>,
    pub rawbox: BoxRef,
    pub vec: BoxVec<u64>,
    pub mid_counter: GlobalState<u64>,
}

#[contract(name = "InheritanceEquiv")]
impl InheritanceEquiv {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.version.set(1);
        self.counter_seed();
    }

    fn counter_seed(&mut self) {
        self.mid_counter.set(0);
        self.derived_counter.set(0);
    }

    #[method]
    pub fn bump(&mut self, delta: u64) -> u64 {
        let next = self.version.get() + delta;
        self.version.set(next);
        self.mid_counter.set(self.mid_counter.get() + 1);
        self.derived_counter.set(self.derived_counter.get() + 1);
        next
    }

    #[method(readonly)]
    pub fn get(&self) -> u64 {
        self.version.get() + self.mid_counter.get() + self.derived_counter.get()
    }

    #[method]
    pub fn set_admin(&mut self, admin: Address) {
        self.admin.set(admin);
    }

    #[method]
    pub fn touch_storage(&mut self, value: u64, data: Bytes) {
        let sender = tx::sender();
        self.owner.set(sender, value);
        self.flags.set(sender, data);
        self.gmap.set(value, value);
        self.bmap.set(sender, value);
        let _ = self.stash.create(8);
        self.stash.set(value);
        self.rawbox.put(data);
        self.vec.push(value);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
