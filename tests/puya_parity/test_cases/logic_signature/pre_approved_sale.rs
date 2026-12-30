#![no_std]

use puya_sdk::{Address, AssetId, assert, global, gtxn, template_var};
use puya_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig]
pub fn pre_approved_sale() -> bool {
    let pay_txn = gtxn::PaymentTransaction::from_group_index(0);
    let asset_txn = gtxn::AssetTransferTransaction::from_group_index(1);
    assert_correct_payment(pay_txn);
    assert_correct_asset(asset_txn);
    assert(pay_txn.sender() == asset_txn.asset_receiver());
    assert(global::group_size() == 2);
    true
}

fn assert_correct_payment(txn: gtxn::PaymentTransaction) {
    assert(
        txn.receiver() == template_var::<Address>("SELLER")
            && txn.amount() == template_var::<u64>("PRICE"),
    );
}

fn assert_correct_asset(txn: gtxn::AssetTransferTransaction) {
    assert(
        txn.asset_amount() == 1
            && txn.sender() == template_var::<Address>("SELLER")
            && txn.xfer_asset() == template_var::<AssetId>("ASSET_ID")
            && txn.asset_close_to() == global::zero_address()
            && txn.rekey_to() == global::zero_address(),
    );
}
