//! Port of Akita's `DualStakePlugin` (`arc58/plugins/dual-stake/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::{
    Address, AppId, AssetId, Bytes, GlobalState, TxnType, assert, global, intrinsics, itxn, selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const GET_RATE: &[u8; 4] = selector!("get_rate()uint64");
const DUAL_STAKE_MINT: &[u8; 4] = selector!("mint()void");
const DUAL_STAKE_REDEEM: &[u8; 4] = selector!("redeem()void");

#[avm_sdk::contract(name = "DualStakePlugin")]
pub struct DualStakePlugin {
    #[state(key = "registry")]
    registry: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "DualStakePlugin")]
impl DualStakePlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, registry: AppId) {
        self.registry.set(registry);
    }

    fn assert_dual_stake_app(&self, appId: AppId) {
        avm_sdk::logged_assert!(
            self.registry.value().creator() == appId.creator(),
            "errNdsa"
        );
    }

    fn call_get_rate(&self, sender: Address, appId: AppId) {
        itxn::begin();
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_application_args(Bytes::from_slice(GET_RATE));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method]
    pub fn mint(&self, wallet: AppId, rekeyBack: bool, appId: AppId, amount: u64) {
        let sender = get_controlled_spending_account(wallet);

        self.assert_dual_stake_app(appId);

        self.call_get_rate(sender, appId);
        let rate = arc4::abi_return::<u64>();

        if rate > 0 {
            let (asaID, _) = intrinsics::app_global_get_ex_u64(
                appId.0,
                Bytes::from_slice(b"asa_id"),
            );
            let (precision, _) = intrinsics::app_global_get_ex_u64(
                appId.0,
                Bytes::from_slice(b"rate_precision"),
            );
            let asaAmount = divw(amount, rate, precision) + 1;

            let (holdings, isOptedIn) =
                intrinsics::asset_holding_balance(sender, AssetId(asaID));
            avm_sdk::logged_assert!(isOptedIn && holdings >= asaAmount, "errNeoa");

            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_sender(sender);
            itxn::field_application_id(appId);
            itxn::field_application_args(Bytes::from_slice(DUAL_STAKE_MINT));
            itxn::field_fee(0);

            itxn::next();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(sender);
            itxn::field_receiver(appId.address());
            itxn::field_amount(amount);
            itxn::field_fee(0);

            itxn::next();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(appId.address());
            itxn::field_asset_amount(asaAmount);
            itxn::field_xfer_asset(AssetId(asaID));
            itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
            itxn::field_fee(0);
            itxn::submit();
            return;
        }

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_application_args(Bytes::from_slice(DUAL_STAKE_MINT));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(appId.address());
        itxn::field_amount(amount);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method]
    pub fn redeem(&self, wallet: AppId, rekeyBack: bool, appId: AppId, amount: u64) {
        let sender = get_controlled_spending_account(wallet);

        self.assert_dual_stake_app(appId);

        let (dualStakeTokenId, _) = intrinsics::app_global_get_ex_u64(
            appId.0,
            Bytes::from_slice(b"lst_id"),
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_sender(sender);
        itxn::field_asset_receiver(appId.address());
        itxn::field_asset_amount(amount);
        itxn::field_xfer_asset(AssetId(dualStakeTokenId));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_application_args(Bytes::from_slice(DUAL_STAKE_REDEEM));
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }
}
