#![no_std]

use puya_sdk::{AppId, Bytes, global, gtxn, template_var, tx};
use puya_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig]
pub fn subsidize_app_call(prev_call: gtxn::ApplicationCallTransaction) -> bool {
    let current_txn = gtxn::PaymentTransaction::from_group_index(tx::group_index());
    current_txn.receiver() == current_txn.sender()
        && current_txn.amount() == 0
        && current_txn.rekey_to() == global::zero_address()
        && current_txn.close_remainder_to() == global::zero_address()
        && current_txn.fee() == 2 * global::min_txn_fee()
        && current_txn.last_valid() <= template_var::<u64>("EXPIRATION_ROUND")
        && global::genesis_hash() == template_var::<Bytes>("TARGET_NETWORK_GENESIS")
        && prev_call.app_id() == template_var::<AppId>("KNOWN_APP")
        && prev_call.fee() == 0
}
