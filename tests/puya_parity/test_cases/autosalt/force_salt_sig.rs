#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig(avm_version = 13, autosalt = true)]
pub fn force_salt_sig() -> u64 {
    1
}
