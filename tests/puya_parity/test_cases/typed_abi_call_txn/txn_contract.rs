#![no_std]

use puya_sdk::gtxn::TransactionBase;
use puya_sdk::{Bytes, TxnType, assert, gtxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct TxnContract;

#[puya_macros::contract]
impl TxnContract {
    #[puya_macros::method]
    pub fn call_with_txn(&self, a: Bytes, acfg: gtxn::Transaction, b: Bytes) -> u64 {
        assert(a == Bytes::from_str("a"));
        assert(b == Bytes::from_str("b"));
        assert(acfg.type_enum() == TxnType::AssetConfig as u64);
        let id = acfg.created_asset().0;
        assert(id != 0);
        id
    }

    #[puya_macros::method]
    pub fn call_with_acfg(&self, a: Bytes, acfg: gtxn::AssetConfigTransaction, b: Bytes) -> u64 {
        assert(a == Bytes::from_str("a"));
        assert(b == Bytes::from_str("b"));
        let id = acfg.created_asset().0;
        assert(id != 0);
        id
    }

    #[puya_macros::method]
    pub fn call_with_acfg_no_return(&self, a: Bytes, acfg: gtxn::AssetConfigTransaction, b: Bytes) {
        assert(a == Bytes::from_str("a"));
        assert(b == Bytes::from_str("b"));
        assert(acfg.created_asset().0 != 0);
    }
}
