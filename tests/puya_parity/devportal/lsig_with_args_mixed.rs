#![no_std]

use avm_sdk::{Address, DynamicBytes, TxnType, crypto, global, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig(name = "MixedArgsLsig", avm_version = 11)]
pub fn mixed_args(amount: u64, recipient: Address, note: DynamicBytes) -> u64 {
    avm_sdk::assert(tx::type_enum() == TxnType::Payment as u64);
    avm_sdk::assert(tx::receiver() == recipient);
    avm_sdk::assert(tx::amount() >= amount);
    avm_sdk::assert(tx::note() == note.native());
    avm_sdk::assert(tx::fee() <= global::min_txn_fee());
    avm_sdk::assert(tx::rekey_to() == global::zero_address());
    avm_sdk::assert(tx::close_remainder_to() == global::zero_address());

    let digest = crypto::sha256(lsig::arg(0).concat(lsig::arg(1)).concat(lsig::arg(2)));
    avm_sdk::assert(tx::lease() == digest);
    1
}
