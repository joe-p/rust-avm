#![no_std]

use avm_sdk::{Bytes, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let b = Bytes::from_slice(&[0xab]);
    let mode = tx::num_app_args();
    if mode == 0 {
        assert(b.extract(0, 5) == Bytes::empty());
    } else if mode == 1 {
        assert(b.extract(5, 1) == Bytes::empty());
    } else {
        assert(b.substring(0, 5) == Bytes::empty());
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
