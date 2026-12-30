//! Fixture exercising all typed inner-transaction builders and `AbiCall` application-call
//! fields. `abi_txn_builders_lowlevel.rs` contains the equivalent hand-written `itxn`
//! sequences; the integration test asserts both contracts compile to identical TEAL.
#![no_std]

use puya_sdk::arc4::{
    AbiApplicationCall, AbiAssetConfig, AbiAssetFreeze, AbiAssetTransfer, AbiCall,
    AbiKeyRegistration, AbiPayment, InnerTxnFee,
};
use puya_sdk::{Address, AppId, AssetId, Bytes, OnCompletion};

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
        AbiPayment::new(receiver, amount)
            .sender(sender)
            .close_remainder_to(close_to)
            .note(note)
            .rekey_to(rekey_to)
            .exact_fee(1234)
            .submit();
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
        AbiAssetTransfer::new(asset, receiver, amount)
            .sender(sender)
            .asset_sender(asset_sender)
            .asset_close_to(close_to)
            .note(note)
            .rekey_to(rekey_to)
            .exact_fee(0)
            .submit();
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
        AbiAssetConfig::new()
            .sender(sender)
            .config_asset(asset)
            .total(total)
            .decimals(decimals)
            .default_frozen(default_frozen)
            .unit_name(Bytes::from_slice(b"UT"))
            .name(Bytes::from_slice(b"Name"))
            .url(Bytes::from_slice(b"https://x"))
            .metadata_hash(Bytes::from_slice(&[9u8; 32]))
            .manager(manager)
            .reserve(reserve)
            .freeze(freeze)
            .clawback(clawback)
            .note(note)
            .rekey_to(rekey_to)
            .fee(InnerTxnFee::Pooled)
            .submit();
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
        AbiAssetFreeze::new(asset, account, frozen)
            .sender(sender)
            .note(note)
            .rekey_to(rekey_to)
            .fee(InnerTxnFee::Pooled)
            .submit();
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
        AbiKeyRegistration::new()
            .sender(sender)
            .vote_pk(vote_pk)
            .selection_pk(selection_pk)
            .vote_first(vote_first)
            .vote_last(vote_last)
            .vote_key_dilution(dilution)
            .nonparticipation(nonparticipation)
            .state_proof_pk(state_proof_pk)
            .note(note)
            .rekey_to(rekey_to)
            .exact_fee(0)
            .submit();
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
        AbiApplicationCall::new(app_id)
            .approval_program(Bytes::from_slice(b"\x0a\x81"))
            .clear_state_program(Bytes::from_slice(b"\x0a"))
            .extra_program_pages(2)
            .schema(1, 2, 3, 4)
            .on_completion(OnCompletion::UpdateApplication)
            .sender(sender)
            .note(note)
            .rekey_to(rekey_to)
            .accounts(account)
            .assets(asset)
            .applications(application)
            .reject_version(reject_version)
            .exact_fee(3000)
            .submit();
    }

    #[puya_sdk::method]
    pub fn application_call_pages(&self) {
        AbiApplicationCall::create()
            .approval_program_pages((
                Bytes::from_slice(b"\x0a\x81"),
                Bytes::from_slice(b"\x0a\x81\x01"),
            ))
            .clear_state_program_pages(Bytes::from_slice(b"\x0a"))
            .extra_program_pages(1)
            .global_uints(1)
            .on_completion(OnCompletion::NoOp)
            .fee(InnerTxnFee::Pooled)
            .submit();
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
        AbiCall::new(app_id, selector)
            .args((arg_value, arg_addr))
            .txns((AbiPayment::new(receiver, amount),))
            .sender(sender)
            .rekey_to(rekey_to)
            .on_completion(OnCompletion::UpdateApplication)
            .approval_program(Bytes::from_slice(b"\x0a\x81"))
            .clear_state_program(Bytes::from_slice(b"\x0a"))
            .extra_program_pages(2)
            .schema(1, 2, 3, 4)
            .note(note)
            .accounts((account_a, account_b))
            .assets((asset_a, asset_b))
            .applications(other_app)
            .reject_version(13)
            .exact_fee(3000)
            .submit();
    }

    #[puya_sdk::method]
    pub fn abi_call_pages(&self, app_id: AppId, sender: Address, account: Address) {
        AbiCall::new(app_id, puya_sdk::selector!("pages()void"))
            .sender(sender)
            .approval_program_pages((
                Bytes::from_slice(b"\x0a\x81"),
                Bytes::from_slice(b"\x0a\x81\x01"),
                Bytes::from_slice(b"\x0a\x81\x02"),
            ))
            .clear_state_program_pages((Bytes::from_slice(b"\x0a"), Bytes::from_slice(b"\x0a\x81")))
            .accounts(account)
            .submit();
    }

    #[puya_sdk::method]
    pub fn abi_call_group_all_kinds(
        &self,
        app_id: AppId,
        receiver: Address,
        asset: AssetId,
        other_app: AppId,
    ) {
        AbiCall::new(app_id, puya_sdk::selector!("group_all()void"))
            .txns((
                AbiPayment::new(receiver, 100),
                AbiAssetTransfer::new(asset, receiver, 5),
                AbiAssetConfig::new().config_asset(asset),
                AbiAssetFreeze::new(asset, receiver, true),
                AbiKeyRegistration::new().nonparticipation(true),
                AbiApplicationCall::new(other_app).on_completion(OnCompletion::NoOp),
            ))
            .submit();
    }
}
