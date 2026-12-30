#![no_std]

use puya_sdk::{
    Address, Bytes, GlobalState, BigUInt, address, approval, clear, log, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn match_uint64(x: u64) {
    match x {
        0 | 123 => log(Bytes::from_slice(b"Hello zero or 123")),
        10 => log(Bytes::from_slice(b"Hello ten")),
        _ => {}
    }
}

fn match_biguint(x: BigUInt) {
    if x == BigUInt::from_u64(10) {
        log(Bytes::from_slice(b"Hello There biguint"));
    }
}

fn match_bytes(x: Bytes) {
    if x == Bytes::empty() {
        log(Bytes::from_slice(b"Hello bytes"));
    } else if x == Bytes::from_slice(b"10") {
        log(Bytes::from_slice(b"Hello 10 bytes"));
    }
}

fn match_address(a: Address) {
    let known = address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");
    if a == Address::zero() {
        log(Bytes::from_slice(b"Hello zero"));
    } else if a == known {
        log(Bytes::from_slice(b"Hello known"));
    }
}

fn match_attributes(x: u64, case_one: GlobalState<u64>, case_two: GlobalState<u64>) {
    if x == case_one.get() {
        log(Bytes::from_slice(b"Hello one"));
    } else if x == case_two.get() {
        log(Bytes::from_slice(b"Hello two"));
    }
}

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
    match_biguint(BigUInt::from_u64(n) * BigUInt::from_u64(10));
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
