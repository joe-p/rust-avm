#![no_std]

use avm_sdk::{Address, AssetId, global, gtxn, template_var};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig]
pub fn pre_approved_sale() -> bool {
    let pay_txn = gtxn::PaymentTransaction::from_group_index(0);
    let asset_txn = gtxn::AssetTransferTransaction::from_group_index(1);
    assert_correct_payment(pay_txn);
    assert_correct_asset(asset_txn);
    avm_sdk::assert(pay_txn.sender() == asset_txn.asset_receiver());
    avm_sdk::assert(global::group_size() == 2);
    true
}

fn assert_correct_payment(txn: gtxn::PaymentTransaction) {
    avm_sdk::assert(
        txn.receiver() == template_var::<Address>("SELLER")
            && txn.amount() == template_var::<u64>("PRICE"),
    );
}

fn assert_correct_asset(txn: gtxn::AssetTransferTransaction) {
    avm_sdk::assert(
        txn.asset_amount() == 1
            && txn.sender() == template_var::<Address>("SELLER")
            && txn.xfer_asset() == template_var::<AssetId>("ASSET_ID")
            && txn.asset_close_to() == global::zero_address()
            && txn.rekey_to() == global::zero_address(),
    );
}
