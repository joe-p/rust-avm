#![no_std]

use puya_sdk::{Bytes, assert, contract, scratch, tx};

const TWO: u64 = 2;
const TWENTY: u64 = 20;

#[contract(scratch_slots = "1, 2, 3..20, 5, 25, 50..53:2, 100..105, 110..115")]
pub struct MyContract2;

#[contract]
impl MyContract2 {
    pub fn approval_program(&mut self) -> bool {
        scratch::store_u64(1, if tx::application_id() == 0 { 5 } else { 0 });
        scratch::store_bytes(TWO, Bytes::from_str("Hello World"));
        let mut i = 3u64;
        while i < 20 {
            scratch::store_u64(i, i);
            i += 1;
        }
        assert(scratch::load_u64(1) == 5);
        assert(scratch::load_bytes(2) == Bytes::from_str("Hello World"));
        assert(scratch::load_u64(5) == 5);
        scratch::store_bytes(TWENTY - 1, Bytes::from_str("last"));
        assert(scratch::load_bytes(TWENTY - 1) == Bytes::from_str("last"));
        true
    }

    #[allow(dead_code)]
    fn my_sub(&self) {
        scratch::store_bytes(1, Bytes::from_str("abc"));
        scratch::store_bytes(52, Bytes::from_str("52"));
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
