#![no_std]

use puya_sdk::arc4::Address;
use puya_sdk::{GlobalState, contract, init, method};

#[contract]
pub struct MyContract {
    pub g: GlobalState<Address>,
}

#[contract]
impl MyContract {
    #[init]
    pub fn init(&mut self) {
        self.g.set(Address::default());
    }

    #[method]
    pub fn okay(&self) {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
