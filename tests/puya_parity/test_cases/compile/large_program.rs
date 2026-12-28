#![no_std]

use avm_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

fn get_big_bytes() -> Bytes {
    Bytes::bzero(4096)
}

#[avm_macros::contract]
pub struct LargeProgram;

#[avm_macros::contract]
impl LargeProgram {
    #[avm_macros::method]
    pub fn get_big_bytes_length(&self) -> u64 {
        get_big_bytes().len()
    }

    #[avm_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}
}
