#![no_std]

use puya_sdk::{
    Address, Bytes, GlobalState, LocalState, OnCompletion, BigUInt, approval, assert, clear, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn get_sender_with_side_effect(counter: GlobalState<u64>) -> Address {
    counter.set(counter.get() + 1);
    tx::sender()
}

#[approval]
pub fn approval() -> bool {
    let counter = GlobalState::<u64>::new(b"counter");
    let global_uint = GlobalState::<u64>::new(b"global_uint");
    let global_bytes = GlobalState::<Bytes>::new(b"global_bytes");
    let my_uint = LocalState::<u64>::new(b"my_uint");
    let my_bytes = LocalState::<Bytes>::new(b"my_bytes");

    if tx::on_completion() == OnCompletion::OptIn as u64 {
        my_uint.set(tx::sender(), 0);
        my_bytes.set(tx::sender(), Bytes::empty());
    }

    if tx::application_id() != 0 {
        let _big_bytes = BigUInt::from_u64(tx::num_app_args()).as_bytes();
        global_uint.set(global_uint.get() + 1);
        global_bytes.set(global_bytes.get() + Bytes::from_slice(b"a"));

        // Evaluate side-effecting account expression ONCE per augmented op.
        let prev = counter.get();
        let acct1 = get_sender_with_side_effect(counter);
        my_uint.set(acct1, my_uint.get(acct1) + 1);
        assert(counter.get() == prev + 1);

        let acct2 = get_sender_with_side_effect(counter);
        my_uint.set(acct2, my_uint.get(acct2) - 1);
        assert(counter.get() == prev + 2);

        my_bytes.set(tx::sender(), my_bytes.get(tx::sender()) + Bytes::from_slice(b"b"));
    } else {
        counter.set(0);
        global_uint.set(0);
        global_bytes.set(Bytes::empty());
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
