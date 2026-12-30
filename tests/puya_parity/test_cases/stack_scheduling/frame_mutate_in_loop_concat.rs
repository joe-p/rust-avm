#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let mut result = Bytes::empty();
    let sep = Bytes::from_slice(b",");
    let n = tx::num_app_args();
    let mut i = 0u64;
    while i < n {
        result = result.concat(sep).concat(tx::app_arg(i));
        i += 1;
    }
    log(result);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
