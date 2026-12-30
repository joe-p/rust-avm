#![no_std]

//! Compile-fail regression fixture for non-zero-sized contract shells. The plain `u64` field
//! makes the shell non-ZST, which backend trait-dispatch lowering rejects with a clear
//! diagnostic instead of silently dropping shell data.

use puya_sdk::contract;

#[contract]
pub struct NonZstShell {
    pub value: u64,
}

#[contract]
impl NonZstShell {
    #[method]
    pub fn ping(&self) -> u64 {
        self.value
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
