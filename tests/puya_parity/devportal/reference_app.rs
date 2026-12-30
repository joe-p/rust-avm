#![no_std]

use puya_sdk::itxn;
use puya_sdk::{AppId, Arc4Codec, Bytes, TxnType, assert, contract, method, selector, template_var};

#[contract]
pub struct ReferenceApp;

#[contract]
impl ReferenceApp {
    #[method]
    pub fn increment_via_inner(&self) -> u64 {
        let app: AppId = template_var("KNOWN_APP");
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_fee(0);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<DevportalReferenceAppAbiMarker as DevportalReferenceAppAbi>::increment));
        itxn::submit();

        let last = itxn::last_log();
        assert(last.extract(0, 4) == Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]));
        u64::arc4_decode(last.extract_from(4))
    }

    #[method]
    pub fn increment_via_inner_with_arg(&self, app: AppId) -> u64 {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_fee(0);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<DevportalReferenceAppAbiMarker as DevportalReferenceAppAbi>::increment));
        itxn::submit();

        let last = itxn::last_log();
        assert(last.extract(0, 4) == Bytes::from_slice(&[0x15, 0x1f, 0x7c, 0x75]));
        u64::arc4_decode(last.extract_from(4))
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
pub trait DevportalReferenceAppAbi {
    #[puya_sdk::method(name = "increment")]
    fn increment(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct DevportalReferenceAppAbiMarker;
impl DevportalReferenceAppAbi for DevportalReferenceAppAbiMarker {}

