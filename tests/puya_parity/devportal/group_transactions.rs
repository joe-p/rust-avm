#![no_std]

use avm_sdk::{AssetId, arc4, global, gtxn, itxn, tx};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct GroupTransactions;

#[avm_macros::contract]
impl GroupTransactions {
    #[avm_macros::method]
    pub fn expect_payment(&self, expected_amount: u64) -> u64 {
        let pay_txn = gtxn::PaymentTransaction::from_group_index(tx::group_index() - 1);
        avm_sdk::assert(pay_txn.receiver() == global::current_application_address());
        avm_sdk::assert(pay_txn.amount() == expected_amount);
        pay_txn.amount()
    }

    #[avm_macros::method]
    pub fn expect_asset_transfer(&self, asset: AssetId) -> u64 {
        let axfer = gtxn::AssetTransferTransaction::from_group_index(tx::group_index() - 1);
        avm_sdk::assert(axfer.xfer_asset() == asset);
        avm_sdk::assert(axfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(axfer.sender() == tx::sender());
        axfer.asset_amount()
    }

    #[avm_macros::method]
    pub fn opt_in_to_asset(&self, asset: AssetId) {
        itxn::asset_transfer(asset, global::current_application_address(), 0);
    }

    #[avm_macros::method]
    pub fn chained_app_call(&self) -> u64 {
        let prev = gtxn::ApplicationCallTransaction::from_group_index(tx::group_index() - 1);
        arc4::from_log::<u64>(prev.last_log())
    }

    #[avm_macros::method]
    pub fn receive_funding(
        &self,
        pay: gtxn::PaymentTransaction,
        axfer: gtxn::AssetTransferTransaction,
        asset: AssetId,
        expected_amount: u64,
    ) -> u64 {
        avm_sdk::assert(pay.receiver() == global::current_application_address());
        avm_sdk::assert(pay.amount() == expected_amount);
        avm_sdk::assert(axfer.xfer_asset() == asset);
        avm_sdk::assert(axfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(axfer.sender() == tx::sender());
        pay.amount() + axfer.asset_amount()
    }

    #[avm_macros::method]
    pub fn observe_app_call(&self, prev: gtxn::ApplicationCallTransaction) -> u64 {
        arc4::from_log::<u64>(prev.last_log())
    }

    #[avm_macros::method]
    pub fn strict_position(&self, expected_size: u64) {
        avm_sdk::assert(global::group_size() == expected_size);
        avm_sdk::assert(tx::group_index() == 1);
        let pay = gtxn::PaymentTransaction::from_group_index(0);
        let axfer = gtxn::AssetTransferTransaction::from_group_index(2);
        avm_sdk::assert(pay.sender() == axfer.asset_receiver());
    }
}
