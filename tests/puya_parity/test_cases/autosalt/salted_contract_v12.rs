#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract(avm_version = 12, autosalt = true)]
pub struct SaltedContractV12;

#[avm_macros::contract]
impl SaltedContractV12 {
    #[avm_macros::method]
    pub fn noop(&self) {}
}
