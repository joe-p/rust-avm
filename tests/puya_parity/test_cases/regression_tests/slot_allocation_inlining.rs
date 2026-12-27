#![no_std]

use avm_sdk::{ReferenceArray, approval, clear, ensure_budget, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    ensure_budget(800);
    do_something_with_array();
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

fn do_something_with_array() {
    let mut arr = ReferenceArray::<u64>::new();
    append_to_array(&mut arr);
    avm_sdk::assert(arr.len() == 32);
}

#[inline(never)]
fn append_to_array(arr: &mut ReferenceArray<u64>) {
    let sender = tx::sender().as_bytes();
    let mut i = 0u64;
    while i < 32 {
        arr.push(sender.get_byte(i) as u64);
        i += 1;
    }
}
