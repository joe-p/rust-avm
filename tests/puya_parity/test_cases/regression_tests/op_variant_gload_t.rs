#![no_std]

use avm_sdk::{approval, clear, tx};

#[approval]
pub fn approval() -> u64 {
    tx::gload_u64(256, 0)
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
