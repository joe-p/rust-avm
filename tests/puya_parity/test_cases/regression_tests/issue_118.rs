#![no_std]

use puya_sdk::{DynamicArray, arc4, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct Issue118;

#[puya_sdk::contract]
impl Issue118 {
    #[puya_sdk::method]
    pub fn verify(&self, values: DynamicArray<arc4::UInt256>) -> (arc4::Bool, arc4::String) {
        let val1 = arc4::Bool::new(tx::num_app_args() != 0);
        if values.len() != 2 {
            return (val1, arc4::String::from_str(""));
        }
        (val1, arc4::String::from_str(""))
    }
}
