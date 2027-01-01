//! Port of Akita's `StakingPoolPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/staking-pool/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{
    Address, AppId, Array, Bytes, FixedBytes, GlobalState, String, intrinsics, selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

type StakeEntry = (u64, u64, Array<FixedBytes<32>>);
type GateArgs = Array<Bytes>;

#[inline(always)]
#[allow(non_snake_case)]
fn POOL_NEW_POOL_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::new_pool_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_NEW_POOL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::new_pool)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_DELETE_POOL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::delete_pool)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_INIT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::init)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_FINALIZE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::finalize)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ENTER_COST_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::enter_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ENTER_COST_HINTED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::enter_cost_2)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ENTER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::enter)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_GATED_ENTER_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::gated_enter)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_GATED_ENTER_HINTED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::gated_enter_2)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ADD_REWARD_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::add_reward_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ADD_REWARD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::add_reward)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ADD_REWARD_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::add_reward_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_OPT_IN_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::opt_in_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GATE_MUST_CHECK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GATE_MUST_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
}

#[puya_sdk::contract]
pub struct StakingPoolPlugin {
    version: GlobalState<String>,
    #[state(key = "pool_factory")]
    factory: GlobalState<u64>,
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<u64>,
}

#[puya_sdk::contract]
impl StakingPoolPlugin {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version.set(version);
        self.factory.set(factory);
        self.akita_dao.set(akitaDAO);
    }

    fn is_hinted_pool(&self, appId: u64) -> bool {
        intrinsics::app_global_get_ex_u64(appId, Bytes::from_slice(b"pv")).1
    }

    fn reward_storage_cost(
        &self,
        sender: Address,
        appId: u64,
        winnerCount: u64,
        asset: u64,
    ) -> u64 {
        if !self.is_hinted_pool(appId) {
            return staking_rewards_mbr(winnerCount);
        }
        begin_app_call(Some(sender), appId, None);
        app_selector(POOL_ADD_REWARD_COST());
        app_arg(winnerCount);
        app_arg(asset);
        submit();
        abi_return::<u64>()
    }

    fn legacy_child_gate_subject(&self, sender: Address) -> Address {
        let registered = legacy_wallet_of(self.akita_dao.get(), sender);
        if registered == 0 {
            sender
        } else {
            get_origin_account(registered)
        }
    }

    fn legacy_enter(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        entries: Array<StakeEntry>,
        args: GateArgs,
        sender: Address,
        gateID: u64,
    ) {
        let mut subject = sender;
        if gateID != 0 {
            subject = self.legacy_child_gate_subject(sender);
        }

        begin_app_call(Some(sender), appId, None);
        app_selector(POOL_ENTER_COST_LEGACY());
        app_arg(sender);
        app_arg(entries);
        submit();
        let total: u64 = abi_return::<u64>();

        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, total, None);

        if gateID != 0 {
            let gate = get_akita_app_list_field::<40>(self.akita_dao.get());
            next_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK());
            app_arg(subject);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_GATED_ENTER_LEGACY());
            app_arg(entries);
            submit();
        } else {
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ENTER());
            app_arg(entries);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn newPool(
        &self,
        wallet: u64,
        rekeyBack: bool,
        title: String,
        r#type: u8,
        marketplace: Address,
        stakeKey: RootKey,
        minimumStakeAmount: u64,
        allowLateSignups: bool,
        gateID: u64,
        maxEntries: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let hint = wallet;

        let factoryId = self.factory.get();
        begin_app_call(Some(sender), factoryId, None);
        app_selector(POOL_NEW_POOL_COST());
        app_arg(hint);
        submit();
        let poolCost: u64 = abi_return::<u64>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        let factoryAddr = AppId(factoryId).address();
        begin_payment(Some(sender), factoryAddr, poolCost, None);
        next_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(POOL_NEW_POOL());
        app_arg(title);
        app_arg(r#type);
        app_arg(marketplace);
        app_arg(stakeKey);
        app_arg(minimumStakeAmount);
        app_arg(allowLateSignups);
        app_arg(gateID);
        app_arg(maxEntries);
        app_arg(hint);
        submit();
    }

    #[puya_sdk::method]
    pub fn initPool(&self, wallet: u64, rekeyBack: bool, poolID: u64) {
        puya_sdk::logged_assert!(
            AppId(poolID).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), poolID, Some(rekeyTo));
        app_selector(POOL_INIT());
        app_arg(0u64);
        submit();
    }

    #[puya_sdk::method]
    pub fn deletePool(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        puya_sdk::logged_assert!(
            AppId(appId).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(POOL_DELETE_POOL());
        app_arg(appId);
        submit();
    }

    #[puya_sdk::method]
    pub fn addReward(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        reward: AddRewardParams,
        amount: u64,
    ) {
        puya_sdk::logged_assert!(
            AppId(appId).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if reward.asset == 0 {
            let storage = self.reward_storage_cost(sender, appId, reward.winnerCount, 0);
            begin_payment(Some(sender), appAddr, amount + storage, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ADD_REWARD());
            app_arg(reward);
            submit();
        } else {
            if !appAddr.is_opted_in_asset(puya_sdk::AssetId(reward.asset)) {
                begin_app_call(Some(sender), appId, None);
                app_selector(POOL_OPT_IN_COST());
                app_arg(reward.asset);
                submit();
                let optInCost: u64 = abi_return::<u64>();

                begin_payment(Some(sender), appAddr, optInCost, None);
                next_app_call(Some(sender), appId, None);
                app_selector(POOL_OPT_IN());
                app_arg(reward.asset);
                submit();
            }

            let storage = self.reward_storage_cost(sender, appId, reward.winnerCount, reward.asset);
            begin_payment(Some(sender), appAddr, storage, None);
            next_asset_transfer(Some(sender), reward.asset, appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ADD_REWARD_ASA());
            app_arg(reward);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn finalizePool(
        &self,
        wallet: u64,
        rekeyBack: bool,
        poolID: u64,
        signupTimestamp: u64,
        startTimestamp: u64,
        endTimestamp: u64,
    ) {
        puya_sdk::logged_assert!(
            AppId(poolID).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), poolID, Some(rekeyTo));
        app_selector(POOL_FINALIZE());
        app_arg(signupTimestamp);
        app_arg(startTimestamp);
        app_arg(endTimestamp);
        submit();
    }

    #[puya_sdk::method]
    pub fn enter(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        entries: Array<StakeEntry>,
        args: GateArgs,
    ) {
        puya_sdk::logged_assert!(
            AppId(appId).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let gateID = app_global_u64(appId, b"gate_id");

        if !self.is_hinted_pool(appId) {
            self.legacy_enter(wallet, rekeyBack, appId, entries, args, sender, gateID);
            return;
        }

        let hint = wallet;
        begin_app_call(Some(sender), appId, None);
        app_selector(POOL_ENTER_COST_HINTED());
        app_arg(sender);
        app_arg(entries);
        app_arg(args);
        app_arg(hint);
        submit();
        let total: u64 = abi_return::<u64>();

        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, total, None);

        if gateID != 0 {
            let ctx = gate_ctx(plugin_principal_of(self.akita_dao.get(), wallet));
            let gate = get_akita_app_list_field::<40>(self.akita_dao.get());
            next_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK_FOR());
            app_arg(ctx);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_GATED_ENTER_HINTED());
            app_arg(entries);
            app_arg(hint);
            submit();
        } else {
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ENTER());
            app_arg(entries);
            submit();
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn mbr(&self, winningTickets: u64) -> StakingPoolMBRData {
        staking_pool_mbr(winningTickets)
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "mustCheck")]
    fn must_check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PoolAbi {
    #[puya_sdk::method(name = "newPoolCost")]
    fn new_pool_cost(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "newPool")]
    fn new_pool(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: u8, arg3: puya_sdk::Address, arg4: (puya_sdk::Address, puya_sdk::String), arg5: u64, arg6: bool, arg7: u64, arg8: u64, arg9: u64) -> u64;
    #[puya_sdk::method(name = "deletePool")]
    fn delete_pool(&self, arg0: u64);
    #[puya_sdk::method(name = "init")]
    fn init(&self, arg0: u64);
    #[puya_sdk::method(name = "finalize")]
    fn finalize(&self, arg0: u64, arg1: u64, arg2: u64);
    #[puya_sdk::method(name = "enterCost")]
    fn enter_cost(&self, arg0: puya_sdk::Address, arg1: puya_sdk::DynamicArray<(u64, u64, puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>)>) -> u64;
    #[puya_sdk::method(name = "enterCost")]
    fn enter_cost_2(&self, arg0: puya_sdk::Address, arg1: puya_sdk::DynamicArray<(u64, u64, puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>)>, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>, arg3: u64) -> u64;
    #[puya_sdk::method(name = "enter")]
    fn enter(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::DynamicArray<(u64, u64, puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>)>);
    #[puya_sdk::method(name = "gatedEnter")]
    fn gated_enter(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::DynamicArray<(u64, u64, puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>)>);
    #[puya_sdk::method(name = "gatedEnter")]
    fn gated_enter_2(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::DynamicArray<(u64, u64, puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>)>, arg3: u64);
    #[puya_sdk::method(name = "addRewardCost")]
    fn add_reward_cost(&self, arg0: u64, arg1: u64) -> u64;
    #[puya_sdk::method(name = "addReward")]
    fn add_reward(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: (u64, u8, u64, u64, u64, u64));
    #[puya_sdk::method(name = "addRewardAsa")]
    fn add_reward_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: (u64, u8, u64, u64, u64, u64));
    #[puya_sdk::method(name = "optInCost")]
    fn opt_in_cost(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct PoolAbiMarker;
impl PoolAbi for PoolAbiMarker {}

