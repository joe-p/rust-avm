#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct Orphan;

#[avm_sdk::contract]
impl Orphan {}
