#![no_std]

//! Spike fixture for trait-based `#[avm_sdk::contract_state]`:
//! - `BaseState` trait with all supported storage handle getters (`GlobalState`, `LocalState`,
//!   `GlobalMap`, `LocalMap`, `Box`, `BoxRef`, `BoxMap`, `BoxVec`), a raw-identifier getter
//!   (`r#type` -> canonical key `"type"`), explicit `key_type`/`value_type` overrides, and a
//!   non-ABI helper default method
//! - multiple state traits with a supertrait diamond (`FeeState: BaseState`,
//!   `FactoryState: BaseState + FeeState`)
//! - `#[interface] trait BaseOps: FactoryState` with default ABI bodies calling
//!   `self.<getter>()`, plus `MetaOps` for interface ordering
//! - contract with direct `#[state]` fields, empty state-trait impls, and an explicit method
//!   override

use avm_sdk::{
    Address, Box, BoxMap, BoxRef, BoxVec, Bytes, GlobalMap, GlobalState, LocalMap, LocalState,
    contract, contract_state, interface, interface_stub_impl, tx,
};

#[contract_state]
pub trait BaseState {
    #[state(key = "version")]
    fn version(&self) -> GlobalState<u64>;

    #[state(key = "dao")]
    fn dao(&self) -> GlobalState<Address>;

    #[state(key = "owner")]
    fn owner(&self) -> LocalState<u64>;

    #[state(key = "flags")]
    fn flags(&self) -> LocalState<Bytes>;

    #[state(key_prefix = "gm:")]
    fn gmap(&self) -> GlobalMap<u64, u64>;

    #[state(key_prefix = "lm:")]
    fn lmap(&self) -> LocalMap<u64, u64>;

    #[state(key_prefix = "bm:")]
    fn bmap(&self) -> BoxMap<Address, u64>;

    #[state(key = "stash")]
    fn stash(&self) -> Box<u64>;

    #[state(key = "rawbox")]
    fn rawbox(&self) -> BoxRef;

    #[state(key = "vec")]
    fn vec(&self) -> BoxVec<u64>;

    // Raw-identifier getter with default key: canonical field/key name must be `"type"`.
    #[state]
    fn r#type(&self) -> GlobalState<u64>;

    // Explicit key/value type overrides.
    #[state(key = "typed", key_type = "AVMBytes", value_type = "byte[32]")]
    fn typed(&self) -> GlobalState<Bytes>;

    /// Optional non-ABI helper default method (no `#[state]`) calling a getter.
    fn current_version(&self) -> u64 {
        self.version().get()
    }
}

#[contract_state]
pub trait FeeState: BaseState {
    #[state(key = "fee_bps")]
    fn fee_bps(&self) -> GlobalState<u64>;

    #[state(key_prefix = "fb:")]
    fn fee_boxes(&self) -> BoxMap<u64, u64>;

    fn fee_percent(&self) -> u64 {
        self.fee_bps().get() / 100
    }
}

#[contract_state]
pub trait FactoryState: BaseState + FeeState {
    #[state(key = "factory")]
    fn factory(&self) -> GlobalState<Address>;

    #[state(key = "diamond_note")]
    fn diamond_note(&self) -> GlobalState<u64>;
}

/// Empty state trait: no storage getters, still valid to implement and collect.
#[contract_state]
pub trait EmptyState {}

#[interface]
pub trait BaseOps: FactoryState {
    #[method]
    fn set_version(&mut self, value: u64) {
        self.version().set(value);
    }

    #[method]
    fn set_dao(&mut self, dao: Address) {
        self.dao().set(dao);
    }

    #[method]
    fn set_local(&mut self, value: u64, flags: Bytes) {
        let account = tx::sender();
        self.owner().set(account, value);
        self.flags().set(account, flags);
    }

    #[method(readonly)]
    fn get_version(&self) -> u64 {
        self.current_version()
    }

    #[method(readonly)]
    fn get_local(&self) -> u64 {
        self.owner().get(tx::sender())
    }

    #[method]
    fn gmap_put(&mut self, key: u64, value: u64) {
        self.gmap().set(key, value);
    }

    #[method]
    fn lmap_put(&mut self, key: u64, value: u64) {
        self.lmap().set(tx::sender(), key, value);
    }

    #[method]
    fn bmap_put(&mut self, who: Address, value: u64) {
        self.bmap().set(who, value);
    }

    #[method]
    fn stash_put(&mut self, value: u64) {
        let _ = self.stash().create(8);
        self.stash().set(value);
    }

    #[method]
    fn raw_put(&mut self, data: Bytes) {
        self.rawbox().put(data);
    }

    #[method]
    fn vec_push(&mut self, value: u64) {
        self.vec().push(value);
    }

    #[method]
    fn type_put(&mut self, value: u64) {
        self.r#type().set(value);
    }

    #[method]
    fn typed_put(&mut self, data: Bytes) {
        self.typed().set(data);
    }

    #[method]
    fn fee_put(&mut self, bps: u64, key: u64, value: u64) {
        self.fee_bps().set(bps);
        self.fee_boxes().set(key, value);
    }

    #[method]
    fn factory_put(&mut self, app: Address, note: u64) {
        self.factory().set(app);
        self.diamond_note().set(note);
    }

    #[method(readonly)]
    fn override_me(&self) -> u64 {
        1
    }
}

#[interface]
pub trait MetaOps {
    #[method(readonly)]
    fn tag(&self) -> u64 {
        42
    }
}

#[contract(name = "TraitStateContract")]
pub struct TraitStateContract {
    #[state(key = "contract_u")]
    pub contract_u: GlobalState<u64>,
    #[state(key_prefix = "cb:")]
    pub contract_map: BoxMap<Address, u64>,
}

impl BaseState for TraitStateContract {}
impl FeeState for TraitStateContract {}
impl FactoryState for TraitStateContract {}
impl EmptyState for TraitStateContract {}

#[contract(
    name = "TraitStateContract",
    interfaces = [BaseOps, MetaOps],
    method_order = "explicit_first"
)]
impl TraitStateContract {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version().set(1);
        self.fee_bps().set(30);
        self.contract_u.set(0);
    }

    #[method]
    pub fn bump_counter(&mut self, delta: u64) -> u64 {
        let next = self.contract_u.get() + delta;
        self.contract_u.set(next);
        next
    }

    #[method]
    pub fn contract_map_put(&mut self, who: Address, value: u64) {
        self.contract_map.set(who, value);
    }

    // Explicit contract method overrides `BaseOps::override_me` despite the interface stub.
    #[method]
    pub fn override_me(&self) -> u64 {
        99
    }

    #[method(readonly)]
    pub fn helper_read(&self) -> u64 {
        self.current_version() + self.fee_percent()
    }

    #[method(readonly)]
    pub fn factory_read(&self) -> Address {
        self.factory().get()
    }
}

interface_stub_impl!(BaseOps for TraitStateContract);
interface_stub_impl!(MetaOps for TraitStateContract);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
