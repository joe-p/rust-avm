#![no_std]

use puya_sdk::{Bytes, GlobalState, contract, init, method};

#[contract(state_totals(global_uints = 16, global_bytes = 8, local_uints = 4))]
pub struct ContractWithStateReservation {
    pub counter: GlobalState<u64>,
    pub label: GlobalState<Bytes>,
}

#[contract]
impl ContractWithStateReservation {
    #[init]
    pub fn init(&mut self) {
        self.counter.set(0);
        self.label.set(Bytes::empty());
    }

    #[method]
    pub fn increment(&self) -> u64 {
        let next = self.counter.get() + 1;
        self.counter.set(next);
        next
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
