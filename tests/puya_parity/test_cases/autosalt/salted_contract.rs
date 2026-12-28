#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract(avm_version = 13, autosalt = true)]
pub struct SaltedContract;

#[avm_macros::contract]
impl SaltedContract {
    #[avm_macros::method]
    pub fn noop(&self) {}
}
