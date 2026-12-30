#![no_std]

use puya_sdk::gtxn::TransactionBase;
use puya_sdk::{TxnType, assert, gtxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct VerifierContract;

#[puya_macros::contract]
impl VerifierContract {
    #[puya_macros::method]
    pub fn verify(&self) {
        let mut i: u64 = 0;
        let cur = tx::group_index();
        while i < cur {
            let t = gtxn::Transaction::from_group_index(i);
            assert(t.type_enum() == TxnType::Payment as u64);
            i += 1;
        }
    }
}
