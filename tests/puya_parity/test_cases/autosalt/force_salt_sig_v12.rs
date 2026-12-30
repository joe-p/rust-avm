#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig(avm_version = 12, autosalt = true)]
pub fn force_salt_sig_v12() -> u64 {
    2
}
