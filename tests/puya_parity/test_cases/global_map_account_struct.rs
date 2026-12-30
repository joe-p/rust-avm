#![no_std]

use puya_sdk::{Address, Bytes, FixedBytes, GlobalMap};

pub type Bytes4 = FixedBytes<4>;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Data {
    pub foo: u64,
    pub bar: Bytes4,
}

#[puya_sdk::contract(state_totals(global_bytes = 10))]
pub struct GlobalMapAccountStruct {
    map: GlobalMap<Address, Data>,
}

#[puya_sdk::contract]
impl GlobalMapAccountStruct {
    #[puya_sdk::method]
    pub fn get(&self, key: Address) -> Data {
        self.map.get(key)
    }

    #[puya_sdk::method]
    pub fn get_with_default(&self, key: Address, default: Data) -> Data {
        self.map.get_or(key, default)
    }

    #[puya_sdk::method]
    pub fn set(&self, key: Address, value: Data) {
        self.map.set(key, value);
    }

    #[puya_sdk::method]
    pub fn delete(&self, key: Address) {
        self.map.delete(key);
    }

    #[puya_sdk::method]
    pub fn in_(&self, key: Address) -> bool {
        self.map.contains(key)
    }

    #[puya_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[puya_sdk::method]
    pub fn maybe(&self, key: Address) -> (Data, bool) {
        let (mut value, exists) = self.map.maybe(key);
        if !exists {
            value = Data {
                foo: 0,
                bar: Bytes4::zero(),
            };
        }
        (value, exists)
    }

    #[puya_sdk::method]
    pub fn get_via_state(&self, key: Address) -> Data {
        let state = self.map.state(key);
        state.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
