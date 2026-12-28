#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig(name = "always_allow")]
pub fn some_sig() -> bool {
    true
}
