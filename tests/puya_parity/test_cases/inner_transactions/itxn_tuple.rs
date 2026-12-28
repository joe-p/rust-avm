#![no_std]

use avm_sdk::{itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[derive(Copy, Clone)]
struct PaymentResult {
    amount: u64,
}

#[derive(Copy, Clone)]
struct Hmmm {
    _foo: u64,
    bar: PaymentResult,
}

#[avm_macros::contract]
pub struct ItxnNamedTuple;

#[avm_macros::contract]
impl ItxnNamedTuple {
    #[avm_macros::method]
    pub fn named_tuple_itxn(&self, amt: u64) {
        itxn::pay(tx::sender(), amt);
        let hmm = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        };
        avm_sdk::assert(hmm.bar.amount == 0);
    }

    #[avm_macros::method]
    pub fn named_tuple_itxn2(&self, amt: u64) {
        itxn::pay(tx::sender(), amt);
        let txn = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        }
        .bar;
        avm_sdk::assert(txn.amount == 0);
    }

    #[avm_macros::method]
    pub fn named_tuple_itxn3(&self, amt: u64) {
        itxn::pay(tx::sender(), amt);
        let hmmm = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        };
        let txn = hmmm.bar;
        avm_sdk::assert(txn.amount == 0);
    }
}
