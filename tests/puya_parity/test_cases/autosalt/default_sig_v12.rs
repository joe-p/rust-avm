#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig(avm_version = 12)]
pub fn default_sig_v12() -> u64 {
    2
}
