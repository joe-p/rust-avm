#![no_std]

use avm_sdk::{Address, Bytes, FixedBytes, LocalMap};

pub type Bytes4 = FixedBytes<4>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Data {
    pub foo: u64,
    pub bar: Bytes4,
}

#[avm_sdk::contract(state_totals(local_bytes = 10))]
pub struct LocalMapAccountStruct {
    map: LocalMap<Address, Data>,
}

#[avm_sdk::contract]
impl LocalMapAccountStruct {
    #[avm_sdk::method(allow_actions = ["OptIn"], create = "require")]
    pub fn create(&self) {}

    #[avm_sdk::method(abi = "get(address,address)(uint64,byte[4])")]
    pub fn get(&self, account: Address, key: Address) -> Data {
        self.map.get(account, key)
    }

    #[avm_sdk::method(
        abi = "get_with_default(address,address,(uint64,byte[4]))(uint64,byte[4])"
    )]
    pub fn get_with_default(&self, account: Address, key: Address, default: Data) -> Data {
        self.map.get_or(account, key, default)
    }

    #[avm_sdk::method(abi = "set(address,address,(uint64,byte[4]))void")]
    pub fn set(&self, account: Address, key: Address, value: Data) {
        self.map.set(account, key, value);
    }

    #[avm_sdk::method]
    pub fn delete(&self, account: Address, key: Address) {
        self.map.delete(account, key);
    }

    #[avm_sdk::method]
    pub fn in_(&self, account: Address, key: Address) -> bool {
        self.map.contains(account, key)
    }

    #[avm_sdk::method]
    pub fn prefix(&self) -> Bytes {
        self.map.key_prefix()
    }

    #[avm_sdk::method(abi = "maybe(address,address)((uint64,byte[4]),bool)")]
    pub fn maybe(&self, account: Address, key: Address) -> (Data, bool) {
        let (mut value, exists) = self.map.maybe(account, key);
        if !exists {
            value = Data {
                foo: 0,
                bar: Bytes4::zero(),
            };
        }
        (value, exists)
    }

    #[avm_sdk::method(abi = "get_via_state(address,address)(uint64,byte[4])")]
    pub fn get_via_state(&self, account: Address, key: Address) -> Data {
        let local_state = self.map.state(key);
        local_state.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
