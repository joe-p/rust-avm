//! Phase 3 regression fixture: generated typed clients with preceding transaction arguments,
//! composable `AbiGroup` / `AbiTxnGroupBuilder` static and dynamic groups, creation/update/delete
//! program-page calls, created-ID receipts, and convenience constructors.
//!
//! `abi_group_builder_lowlevel.rs` contains the equivalent hand-written `itxn` sequences; the
//! integration test asserts both contracts compile to identical approval TEAL.
#![no_std]

use avm_sdk::arc4::{
    AbiApplicationCall, AbiAssetConfig, AbiAssetTransfer, AbiCall, AbiGroup, AbiPayment,
    AbiTxnGroupBuilder,
};
use avm_sdk::arc4_struct;
use avm_sdk::{
    Address, AppId, AssetId, Bytes, contract, interface, interface_stub_impl, selector,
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

#[contract(interfaces = [Peer])]
impl AbiGroupBuilder {
    // ---- target methods (router reverse-offset txn decoding is exercised by these) ----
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

    // ---- generated typed client calls ----
    #[method]
    pub fn call_pay(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        value: u64,
    ) -> u64 {
        crate::__avm_client_Peer::peer_pay(target, AbiPayment::new(receiver, amount), value)
            .submit_ret()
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
        crate::__avm_client_Peer::peer_multi(
            target,
            AbiPayment::new(receiver, amount),
            AbiAssetTransfer::new(asset, receiver, 2),
            AbiAssetConfig::new().config_asset(acfg_asset),
            value,
        )
        .submit_ret()
    }

    #[method]
    pub fn call_record(&self, target: AppId, value: u64) -> Receipt {
        crate::__avm_client_Peer::peer_record(target, value).submit_ret()
    }

    // ---- static group builder ----
    #[method]
    pub fn group_static(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        asset: AssetId,
        value: u64,
    ) -> Receipt {
        let group: AbiTxnGroupBuilder<1> = AbiPayment::pooled(receiver, amount)
            .begin_group()
            .next(AbiAssetTransfer::new(asset, receiver, 1));
        group
            .call(crate::__avm_client_Peer::peer_record(target, value))
            .submit_ret()
    }

    // ---- dynamic group with conditional middle txn ----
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
        let mut group = AbiTxnGroupBuilder::begin_counted(AbiPayment::new(receiver, amount));
        if flag {
            group = group.next(AbiAssetTransfer::new(asset, receiver, 1));
        }
        let (ret, receipt) = group
            .call(crate::__avm_client_Peer::peer_record(target, value))
            .submit_ret_receipt();
        ret.total + receipt.app_call_group_index * 100 + receipt.group_size
    }

    // ---- dynamic loop-staged payments ----
    #[method]
    pub fn group_loop(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        count: u64,
        value: u64,
    ) -> u64 {
        let mut group = AbiGroup::begin(AbiPayment::new(receiver, amount));
        let mut i = 0u64;
        while i < count {
            group = group.next(AbiPayment::new(receiver, amount));
            i += 1;
        }
        group
            .call(crate::__avm_client_Peer::peer_record(target, value))
            .submit_ret()
            .total
    }

    // ---- inner app creation staged before a terminal typed call returning a struct ----
    #[method]
    pub fn group_create_then_call(
        &self,
        target: AppId,
        value: u64,
    ) -> u64 {
        let group = AbiApplicationCall::create_with_pages(
            (
                Bytes::from_slice(b"\x0a\x81"),
                Bytes::from_slice(b"\x0a\x81\x01"),
            ),
            Bytes::from_slice(b"\x0a"),
        )
        .schema(1, 0, 0, 0)
        .begin_counted_group();
        let (ret, receipt) = group
            .call(crate::__avm_client_Peer::peer_record(target, value))
            .submit_ret_receipt();
        let created = receipt.created_application_id_at(0);
        created.id() + ret.total + receipt.last_log().len()
    }

    #[method]
    pub fn create_standalone(&self) -> AppId {
        AbiApplicationCall::create_with_pages(
            (
                Bytes::from_slice(b"\x0a\x81"),
                Bytes::from_slice(b"\x0a\x81\x01"),
            ),
            Bytes::from_slice(b"\x0a"),
        )
        .schema(1, 0, 0, 0)
        .submit_created()
    }

    // ---- on_completion update/delete + program pages ----
    #[method]
    pub fn call_update_with_pages(&self, target: AppId, value: u64) {
        AbiCall::new(target, selector!("peer_touch(uint64)void"))
            .args((value,))
            .on_update()
            .approval_program_pages((
                Bytes::from_slice(b"\x0a\x81"),
                Bytes::from_slice(b"\x0a\x81\x01"),
            ))
            .clear_state_program_pages(Bytes::from_slice(b"\x0a"))
            .extra_program_pages(1)
            .submit();
    }

    #[method]
    pub fn call_delete(&self, target: AppId, value: u64) {
        AbiCall::new(target, selector!("peer_touch(uint64)void"))
            .args((value,))
            .on_delete()
            .submit();
    }

    #[method]
    pub fn raw_delete(&self, target: AppId) {
        AbiApplicationCall::delete(target).submit();
    }

    #[method]
    pub fn asset_create(
        &self,
        manager: Address,
        reserve: Address,
        freeze: Address,
        clawback: Address,
    ) -> AssetId {
        AbiAssetConfig::new()
            .total(1000)
            .decimals(6)
            .default_frozen(false)
            .unit_name(Bytes::from_slice(b"UT"))
            .name(Bytes::from_slice(b"Name"))
            .url(Bytes::from_slice(b"https://x"))
            .manager(manager)
            .reserve(reserve)
            .freeze(freeze)
            .clawback(clawback)
            .submit_created_asset()
    }

    #[method]
    pub fn payment_min_fee(&self, receiver: Address, amount: u64) {
        AbiPayment::with_min_fee(receiver, amount).submit();
    }

}

interface_stub_impl!(Peer for AbiGroupBuilder);
