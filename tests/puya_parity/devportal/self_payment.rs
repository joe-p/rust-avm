#![no_std]

use puya_sdk::{Bytes, crypto, global, gtxn, template_var, tx};
use puya_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig]
pub fn self_payment() -> bool {
    let current_txn = gtxn::PaymentTransaction::from_group_index(tx::group_index());
    current_txn.receiver() == current_txn.sender()
        && current_txn.amount() == 0
        && current_txn.rekey_to() == global::zero_address()
        && current_txn.close_remainder_to() == global::zero_address()
        && current_txn.fee() == global::min_txn_fee()
        && global::genesis_hash() == template_var::<Bytes>("TARGET_NETWORK_GENESIS")
        && current_txn.last_valid() == template_var::<u64>("LAST_ROUND")
        && current_txn.lease() == crypto::sha256(Bytes::from_str("self-payment"))
}
