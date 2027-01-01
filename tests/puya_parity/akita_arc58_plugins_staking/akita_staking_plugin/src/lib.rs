//! Port of Akita's `StakingPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/staking/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, AppId, Array, String, global, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::stake)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_STAKE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::stake_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_WITHDRAW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::withdraw)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_CREATE_HEARTBEAT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::create_heartbeat)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_CHECKPOINT_SOFT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::checkpoint_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_CHECKPOINT_APP_SOFT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::checkpoint_app_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_GET_SETTINGS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_settings)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_UPDATE_SETTINGS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::update_settings)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_SET_HEARTBEAT_MANAGER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::set_heartbeat_manager)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_CLOSE_SOFT_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::close_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_CLOSE_HEARTBEAT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::close_heartbeat)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_RELEASE_APP_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::release_app_stake)
}

#[puya_sdk::contract]
pub struct StakingPlugin {}

impl AkitaBaseState for StakingPlugin {}

#[puya_sdk::contract]
impl StakingPlugin {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, akitaDAO: u64, version: String) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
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
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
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
            app_selector(STAKING_STAKE());
            app_arg(r#type);
            app_arg(amount);
            app_arg(expiration);
            submit();
        } else {
            if isEscrow && !stakingAddr.is_opted_in_asset(puya_sdk::AssetId(assetID)) {
                let optInAmount = TOTALS_MBR + global::asset_opt_in_min_balance();
                begin_payment(Some(sender), stakingAddr, optInAmount, None);
                next_app_call(Some(sender), stakingAppID, None);
                app_selector(STAKING_OPT_IN());
                app_arg(assetID);
                submit();
            }

            let rekeyTo = rekey_address(rekeyBack, wallet);
            let assetAmount = if isEscrow { amount } else { 0 };
            begin_payment(Some(sender), stakingAddr, sendAmount, None);
            next_asset_transfer(Some(sender), assetID, stakingAddr, assetAmount, None);
            next_app_call(Some(sender), stakingAppID, Some(rekeyTo));
            app_selector(STAKING_STAKE_ASA());
            app_arg(r#type);
            app_arg(amount);
            app_arg(expiration);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn withdraw(&self, wallet: u64, rekeyBack: bool, asset: u64, r#type: u8) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_WITHDRAW());
        app_arg(asset);
        app_arg(r#type);
        submit();
    }

    #[puya_sdk::method]
    pub fn createHeartbeat(&self, wallet: u64, rekeyBack: bool, address: Address, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CREATE_HEARTBEAT());
        app_arg(address);
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn checkpointSoftStake(
        &self,
        wallet: u64,
        rekeyBack: bool,
        stakeKeys: Array<(Address, u64)>,
    ) -> Array<(bool, u64)> {
        puya_sdk::logged_assert!(stakeKeys.len() > 0, "errEbat");
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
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
            app_selector(STAKING_CHECKPOINT_SOFT());
            app_arg(key.0);
            app_arg(key.1);
            submit();
            let result: (bool, u64) = abi_return::<(bool, u64)>();
            results.push(result);
            i += 1;
        }
        results
    }

    #[puya_sdk::method]
    pub fn checkpointAppSoftStake(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appStakeKeys: Array<(u64, Address, u64)>,
    ) -> Array<(bool, u64)> {
        puya_sdk::logged_assert!(appStakeKeys.len() > 0, "errEbat");
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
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
            app_selector(STAKING_CHECKPOINT_APP_SOFT());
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

    #[puya_sdk::method]
    pub fn updateSettings(&self, wallet: u64, rekeyBack: bool, asset: u64, value: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list_field::<0>(self.akita_dao().get());

        let mut assets = Array::<u64>::new();
        assets.push(asset);
        begin_app_call(Some(sender), appId, None);
        app_selector(STAKING_GET_SETTINGS());
        app_arg(assets);
        submit();
        let settings: Array<(u64, bool)> = abi_return::<Array<(u64, bool)>>();
        let exists = settings.get(0).1;

        let payAmount = if exists { 0 } else { SETTINGS_MBR };
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(appId).address(), payAmount, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(STAKING_UPDATE_SETTINGS());
        app_arg(asset);
        app_arg(value);
        submit();
    }

    #[puya_sdk::method]
    pub fn setHeartbeatManager(&self, wallet: u64, rekeyBack: bool, manager: Address) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_SET_HEARTBEAT_MANAGER());
        app_arg(manager);
        submit();
    }

    #[puya_sdk::method]
    pub fn closeSoftStake(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CLOSE_SOFT_STAKE());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn closeHeartbeat(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_CLOSE_HEARTBEAT());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn releaseAppStake(&self, wallet: u64, rekeyBack: bool, app: u64, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let stakingAppID = get_akita_app_list_field::<0>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), stakingAppID, Some(rekeyTo));
        app_selector(STAKING_RELEASE_APP_STAKE());
        app_arg(app);
        app_arg(sender);
        app_arg(asset);
        submit();
    }

}

impl AkitaBase for StakingPlugin {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingAbi {
    #[puya_sdk::method(name = "stake")]
    fn stake(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u8, arg2: u64, arg3: u64);
    #[puya_sdk::method(name = "stakeAsa")]
    fn stake_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u8, arg3: u64, arg4: u64);
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "withdraw")]
    fn withdraw(&self, arg0: u64, arg1: u8);
    #[puya_sdk::method(name = "createHeartbeat")]
    fn create_heartbeat(&self, arg0: puya_sdk::Address, arg1: u64);
    #[puya_sdk::method(name = "checkpointSoftStake")]
    fn checkpoint_soft_stake(&self, arg0: puya_sdk::Address, arg1: u64) -> (bool, u64);
    #[puya_sdk::method(name = "checkpointAppSoftStake")]
    fn checkpoint_app_soft_stake(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64) -> (bool, u64);
    #[puya_sdk::method(name = "getSettings")]
    fn get_settings(&self, arg0: puya_sdk::DynamicArray<u64>) -> puya_sdk::DynamicArray<(u64, bool)>;
    #[puya_sdk::method(name = "updateSettings")]
    fn update_settings(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64);
    #[puya_sdk::method(name = "setHeartbeatManager")]
    fn set_heartbeat_manager(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "closeSoftStake")]
    fn close_soft_stake(&self, arg0: u64);
    #[puya_sdk::method(name = "closeHeartbeat")]
    fn close_heartbeat(&self, arg0: u64);
    #[puya_sdk::method(name = "releaseAppStake")]
    fn release_app_stake(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

