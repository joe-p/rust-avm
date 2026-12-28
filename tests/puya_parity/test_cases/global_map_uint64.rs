#![no_std]

use avm_sdk::{Bytes, GlobalMap};

#[avm_sdk::contract(state_totals(global_uints = 10))]
pub struct GlobalMapUInt64 {
    map: GlobalMap<u64, u64>,
}

#[avm_sdk::contract]
impl GlobalMapUInt64 {
    #[avm_sdk::method]
    pub fn get(&self, key: u64) -> u64 {
        let result = self.map.get(key);
        let map_ = GlobalMap::<u64, u64>::from_bytes_prefix(self.map.key_prefix());
        avm_sdk::assert(map_.get(key) == result);
        result
    }

    #[avm_sdk::method]
    pub fn get_with_default(&self, key: u64, default: u64) -> u64 {
        self.map.get_or(key, default)
    }

    #[avm_sdk::method]
    pub fn set(&self, key: u64, value: u64) {
        self.map.set(key, value);
    }

    #[avm_sdk::method]
    pub fn delete(&self, key: u64) {
        self.map.delete(key);
    }

    #[avm_sdk::method]
    pub fn in_(&self, key: u64) -> bool {
        self.map.contains(key)
    }

    #[avm_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[avm_sdk::method]
    pub fn maybe(&self, key: u64) -> (u64, bool) {
        self.map.maybe(key)
    }

    #[avm_sdk::method]
    pub fn get_via_state(&self, key: u64) -> u64 {
        let state = self.map.state(key);
        state.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
