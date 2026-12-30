#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig(name = "always_allow")]
pub fn some_sig() -> bool {
    true
}
