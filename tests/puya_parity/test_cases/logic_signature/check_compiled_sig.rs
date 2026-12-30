#![no_std]

use puya_sdk::{assert, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct CheckCompiledSig;

#[puya_macros::contract]
impl CheckCompiledSig {
    #[puya_macros::method]
    pub fn check_sig_with_logic_sig_only_op_compiles(&self) {
        // Compile-time folded LogicSig address (`SHA-512/256("Program" || bytecode)`).
        let sig_addr = puya_macros::logicsig_address!("0b810143");
        assert(tx::sender() == sig_addr);
    }
}
