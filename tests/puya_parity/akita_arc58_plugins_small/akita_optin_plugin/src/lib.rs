//! Port of Akita's `OptInPlugin` (`arc58/plugins/optin/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::gtxn::{PaymentTransaction, TransactionBase};
use avm_sdk::{Address, AppId, Array, AssetId, Bytes, TxnType, global, intrinsics, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(name = "OptInPlugin")]
pub struct OptInPlugin {}

#[avm_sdk::contract(name = "OptInPlugin")]
impl OptInPlugin {
    #[avm_sdk::method(name = "optIn")]
    pub fn opt_in(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        assets: Array<u64>,
        mbrPayment: PaymentTransaction,
    ) {
        let sender = get_controlled_spending_account(wallet);
        avm_sdk::logged_assert!(mbrPayment.receiver() == sender, "errIpay");
        avm_sdk::logged_assert!(
            mbrPayment.amount() == global::asset_opt_in_min_balance() * assets.len(),
            "errIpay"
        );

        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            avm_sdk::logged_assert!(
                !intrinsics::asset_holding_balance(sender, AssetId(asset)).1,
                "errAopt"
            );
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(sender);
            itxn::field_asset_amount(0);
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_rekey_to(if i < assets.len() - 1 {
                Address::zero()
            } else {
                rekey_address(rekeyBack, wallet)
            });
            itxn::field_fee(0);
            itxn::submit();
            i += 1;
        }
    }
}
