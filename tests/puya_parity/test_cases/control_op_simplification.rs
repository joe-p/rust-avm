#![no_std]

use puya_sdk::{approval, clear, log_val, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let mut do_log = false;
    match tx::num_app_args() {
        1 | 3 => {
            do_log = true;
        }
        _ => {}
    }
    if do_log {
        log_val(tx::num_app_args());
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
