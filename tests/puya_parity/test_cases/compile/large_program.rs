#![no_std]

use puya_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn get_big_bytes() -> Bytes {
    Bytes::bzero(4096)
}

#[puya_macros::contract]
pub struct LargeProgram;

#[puya_macros::contract]
impl LargeProgram {
    #[puya_macros::method]
    pub fn get_big_bytes_length(&self) -> u64 {
        get_big_bytes().len()
    }

    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}
}
