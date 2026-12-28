#![no_std]

use avm_sdk::{Address, TxnType, global, template_var, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig]
pub fn escrow_release(amount: u64) -> bool {
    let beneficiary = template_var::<Address>("BENEFICIARY");
    tx::type_enum() == TxnType::Payment as u64
        && tx::receiver() == beneficiary
        && tx::amount() == amount
        && tx::fee() <= global::min_txn_fee()
        && tx::rekey_to() == global::zero_address()
        && tx::close_remainder_to() == global::zero_address()
}
