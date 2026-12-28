#![no_std]

use avm_sdk::arc4::Bool;
use avm_sdk::{Bytes, DynamicArray, StaticArray, approval, clear, tx};

#[inline(never)]
fn get_arr() -> DynamicArray<Bool> {
    DynamicArray::new()
}

fn test_stuff(t: Bool, f: Bool) {
    avm_sdk::assert(t == Bool::new(t.native()));
    avm_sdk::assert(f == Bool::new(f.native()));
    avm_sdk::assert(t == true);
    avm_sdk::assert(true == t);
    avm_sdk::assert(f == false);
    avm_sdk::assert(false == f);
    avm_sdk::assert(t != false);
    avm_sdk::assert(false != t);
    avm_sdk::assert(f != true);
    avm_sdk::assert(true != f);
}

#[approval]
pub fn approval() -> u64 {
    let t = Bool::new(true);
    let f = Bool::new(false);
    let cond = Bool::new(tx::num_app_args() == 0);
    avm_sdk::assert(cond.native() == (tx::num_app_args() == 0));

    test_stuff(t, f);

    let s12 = StaticArray::<Bool, 12>::from((t, t, t, t, t, t, t, t, t, t, t, t));
    avm_sdk::assert(s12.as_bytes() == Bytes::from_slice(avm_sdk::hex!("fff0")));
    avm_sdk::assert(s12.get(0) == true);
    avm_sdk::assert(s12.get_neg(1) == true);

    let d3 = DynamicArray::<Bool>::from((t, f, t));
    avm_sdk::assert(d3.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0003a0")));

    let mut d_ext = get_arr();
    d_ext.extend(DynamicArray::from((t, f, t, f, t)));
    avm_sdk::assert(d_ext.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0005a8")));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
