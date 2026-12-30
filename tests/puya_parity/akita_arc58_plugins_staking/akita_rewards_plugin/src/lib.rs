//! Port of Akita's `RewardsPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/rewards/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{Address, AppId, Array, AssetId, GlobalState, String, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const REWARDS_CREATE_DISBURSEMENT: &[u8; 4] =
    selector!("createDisbursement(pay,string,uint64,uint64,string,address)uint64");
const REWARDS_LEGACY_CREATE_DISBURSEMENT: &[u8; 4] =
    selector!("createDisbursement(pay,string,uint64,uint64,string)uint64");
const REWARDS_EDIT_DISBURSEMENT: &[u8; 4] =
    selector!("editDisbursement(uint64,string,uint64,uint64,string)void");
const REWARDS_CREATE_USER_ALLOCATIONS: &[u8; 4] =
    selector!("createUserAllocations(pay,uint64,(address,uint64)[])void");
const REWARDS_CREATE_ASA_USER_ALLOCATIONS: &[u8; 4] =
    selector!("createAsaUserAllocations(axfer,uint64,(address,uint64)[])void");
const REWARDS_FINALIZE_DISBURSEMENT: &[u8; 4] = selector!("finalizeDisbursement(uint64)void");
const REWARDS_CREATE_INSTANT_DISBURSEMENT: &[u8; 4] =
    selector!("createInstantDisbursement(pay,uint64,uint64,(address,uint64)[])uint64");
const REWARDS_CREATE_INSTANT_ASA_DISBURSEMENT: &[u8; 4] =
    selector!("createInstantAsaDisbursement(pay,axfer,uint64,uint64,(address,uint64)[])uint64");
const REWARDS_CLAIM_REWARDS: &[u8; 4] = selector!("claimRewards((uint64,uint64)[])void");
const REWARDS_RECLAIM_REWARDS: &[u8; 4] =
    selector!("reclaimRewards(uint64,(address,uint64)[])void");
const REWARDS_WITHDRAW_MBR_CREDITS: &[u8; 4] =
    selector!("withdrawMbrCredits(uint64,uint64)void");
const REWARDS_CLOSE_DISBURSEMENT: &[u8; 4] = selector!("closeDisbursement(uint64)void");
const INBOX_CLAIM: &[u8; 4] = selector!("arc59_claim(uint64)void");
const INBOX_REJECT: &[u8; 4] = selector!("arc59_reject(uint64)void");
const INBOX_CLAIM_ALGO: &[u8; 4] = selector!("arc59_claimAlgo()void");

#[avm_sdk::contract]
pub struct RewardsPlugin {
    #[state(key = "legacy_rewards")]
    legacyRewards: GlobalState<u64>,
    #[state(key = "inbox_router")]
    inboxRouter: GlobalState<u64>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
}

