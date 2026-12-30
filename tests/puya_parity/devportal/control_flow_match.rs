#![no_std]

use puya_sdk::{AvmString, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct MatchStatements;

#[contract]
impl MatchStatements {
    #[method]
    pub fn get_day(&self, date: u64) -> AvmString {
        match date {
            0 => AvmString::from_str("Monday"),
            1 => AvmString::from_str("Tuesday"),
            2 => AvmString::from_str("Wednesday"),
            3 => AvmString::from_str("Thursday"),
            4 => AvmString::from_str("Friday"),
            5 => AvmString::from_str("Saturday"),
            6 => AvmString::from_str("Sunday"),
            _ => AvmString::from_str("Invalid day"),
        }
    }
}
