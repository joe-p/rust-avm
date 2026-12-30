#![no_std]

use puya_sdk::{Bytes, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let a = Bytes::from_slice(&[0u8; 3000]);
    let b = Bytes::from_slice(&[0u8; 2000]);
    if tx::num_app_args() == 0 {
        log(a + b);
    } else if tx::num_app_args() == 1 {
        log(tx::sender().as_bytes() + a + b);
    } else {
        log(a + b + tx::sender().as_bytes());
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
