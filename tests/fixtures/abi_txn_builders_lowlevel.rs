//! Low-level `itxn` counterpart of `abi_txn_builders.rs`; the integration test asserts both
//! contracts produce identical TEAL.
#![no_std]

use puya_sdk::{Address, AppId, Arc4Codec, AssetId, Bytes, OnCompletion, TxnType, itxn};

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(avm_version = 12)]
pub struct AbiTxnBuilders;

#[puya_sdk::contract]
impl AbiTxnBuilders {
    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn payment(
        &self,
        receiver: Address,
        amount: u64,
        sender: Address,
        close_to: Address,
        note: Bytes,
        rekey_to: Address,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(receiver);
        itxn::field_amount(amount);
        itxn::field_close_remainder_to(close_to);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_fee(1234);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn asset_transfer(
        &self,
        asset: AssetId,
        receiver: Address,
        amount: u64,
        sender: Address,
        asset_sender: Address,
        close_to: Address,
        note: Bytes,
        rekey_to: Address,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_sender(sender);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(receiver);
        itxn::field_asset_amount(amount);
        itxn::field_asset_sender(asset_sender);
        itxn::field_asset_close_to(close_to);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn asset_config(
        &self,
        asset: AssetId,
        total: u64,
        decimals: u64,
        default_frozen: bool,
        manager: Address,
        reserve: Address,
        freeze: Address,
        clawback: Address,
        sender: Address,
        rekey_to: Address,
        note: Bytes,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_sender(sender);
        itxn::field_config_asset(asset);
        itxn::field_config_asset_total(total);
        itxn::field_config_asset_decimals(decimals);
        itxn::field_config_asset_default_frozen(default_frozen);
        itxn::field_config_asset_unit_name(Bytes::from_slice(b"UT"));
        itxn::field_config_asset_name(Bytes::from_slice(b"Name"));
        itxn::field_config_asset_url(Bytes::from_slice(b"https://x"));
        itxn::field_config_asset_metadata_hash(Bytes::from_slice(&[9u8; 32]));
        itxn::field_config_asset_manager(manager);
        itxn::field_config_asset_reserve(reserve);
        itxn::field_config_asset_freeze(freeze);
        itxn::field_config_asset_clawback(clawback);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn asset_freeze(
        &self,
        asset: AssetId,
        account: Address,
        frozen: bool,
        sender: Address,
        rekey_to: Address,
        note: Bytes,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetFreeze);
        itxn::field_sender(sender);
        itxn::field_freeze_asset(asset);
        itxn::field_freeze_asset_account(account);
        itxn::field_freeze_asset_frozen(frozen);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn key_registration(
        &self,
        vote_pk: Bytes,
        selection_pk: Bytes,
        vote_first: u64,
        vote_last: u64,
        dilution: u64,
        nonparticipation: bool,
        state_proof_pk: Bytes,
        sender: Address,
        rekey_to: Address,
        note: Bytes,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::KeyRegistration);
        itxn::field_sender(sender);
        itxn::field_vote_pk(vote_pk);
        itxn::field_selection_pk(selection_pk);
        itxn::field_vote_first(vote_first);
        itxn::field_vote_last(vote_last);
        itxn::field_vote_key_dilution(dilution);
        itxn::field_nonparticipation(nonparticipation);
        itxn::field_state_proof_pk(state_proof_pk);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn application_call(
        &self,
        app_id: AppId,
        sender: Address,
        rekey_to: Address,
        note: Bytes,
        account: Address,
        asset: AssetId,
        application: AppId,
        reject_version: u64,
    ) {
        itxn::begin();
        itxn::field_application_id(app_id);
        itxn::field_approval_program(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_clear_state_program(Bytes::from_slice(b"\x0a"));
        itxn::field_extra_program_pages(2);
        itxn::field_global_num_uint(1);
        itxn::field_global_num_byte_slice(2);
        itxn::field_local_num_uint(3);
        itxn::field_local_num_byte_slice(4);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_sender(sender);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_accounts(account);
        itxn::field_assets(asset);
        itxn::field_applications(application);
        itxn::field_reject_version(reject_version);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(3000);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn application_call_pages(&self) {
        itxn::begin();
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x01"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a"));
        itxn::field_extra_program_pages(1);
        itxn::field_global_num_uint(1);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn abi_call_fields(
        &self,
        app_id: AppId,
        receiver: Address,
        amount: u64,
        arg_value: u64,
        arg_addr: Address,
        sender: Address,
        rekey_to: Address,
        note: Bytes,
        account_a: Address,
        account_b: Address,
        asset_a: AssetId,
        asset_b: AssetId,
        other_app: AppId,
    ) {
        let selector = puya_sdk::selector!("with_fields(uint64,address)void");
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(receiver);
        itxn::field_amount(amount);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_application_id(app_id);
        itxn::field_application_args(Bytes::from_slice(selector));
        itxn::field_application_args(arg_value.arc4_encode());
        itxn::field_application_args(arg_addr.arc4_encode());
        itxn::field_approval_program(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_clear_state_program(Bytes::from_slice(b"\x0a"));
        itxn::field_extra_program_pages(2);
        itxn::field_global_num_uint(1);
        itxn::field_global_num_byte_slice(2);
        itxn::field_local_num_uint(3);
        itxn::field_local_num_byte_slice(4);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_sender(sender);
        itxn::field_note(note);
        itxn::field_rekey_to(rekey_to);
        itxn::field_accounts(account_a);
        itxn::field_accounts(account_b);
        itxn::field_assets(asset_a);
        itxn::field_assets(asset_b);
        itxn::field_applications(other_app);
        itxn::field_reject_version(13);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(3000);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn abi_call_pages(&self, app_id: AppId, sender: Address, account: Address) {
        let selector = puya_sdk::selector!("pages()void");
        itxn::begin();
        itxn::field_application_id(app_id);
        itxn::field_application_args(Bytes::from_slice(selector));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x01"));
        itxn::field_approval_program_pages(Bytes::from_slice(b"\x0a\x81\x02"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a"));
        itxn::field_clear_state_program_pages(Bytes::from_slice(b"\x0a\x81"));
        itxn::field_sender(sender);
        itxn::field_accounts(account);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn abi_call_group_all_kinds(
        &self,
        app_id: AppId,
        receiver: Address,
        asset: AssetId,
        other_app: AppId,
    ) {
        let selector = puya_sdk::selector!("group_all()void");
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(receiver);
        itxn::field_amount(100);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(receiver);
        itxn::field_asset_amount(5);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset(asset);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::AssetFreeze);
        itxn::field_freeze_asset(asset);
        itxn::field_freeze_asset_account(receiver);
        itxn::field_freeze_asset_frozen(true);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::KeyRegistration);
        itxn::field_nonparticipation(true);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_application_id(other_app);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_application_id(app_id);
        itxn::field_application_args(Bytes::from_slice(selector));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }
}
