//! Hand-written `AbiCall`/`selector!` counterpart of `typed_abi_clients.rs`; the integration
//! test asserts both contracts produce identical approval TEAL.
#![no_std]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment, InnerTxnFee};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, arc4_struct, contract, interface, interface_stub_impl,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub type Amount = u64;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub total: Amount,
    pub who: Address,
}

#[interface]
pub trait Vault {
    #[method]
    fn deposit(
        &self,
        pay: avm_sdk::gtxn::PaymentTxn,
        amount: Amount,
        who: Address,
    ) -> Receipt;

    #[method]
    fn swap(
        &self,
        pay: avm_sdk::gtxn::PaymentTxn,
        axfer: avm_sdk::gtxn::AssetTransferTxn,
        value: Amount,
    ) -> u64;

    #[method(name = "renamed_echo")]
    fn echo(&self, data: Bytes) -> Bytes;

    #[method(abi = "custom_override(uint64)uint64")]
    fn custom(&self, x: u64) -> u64;

    #[method(resource_encoding = "index")]
    #[allow(clippy::too_many_arguments)]
    fn index_resources(
        &self,
        asset_a: AssetId,
        asset_b: AssetId,
        account_a: Address,
        account_b: Address,
        app_a: AppId,
        app_b: AppId,
    ) -> u64;

    #[method(resource_encoding = "value")]
    fn value_resources(&self, asset: AssetId, account: Address, app: AppId) -> u64;

    #[method]
    #[allow(clippy::too_many_arguments)]
    fn packed(
        &self,
        a0: u64,
        a1: u64,
        a2: u64,
        a3: u64,
        a4: u64,
        a5: u64,
        a6: u64,
        a7: u64,
        a8: u64,
        a9: u64,
        a10: u64,
        a11: u64,
        a12: u64,
        a13: u64,
        a14: u64,
        a15: u64,
        a16: u64,
    ) -> u64;

    #[method]
    fn noop(&self);

    #[method]
    fn ping(&self) -> ();

    #[method]
    fn raw_ident(&self, r#type: u64) -> u64;
}

#[contract]
pub struct Caller;

#[contract(interfaces = [Vault])]
impl Caller {
    #[method]
    pub fn call_deposit(
        &self,
        target: AppId,
        pay_receiver: Address,
        amount: u64,
        who: Address,
    ) -> Receipt {
        AbiCall::new(
            target,
            avm_sdk::selector!("deposit(pay,uint64,address)(uint64,address)"),
        )
        .args((amount, who))
        .txns((AbiPayment::new(pay_receiver, amount),))
        .fee(InnerTxnFee::Pooled)
        .submit_ret::<Receipt>()
    }

    #[method]
    pub fn call_swap(
        &self,
        target: AppId,
        pay_receiver: Address,
        asset: AssetId,
        axfer_receiver: Address,
        value: u64,
    ) -> u64 {
        let (result, _receipt) = AbiCall::new(
            target,
            avm_sdk::selector!("swap(pay,axfer,uint64)uint64"),
        )
        .args((value,))
        .txns((
            AbiPayment::new(pay_receiver, 1),
            AbiAssetTransfer::new(asset, axfer_receiver, 2),
        ))
        .exact_fee(2500)
        .submit_ret_receipt::<u64>();
        result
    }

    #[method]
    pub fn call_echo(&self, target: AppId, pay_receiver: Address, data: Bytes) {
        AbiCall::new(target, avm_sdk::selector!("renamed_echo(byte[])byte[]"))
            .args((data,))
            .txns((AbiPayment::new(pay_receiver, 10),))
            .submit();
    }

    #[method]
    pub fn call_custom(&self, target: AppId, x: u64) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!("custom_override(uint64)uint64"),
        )
        .args((x,))
        .submit_ret::<u64>()
    }

    #[method]
    #[allow(clippy::too_many_arguments)]
    pub fn call_index(
        &self,
        target: AppId,
        asset_a: AssetId,
        asset_b: AssetId,
        account_a: Address,
        account_b: Address,
        app_a: AppId,
        app_b: AppId,
    ) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!(
                "index_resources(asset,asset,account,account,application,application)uint64"
            ),
        )
        .args((0u8, 1u8, 1u8, 2u8, 1u8, 2u8))
        .accounts((account_a, account_b))
        .assets((asset_a, asset_b))
        .applications((app_a, app_b))
        .submit_ret::<u64>()
    }

    #[method]
    pub fn call_value(
        &self,
        target: AppId,
        asset: AssetId,
        account: Address,
        app: AppId,
    ) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!("value_resources(uint64,address,uint64)uint64"),
        )
        .args((asset, account, app))
        .submit_ret::<u64>()
    }

    #[method]
    #[allow(clippy::too_many_arguments)]
    pub fn call_packed(
        &self,
        target: AppId,
        a0: u64,
        a1: u64,
        a2: u64,
        a3: u64,
        a4: u64,
        a5: u64,
        a6: u64,
        a7: u64,
        a8: u64,
        a9: u64,
        a10: u64,
        a11: u64,
        a12: u64,
        a13: u64,
        a14: u64,
        a15: u64,
        a16: u64,
    ) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!(
                "packed(uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64)uint64"
            ),
        )
        .args(avm_sdk::arc4::AbiPackedTailArgs::new(
            (a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13),
            (a14, a15, a16),
        ))
        .submit_ret::<u64>()
    }

    #[method]
    pub fn call_noop_receipt(&self, target: AppId) -> u64 {
        let receipt = AbiCall::new(target, avm_sdk::selector!("noop()void")).submit_receipt();
        receipt.group_size
    }

    #[method]
    pub fn call_ping(&self, target: AppId) {
        AbiCall::new(target, avm_sdk::selector!("ping()void")).submit();
    }

    #[method]
    pub fn call_raw_ident(&self, target: AppId, r#type: u64) -> u64 {
        AbiCall::new(target, avm_sdk::selector!("raw_ident(uint64)uint64"))
            .args((r#type,))
            .submit_ret::<u64>()
    }

    #[method]
    pub fn inherent_echo(&self, x: u64) -> u64 {
        x + 1
    }

    #[method(abi = "inherent_override(uint64)uint64")]
    pub fn inherent_custom(&self, x: u64) -> u64 {
        x + 2
    }

    #[method]
    pub fn call_inherent(&self, target: AppId, x: u64) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!("inherent_echo(uint64)uint64"),
        )
        .args((x,))
        .submit_ret::<u64>()
    }

    #[method]
    pub fn call_inherent_custom(&self, target: AppId, x: u64) -> u64 {
        AbiCall::new(
            target,
            avm_sdk::selector!("inherent_override(uint64)uint64"),
        )
        .args((x,))
        .submit_ret::<u64>()
    }

    #[method]
    pub fn selector_checks(&self) {
        avm_sdk::assert(
            avm_sdk::arc4::method_selector(Caller::inherent_custom)
                == avm_sdk::Bytes::from_slice(&[0xf8, 0x49, 0x0d, 0x82]),
        );
        avm_sdk::assert(
            avm_sdk::arc4::method_selector(Caller::inherent_echo)
                == avm_sdk::Bytes::from_slice(&[0x20, 0x40, 0x9c, 0x11]),
        );
    }
}

interface_stub_impl!(Vault for Caller);
