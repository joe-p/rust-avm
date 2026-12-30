//! Port of Akita `HaystackRouterPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/haystack-router/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, Transaction};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, FixedBytes, GlobalState, OnCompletion, TxnType,
    global, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const FINALIZE_ASSETS_ARG_INDEX: u64 = 1;
const FINALIZE_TERMS_ARG_INDEX: u64 = 4;
const FINALIZE_TERMS_LENGTH: u64 = 93;
const FINALIZE_TERMS_HEADER: [u8; 3] = [0x00, 0x01, 0x00];
const FINALIZE_TERMS_MIN_OUTPUT_OFFSET: u64 = 3;
const FINALIZE_TERMS_BENEFICIARY_OFFSET: u64 = 29;
const FINALIZE_TERMS_REFERRER_OFFSET: u64 = 61;

#[avm_sdk::contract(
    name = "HaystackRouterPlugin",
    state_totals(global_bytes = 2, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct HaystackRouterPlugin {
    #[state(key = "router")]
    router: GlobalState<AppId>,
    #[state(key = "routerMethod")]
    routerMethod: GlobalState<FixedBytes<4>>,
    #[state(key = "referrer")]
    referrer: GlobalState<Address>,
    #[state(key = "referrerTreasury")]
    referrerTreasury: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "HaystackRouterPlugin")]
impl HaystackRouterPlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(
        &self,
        router: AppId,
        routerMethod: FixedBytes<4>,
        referrer: Address,
        referrerTreasury: AppId,
    ) {
        self.router.set(router);
        self.routerMethod.set(routerMethod);
        self.referrer.set(referrer);
        self.referrerTreasury.set(referrerTreasury);
    }

    fn assert_router_call(
        &self,
        sender: Address,
        asset: u64,
        outputAsset: u64,
        minOutputAmount: u64,
        fundingTxnIndex: u64,
    ) {
        let mut foundRouterCall = false;
        let mut i = tx::group_index() + 1;
        while i < global::group_size() {
            let txn = Transaction(i);
            if txn.type_enum() != TxnType::ApplicationCall as u64
                || txn.application_id() != self.router.get()
            {
                i += 1;
                continue;
            }
            let routerCall = AppCallTxn::from_group_index(i);
            avm_sdk::logged_assert!(
                routerCall.on_completion() == OnCompletion::NoOp as u64,
                "errIhrc"
            );
            avm_sdk::logged_assert!(routerCall.num_app_args() > 0, "errIhrc");
            if routerCall.app_args(0) != self.routerMethod.get().as_bytes() {
                avm_sdk::logged_assert!(i < fundingTxnIndex, "errIhrc");
                i += 1;
                continue;
            }
            avm_sdk::logged_assert!(
                !foundRouterCall && i == fundingTxnIndex + 1,
                "errIhfd"
            );
            avm_sdk::logged_assert!(routerCall.num_app_args() > FINALIZE_TERMS_ARG_INDEX, "errIhrc");

            let assets = routerCall.app_args(FINALIZE_ASSETS_ARG_INDEX);
            avm_sdk::logged_assert!(
                assets.len() >= 18 && assets.extract_u16(0) >= 2,
                "errIhrc"
            );
            avm_sdk::logged_assert!(assets.extract_u64(2) == asset, "errIhfd");
            avm_sdk::logged_assert!(assets.extract_u64(10) == outputAsset, "errIhoa");

            let terms = routerCall.app_args(FINALIZE_TERMS_ARG_INDEX);
            avm_sdk::logged_assert!(terms.len() == FINALIZE_TERMS_LENGTH, "errIhrc");
            avm_sdk::logged_assert!(
                terms.extract(0, 3) == Bytes::from_slice(&FINALIZE_TERMS_HEADER),
                "errIhrc"
            );
            avm_sdk::logged_assert!(
                terms.extract(FINALIZE_TERMS_MIN_OUTPUT_OFFSET, 8)
                    == Bytes::from_u64(minOutputAmount),
                "errIhmo"
            );
            avm_sdk::logged_assert!(
                terms.extract(FINALIZE_TERMS_BENEFICIARY_OFFSET, 32) == sender.as_bytes(),
                "errIhra"
            );
            avm_sdk::logged_assert!(
                terms.extract(FINALIZE_TERMS_REFERRER_OFFSET, 32)
                    == self.referrer.get().as_bytes(),
                "errIhbi"
            );
            foundRouterCall = true;
            i += 1;
        }
        avm_sdk::logged_assert!(foundRouterCall, "errIhtr");
    }

    fn find_funding_txn_index(&self, asset: u64, amount: u64) -> u64 {
        let mut fundingTxnIndex = global::group_size();
        let mut i = tx::group_index() + 1;
        while i < global::group_size() {
            let funding = Transaction(i);
            if funding.type_enum() == TxnType::ApplicationCall as u64
                && funding.application_id() == global::current_application_id()
            {
                break;
            }
            if asset == 0 && funding.type_enum() == TxnType::Payment as u64 {
                let payment = PaymentTxn::from_group_index(i);
                if payment.receiver() != self.router.get().address()
                    || payment.amount() != amount
                {
                    i += 1;
                    continue;
                }
                avm_sdk::logged_assert!(
                    payment.close_remainder_to() == Address::zero(),
                    "errIhfd"
                );
            } else if asset != 0 && funding.type_enum() == TxnType::AssetTransfer as u64 {
                let transfer = AssetTransferTxn::from_group_index(i);
                if transfer.asset_receiver() != self.router.get().address()
                    || transfer.xfer_asset() != AssetId(asset)
                    || transfer.asset_amount() != amount
                {
                    i += 1;
                    continue;
                }
                avm_sdk::logged_assert!(
                    transfer.asset_sender() == Address::zero(),
                    "errIhfd"
                );
                avm_sdk::logged_assert!(
                    transfer.asset_close_to() == Address::zero(),
                    "errIhfd"
                );
            } else {
                i += 1;
                continue;
            }
            avm_sdk::logged_assert!(funding.rekey_to() == Address::zero(), "errIhfd");
            avm_sdk::logged_assert!(fundingTxnIndex == global::group_size(), "errIhfd");
            fundingTxnIndex = i;
            i += 1;
        }
        avm_sdk::logged_assert!(fundingTxnIndex < global::group_size(), "errIhfd");
        fundingTxnIndex
    }

    fn execute_swap(
        &self,
        sender: Address,
        rekeyBack: bool,
        wallet: AppId,
        asset: u64,
        amount: u64,
        outputAsset: u64,
        minOutputAmount: u64,
    ) {
        avm_sdk::logged_assert!(amount > 0, "errIhfd");
        let fundingTxnIndex = self.find_funding_txn_index(asset, amount);
        let fundingAccount = Transaction(fundingTxnIndex).sender();
        self.assert_router_call(
            sender,
            asset,
            outputAsset,
            minOutputAmount,
            fundingTxnIndex,
        );

        let rekey = rekey_address(rekeyBack, wallet);
        if asset == 0 {
            emit_payment(true, true, sender, fundingAccount, amount, true, rekey);
            submit_inner();
        } else {
            emit_asset_transfer(
                true,
                true,
                sender,
                AssetId(asset),
                fundingAccount,
                amount,
                true,
                rekey,
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn swap(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        asset: u64,
        amount: u64,
        outputAsset: u64,
        minOutputAmount: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.execute_swap(
            sender,
            rekeyBack,
            wallet,
            asset,
            amount,
            outputAsset,
            minOutputAmount,
        );
    }
}
