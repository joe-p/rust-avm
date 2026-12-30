//! Phase 3 fixture: `puya-sdk` opaque types (`Bytes`, `Address`, `BigUInt`),
//! storage (`GlobalState`, `BoxMap`), transaction/global fields, inner txns, and crypto.
#![no_std]

use puya_sdk::{
    Address, BigUInt, BoxMap, Bytes, GlobalState, approval, crypto, global, tx,
};
use puya_sdk::arc4::AbiPayment;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let counter: GlobalState<u64> = GlobalState::new(b"counter");
    let deposits: BoxMap<Address, u64> = BoxMap::new(b"dep_");

    let sender = tx::sender();
    let cur = counter.get();
    let next = cur + 1;
    counter.set(next);

    let prev_dep = deposits.get(sender);
    let new_dep = prev_dep + tx::amount();
    deposits.set(sender, new_dep);

    let big_sum = BigUInt::from_u64(next) + BigUInt::from_u64(global::round());
    let digest = crypto::sha256(big_sum.as_bytes().concat(Bytes::from_str("ok")));
    digest.log();

    if new_dep > 1000 {
        AbiPayment::new(sender, 100).submit();
    }

    1
}
