//! Phase 3 fixture: `#[puya_sdk::packed]` struct lowering (`extract`/`extract_uint64`/
//! `extract_uint32`/`getbyte`/`replace3`/`setbyte`) and zero-overhead `BoxMap` storage.
#![no_std]

use puya_sdk::{Address, BoxMap, approval, assert, packed, tx};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[packed]
#[derive(Copy, Clone)]
pub struct UserRecord {
    pub owner: Address,
    pub balance: u64,
    pub nonce: u32,
    pub active: bool,
}

#[inline(never)]
fn update_record(mut rec: UserRecord, bonus: u64) -> UserRecord {
    if rec.active {
        rec.balance += bonus;
        rec.nonce += 1;
    } else {
        rec.active = true;
    }
    rec
}

#[approval]
pub fn approval() -> u64 {
    let table: BoxMap<Address, UserRecord> = BoxMap::new(b"u:");
    let sender = tx::sender();
    let rec = UserRecord {
        owner: sender,
        balance: 500,
        nonce: 1,
        active: true,
    };
    let updated = update_record(rec, 250);
    table.set(sender, updated);
    let loaded = table.get(sender);
    assert(loaded.owner == sender);
    loaded.balance + (loaded.nonce as u64)
}
