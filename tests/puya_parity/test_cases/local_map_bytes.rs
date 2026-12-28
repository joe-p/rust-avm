#![no_std]

use avm_sdk::{Address, Bytes, LocalMap};

#[avm_sdk::contract(state_totals(local_bytes = 10))]
pub struct LocalMapBytes {
    map: LocalMap<Bytes, Bytes>,
}

#[avm_sdk::contract]
impl LocalMapBytes {
    #[avm_sdk::method(allow_actions = ["OptIn"], create = "require")]
    pub fn create(&self) {}

    #[avm_sdk::method]
    pub fn get(&self, account: Address, key: Bytes) -> Bytes {
        self.map.get(account, key)
    }

    #[avm_sdk::method]
    pub fn get_with_default(&self, account: Address, key: Bytes, default: Bytes) -> Bytes {
        self.map.get_or(account, key, default)
    }

    #[avm_sdk::method]
    pub fn set(&self, account: Address, key: Bytes, value: Bytes) {
        self.map.set(account, key, value);
    }

    #[avm_sdk::method]
    pub fn delete(&self, account: Address, key: Bytes) {
        self.map.delete(account, key);
    }

    #[avm_sdk::method]
    pub fn in_(&self, account: Address, key: Bytes) -> bool {
        self.map.contains(account, key)
    }

    #[avm_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[avm_sdk::method]
    pub fn maybe(&self, account: Address, key: Bytes) -> (Bytes, bool) {
        let (mut value, exists) = self.map.maybe(account, key);
        if !exists {
            value = Bytes::empty();
        }
        (value, exists)
    }

    #[avm_sdk::method]
    pub fn get_via_state(&self, account: Address, key: Bytes) -> Bytes {
        let state = self.map.state(key);
        state.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
