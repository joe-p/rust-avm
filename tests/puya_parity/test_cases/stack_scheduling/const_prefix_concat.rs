#![no_std]

use avm_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let prefix = Bytes::from_slice(b"log:");
    let value = Bytes::from_u64(tx::num_app_args());
    log(prefix.concat(value));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
