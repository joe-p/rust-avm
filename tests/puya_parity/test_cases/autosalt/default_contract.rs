#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract(avm_version = 13)]
pub struct DefaultContract;

#[puya_macros::contract]
impl DefaultContract {
    #[puya_macros::method]
    pub fn noop(&self) {}
}
