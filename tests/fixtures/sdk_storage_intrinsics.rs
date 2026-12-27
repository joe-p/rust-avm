//! Phase 3 fixture: `avm-sdk` opaque types (`Bytes`, `Address`, `UInt512`),
//! storage (`GlobalState`, `BoxMap`), transaction/global fields, inner txns, and crypto.
#![no_std]

use avm_sdk::{Address, BoxMap, Bytes, GlobalState, UInt512, approval, crypto, global, itxn, tx};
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

    let big_sum = UInt512::from_u64(next) + UInt512::from_u64(global::round());
    let digest = crypto::sha256(big_sum.as_bytes().concat(Bytes::from_str("ok")));
    avm_sdk::assert(digest.len() == 32);

    if new_dep > 1000 {
        itxn::pay(sender, 100);
    }

    1
}
