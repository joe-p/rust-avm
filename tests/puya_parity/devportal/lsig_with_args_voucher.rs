#![no_std]

use puya_sdk::{Address, Arc4Codec, TxnType, crypto, global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct Voucher {
    pub recipient: Address,
    pub max_amount: u64,
    pub expires_at: u64,
}

#[puya_macros::logicsig]
pub fn voucher_redeem(voucher: Voucher) -> bool {
    tx::type_enum() == TxnType::Payment as u64
        && tx::receiver() == voucher.recipient
        && tx::amount() <= voucher.max_amount
        && tx::last_valid() == voucher.expires_at
        && tx::lease() == crypto::sha256(voucher.arc4_encode())
        && tx::fee() <= global::min_txn_fee()
        && tx::rekey_to() == global::zero_address()
        && tx::close_remainder_to() == global::zero_address()
}
