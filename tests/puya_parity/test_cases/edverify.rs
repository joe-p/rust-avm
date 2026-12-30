#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, crypto, log, tx};

#[approval]
pub fn approval() -> u64 {
    assert(tx::num_app_args() == 3);
    let result = crypto::ed25519_verify_bare(tx::app_arg(0), tx::app_arg(1), tx::app_arg(2));
    log(Bytes::from_u64(result as u64));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
