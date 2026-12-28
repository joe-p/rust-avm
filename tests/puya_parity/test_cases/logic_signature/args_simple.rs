#![no_std]

use avm_sdk::{Arc4Codec, Bytes, gtxn, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig]
pub fn args_simple(
    mut arg0: u64,
    pay: gtxn::PaymentTransaction,
    mut arg1: Bytes,
    mut arg2: bool,
    app_call: gtxn::ApplicationCallTransaction,
) -> u64 {
    avm_sdk::assert(arg0 == u64::arc4_decode_unchecked(lsig::arg(0)));
    avm_sdk::assert(arg1 == Bytes::arc4_decode_unchecked(lsig::arg(1)));
    avm_sdk::assert(arg2 == (lsig::arg(2).as_u64() != 0));

    avm_sdk::assert(pay.group_index() == tx::group_index() - 2);
    avm_sdk::assert(app_call.group_index() == tx::group_index() - 1);

    if arg0 < 10 {
        arg0 = 10;
    }
    arg1 = arg1.concat(Bytes::from_str("suffix"));
    arg2 = !arg2;

    avm_sdk::assert(arg0 >= 10);
    avm_sdk::assert(arg1.len() > 0);

    if arg2 {
        arg0 += arg1.len();
    }
    arg0
}
