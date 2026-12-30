#![no_std]

use puya_sdk::{Address, AppId, Arc4Codec, Array, Bytes, String, TxnType, assert, global, gtxn, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const HELLO_APPROVAL: &[u8] = puya_macros::base64!("C4EBQw==");
const HELLO_CLEAR: &[u8] = puya_macros::base64!("C4EBQw==");

#[puya_macros::contract]
pub struct ItxnComposeAlgo;

#[puya_macros::contract]
impl ItxnComposeAlgo {
    #[puya_macros::method]
    pub fn distribute(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        assert(len != 0);
        let share = funds.amount() / len;

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_amount(share);
        itxn::field_receiver(addresses.get(0));
        itxn::field_fee(0);

        let mut i: u64 = 1;
        while i < len {
            itxn::next();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_amount(share);
            itxn::field_receiver(addresses.get(i));
            itxn::field_fee(0);
            i += 1;
        }

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(verifier);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<ItxnComposeItxnComposeAlgoAbiMarker as ItxnComposeItxnComposeAlgoAbi>::verify));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_name(Bytes::from_str("abc"));
        itxn::field_fee(0);

        itxn::submit();
    }

    #[puya_macros::method(name = "conditionalBegin")]
    pub fn conditional_begin(&self, count: u64) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_global_num_byte_slice(1);
        itxn::field_approval_program_pages(Bytes::from_slice(HELLO_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(HELLO_CLEAR));
        itxn::field_application_args(puya_sdk::arc4::method_selector(<ItxnComposeItxnComposeAlgoAbiMarker as ItxnComposeItxnComposeAlgoAbi>::hello_create));
        itxn::field_application_args(String::from_str("Hi").arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        let app_id = itxn::group_created_application_id(0);

        let mut i: u64 = 0;
        while i < count {
            itxn::begin_or_next(i == 0);
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(app_id);
            itxn::field_application_args(puya_sdk::arc4::method_selector(<ItxnComposeItxnComposeAlgoAbiMarker as ItxnComposeItxnComposeAlgoAbi>::greet));
            itxn::field_application_args(String::from_str("ho").arc4_encode());
            itxn::field_fee(0);
            i += 1;
        }
        if count != 0 {
            itxn::submit();
        }
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ItxnComposeItxnComposeAlgoAbi {
    #[puya_sdk::method(name = "verify")]
    fn verify(&self);
    #[puya_sdk::method(name = "helloCreate")]
    fn hello_create(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "greet")]
    fn greet(&self, arg0: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct ItxnComposeItxnComposeAlgoAbiMarker;
impl ItxnComposeItxnComposeAlgoAbi for ItxnComposeItxnComposeAlgoAbiMarker {}

