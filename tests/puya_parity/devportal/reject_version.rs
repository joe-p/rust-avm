#![no_std]

use puya_sdk::itxn;
use puya_sdk::{AppId, Arc4Codec, AvmString, Bytes, TxnType, assert, contract, method, selector};

#[contract(avm_version = 12)]
pub struct RejectVersion;

#[contract]
impl RejectVersion {
    #[method]
    pub fn call_pinned(&self, target: AppId, max_version: u64) -> AvmString {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(target);
        itxn::field_reject_version(max_version + 1);
        itxn::field_fee(0);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<DevportalRejectVersionAbiMarker as DevportalRejectVersionAbi>::hello));
        itxn::field_application_args(AvmString::from_str("World").arc4_encode());
        itxn::submit();

        let last = itxn::last_log();
        assert(last.extract(0, 4) == Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]));
        AvmString::arc4_decode(last.extract_from(4))
    }

    #[method]
    pub fn call_checked(&self, target: AppId, unsafe_version: u64) -> AvmString {
        assert(target.version() > unsafe_version);

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(target);
        itxn::field_fee(0);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<DevportalRejectVersionAbiMarker as DevportalRejectVersionAbi>::hello));
        itxn::field_application_args(AvmString::from_str("World").arc4_encode());
        itxn::submit();

        let last = itxn::last_log();
        assert(last.extract(0, 4) == Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]));
        AvmString::arc4_decode(last.extract_from(4))
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DevportalRejectVersionAbi {
    #[puya_sdk::method(name = "hello")]
    fn hello(&self, arg0: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct DevportalRejectVersionAbiMarker;
impl DevportalRejectVersionAbi for DevportalRejectVersionAbiMarker {}

