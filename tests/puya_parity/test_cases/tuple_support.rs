#![no_std]

use avm_sdk::{Bytes, GlobalState, approval, clear, log_val, ops};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let state = GlobalState::<u64>::new(b"state");
    state.set(0);

    let total = add_three_values((101, 102, 103));
    log_val(total);

    let (a, b) = (1u64, 2u64);
    let (did_overflow, sum) = ops::addw(a, b);
    state.set(sum);
    avm_sdk::assert(did_overflow == 0);

    let ab = (a, b);
    avm_sdk::assert(ab.1 == ab.1);
    let result = ops::addw(a, b);
    avm_sdk::assert(result.0 == 0);

    let c = 3u64;
    let d = 3u64;
    let ((a2, b2), cd, ab2) = (ab, (c, d), ab);
    let tup = if a == b { ab2 } else { cd };
    avm_sdk::assert(a2 == a);
    avm_sdk::assert(b2 == b);
    avm_sdk::assert(cd.0 == tup.0);
    avm_sdk::assert(cd.1 == tup.1);

    let (m, n) = get_tuple(a, b);
    avm_sdk::assert((m, n) == (a, b));

    log_val(bytes_combine((
        Bytes::from_slice(b"Hello, "),
        Bytes::from_slice(b"world!"),
    )));

    let max_u64 = u64::MAX;
    let (hi, mid, lo) = addw2(ops::addw(max_u64, max_u64), ops::addw(a, b));
    log_val(hi);
    log_val(mid);
    log_val(lo);

    log_val(bytes_multiply((Bytes::from_slice(b"na"), 5)));
    test_tuple_swap(0);
    slicing((1, 2, 3, 4, 5, 6, 7, 8));
    bin_ops();

    let _ = non_empty_tuple();
    log_val(Bytes::from_slice(b"not empty"));
    let _ = (get_uint_with_side_effect(),);
    log_val(Bytes::from_slice(b"not empty2"));
    single_tuple();

    let x: (u64, Bytes) = (0, Bytes::empty());
    avm_sdk::assert(x.0 == 0);
    avm_sdk::assert(x.1 == Bytes::empty());
    test_empty();
    a + b
}

#[clear]
pub fn clear() -> u64 {
    0
}

fn get_tuple(a: u64, b: u64) -> (u64, u64) {
    (a, b)
}

fn single_tuple() {
    let tup = (1u64,);
    avm_sdk::assert(tup.0 == 1);
}

fn get_uint_with_side_effect() -> u64 {
    log_val(Bytes::from_slice(b"get_uint_with_side_effect called"));
    4
}

fn non_empty_tuple() -> (u64, u64) {
    log_val(Bytes::from_slice(b"non_empty_tuple called"));
    (4, 2)
}

fn bin_ops() {
    let a = (1u64, 1u64, 1u64);
    avm_sdk::assert(a.0 == 1);
    avm_sdk::assert(a.1 == 1);
    avm_sdk::assert(a.2 == 1);

    let tup = (1u64, 2u64);
    let b = (tup.0, tup.1, tup.0, tup.1, tup.0, tup.1);
    avm_sdk::assert(b.0 == 1);
    avm_sdk::assert(b.1 == 2);
    avm_sdk::assert(b.2 == 1);
    avm_sdk::assert(b.3 == 2);
    avm_sdk::assert(b.4 == 1);
    avm_sdk::assert(b.5 == 2);

    let c = (1u64, Bytes::from_slice(b"2"), 3u64);
    avm_sdk::assert(c.0 == 1);
    avm_sdk::assert(c.1 == Bytes::from_slice(b"2"));
    avm_sdk::assert(c.2 == 3);

    let d = (tup.0, tup.1, tup.0, tup.1);
    avm_sdk::assert(d.0 == 1);
    avm_sdk::assert(d.1 == 2);
    avm_sdk::assert(d.2 == 1);
    avm_sdk::assert(d.3 == 2);
}

fn bytes_combine(arg: (Bytes, Bytes)) -> Bytes {
    let (a, b) = arg;
    a.concat(b)
}

fn bytes_multiply(arg: (Bytes, u64)) -> Bytes {
    let (b, count) = arg;
    let mut result = Bytes::empty();
    let mut i = 0u64;
    while i < count {
        result = result.concat(b);
        i += 1;
    }
    result
}

fn add_three_values(values: (u64, u64, u64)) -> u64 {
    values.0 + values.1 + values.2
}

fn addw2(a: (u64, u64), b: (u64, u64)) -> (u64, u64, u64) {
    let (a_hi, a_lo) = a;
    let (b_hi, b_lo) = b;
    let (lo_carry, c_lo) = ops::addw(a_lo, b_lo);
    let (hi_carry1, c_mid) = ops::addw(a_hi, b_hi);
    let (hi_carry2, c_mid) = ops::addw(c_mid, lo_carry);
    let (did_overflow, c_hi) = ops::addw(hi_carry1, hi_carry2);
    avm_sdk::assert(did_overflow == 0);
    (c_hi, c_mid, c_lo)
}

fn test_tuple_swap(zero: u64) {
    let mut a = zero + 1;
    let mut b = zero + 2;
    let tmp = (b, a);
    a = tmp.0;
    b = tmp.1;
    avm_sdk::assert(a == 2);
    avm_sdk::assert(b == 1);
}

fn slicing(values: (u64, u64, u64, u64, u64, u64, u64, u64)) {
    let one_to_three = (values.0, values.1, values.2);
    avm_sdk::assert(add_three_values(one_to_three) == values.0 + values.1 + values.2);
    let mid_slice = (one_to_three.1,);
    avm_sdk::assert(mid_slice.0 == one_to_three.1);
    avm_sdk::assert(one_to_three == (one_to_three.0, one_to_three.1, one_to_three.2));
}

fn test_empty() {
    let empty = ();
    let empty2 = empty;
    let () = empty;
    let () = ();
    let _ = empty2;
}
