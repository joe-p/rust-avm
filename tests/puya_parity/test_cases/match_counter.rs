#![no_std]

use puya_sdk::{GlobalState, OnCompletion, approval, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let counter = GlobalState::<u64>::new(b"counter");
    if tx::application_id() == 0 {
        counter.set(0);
    }
    let oc = tx::on_completion();
    if oc == OnCompletion::NoOp as u64 {
        counter.set(counter.get() + 1);
        true
    } else {
        false
    }
}

#[clear]
pub fn clear() -> bool {
    true
}
