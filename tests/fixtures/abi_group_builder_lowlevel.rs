//! Low-level `itxn` counterpart of `abi_group_builder.rs`; the integration test asserts both
//! contracts produce identical approval TEAL.
#![no_std]

use avm_sdk::arc4::{Arc4Codec, abi_return};
use avm_sdk::arc4_struct;
use avm_sdk::{
    Address, AppId, AssetId, Bytes, OnCompletion, TxnType, contract, global, interface,
    interface_stub_impl, itxn, selector,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub total: u64,
    pub who: Address,
}

#[interface]
pub trait Peer {
    #[method]
    fn peer_pay(&self, pay: avm_sdk::gtxn::PaymentTxn, value: u64) -> u64;

    #[method]
    fn peer_multi(
        &self,
        pay: avm_sdk::gtxn::PaymentTxn,
        axfer: avm_sdk::gtxn::AssetTransferTxn,
        acfg: avm_sdk::gtxn::AssetConfigTxn,
        value: u64,
    ) -> Receipt;

    #[method]
    fn peer_record(&self, value: u64) -> Receipt;

    #[method]
    fn peer_touch(&self, value: u64);
}

#[contract]
pub struct AbiGroupBuilder;

macro_rules! raw_pay {
    ($first:expr, $receiver:expr, $amount:expr $(,)?) => {{
        if $first {
            itxn::begin();
        } else {
            itxn::next();
        }
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver($receiver);
        itxn::field_amount($amount);
        itxn::field_fee(0);
    }};
}

macro_rules! raw_axfer {
    ($first:expr, $asset:expr, $receiver:expr, $amount:expr $(,)?) => {{
        if $first {
            itxn::begin();
        } else {
            itxn::next();
        }
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset($asset);
        itxn::field_asset_receiver($receiver);
        itxn::field_asset_amount($amount);
        itxn::field_fee(0);
    }};
}

macro_rules! raw_acfg {
    ($first:expr, $asset:expr $(,)?) => {{
        if $first {
            itxn::begin();
        } else {
            itxn::next();
        }
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset($asset);
        itxn::field_fee(0);
    }};
}

macro_rules! raw_app_call_after_next_args {
    ($app_id:expr, $selector:expr $(,)?) => {{
        itxn::field_application_id($app_id);
        itxn::field_application_args(Bytes::from_slice($selector));
    }};
}

#[contract(interfaces = [Peer])]
impl AbiGroupBuilder {
    #[method]
    pub fn peer_pay(&self, pay: avm_sdk::gtxn::PaymentTxn, value: u64) -> u64 {
        pay.amount() + value
    }

    #[method]
    pub fn peer_multi(
        &self,
        pay: avm_sdk::gtxn::PaymentTxn,
        axfer: avm_sdk::gtxn::AssetTransferTxn,
        acfg: avm_sdk::gtxn::AssetConfigTxn,
        value: u64,
    ) -> Receipt {
        Receipt {
            total: pay.amount() + axfer.asset_amount() + acfg.config_asset().id() + value,
            who: axfer.asset_receiver(),
        }
    }

    #[method]
    pub fn peer_record(&self, value: u64) -> Receipt {
        Receipt {
            total: value,
            who: Address::zero(),
        }
    }

    #[method]
    pub fn peer_touch(&self, value: u64) {
        avm_sdk::assert(value != 0);
    }

