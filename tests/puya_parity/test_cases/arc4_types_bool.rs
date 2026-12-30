#![no_std]

use puya_sdk::arc4::Bool;
use puya_sdk::{Bytes, DynamicArray, StaticArray, approval, assert, clear, tx};

#[inline(never)]
fn get_arr() -> DynamicArray<Bool> {
    DynamicArray::new()
}

fn test_stuff(t: Bool, f: Bool) {
    assert(t == Bool::new(t.native()));
    assert(f == Bool::new(f.native()));
    assert(t == true);
    assert(true == t);
    assert(f == false);
    assert(false == f);
    assert(t != false);
    assert(false != t);
    assert(f != true);
    assert(true != f);
}

#[approval]
pub fn approval() -> u64 {
    let t = Bool::new(true);
    let f = Bool::new(false);
    let cond = Bool::new(tx::num_app_args() == 0);
    assert(cond.native() == (tx::num_app_args() == 0));

    test_stuff(t, f);

    let s12 = StaticArray::<Bool, 12>::from((t, t, t, t, t, t, t, t, t, t, t, t));
    assert(s12.as_bytes() == Bytes::from_slice(puya_sdk::hex!("fff0")));
    assert(s12.get(0) == true);
    assert(s12.get_neg(1) == true);

    let d3 = DynamicArray::<Bool>::from((t, f, t));
    assert(d3.as_bytes() == Bytes::from_slice(puya_sdk::hex!("0003a0")));

    let mut d_ext = get_arr();
    d_ext.extend(DynamicArray::from((t, f, t, f, t)));
    assert(d_ext.as_bytes() == Bytes::from_slice(puya_sdk::hex!("0005a8")));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
