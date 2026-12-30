#![no_std]

use puya_sdk::{assert, crypto, global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct Issue434;

#[puya_sdk::contract]
impl Issue434 {
    #[puya_sdk::method]
    pub fn method(&self, c: u64) {
        while global::opcode_budget() > 350 {
            assert(crypto::sha3_256(tx::sender().as_bytes()) != tx::sender().as_bytes());
        }

        let x = if c > 0 { c + 2 } else { c + 2 };
        assert(x - 2 == c);
    }
}
