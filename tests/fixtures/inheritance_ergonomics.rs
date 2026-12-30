#![no_std]

//! Fixture for storage-aware contract composition:
//! - `#[avm_sdk::contract_state]` base with all storage handle kinds
//! - `#[contract]` with a single `#[flatten]` base (auto `Deref`/`DerefMut`) + own storage
//! - `#[interface]` trait with `Deref<Target = BaseState>` supertrait, default method bodies
//!   accessing base storage fields, a helper method, and an explicit contract override
//! - `interface_stub_impl!` for both stateful and stateless interfaces

use core::ops::Deref;

use avm_sdk::{
    Address, Box, BoxMap, BoxRef, BoxVec, Bytes, GlobalMap, GlobalState, LocalMap, LocalState,
    contract, contract_state, interface, interface_stub_impl, tx,
};

#[contract_state]
pub struct BaseState {
    #[state(key = "version")]
    pub version: GlobalState<u64>,
    #[state(key = "dao")]
    pub dao: GlobalState<Address>,
    #[state(key = "owner")]
    pub owner: LocalState<u64>,
    #[state(key = "flags")]
    pub flags: LocalState<Bytes>,
    #[state(key_prefix = "gm:")]
    pub gmap: GlobalMap<u64, u64>,
    #[state(key_prefix = "lm:")]
    pub lmap: LocalMap<u64, u64>,
    #[state(key_prefix = "bm:")]
    pub bmap: BoxMap<Address, u64>,
    #[state(key = "stash")]
    pub stash: Box<u64>,
    #[state(key = "rawbox")]
    pub rawbox: BoxRef,
    #[state(key = "vec")]
    pub vec: BoxVec<u64>,
}

#[interface]
pub trait BaseOps: Deref<Target = BaseState> {
    #[method(create = "require")]
    fn create(&mut self) {
        self.version.set(1);
    }

    #[method]
    fn set_version(&mut self, value: u64) {
        self.version.set(value);
    }

    #[method(readonly)]
    fn get_version(&self) -> u64 {
        self.current_version()
    }

    #[method]
    fn set_dao(&mut self, dao: Address) {
        self.dao.set(dao);
    }

    #[method]
    fn set_local(&mut self, value: u64, flags: Bytes) {
        let account = tx::sender();
        self.owner.set(account, value);
        self.flags.set(account, flags);
    }

    #[method(readonly)]
    fn get_local(&self) -> u64 {
        self.owner.get(tx::sender())
    }

    #[method]
    fn gmap_put(&mut self, key: u64, value: u64) {
        self.gmap.set(key, value);
    }

    #[method]
    fn lmap_put(&mut self, key: u64, value: u64) {
        self.lmap.set(tx::sender(), key, value);
    }

    #[method]
    fn bmap_put(&mut self, who: Address, value: u64) {
        self.bmap.set(who, value);
    }

    #[method]
    fn stash_put(&mut self, value: u64) {
        let _ = self.stash.create(8);
        self.stash.set(value);
    }

    #[method]
    fn raw_put(&mut self, data: Bytes) {
        self.rawbox.put(data);
    }

    #[method]
    fn vec_push(&mut self, value: u64) {
        self.vec.push(value);
    }

    #[method(readonly)]
    fn override_me(&self) -> u64 {
        1
    }

    fn current_version(&self) -> u64 {
        self.version.get()
    }
}

#[interface]
pub trait RewardsMeta {
    #[method(readonly)]
    fn tag(&self) -> u64 {
        42
    }
}

#[contract(name = "InheritanceRewards")]
pub struct InheritanceRewards {
    #[flatten]
    pub base: BaseState,
    #[state(key = "counter")]
    pub counter: GlobalState<u64>,
}

#[contract(name = "InheritanceRewards", interfaces = [BaseOps, RewardsMeta])]
impl InheritanceRewards {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version.set(1);
        self.counter.set(0);
    }

    #[method]
    pub fn bump_counter(&mut self, delta: u64) -> u64 {
        let next = self.counter.get() + delta;
        self.counter.set(next);
        next
    }

    // Explicit contract method overrides `BaseOps::override_me` despite the stub impl.
    #[method]
    pub fn override_me(&self) -> u64 {
        99
    }

    #[method(readonly)]
    pub fn base_helper_read(&self) -> u64 {
        self.current_version()
    }
}

interface_stub_impl!(BaseOps for InheritanceRewards);
interface_stub_impl!(RewardsMeta for InheritanceRewards);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