    #[method]
    pub fn call_pay(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        value: u64,
    ) -> u64 {
        raw_pay!(true, receiver, amount);
        itxn::next();
        raw_app_call_after_next_args!(target, selector!("peer_pay(pay,uint64)uint64"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        abi_return::<u64>()
    }

    #[method]
    #[allow(clippy::too_many_arguments)]
    pub fn call_multi_generated(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        asset: AssetId,
        acfg_asset: AssetId,
        value: u64,
    ) -> Receipt {
        raw_pay!(true, receiver, amount);
        raw_axfer!(false, asset, receiver, 2);
        raw_acfg!(false, acfg_asset);
        itxn::next();
        raw_app_call_after_next_args!(
            target,
            selector!("peer_multi(pay,axfer,acfg,uint64)(uint64,address)"),
        );
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        abi_return::<Receipt>()
    }

    #[method]
    pub fn call_record(&self, target: AppId, value: u64) -> Receipt {
        itxn::begin();
        raw_app_call_after_next_args!(target, selector!("peer_record(uint64)(uint64,address)"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        abi_return::<Receipt>()
    }

    #[method]
    pub fn group_static(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        asset: AssetId,
        value: u64,
    ) -> Receipt {
        raw_pay!(true, receiver, amount);
        raw_axfer!(false, asset, receiver, 1);
        itxn::next();
        raw_app_call_after_next_args!(target, selector!("peer_record(uint64)(uint64,address)"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        abi_return::<Receipt>()
    }

    #[method]
    pub fn group_conditional(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        asset: AssetId,
        flag: bool,
        value: u64,
    ) -> u64 {
        raw_pay!(true, receiver, amount);
        let mut count = 1u64;
        if flag {
            raw_axfer!(false, asset, receiver, 1);
            count += 1;
        }
        itxn::next();
        raw_app_call_after_next_args!(target, selector!("peer_record(uint64)(uint64,address)"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        let app_call_group_index = count;
        let group_size = app_call_group_index + 1;
        let ret = abi_return::<Receipt>();
        ret.total + app_call_group_index * 100 + group_size
    }

    #[method]
    pub fn group_loop(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        count: u64,
        value: u64,
    ) -> u64 {
        raw_pay!(true, receiver, amount);
        let mut i = 0u64;
        while i < count {
            raw_pay!(false, receiver, amount);
            i += 1;
        }
        itxn::next();
        raw_app_call_after_next_args!(target, selector!("peer_record(uint64)(uint64,address)"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        abi_return::<Receipt>().total
    }

    #[method]
    pub fn group_create_then_call(&self, target: AppId, value: u64) -> u64 {
        itxn::begin();
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x01"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a"));
        itxn::field_global_num_uint(1);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::next();
        raw_app_call_after_next_args!(target, selector!("peer_record(uint64)(uint64,address)"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        let ret = abi_return::<Receipt>();
        let created = itxn::group_created_application_id(0);
        created.id() + ret.total + itxn::last_log().len()
    }

    #[method]
    pub fn create_standalone(&self) -> AppId {
        itxn::begin();
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x01"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a"));
        itxn::field_global_num_uint(1);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id()
    }

    #[method]
    pub fn call_update_with_pages(&self, target: AppId, value: u64) {
        itxn::begin();
        raw_app_call_after_next_args!(target, selector!("peer_touch(uint64)void"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x01"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a"));
        itxn::field_extra_program_pages(1);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[method]
    pub fn call_delete(&self, target: AppId, value: u64) {
        itxn::begin();
        raw_app_call_after_next_args!(target, selector!("peer_touch(uint64)void"));
        itxn::field_application_args(value.arc4_encode());
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[method]
    pub fn raw_delete(&self, target: AppId) {
        itxn::begin();
        itxn::field_application_id(target);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[method]
    pub fn asset_create(
        &self,
        manager: Address,
        reserve: Address,
        freeze: Address,
        clawback: Address,
    ) -> AssetId {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_total(1000);
        itxn::field_config_asset_decimals(6);
        itxn::field_config_asset_default_frozen(false);
        itxn::field_config_asset_unit_name(Bytes::from_slice(b"UT"));
        itxn::field_config_asset_name(Bytes::from_slice(b"Name"));
        itxn::field_config_asset_url(Bytes::from_slice(b"https://x"));
        itxn::field_config_asset_manager(manager);
        itxn::field_config_asset_reserve(reserve);
        itxn::field_config_asset_freeze(freeze);
        itxn::field_config_asset_clawback(clawback);
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_asset_id()
    }

    #[method]
    pub fn payment_min_fee(&self, receiver: Address, amount: u64) {
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(receiver);
        itxn::field_amount(amount);
        itxn::field_fee(global::min_txn_fee());
        itxn::submit();
    }

}

interface_stub_impl!(Peer for AbiGroupBuilder);
