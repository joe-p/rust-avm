#![no_std]

use avm_sdk::{Address, BoxMap, Bytes, GlobalState, LocalState, tx};

#[inline(never)]
fn get_key() -> Bytes {
    avm_sdk::log(Bytes::from_slice(b"key"));
    Bytes::from_slice(b"box")
}

#[inline(never)]
fn get_account() -> Address {
    avm_sdk::log(Bytes::from_slice(b"account"));
    tx::sender()
}

#[inline(never)]
fn default_value() -> u64 {
    avm_sdk::log(Bytes::from_slice(b"default"));
    42
}

#[avm_sdk::contract(state_totals(global_uints = 3))]
pub struct StateProxyContract {
    #[state(key = "l1", description = "l1 description")]
    local1: LocalState<u64>,
    #[state(key = "l2", description = "l2 description")]
    local2: LocalState<u64>,
    #[state(key = "g1", description = "g1 description")]
    global1: GlobalState<u64>,
    #[state(key = "g2", description = "g2 description")]
    global2: GlobalState<u64>,
    box_map: BoxMap<Bytes, u64>,
}

#[avm_sdk::contract]
impl StateProxyContract {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.global2.set(0);
        let funky_town = if tx::num_app_args() != 0 {
            GlobalState::<u64>::new(b"funky")
        } else {
            GlobalState::<u64>::new(b"town")
        };
        funky_town.set(123);
    }

    #[avm_sdk::method(allow_actions = ["OptIn"], create = "require")]
    pub fn create(&self) {
        let sender = tx::sender();
        self.global1.set(1);
        self.local1.set(sender, 2);
        self.local2.set(sender, 3);
    }

    #[avm_sdk::method]
    pub fn clear(&self) {
        let sender = tx::sender();
        self.global1.delete();
        self.local1.delete(sender);
        self.local2.delete(sender);
        let _ = self.box_map.delete(get_key());
    }

    #[avm_sdk::method]
    pub fn order_of_eval_global(&self) {
        let val = self.global1.get_or(default_value());
        avm_sdk::assert(val == 42);
    }

    #[avm_sdk::method]
    pub fn order_of_eval_local(&self) {
        let val = self.local1.get_or(get_account(), default_value());
        avm_sdk::assert(val == 42);
    }

    #[avm_sdk::method]
    pub fn order_of_eval_box(&self) {
        let val = self.box_map.get_or(get_key(), default_value());
        avm_sdk::assert(val == 42);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
