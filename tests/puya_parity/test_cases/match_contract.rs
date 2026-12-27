#![no_std]

use avm_sdk::{
    Address, Bytes, GlobalState, UInt512, address, approval, clear, log, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn match_uint64(x: u64) {
    match x {
        0 | 123 => log(Bytes::from_slice(b"Hello zero or 123")),
        10 => log(Bytes::from_slice(b"Hello ten")),
        _ => {}
    }
}

#[inline(never)]
fn match_biguint(x: UInt512) {
    if x == UInt512::from_u64(10) {
        log(Bytes::from_slice(b"Hello There biguint"));
    }
}

#[inline(never)]
fn match_bytes(x: Bytes) {
    if x == Bytes::empty() {
        log(Bytes::from_slice(b"Hello bytes"));
    } else if x == Bytes::from_slice(b"10") {
        log(Bytes::from_slice(b"Hello 10 bytes"));
    }
}

#[inline(never)]
fn match_address(a: Address) {
    let known = address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");
    if a == Address::zero() {
        log(Bytes::from_slice(b"Hello zero"));
    } else if a == known {
        log(Bytes::from_slice(b"Hello known"));
    }
}

#[inline(never)]
fn match_attributes(x: u64, case_one: GlobalState<u64>, case_two: GlobalState<u64>) {
    if x == case_one.get() {
        log(Bytes::from_slice(b"Hello one"));
    } else if x == case_two.get() {
        log(Bytes::from_slice(b"Hello two"));
    }
}

#[inline(never)]
fn match_bools(b: bool) {
    match b {
        true => log(Bytes::from_slice(b"Hello True")),
        false => log(Bytes::from_slice(b"Hello False")),
    }
}

#[approval]
pub fn approval() -> bool {
    let case_one = GlobalState::<u64>::new(b"case_one");
    let case_two = GlobalState::<u64>::new(b"case_two");
    case_one.set(1);
    case_two.set(2);

    let n = tx::num_app_args();
    match_uint64(n);
    match_biguint(UInt512::from_u64(n) * UInt512::from_u64(10));
    if n > 0 {
        match_bytes(tx::app_arg(0));
    }
    match_address(tx::sender());
    match_attributes(n, case_one, case_two);
    match_bools(n > 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
