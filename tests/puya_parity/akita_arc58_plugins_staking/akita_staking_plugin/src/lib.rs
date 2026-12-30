//! Port of Akita's `StakingPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/staking/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{Address, AppId, Array, GlobalState, String, global, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const STAKING_STAKE: &[u8; 4] = selector!("stake(pay,uint8,uint64,uint64)void");
const STAKING_STAKE_ASA: &[u8; 4] = selector!("stakeAsa(pay,axfer,uint8,uint64,uint64)void");
const STAKING_OPT_IN: &[u8; 4] = selector!("optIn(pay,uint64)void");
const STAKING_WITHDRAW: &[u8; 4] = selector!("withdraw(uint64,uint8)void");
const STAKING_CREATE_HEARTBEAT: &[u8; 4] = selector!("createHeartbeat(address,uint64)void");
const STAKING_CHECKPOINT_SOFT: &[u8; 4] =
    selector!("checkpointSoftStake(address,uint64)(bool,uint64)");
const STAKING_CHECKPOINT_APP_SOFT: &[u8; 4] =
    selector!("checkpointAppSoftStake(uint64,address,uint64)(bool,uint64)");
const STAKING_GET_SETTINGS: &[u8; 4] = selector!("getSettings(uint64[])(uint64,bool)[]");
const STAKING_UPDATE_SETTINGS: &[u8; 4] = selector!("updateSettings(pay,uint64,uint64)void");
const STAKING_SET_HEARTBEAT_MANAGER: &[u8; 4] =
    selector!("setHeartbeatManager(address)void");
const STAKING_CLOSE_SOFT_STAKE: &[u8; 4] = selector!("closeSoftStake(uint64)void");
const STAKING_CLOSE_HEARTBEAT: &[u8; 4] = selector!("closeHeartbeat(uint64)void");
const STAKING_RELEASE_APP_STAKE: &[u8; 4] =
    selector!("releaseAppStake(uint64,address,uint64)void");

#[avm_sdk::contract]
pub struct StakingPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
}