#[avm_sdk::contract]
impl RewardsPlugin {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        akitaDAO: u64,
        legacyRewards: u64,
        inboxRouter: u64,
    ) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.legacyRewards.set(legacyRewards);
        self.inboxRouter.set(inboxRouter);
    }

    fn assert_known_rewards(&self, rewardsApp: u64) {
        avm_sdk::logged_assert!(
            rewardsApp != 0
                && (rewardsApp == get_akita_app_list(self.akitaDAO.get()).rewards
                    || rewardsApp == self.legacyRewards.get()),
            "errRwap"
        );
    }

    #[avm_sdk::method]
    pub fn createDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
        mbrCredits: u64,
        reclaimTo: Address,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let mbrAmount = rewards_mbr(title, note).disbursements;
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(
            Some(sender),
            AppId(rewardsID).address(),
            mbrAmount + mbrCredits,
            None,
        );
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_DISBURSEMENT);
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        app_arg(reclaimTo);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method(name = "createDisbursement")]
    pub fn legacyCreateDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
        mbrCredits: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let mbrAmount = rewards_mbr(title, note).disbursements;
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(
            Some(sender),
            AppId(rewardsID).address(),
            mbrAmount + mbrCredits,
            None,
        );
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_LEGACY_CREATE_DISBURSEMENT);
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn editDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_EDIT_DISBURSEMENT);
        app_arg(id);
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        submit();
    }

    #[avm_sdk::method]
    pub fn createUserAllocations(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        allocations: Array<(Address, u64)>,
        sum: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rewardsAddr = AppId(rewardsID).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_USER_ALLOCATIONS);
        app_arg(id);
        app_arg(allocations);
        submit();
    }

    #[avm_sdk::method]
    pub fn createAsaUserAllocations(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        assetID: u64,
        allocations: Array<(Address, u64)>,
        sum: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rewardsAddr = AppId(rewardsID).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_asset_transfer(Some(sender), assetID, rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_ASA_USER_ALLOCATIONS);
        app_arg(id);
        app_arg(allocations);
        submit();
    }

    #[avm_sdk::method]
    pub fn finalizeDisbursement(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_FINALIZE_DISBURSEMENT);
        app_arg(id);
        submit();
    }

    #[avm_sdk::method]
    pub fn createInstantDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<(Address, u64)>,
        sum: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rewardsAddr = AppId(rewardsID).address();
        let costs = rewards_mbr(String::empty(), String::empty());
        let mbrAmount = costs.disbursements + costs.userAllocations * allocations.len();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(Some(sender), rewardsAddr, mbrAmount + sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_INSTANT_DISBURSEMENT);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(allocations);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn createInstantAsaDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        assetID: u64,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<(Address, u64)>,
        sum: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rewardsAddr = AppId(rewardsID).address();
        let costs = rewards_mbr(String::empty(), String::empty());
        let mbrAmount = costs.disbursements + costs.userAllocations * allocations.len();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(Some(sender), rewardsAddr, mbrAmount, None);
        next_asset_transfer(Some(sender), assetID, rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_INSTANT_ASA_DISBURSEMENT);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(allocations);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn claimRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewards: Array<(u64, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CLAIM_REWARDS);
        app_arg(rewards);
        submit();
    }

    #[avm_sdk::method]
    pub fn reclaimRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        reclaims: Array<(Address, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list(self.akitaDAO.get()).rewards;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_RECLAIM_REWARDS);
        app_arg(id);
        app_arg(reclaims);
        submit();
    }

    #[avm_sdk::method]
    pub fn claimLegacyRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewards: Array<(u64, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let legacy = self.legacyRewards.get();
        avm_sdk::logged_assert!(legacy != 0, "errRwap");
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), legacy, Some(rekeyTo));
        app_selector(REWARDS_CLAIM_REWARDS);
        app_arg(rewards);
        submit();
    }

    #[avm_sdk::method]
    pub fn reclaimLegacyRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        reclaims: Array<(Address, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let legacy = self.legacyRewards.get();
        avm_sdk::logged_assert!(legacy != 0, "errRwap");
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), legacy, Some(rekeyTo));
        app_selector(REWARDS_RECLAIM_REWARDS);
        app_arg(id);
        app_arg(reclaims);
        submit();
    }

    #[avm_sdk::method]
    pub fn withdrawMbrCredits(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewardsApp: u64,
        id: u64,
        amount: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.assert_known_rewards(rewardsApp);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsApp, Some(rekeyTo));
        app_selector(REWARDS_WITHDRAW_MBR_CREDITS);
        app_arg(id);
        app_arg(amount);
        submit();
    }

    #[avm_sdk::method]
    pub fn closeDisbursement(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewardsApp: u64,
        id: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.assert_known_rewards(rewardsApp);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsApp, Some(rekeyTo));
        app_selector(REWARDS_CLOSE_DISBURSEMENT);
        app_arg(id);
        submit();
    }

    #[avm_sdk::method]
    pub fn claimInbox(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        if !sender.is_opted_in_asset(AssetId(asset)) {
            begin_asset_transfer(Some(sender), asset, sender, 0, None);
            submit();
        }
        let inbox = self.inboxRouter.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_CLAIM);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn rejectInbox(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let inbox = self.inboxRouter.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_REJECT);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn claimInboxAlgo(&self, wallet: u64, rekeyBack: bool) {
        let sender = get_controlled_spending_account(wallet);
        let inbox = self.inboxRouter.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_CLAIM_ALGO);
        submit();
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        require_akita_dao_wallet(self.akitaDAO.get());
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self, title: String, note: String) -> RewardsMBRData {
        rewards_mbr(title, note)
    }
}
