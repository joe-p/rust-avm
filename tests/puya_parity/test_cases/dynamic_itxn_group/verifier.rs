#![no_std]

use avm_sdk::gtxn::TransactionBase;
use avm_sdk::{TxnType, gtxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct VerifierContract;

#[avm_macros::contract]
impl VerifierContract {
    #[avm_macros::method]
    pub fn verify(&self) {
        let mut i: u64 = 0;
        let cur = tx::group_index();
        while i < cur {
            let t = gtxn::Transaction::from_group_index(i);
            avm_sdk::assert(t.type_enum() == TxnType::Payment as u64);
            i += 1;
        }
    }
}
