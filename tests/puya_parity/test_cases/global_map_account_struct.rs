#![no_std]

use avm_sdk::{Address, Bytes, FixedBytes, GlobalMap};

pub type Bytes4 = FixedBytes<4>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Data {
    pub foo: u64,
    pub bar: Bytes4,
}

#[avm_sdk::contract(state_totals(global_bytes = 10))]
pub struct GlobalMapAccountStruct {
    map: GlobalMap<Address, Data>,
}

#[avm_sdk::contract]
impl GlobalMapAccountStruct {
    #[avm_sdk::method(abi = "get(address)(uint64,byte[4])")]
    pub fn get(&self, key: Address) -> Data {
        self.map.get(key)
    }

    #[avm_sdk::method(abi = "get_with_default(address,(uint64,byte[4]))(uint64,byte[4])")]
    pub fn get_with_default(&self, key: Address, default: Data) -> Data {
        self.map.get_or(key, default)
    }

    #[avm_sdk::method(abi = "set(address,(uint64,byte[4]))void")]
    pub fn set(&self, key: Address, value: Data) {
        self.map.set(key, value);
    }

    #[avm_sdk::method]
    pub fn delete(&self, key: Address) {
        self.map.delete(key);
    }

    #[avm_sdk::method]
    pub fn in_(&self, key: Address) -> bool {
        self.map.contains(key)
    }

    #[avm_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[avm_sdk::method(abi = "maybe(address)((uint64,byte[4]),bool)")]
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

    #[avm_sdk::method(abi = "get_via_state(address)(uint64,byte[4])")]
    pub fn get_via_state(&self, key: Address) -> Data {
        let state = self.map.state(key);
        state.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
