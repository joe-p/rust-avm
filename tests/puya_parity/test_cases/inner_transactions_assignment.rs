#![no_std]

use avm_sdk::{Bytes, TxnType, itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

fn echo(value: Bytes) -> Bytes {
    value
}

fn submit_4_txns(acfg_note: Bytes, pay2_note: Bytes, pay3_note: Bytes) -> (Bytes, Bytes) {
    let sender = tx::sender();
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(sender);
    itxn::field_amount(0);
    itxn::field_note(Bytes::from_str("pay1"));
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_unit_name(Bytes::from_str("TST"));
    itxn::field_config_asset_name(Bytes::from_str("TEST"));
    itxn::field_note(acfg_note);
    itxn::field_config_asset_total(1);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(sender);
    itxn::field_amount(0);
    itxn::field_note(pay2_note);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(sender);
    itxn::field_amount(0);
    itxn::field_note(pay3_note);
    itxn::field_fee(0);

    itxn::submit();
    // Slice [1:-1] = indices 1 (acfg) and 2 (pay2)
    (itxn::group_note(1), itxn::group_note(2))
}

#[avm_macros::contract]
pub struct Contract;

#[avm_macros::contract]
impl Contract {
    #[avm_macros::method]
    pub fn test_itxn_slice(&self) {
        let sliced = submit_4_txns(
            Bytes::from_str("acfg"),
            Bytes::from_str("pay2"),
            Bytes::from_str("pay3"),
        );
        avm_sdk::assert(sliced.0 == Bytes::from_str("acfg"));
        avm_sdk::assert(sliced.1 == Bytes::from_str("pay2"));
    }

    #[avm_macros::method]
    pub fn test_itxn_nested(&self) {
        let mut nested_tuple = (
            echo(Bytes::from_str("hi")),
            submit_4_txns(
                Bytes::from_str("acfg"),
                Bytes::from_str("pay2"),
                Bytes::from_str("pay3"),
            ),
            echo(Bytes::from_str("there")),
        );
        avm_sdk::assert(nested_tuple.0 == Bytes::from_str("hi"));
        avm_sdk::assert(nested_tuple.1.0 == Bytes::from_str("acfg"));
        avm_sdk::assert(nested_tuple.1.1 == Bytes::from_str("pay2"));
        avm_sdk::assert(nested_tuple.2 == Bytes::from_str("there"));
        let nested_tuple_copy = nested_tuple;

        if echo(Bytes::from_str("maybe")) == Bytes::from_str("maybe") {
            let sender = tx::sender();
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(sender);
            itxn::field_amount(0);
            itxn::field_note(Bytes::from_str("pay1"));
            itxn::field_fee(0);

            itxn::next();
            itxn::field_type_enum(TxnType::AssetConfig);
            itxn::field_config_asset_unit_name(Bytes::from_str("TST"));
            itxn::field_config_asset_name(Bytes::from_str("TEST"));
            itxn::field_note(Bytes::from_str("acfg2"));
            itxn::field_config_asset_total(1);
            itxn::field_fee(0);

            itxn::next();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(sender);
            itxn::field_amount(0);
            itxn::field_note(Bytes::from_str("pay5"));
            itxn::field_fee(0);
            itxn::submit();

            nested_tuple = (
                echo(Bytes::from_str("hi2")),
                (itxn::group_note(1), itxn::note()),
                echo(Bytes::from_str("there2")),
            );
        }

        avm_sdk::assert(nested_tuple.0 == Bytes::from_str("hi2"));
        avm_sdk::assert(nested_tuple.1.0 == Bytes::from_str("acfg2"));
        avm_sdk::assert(nested_tuple.1.1 == Bytes::from_str("pay5"));
        avm_sdk::assert(nested_tuple.2 == Bytes::from_str("there2"));

        let mish_mash = (nested_tuple_copy.1.0, nested_tuple_copy.1.1, nested_tuple.1);
        avm_sdk::assert(mish_mash.0 == Bytes::from_str("acfg"));
        avm_sdk::assert(mish_mash.1 == Bytes::from_str("pay2"));
        avm_sdk::assert(mish_mash.2.0 == Bytes::from_str("acfg2"));
        avm_sdk::assert(mish_mash.2.1 == Bytes::from_str("pay5"));
    }
}
