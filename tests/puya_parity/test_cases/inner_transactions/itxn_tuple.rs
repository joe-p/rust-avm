#![no_std]

use puya_sdk::arc4::AbiPayment;
use puya_sdk::{assert, itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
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

#[puya_macros::contract]
pub struct ItxnNamedTuple;

#[puya_macros::contract]
impl ItxnNamedTuple {
    #[puya_macros::method]
    pub fn named_tuple_itxn(&self, amt: u64) {
        AbiPayment::new(tx::sender(), amt).submit();
        let hmm = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        };
        assert(hmm.bar.amount == 0);
    }

    #[puya_macros::method]
    pub fn named_tuple_itxn2(&self, amt: u64) {
        AbiPayment::new(tx::sender(), amt).submit();
        let txn = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        }
        .bar;
        assert(txn.amount == 0);
    }

    #[puya_macros::method]
    pub fn named_tuple_itxn3(&self, amt: u64) {
        AbiPayment::new(tx::sender(), amt).submit();
        let hmmm = Hmmm {
            _foo: amt,
            bar: PaymentResult {
                amount: itxn::amount(),
            },
        };
        let txn = hmmm.bar;
        assert(txn.amount == 0);
    }
}
