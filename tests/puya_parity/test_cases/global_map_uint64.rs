#![no_std]

use puya_sdk::{Bytes, GlobalMap, assert};

#[puya_sdk::contract(state_totals(global_uints = 10))]
pub struct GlobalMapUInt64 {
    map: GlobalMap<u64, u64>,
}

#[puya_sdk::contract]
impl GlobalMapUInt64 {
    #[puya_sdk::method]
    pub fn get(&self, key: u64) -> u64 {
        let result = self.map.get(key);
        let map_ = GlobalMap::<u64, u64>::from_bytes_prefix(self.map.key_prefix());
        assert(map_.get(key) == result);
        result
    }

    #[puya_sdk::method]
    pub fn get_with_default(&self, key: u64, default: u64) -> u64 {
        self.map.get_or(key, default)
    }

    #[puya_sdk::method]
    pub fn set(&self, key: u64, value: u64) {
        self.map.set(key, value);
    }

    #[puya_sdk::method]
    pub fn delete(&self, key: u64) {
        self.map.delete(key);
    }

    #[puya_sdk::method]
    pub fn in_(&self, key: u64) -> bool {
        self.map.contains(key)
    }

    #[puya_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[puya_sdk::method]
    pub fn maybe(&self, key: u64) -> (u64, bool) {
        self.map.maybe(key)
    }

    #[puya_sdk::method]
    pub fn get_via_state(&self, key: u64) -> u64 {
        let state = self.map.state(key);
        state.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
