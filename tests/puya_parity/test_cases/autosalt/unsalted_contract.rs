#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract(avm_version = 13, autosalt = false)]
pub struct UnsaltedContract;

#[avm_macros::contract]
impl UnsaltedContract {
    #[avm_macros::method]
    pub fn noop(&self) {}
}
