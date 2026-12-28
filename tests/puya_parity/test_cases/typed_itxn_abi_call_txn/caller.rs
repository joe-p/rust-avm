#![no_std]

use avm_sdk::{AppId, Arc4Codec, Bytes, TxnType, arc4, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[inline(always)]
fn submit_acfg_and_call(app: AppId, selector: &[u8; 4], a: Bytes, b: Bytes, note: Option<Bytes>) {
    itxn::begin();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_unit_name(Bytes::from_str("TST"));
    itxn::field_config_asset_name(Bytes::from_str("TEST"));
    itxn::field_config_asset_total(1);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_application_args(Bytes::from_slice(selector));
    itxn::field_application_args(a.arc4_encode());
    itxn::field_application_args(b.arc4_encode());
    if let Some(n) = note {
        itxn::field_note(n);
    }
    itxn::field_fee(0);
    itxn::submit();
}

/// Mirrors `test_cases/typed_itxn_abi_call_txn/caller.py`: `itxn.abi_call(...).submit()`
/// only decodes `itxn LastLog` when `.result` is actually accessed.
#[avm_macros::contract]
pub struct Caller;

#[avm_macros::contract]
impl Caller {
    #[avm_macros::method]
    pub fn test_call_with_txn(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            avm_macros::selector!("call_with_txn(byte[],txn,byte[])uint64"),
            a,
            b,
            None,
        );
        let asset_id = arc4::abi_return::<u64>();
        avm_sdk::assert(asset_id != 0);
    }

    #[avm_macros::method]
    pub fn test_call_with_acfg(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            avm_macros::selector!("call_with_acfg(byte[],acfg,byte[])uint64"),
            a,
            b,
            None,
        );
    }

    #[avm_macros::method]
    pub fn test_call_with_infer(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            avm_macros::selector!("call_with_acfg(byte[],acfg,byte[])uint64"),
            a,
            b,
            None,
        );
    }

    #[avm_macros::method]
    pub fn test_call_with_acfg_no_return(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            avm_macros::selector!("call_with_acfg_no_return(byte[],acfg,byte[])void"),
            a,
            b,
            Some(Bytes::from_str("1")),
        );
        let note = itxn::note();
        avm_sdk::assert(note == Bytes::from_str("1"));
        let note_copy = note;
        avm_sdk::assert(note_copy == note);
        let asset_id = itxn::group_created_asset_id(0).0;
        avm_sdk::assert(asset_id != 0);
    }
}
