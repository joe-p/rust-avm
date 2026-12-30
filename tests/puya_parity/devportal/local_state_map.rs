#![no_std]

use puya_sdk::{Address, LocalMap, arc4, tx};

#[puya_sdk::contract(state_totals(local_uints = 16))]
pub struct LocalStorageMap {
    balances: LocalMap<arc4::String, u64>,
    #[state(key_prefix = "flag")]
    flags: LocalMap<u64, bool>,
}

#[puya_sdk::contract]
impl LocalStorageMap {
    #[puya_sdk::method(allow_actions = ["OptIn"])]
    pub fn opt_in(&self) {
        let sender = tx::sender();
        self.balances.set(sender, arc4::String::from_str("USD"), 100);
        self.flags.set(sender, 0, true);
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn get_balance(&self, account: Address, currency: arc4::String) -> u64 {
        self.balances.get(account, currency)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_balance_or_default(&self, account: Address, currency: arc4::String) -> u64 {
        self.balances.get_or(account, currency, 0)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn maybe_balance(&self, account: Address, currency: arc4::String) -> (u64, bool) {
        self.balances.maybe(account, currency)
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn has_flag(&self, account: Address, key: u64) -> bool {
        self.flags.contains(account, key)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn set_balance(&self, account: Address, currency: arc4::String, value: u64) {
        self.balances.set(account, currency, value);
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn set_flag(&self, account: Address, key: u64, value: bool) {
        self.flags.set(account, key, value);
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn delete_balance(&self, account: Address, currency: arc4::String) {
        self.balances.delete(account, currency);
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_slot_proxy(&self, account: Address, currency: arc4::String) -> u64 {
        let slot = self.balances.state(currency);
        slot.value(account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
