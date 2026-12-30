#![no_std]

use puya_sdk::{Bytes, GlobalMap};

#[puya_sdk::contract(state_totals(global_bytes = 10))]
pub struct GlobalMapBytes {
    map: GlobalMap<Bytes, Bytes>,
}

#[puya_sdk::contract]
impl GlobalMapBytes {
    #[puya_sdk::method]
    pub fn get(&self, key: Bytes) -> Bytes {
        self.map.get(key)
    }

    #[puya_sdk::method]
    pub fn get_with_default(&self, key: Bytes, default: Bytes) -> Bytes {
        self.map.get_or(key, default)
    }

    #[puya_sdk::method]
    pub fn set(&self, key: Bytes, value: Bytes) {
        self.map.set(key, value);
    }

    #[puya_sdk::method]
    pub fn delete(&self, key: Bytes) {
        self.map.delete(key);
    }

    #[puya_sdk::method]
    pub fn in_(&self, key: Bytes) -> bool {
        self.map.contains(key)
    }

    #[puya_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[puya_sdk::method]
    pub fn maybe(&self, key: Bytes) -> (Bytes, bool) {
        let (mut value, exists) = self.map.maybe(key);
        if !exists {
            value = Bytes::empty();
        }
        (value, exists)
    }

    #[puya_sdk::method]
    pub fn get_via_state(&self, key: Bytes) -> Bytes {
        let state = self.map.state(key);
        state.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
