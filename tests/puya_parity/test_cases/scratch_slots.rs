#![no_std]

use puya_sdk::{Bytes, assert, contract, scratch, tx};

const TWO: u64 = 2;
const TWENTY: u64 = 20;

#[contract(scratch_slots = "1, 2, 3..20")]
pub struct MyContract;

#[contract]
impl MyContract {
    pub fn approval_program(&mut self) -> bool {
        scratch::store_u64(1, if tx::application_id() == 0 { 5 } else { 0 });

        let hello_world = Bytes::from_str("Hello World");
        scratch::store_bytes(TWO, hello_world);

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
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
