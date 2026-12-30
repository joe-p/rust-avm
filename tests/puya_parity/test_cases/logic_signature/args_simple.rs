#![no_std]

use puya_sdk::{Arc4Codec, Bytes, assert, gtxn, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig]
pub fn args_simple(
    mut arg0: u64,
    pay: gtxn::PaymentTransaction,
    mut arg1: Bytes,
    mut arg2: bool,
    app_call: gtxn::ApplicationCallTransaction,
) -> u64 {
    assert(arg0 == u64::arc4_decode_unchecked(lsig::arg(0)));
    assert(arg1 == Bytes::arc4_decode_unchecked(lsig::arg(1)));
    assert(arg2 == (lsig::arg(2).as_u64() != 0));

    assert(pay.group_index() == tx::group_index() - 2);
    assert(app_call.group_index() == tx::group_index() - 1);

    if arg0 < 10 {
        arg0 = 10;
    }
    arg1 = arg1.concat(Bytes::from_str("suffix"));
    arg2 = !arg2;

    assert(arg0 >= 10);
    assert(arg1.len() > 0);

    if arg2 {
        arg0 += arg1.len();
    }
    arg0
}
