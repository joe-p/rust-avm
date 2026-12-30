//! Port of Akita's `StakingPoolPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/staking-pool/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{
    Address, AppId, Array, Bytes, FixedBytes, GlobalState, String, intrinsics, selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

type StakeEntry = (u64, u64, Array<FixedBytes<32>>);
type GateArgs = Array<Bytes>;

const POOL_NEW_POOL_COST: &[u8; 4] = selector!("newPoolCost(uint64)uint64");
const POOL_NEW_POOL: &[u8; 4] = selector!(
    "newPool(pay,string,uint8,address,(address,string),uint64,bool,uint64,uint64,uint64)uint64"
);
const POOL_DELETE_POOL: &[u8; 4] = selector!("deletePool(uint64)void");
const POOL_INIT: &[u8; 4] = selector!("init(uint64)void");
const POOL_FINALIZE: &[u8; 4] = selector!("finalize(uint64,uint64,uint64)void");
const POOL_ENTER_COST_LEGACY: &[u8; 4] =
    selector!("enterCost(address,(uint64,uint64,byte[32][])[])uint64");
const POOL_ENTER_COST_HINTED: &[u8; 4] =
    selector!("enterCost(address,(uint64,uint64,byte[32][])[],byte[][],uint64)uint64");
const POOL_ENTER: &[u8; 4] = selector!("enter(pay,(uint64,uint64,byte[32][])[])void");
const POOL_GATED_ENTER_LEGACY: &[u8; 4] =
    selector!("gatedEnter(pay,appl,(uint64,uint64,byte[32][])[])void");
const POOL_GATED_ENTER_HINTED: &[u8; 4] =
    selector!("gatedEnter(pay,appl,(uint64,uint64,byte[32][])[],uint64)void");
const POOL_ADD_REWARD_COST: &[u8; 4] = selector!("addRewardCost(uint64,uint64)uint64");
const POOL_ADD_REWARD: &[u8; 4] =
    selector!("addReward(pay,(uint64,uint8,uint64,uint64,uint64,uint64))void");
const POOL_ADD_REWARD_ASA: &[u8; 4] =
    selector!("addRewardAsa(pay,axfer,(uint64,uint8,uint64,uint64,uint64,uint64))void");
const POOL_OPT_IN_COST: &[u8; 4] = selector!("optInCost(uint64)uint64");
const POOL_OPT_IN: &[u8; 4] = selector!("optIn(pay,uint64)void");
const GATE_MUST_CHECK: &[u8; 4] = selector!("mustCheck(address,uint64,byte[][])void");
const GATE_MUST_CHECK_FOR: &[u8; 4] =
    selector!("mustCheckFor((address,uint64,address),uint64,byte[][])void");

#[avm_sdk::contract]
pub struct StakingPoolPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "pool_factory")]
    factory: GlobalState<u64>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
}

#[avm_sdk::contract]
impl StakingPoolPlugin {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version.set(version);
        self.factory.set(factory);
        self.akitaDAO.set(akitaDAO);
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
        app_selector(POOL_ADD_REWARD_COST);
        app_arg(winnerCount);
        app_arg(asset);
        submit();
        abi_return::<u64>()
    }

    fn legacy_child_gate_subject(&self, sender: Address) -> Address {
        let registered = legacy_wallet_of(self.akitaDAO.get(), sender);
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
        app_selector(POOL_ENTER_COST_LEGACY);
        app_arg(sender);
        app_arg(entries);
        submit();
        let total: u64 = abi_return::<u64>();

        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, total, None);

        if gateID != 0 {
            let gate = get_akita_app_list(self.akitaDAO.get()).gate;
            next_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK);
            app_arg(subject);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_GATED_ENTER_LEGACY);
            app_arg(entries);
            submit();
        } else {
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ENTER);
            app_arg(entries);
            submit();
        }
    }

    #[avm_sdk::method]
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
        app_selector(POOL_NEW_POOL_COST);
        app_arg(hint);
        submit();
        let poolCost: u64 = abi_return::<u64>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        let factoryAddr = AppId(factoryId).address();
        begin_payment(Some(sender), factoryAddr, poolCost, None);
        next_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(POOL_NEW_POOL);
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

    #[avm_sdk::method]
    pub fn initPool(&self, wallet: u64, rekeyBack: bool, poolID: u64) {
        avm_sdk::logged_assert!(
            AppId(poolID).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), poolID, Some(rekeyTo));
        app_selector(POOL_INIT);
        app_arg(0u64);
        submit();
    }

    #[avm_sdk::method]
    pub fn deletePool(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        avm_sdk::logged_assert!(
            AppId(appId).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(POOL_DELETE_POOL);
        app_arg(appId);
        submit();
    }

    #[avm_sdk::method]
    pub fn addReward(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        reward: AddRewardParams,
        amount: u64,
    ) {
        avm_sdk::logged_assert!(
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
            app_selector(POOL_ADD_REWARD);
            app_arg(reward);
            submit();
        } else {
            if !appAddr.is_opted_in_asset(avm_sdk::AssetId(reward.asset)) {
                begin_app_call(Some(sender), appId, None);
                app_selector(POOL_OPT_IN_COST);
                app_arg(reward.asset);
                submit();
                let optInCost: u64 = abi_return::<u64>();

                begin_payment(Some(sender), appAddr, optInCost, None);
                next_app_call(Some(sender), appId, None);
                app_selector(POOL_OPT_IN);
                app_arg(reward.asset);
                submit();
            }

            let storage = self.reward_storage_cost(sender, appId, reward.winnerCount, reward.asset);
            begin_payment(Some(sender), appAddr, storage, None);
            next_asset_transfer(Some(sender), reward.asset, appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ADD_REWARD_ASA);
            app_arg(reward);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn finalizePool(
        &self,
        wallet: u64,
        rekeyBack: bool,
        poolID: u64,
        signupTimestamp: u64,
        startTimestamp: u64,
        endTimestamp: u64,
    ) {
        avm_sdk::logged_assert!(
            AppId(poolID).creator() == AppId(self.factory.get()).address(),
            "errNvpl"
        );
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), poolID, Some(rekeyTo));
        app_selector(POOL_FINALIZE);
        app_arg(signupTimestamp);
        app_arg(startTimestamp);
        app_arg(endTimestamp);
        submit();
    }

    #[avm_sdk::method]
    pub fn enter(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        entries: Array<StakeEntry>,
        args: GateArgs,
    ) {
        avm_sdk::logged_assert!(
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
        app_selector(POOL_ENTER_COST_HINTED);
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
            let ctx = gate_ctx(plugin_principal_of(self.akitaDAO.get(), wallet));
            let gate = get_akita_app_list(self.akitaDAO.get()).gate;
            next_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK_FOR);
            app_arg(ctx);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_GATED_ENTER_HINTED);
            app_arg(entries);
            app_arg(hint);
            submit();
        } else {
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(POOL_ENTER);
            app_arg(entries);
            submit();
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self, winningTickets: u64) -> StakingPoolMBRData {
        staking_pool_mbr(winningTickets)
    }
}
