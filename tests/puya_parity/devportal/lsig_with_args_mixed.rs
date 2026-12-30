#![no_std]

use puya_sdk::{Address, DynamicBytes, TxnType, assert, crypto, global, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig(name = "MixedArgsLsig", avm_version = 11)]
pub fn mixed_args(amount: u64, recipient: Address, note: DynamicBytes) -> u64 {
    assert(tx::type_enum() == TxnType::Payment as u64);
    assert(tx::receiver() == recipient);
    assert(tx::amount() >= amount);
    assert(tx::note() == note.native());
    assert(tx::fee() <= global::min_txn_fee());
    assert(tx::rekey_to() == global::zero_address());
    assert(tx::close_remainder_to() == global::zero_address());

    let digest = crypto::sha256(lsig::arg(0).concat(lsig::arg(1)).concat(lsig::arg(2)));
    assert(tx::lease() == digest);
    1
}
