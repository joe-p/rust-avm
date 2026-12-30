#![no_std]

use puya_sdk::arc4;
use puya_sdk::{contract, method};

#[contract(name = "OnChainName")]
pub struct ContractWithCustomName;

#[contract(name = "OnChainName")]
impl ContractWithCustomName {
    #[method]
    pub fn hello(&self) -> arc4::String {
        arc4::String::from_str("hello")
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
