#![no_std]

use puya_sdk::arc4::{self, AbiAssetTransfer};
use puya_sdk::{AssetId, assert, global, gtxn, tx};
use puya_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct GroupTransactions;

#[puya_macros::contract]
impl GroupTransactions {
    #[puya_macros::method]
    pub fn expect_payment(&self, expected_amount: u64) -> u64 {
        let pay_txn = gtxn::PaymentTransaction::from_group_index(tx::group_index() - 1);
        assert(pay_txn.receiver() == global::current_application_address());
        assert(pay_txn.amount() == expected_amount);
        pay_txn.amount()
    }

    #[puya_macros::method]
    pub fn expect_asset_transfer(&self, asset: AssetId) -> u64 {
        let axfer = gtxn::AssetTransferTransaction::from_group_index(tx::group_index() - 1);
        assert(axfer.xfer_asset() == asset);
        assert(axfer.asset_receiver() == global::current_application_address());
        assert(axfer.sender() == tx::sender());
        axfer.asset_amount()
    }

    #[puya_macros::method]
    pub fn opt_in_to_asset(&self, asset: AssetId) {
        AbiAssetTransfer::new(asset, global::current_application_address(), 0).submit();
    }

    #[puya_macros::method]
    pub fn chained_app_call(&self) -> u64 {
        let prev = gtxn::ApplicationCallTransaction::from_group_index(tx::group_index() - 1);
        arc4::from_log::<u64>(prev.last_log())
    }

    #[puya_macros::method]
    pub fn receive_funding(
        &self,
        pay: gtxn::PaymentTransaction,
        axfer: gtxn::AssetTransferTransaction,
        asset: AssetId,
        expected_amount: u64,
    ) -> u64 {
        assert(pay.receiver() == global::current_application_address());
        assert(pay.amount() == expected_amount);
        assert(axfer.xfer_asset() == asset);
        assert(axfer.asset_receiver() == global::current_application_address());
        assert(axfer.sender() == tx::sender());
        pay.amount() + axfer.asset_amount()
    }

    #[puya_macros::method]
    pub fn observe_app_call(&self, prev: gtxn::ApplicationCallTransaction) -> u64 {
        arc4::from_log::<u64>(prev.last_log())
    }

    #[puya_macros::method]
    pub fn strict_position(&self, expected_size: u64) {
        assert(global::group_size() == expected_size);
        assert(tx::group_index() == 1);
        let pay = gtxn::PaymentTransaction::from_group_index(0);
        let axfer = gtxn::AssetTransferTransaction::from_group_index(2);
        assert(pay.sender() == axfer.asset_receiver());
    }
}
