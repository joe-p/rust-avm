#![no_std]

use avm_sdk::{Bytes, GlobalState, approval, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn join_log_and_return(left: Bytes, right: Bytes) -> Bytes {
    let joined = left + right;
    log(joined);
    joined
}

#[approval]
pub fn approval() -> bool {
    let state1 = GlobalState::<Bytes>::new(b"state1");
    let state2 = GlobalState::<Bytes>::new(b"state2");

    if tx::application_id() == 0 {
        let val = join_log_and_return(
            Bytes::from_slice(b"Hello, world!"),
            Bytes::from_str("👋"),
        );
        state1.set(val);
        state2.set(val);
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
