#![no_std]

use avm_sdk::{Bytes, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn get_a_value() -> u64 {
    42
}

#[contract]
pub struct Unassigned;

#[contract]
impl Unassigned {
    #[method]
    pub fn discard_op(&self) {
        let _ = Bytes::bzero(10);
    }

    #[method]
    pub fn discard_subroutine(&self) {
        let _ = get_a_value();
    }

    #[method]
    pub fn discard_constants(&self) {
        let _ = Bytes::empty();
        let _ = 0u64;
        let _ = true;
    }
}
