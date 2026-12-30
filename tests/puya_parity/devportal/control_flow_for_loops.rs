#![no_std]

use puya_sdk::{assert, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct ForLoopsExample;

#[contract]
impl ForLoopsExample {
    #[method]
    pub fn for_loop(&self) -> [u8; 4] {
        let mut array = [0u8; 4];
        let mut idx = 0usize;
        let mut item = 4u64;
        while item > 0 {
            item -= 1;
            array[idx] = item as u8;
            idx += 1;
        }
        let mut x = 0u64;
        let mut i = 1u64;
        while i < 5 {
            x += i;
            i += 1;
        }
        assert(x == 10);
        array
    }
}
