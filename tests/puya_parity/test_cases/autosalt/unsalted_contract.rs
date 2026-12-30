#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract(avm_version = 13, autosalt = false)]
pub struct UnsaltedContract;

#[puya_macros::contract]
impl UnsaltedContract {
    #[puya_macros::method]
    pub fn noop(&self) {}
}
