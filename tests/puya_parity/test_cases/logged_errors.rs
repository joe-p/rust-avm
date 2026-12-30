#![no_std]

use puya_sdk::{contract, logged_assert, logged_err, method};

#[contract]
pub struct LoggedErrorsContract;

#[contract]
impl LoggedErrorsContract {
    #[method]
    pub fn test_logged_errs(&self, arg: u64) {
        logged_assert!(arg != 1, "01");
        logged_assert!(arg != 2, "arg02", error_message = "arg is two");
        logged_assert!(arg != 3, "arg03", prefix = "AER");
        logged_assert!(arg != 4, "arg04", error_message = "arg is 4", prefix = "AER");

        if arg == 5 {
            logged_err!("arg05");
        }
        if arg == 6 {
            logged_err!("06", error_message = "arg was 6");
        }
        if arg == 7 {
            logged_err!("arg07", prefix = "AER");
        }
        if arg == 8 {
            logged_err!("arg08", error_message = "arg is eight (08)", prefix = "AER");
        }

        logged_assert!(
            arg != 9,
            "arg09",
            error_message = "arg is nine",
            desc = "arg should not be nine because...[insert long-winded explanation about the rather tragic implications of the number 9]"
        );
        if arg == 10 {
            logged_err!(
                "arg10",
                desc = "arg should not be ten because...[insert a long-winded explanation about the somewhat less tragic but still not quite OK implications of using the number 10]"
            );
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
