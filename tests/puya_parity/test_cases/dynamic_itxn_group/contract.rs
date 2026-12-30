#![no_std]

use puya_sdk::{Address, AppId, Array, Bytes, TxnType, assert, global, gtxn, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn finish_staged_group(verifier: AppId) {
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(verifier);
    itxn::field_application_args(puya_sdk::arc4::method_selector(<DynamicItxnGroupContractAbiMarker as DynamicItxnGroupContractAbi>::verify));
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_name(Bytes::from_str("abc"));
    itxn::field_fee(0);

    itxn::submit();
}

#[puya_macros::contract]
pub struct DynamicITxnGroup;

#[puya_macros::contract]
impl DynamicITxnGroup {
    #[puya_macros::method]
    pub fn test_firstly(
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

        finish_staged_group(verifier);
    }

    #[puya_macros::method]
    pub fn test_looply(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        assert(len != 0);
        let share = funds.amount() / len;

        let mut is_first = true;
        for addr in addresses {
            itxn::begin_or_next(is_first);
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_amount(share);
            itxn::field_receiver(addr);
            itxn::field_fee(0);
            is_first = false;
        }

        finish_staged_group(verifier);
    }

    #[puya_macros::method]
    pub fn test_firstly_abi_call(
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

        finish_staged_group(verifier);
    }

    #[puya_macros::method]
    pub fn test_looply_abi_call(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        assert(len != 0);
        let share = funds.amount() / len;

        let mut is_first = true;
        for addr in addresses {
            itxn::begin_or_next(is_first);
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_amount(share);
            itxn::field_receiver(addr);
            itxn::field_fee(0);
            is_first = false;
        }

        finish_staged_group(verifier);
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DynamicItxnGroupContractAbi {
    #[puya_sdk::method(name = "verify")]
    fn verify(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct DynamicItxnGroupContractAbiMarker;
impl DynamicItxnGroupContractAbi for DynamicItxnGroupContractAbiMarker {}

