#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig(avm_version = 13, autosalt = false)]
pub fn no_salt_sig() -> u64 {
    1
}
