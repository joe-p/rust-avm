#![no_std]

use avm_sdk::{Address, AppId, Array, Bytes, TxnType, global, gtxn, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

fn finish_staged_group(verifier: AppId) {
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(verifier);
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!("verify()void")));
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_name(Bytes::from_str("abc"));
    itxn::field_fee(0);

    itxn::submit();
}

#[avm_macros::contract]
pub struct DynamicITxnGroup;

#[avm_macros::contract]
impl DynamicITxnGroup {
    #[avm_macros::method]
    pub fn test_firstly(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        avm_sdk::assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        avm_sdk::assert(len != 0);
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

    #[avm_macros::method]
    pub fn test_looply(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        avm_sdk::assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        avm_sdk::assert(len != 0);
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

    #[avm_macros::method]
    pub fn test_firstly_abi_call(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        avm_sdk::assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        avm_sdk::assert(len != 0);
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

    #[avm_macros::method]
    pub fn test_looply_abi_call(
        &self,
        addresses: Array<Address>,
        funds: gtxn::PaymentTransaction,
        verifier: AppId,
    ) {
        avm_sdk::assert(funds.receiver() == global::current_application_address());
        let len = addresses.len();
        avm_sdk::assert(len != 0);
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
