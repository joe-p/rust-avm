#![no_std]

use avm_sdk::{Address, LocalMap, arc4, tx};

#[avm_sdk::contract(state_totals(local_uints = 16))]
pub struct LocalStorageMap {
    balances: LocalMap<arc4::String, u64>,
    #[state(key_prefix = "flag")]
    flags: LocalMap<u64, bool>,
}

#[avm_sdk::contract]
impl LocalStorageMap {
    #[avm_sdk::method(allow_actions = ["OptIn"])]
    pub fn opt_in(&self) {
        let sender = tx::sender();
        self.balances.set(sender, arc4::String::from_str("USD"), 100);
        self.flags.set(sender, 0, true);
    }

    #[avm_sdk::method(abi = "get_balance(account,string)uint64", resource_encoding = "index")]
    pub fn get_balance(&self, account: Address, currency: arc4::String) -> u64 {
        self.balances.get(account, currency)
    }

    #[avm_sdk::method(
        abi = "get_balance_or_default(account,string)uint64",
        resource_encoding = "index"
    )]
    pub fn get_balance_or_default(&self, account: Address, currency: arc4::String) -> u64 {
        self.balances.get_or(account, currency, 0)
    }

    #[avm_sdk::method(
        abi = "maybe_balance(account,string)(uint64,bool)",
        resource_encoding = "index"
    )]
    pub fn maybe_balance(&self, account: Address, currency: arc4::String) -> (u64, bool) {
        self.balances.maybe(account, currency)
    }

    #[avm_sdk::method(abi = "has_flag(account,uint64)bool", resource_encoding = "index")]
    pub fn has_flag(&self, account: Address, key: u64) -> bool {
        self.flags.contains(account, key)
    }

    #[avm_sdk::method(
        abi = "set_balance(account,string,uint64)void",
        resource_encoding = "index"
    )]
    pub fn set_balance(&self, account: Address, currency: arc4::String, value: u64) {
        self.balances.set(account, currency, value);
    }

    #[avm_sdk::method(abi = "set_flag(account,uint64,bool)void", resource_encoding = "index")]
    pub fn set_flag(&self, account: Address, key: u64, value: bool) {
        self.flags.set(account, key, value);
    }

    #[avm_sdk::method(abi = "delete_balance(account,string)void", resource_encoding = "index")]
    pub fn delete_balance(&self, account: Address, currency: arc4::String) {
        self.balances.delete(account, currency);
    }

    #[avm_sdk::method(
        abi = "get_slot_proxy(account,string)uint64",
        resource_encoding = "index"
    )]
    pub fn get_slot_proxy(&self, account: Address, currency: arc4::String) -> u64 {
        let slot = self.balances.state(currency);
        slot.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
