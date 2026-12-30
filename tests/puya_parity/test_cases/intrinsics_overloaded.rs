#![no_std]

use puya_sdk::{Bytes, GlobalState, assert, contract, init, intrinsics, ops};

#[contract]
pub struct Overloaded {
    key: GlobalState<u64>,
}

#[contract]
impl Overloaded {
    #[init]
    pub fn init(&mut self) {
        self.key.set(0);
    }

    pub fn approval_program(&mut self) -> bool {
        let k = Bytes::from_str("key");
        assert(intrinsics::app_global_get_u64(k) == intrinsics::app_global_get_u64(k));
        assert(self.key.maybe().0 == self.key.maybe().0);
        assert(ops::setbit_u64(0, 0, true) == ops::setbit_u64(0, 0, true));
        assert(ops::select_u64(0, 1, true) == ops::select_u64(1, 0, false));
        assert(!ops::getbit_u64(ops::setbit_u64(u64::MAX, 3, false), 3));
        assert(ops::getbit_u64(ops::setbit_u64(123, 4, true), 4));
        true
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
