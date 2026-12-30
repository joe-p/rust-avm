#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract(avm_version = 12, autosalt = true)]
pub struct SaltedContractV12;

#[puya_macros::contract]
impl SaltedContractV12 {
    #[puya_macros::method]
    pub fn noop(&self) {}
}
