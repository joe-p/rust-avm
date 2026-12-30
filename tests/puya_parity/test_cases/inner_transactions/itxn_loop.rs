#![no_std]

use puya_sdk::{Bytes, OnCompletion, TxnType, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const ALWAYS_APPROVE: &[u8] = &[0x09, 0x81, 0x01];

#[puya_macros::approval]
pub extern "C" fn approval() -> u64 {
    let note = Bytes::from_str("ABCDE");
    let prog = Bytes::from_slice(ALWAYS_APPROVE);
    let mut cur_note = Bytes::empty();
    let mut nargs: u64 = 0;

    let mut i: u64 = 0;
    while i < 4 {
        let i_note = note.extract(0, i);
        if i == 1 {
            cur_note = i_note;
            nargs = 1;
        } else if i == 2 {
            cur_note = i_note;
            nargs = 2;
        } else if i == 3 {
            cur_note = i_note;
            nargs = 3;
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_note(cur_note);
        if nargs == 1 {
            itxn::field_application_args(Bytes::from_str("1"));
        } else if nargs == 2 {
            itxn::field_application_args(Bytes::from_str("2"));
            itxn::field_application_args(Bytes::from_str("1"));
        } else if nargs == 3 {
            itxn::field_application_args(Bytes::from_str("3"));
            itxn::field_application_args(Bytes::from_str("2"));
            itxn::field_application_args(Bytes::from_str("1"));
        }
        itxn::field_fee(0);
        itxn::submit();
        puya_sdk::log(itxn::note());
        puya_sdk::log(Bytes::from_u64(itxn::num_app_args()));
        i += 1;
    }
    1
}

#[puya_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
