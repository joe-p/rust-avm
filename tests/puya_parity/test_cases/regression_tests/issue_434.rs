#![no_std]

use avm_sdk::{crypto, global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct Issue434;

#[avm_sdk::contract]
impl Issue434 {
    #[avm_sdk::method]
    pub fn method(&self, c: u64) {
        while global::opcode_budget() > 350 {
            avm_sdk::assert(crypto::sha3_256(tx::sender().as_bytes()) != tx::sender().as_bytes());
        }

        let x = if c > 0 { c + 2 } else { c + 2 };
        avm_sdk::assert(x - 2 == c);
    }
}
