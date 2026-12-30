#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

mod wrong_import_location_sub {
    pub fn get_return_value() -> u64 {
        0
    }
}

use wrong_import_location_sub::get_return_value;

// Intentional blank lines matching Puya's source-location mapping regression test.














#[puya_macros::contract]
pub struct WrongImportLocation;

#[puya_macros::contract]
impl WrongImportLocation {
    #[puya_macros::method]
    pub fn verify(&self) -> u64 {
        get_return_value()
    }
}
