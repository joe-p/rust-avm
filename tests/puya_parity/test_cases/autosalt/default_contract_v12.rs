#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract(avm_version = 12)]
pub struct DefaultContractV12;

#[puya_macros::contract]
impl DefaultContractV12 {
    #[puya_macros::method]
    pub fn noop(&self) {}
}
