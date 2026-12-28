#![no_std]

use avm_sdk::{Address, Bytes, LocalMap};

#[avm_sdk::contract(state_totals(local_uints = 10))]
pub struct LocalMapUInt64 {
    map: LocalMap<u64, u64>,
}

#[avm_sdk::contract]
impl LocalMapUInt64 {
    #[avm_sdk::method(allow_actions = ["OptIn"], create = "require")]
    pub fn create(&self) {}

    #[avm_sdk::method]
    pub fn get(&self, account: Address, key: u64) -> u64 {
        let result = self.map.get(account, key);
        let map_ = LocalMap::<u64, u64>::from_bytes_prefix(self.map.key_prefix());
        avm_sdk::assert(map_.get(account, key) == result);
        result
    }

    #[avm_sdk::method]
    pub fn get_with_default(&self, account: Address, key: u64, default: u64) -> u64 {
        self.map.get_or(account, key, default)
    }

    #[avm_sdk::method]
    pub fn set(&self, account: Address, key: u64, value: u64) {
        self.map.set(account, key, value);
    }

    #[avm_sdk::method]
    pub fn delete(&self, account: Address, key: u64) {
        self.map.delete(account, key);
    }

    #[avm_sdk::method]
    pub fn in_(&self, account: Address, key: u64) -> bool {
        self.map.contains(account, key)
    }

    #[avm_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[avm_sdk::method]
    pub fn maybe(&self, account: Address, key: u64) -> (u64, bool) {
        self.map.maybe(account, key)
    }

    #[avm_sdk::method]
    pub fn get_via_state(&self, account: Address, key: u64) -> u64 {
        let state = self.map.state(key);
        state.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
