#![no_std]

use avm_sdk::gtxn::TransactionBase;
use avm_sdk::{Bytes, TxnType, gtxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct TxnContract;

#[avm_macros::contract]
impl TxnContract {
    #[avm_macros::method]
    pub fn call_with_txn(&self, a: Bytes, acfg: gtxn::Transaction, b: Bytes) -> u64 {
        avm_sdk::assert(a == Bytes::from_str("a"));
        avm_sdk::assert(b == Bytes::from_str("b"));
        avm_sdk::assert(acfg.type_enum() == TxnType::AssetConfig as u64);
        let id = acfg.created_asset().0;
        avm_sdk::assert(id != 0);
        id
    }

    #[avm_macros::method]
    pub fn call_with_acfg(&self, a: Bytes, acfg: gtxn::AssetConfigTransaction, b: Bytes) -> u64 {
        avm_sdk::assert(a == Bytes::from_str("a"));
        avm_sdk::assert(b == Bytes::from_str("b"));
        let id = acfg.created_asset().0;
        avm_sdk::assert(id != 0);
        id
    }

    #[avm_macros::method]
    pub fn call_with_acfg_no_return(&self, a: Bytes, acfg: gtxn::AssetConfigTransaction, b: Bytes) {
        avm_sdk::assert(a == Bytes::from_str("a"));
        avm_sdk::assert(b == Bytes::from_str("b"));
        avm_sdk::assert(acfg.created_asset().0 != 0);
    }
}
