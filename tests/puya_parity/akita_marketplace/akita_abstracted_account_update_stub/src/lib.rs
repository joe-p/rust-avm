#![no_std]

use avm_sdk::String;

#[path = "../../common.rs"]
mod common;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AbstractedAccountUpdateStub",
    avm_version = "13",
    autosalt = "false"
)]
pub struct AbstractedAccountUpdateStub;

#[avm_sdk::contract(name = "AbstractedAccountUpdateStub")]
impl AbstractedAccountUpdateStub {
    #[avm_sdk::method]
    pub fn update(&self, version: String) {
        let _ = version;
    }
}
