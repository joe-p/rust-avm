#![no_std]

use puya_sdk::{AvmString, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct IfElseExample;

#[contract]
impl IfElseExample {
    #[method]
    pub fn is_rich(&self, account_balance: u64) -> AvmString {
        if account_balance > 1000 {
            AvmString::from_str("This account is rich!")
        } else if account_balance > 100 {
            AvmString::from_str("This account is doing well.")
        } else {
            AvmString::from_str("This account is poor :(")
        }
    }

    #[method]
    pub fn is_even(&self, number: u64) -> AvmString {
        if number % 2 == 0 {
            AvmString::from_str("Even")
        } else {
            AvmString::from_str("Odd")
        }
    }
}
