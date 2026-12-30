#![no_std]

use puya_sdk::{Address, Arc4Codec, Bytes, approval, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let b = tx::sender().as_bytes() + Bytes::from_slice(b"!");
    if tx::num_app_args() == 0 {
        let _ = Address::from_bytes(b);
    } else {
        let _ = Address::arc4_decode(b);
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
