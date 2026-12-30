#![no_std]

use puya_sdk::{Address, TxnType, global, template_var, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig(validate_encoding = "unsafe_disabled")]
pub fn escrow_release_to(payee: Address) -> bool {
    let payee_a = template_var::<Address>("PAYEE_A");
    let payee_b = template_var::<Address>("PAYEE_B");
    tx::type_enum() == TxnType::Payment as u64
        && (payee == payee_a || payee == payee_b)
        && tx::receiver() == payee
        && tx::fee() <= global::min_txn_fee()
        && tx::rekey_to() == global::zero_address()
        && tx::close_remainder_to() == global::zero_address()
}
