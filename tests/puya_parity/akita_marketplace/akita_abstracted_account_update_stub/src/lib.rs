#![no_std]

use puya_sdk::String;

#[path = "../../common.rs"]
mod common;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AbstractedAccountUpdateStub",
    avm_version = "13",
    autosalt = "false"
)]
pub struct AbstractedAccountUpdateStub;

#[puya_sdk::contract(name = "AbstractedAccountUpdateStub")]
impl AbstractedAccountUpdateStub {
    #[puya_sdk::method]
    pub fn update(&self, version: String) {
        let _ = version;
    }
}
