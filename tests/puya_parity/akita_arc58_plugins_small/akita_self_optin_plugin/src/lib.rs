//! Port of Akita's `SelfOptInPlugin` (`arc58/plugins/self-optin/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, AppId, Array, AssetId, TxnType, intrinsics, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(name = "SelfOptInPlugin")]
pub struct SelfOptInPlugin {}

#[puya_sdk::contract(name = "SelfOptInPlugin")]
impl SelfOptInPlugin {
    #[puya_sdk::method(name = "optIn")]
    pub fn opt_in(&self, wallet: AppId, rekeyBack: bool, assets: Array<u64>) {
        let sender = get_controlled_spending_account(wallet);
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

    #[puya_sdk::method(name = "optOut")]
    pub fn opt_out(&self, wallet: AppId, rekeyBack: bool, assets: Array<u64>) {
        let sender = get_controlled_spending_account(wallet);
        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            let (balance, optedIn) =
                intrinsics::asset_holding_balance(sender, AssetId(asset));
            puya_sdk::logged_assert!(optedIn, "errNopt");
            puya_sdk::logged_assert!(balance == 0, "errIaam");

            let (creator, exists) = intrinsics::asset_params_creator(AssetId(asset));
            let closeTo = if exists { creator } else { sender };

            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(closeTo);
            itxn::field_asset_amount(0);
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_asset_close_to(closeTo);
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
