//! Port of Akita's `OptInPlugin` (`arc58/plugins/optin/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::gtxn::{PaymentTransaction, TransactionBase};
use puya_sdk::{Address, AppId, Array, AssetId, Bytes, TxnType, global, intrinsics, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(name = "OptInPlugin")]
pub struct OptInPlugin {}

#[puya_sdk::contract(name = "OptInPlugin")]
impl OptInPlugin {
    #[puya_sdk::method(name = "optIn")]
    pub fn opt_in(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        assets: Array<u64>,
        mbrPayment: PaymentTransaction,
    ) {
        let sender = get_controlled_spending_account(wallet);
        puya_sdk::logged_assert!(mbrPayment.receiver() == sender, "errIpay");
        puya_sdk::logged_assert!(
            mbrPayment.amount() == global::asset_opt_in_min_balance() * assets.len(),
            "errIpay"
        );

        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            puya_sdk::logged_assert!(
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
