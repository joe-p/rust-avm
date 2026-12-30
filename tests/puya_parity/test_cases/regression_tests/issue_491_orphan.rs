#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct Orphan;

#[puya_sdk::contract]
impl Orphan {}
