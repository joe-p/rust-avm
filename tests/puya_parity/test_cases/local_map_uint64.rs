#![no_std]

use puya_sdk::{Address, Bytes, LocalMap, assert};

#[puya_sdk::contract(state_totals(local_uints = 10))]
pub struct LocalMapUInt64 {
    map: LocalMap<u64, u64>,
}

#[puya_sdk::contract]
impl LocalMapUInt64 {
    #[puya_sdk::method(allow_actions = ["OptIn"], create = "require")]
    pub fn create(&self) {}

    #[puya_sdk::method]
    pub fn get(&self, account: Address, key: u64) -> u64 {
        let result = self.map.get(account, key);
        let map_ = LocalMap::<u64, u64>::from_bytes_prefix(self.map.key_prefix());
        assert(map_.get(account, key) == result);
        result
    }

    #[puya_sdk::method]
    pub fn get_with_default(&self, account: Address, key: u64, default: u64) -> u64 {
        self.map.get_or(account, key, default)
    }

    #[puya_sdk::method]
    pub fn set(&self, account: Address, key: u64, value: u64) {
        self.map.set(account, key, value);
    }

    #[puya_sdk::method]
    pub fn delete(&self, account: Address, key: u64) {
        self.map.delete(account, key);
    }

    #[puya_sdk::method]
    pub fn in_(&self, account: Address, key: u64) -> bool {
        self.map.contains(account, key)
    }

    #[puya_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[puya_sdk::method]
    pub fn maybe(&self, account: Address, key: u64) -> (u64, bool) {
        self.map.maybe(account, key)
    }

    #[puya_sdk::method]
    pub fn get_via_state(&self, account: Address, key: u64) -> u64 {
        let state = self.map.state(key);
        state.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
