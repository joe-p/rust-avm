//! Port of akita-sc's `PrizeBox` (`smart_contracts/prize-box/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::AbiAssetTransfer;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Array, AssetId, Bytes, GlobalState, OnCompletion, TxnType, assert, global,
    intrinsics, itxn, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "PrizeBox",
    state_totals(global_uints = 1, global_bytes = 2, local_uints = 0, local_bytes = 0)
)]
pub struct PrizeBox {
    #[state(key = "owner")]
    owner: GlobalState<Address>,
    #[state(key = "optin_count")]
    optinCount: GlobalState<u64>,
    #[state(key = "funder")]
    funder: GlobalState<FunderInfo>,
}

#[avm_sdk::contract(name = "PrizeBox")]
impl PrizeBox {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, owner: Address, funder: FunderInfo) {
        self.owner.set(owner);
        self.optinCount.set(0);
        self.funder.set(funder);
    }

    #[avm_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn delete_application(&self, caller: Address) {
        logged_assert!(tx::sender() == global::creator_address(), "errMbff");
        logged_assert!(caller == self.owner.value(), "errNown");
        logged_assert!(self.optinCount.value() == 0, "errNemt");
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(self.owner.value());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "optin")]
    pub fn optin(&self, payment: PaymentTransaction, asset: u64) {
        logged_assert!(tx::sender() == self.owner.value(), "errNown");
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpay"
        );
        logged_assert!(
            !global::current_application_address().is_opted_in_asset(AssetId(asset)),
            "errAopt"
        );
        logged_assert!(
            AssetId(asset).clawback() == global::zero_address(),
            "errClwa"
        );

        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();

        self.optinCount.set(self.optinCount.value() + 1);
    }

    #[avm_sdk::method(name = "transfer")]
    pub fn transfer(&self, newOwner: Address) {
        logged_assert!(tx::sender() == self.owner.value(), "errNown");
        self.owner.set(newOwner);
    }

    #[avm_sdk::method(name = "withdraw")]
    pub fn withdraw(&self, assets: Array<(u64, u64)>) {
        logged_assert!(tx::sender() == self.owner.value(), "errNown");

        let mut i: u64 = 0;
        while i < assets.len() {
            let item = assets.get(i);
            let asset = item.0;
            let amount = item.1;
            if asset != 0 {
                let (asset_holding, opted_in) = intrinsics::asset_holding_balance(
                    global::current_application_address(),
                    AssetId(asset),
                );
                logged_assert!(opted_in, "errIast");

                let close_out = asset_holding == amount;
                if close_out {
                    self.optinCount.set(self.optinCount.value() - 1);
                    itxn::begin();
                    itxn::field_type_enum(TxnType::AssetTransfer);
                    itxn::field_xfer_asset(AssetId(asset));
                    itxn::field_asset_amount(amount);
                    itxn::field_asset_receiver(self.owner.value());
                    itxn::field_asset_close_to(self.owner.value());
                    itxn::field_fee(0);
                    itxn::submit();
                } else {
                    itxn::begin();
                    itxn::field_type_enum(TxnType::AssetTransfer);
                    itxn::field_xfer_asset(AssetId(asset));
                    itxn::field_asset_amount(amount);
                    itxn::field_asset_receiver(self.owner.value());
                    itxn::field_fee(0);
                    itxn::submit();
                }
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_amount(amount);
                itxn::field_receiver(self.owner.value());
                itxn::field_fee(0);
                itxn::submit();
            }
            i = i + 1;
        }
    }
}
