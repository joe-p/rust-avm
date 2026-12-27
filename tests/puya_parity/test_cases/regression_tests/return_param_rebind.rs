#![no_std]

use avm_sdk::{Array, approval, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let arr = Array::from((1u64,));
    avm_sdk::assert(copy_then_append(arr) == 2);
    avm_sdk::assert(arr.len() == 1);
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

fn copy_then_append(mut arr: Array<u64>) -> u64 {
    // Rebinding a copied array param must not mutate the caller's array.
    arr = arr.copy();
    arr.push(2);
    arr.len()
}
