#![no_std]

use avm_sdk::{assert, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct CheckCompiledSig;

#[avm_macros::contract]
impl CheckCompiledSig {
    #[avm_macros::method]
    pub fn check_sig_with_logic_sig_only_op_compiles(&self) {
        // Compile-time folded LogicSig address (`SHA-512/256("Program" || bytecode)`).
        let sig_addr = avm_macros::logicsig_address!("0b810143");
        assert(tx::sender() == sig_addr);
    }
}