#[avm_sdk::contract]
impl StakingPlugin {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, akitaDAO: u64, version: String) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn stake(
        &self,
        wallet: u64,
        rekeyBack: bool,
        assetID: u64,
        r#type: u8,
        amount: u64,
        expiration: u64,
        isUpdate: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let stakingAddr = AppId(stakingAppID).address();

        let isEscrow = r#type == STAKING_TYPE_HARD || r#type == STAKING_TYPE_LOCK;
        let isAlgo = assetID == 0;

        let mut sendAmount: u64 = 0;
        if !isUpdate {
            if isEscrow && isAlgo {
                sendAmount = amount + STAKES_MBR;
            } else if r#type == STAKING_TYPE_HEARTBEAT {
                sendAmount = STAKES_MBR + HEARTBEATS_MBR;
            } else {
                sendAmount = STAKES_MBR;
            }
        } else if isEscrow && isAlgo {
            sendAmount = amount;
        }

        if isAlgo {
            let rekeyTo = rekey_address(rekeyBack, wallet);
            begin_payment(Some(sender), stakingAddr, sendAmount, None);
            next_app_call(Some(sender), stakingAppID, Some(rekeyTo));
            app_selector(STAKING_STAKE);
            app_arg(r#type);
            app_arg(amount);
            app_arg(expiration);
            submit();
        } else {
            if isEscrow && !stakingAddr.is_opted_in_asset(avm_sdk::AssetId(assetID)) {
                let optInAmount = TOTALS_MBR + global::asset_opt_in_min_balance();
                begin_payment(Some(sender), stakingAddr, optInAmount, None);
                next_app_call(Some(sender), stakingAppID, None);
                app_selector(STAKING_OPT_IN);
                app_arg(assetID);
                submit();
            }

            let rekeyTo = rekey_address(rekeyBack, wallet);
            let assetAmount = if isEscrow { amount } else { 0 };
            begin_payment(Some(sender), stakingAddr, sendAmount, None);
            next_asset_transfer(Some(sender), assetID, stakingAddr, assetAmount, None);
            next_app_call(Some(sender), stakingAppID, Some(rekeyTo));
            app_selector(STAKING_STAKE_ASA);
            app_arg(r#type);
            app_arg(amount);
            app_arg(expiration);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn withdraw(&self, wallet: u64, rekeyBack: bool, asset: u64, r#type: u8) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_WITHDRAW);
        app_arg(asset);
        app_arg(r#type);
        submit();
    }

    #[avm_sdk::method]
    pub fn createHeartbeat(&self, wallet: u64, rekeyBack: bool, address: Address, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CREATE_HEARTBEAT);
        app_arg(address);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn checkpointSoftStake(
        &self,
        wallet: u64,
        rekeyBack: bool,
        stakeKeys: Array<(Address, u64)>,
    ) -> Array<(bool, u64)> {
        avm_sdk::logged_assert!(stakeKeys.len() > 0, "errEbat");
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let len = stakeKeys.len();
        let mut results = Array::<(bool, u64)>::new();
        let mut i: u64 = 0;
        while i < len {
            let key = stakeKeys.get(i);
            let rekeyTo = if i == len - 1 {
                rekey_address(rekeyBack, wallet)
            } else {
                Address::zero()
            };
            begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
            app_selector(STAKING_CHECKPOINT_SOFT);
            app_arg(key.0);
            app_arg(key.1);
            submit();
            let result: (bool, u64) = abi_return::<(bool, u64)>();
            results.push(result);
            i += 1;
        }
        results
    }

    #[avm_sdk::method]
    pub fn checkpointAppSoftStake(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appStakeKeys: Array<(u64, Address, u64)>,
    ) -> Array<(bool, u64)> {
        avm_sdk::logged_assert!(appStakeKeys.len() > 0, "errEbat");
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let len = appStakeKeys.len();
        let mut results = Array::<(bool, u64)>::new();
        let mut i: u64 = 0;
        while i < len {
            let key = appStakeKeys.get(i);
            let rekeyTo = if i == len - 1 {
                rekey_address(rekeyBack, wallet)
            } else {
                Address::zero()
            };
            begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
            app_selector(STAKING_CHECKPOINT_APP_SOFT);
            app_arg(key.0);
            app_arg(key.1);
            app_arg(key.2);
            submit();
            let result: (bool, u64) = abi_return::<(bool, u64)>();
            results.push(result);
            i += 1;
        }
        results
    }

    #[avm_sdk::method]
    pub fn updateSettings(&self, wallet: u64, rekeyBack: bool, asset: u64, value: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).staking;

        let mut assets = Array::<u64>::new();
        assets.push(asset);
        begin_app_call(Some(sender), appId, None);
        app_selector(STAKING_GET_SETTINGS);
        app_arg(assets);
        submit();
        let settings: Array<(u64, bool)> = abi_return::<Array<(u64, bool)>>();
        let exists = settings.get(0).1;

        let payAmount = if exists { 0 } else { SETTINGS_MBR };
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(appId).address(), payAmount, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(STAKING_UPDATE_SETTINGS);
        app_arg(asset);
        app_arg(value);
        submit();
    }

    #[avm_sdk::method]
    pub fn setHeartbeatManager(&self, wallet: u64, rekeyBack: bool, manager: Address) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_SET_HEARTBEAT_MANAGER);
        app_arg(manager);
        submit();
    }

    #[avm_sdk::method]
    pub fn closeSoftStake(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CLOSE_SOFT_STAKE);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn closeHeartbeat(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CLOSE_HEARTBEAT);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn releaseAppStake(&self, wallet: u64, rekeyBack: bool, app: u64, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list(self.akitaDAO.get()).staking;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_RELEASE_APP_STAKE);
        app_arg(app);
        app_arg(sender);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        require_akita_dao_wallet(self.akitaDAO.get());
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
