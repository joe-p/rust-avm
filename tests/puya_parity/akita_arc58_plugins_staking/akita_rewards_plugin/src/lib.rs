//! Port of Akita's `RewardsPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/rewards/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{
    Address,
    AppId,
    Array,
    AssetId,
    GlobalState,
    String,
    selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CREATE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_LEGACY_CREATE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsLegacyAbiMarker as RewardsLegacyAbi>::create_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_EDIT_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::edit_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CREATE_USER_ALLOCATIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_user_allocations)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CREATE_ASA_USER_ALLOCATIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_asa_user_allocations)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_FINALIZE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::finalize_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CREATE_INSTANT_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CREATE_INSTANT_ASA_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_asa_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CLAIM_REWARDS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::claim_rewards)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_RECLAIM_REWARDS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::reclaim_rewards)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_WITHDRAW_MBR_CREDITS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::withdraw_mbr_credits)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REWARDS_CLOSE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::close_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
fn INBOX_CLAIM() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc59InboxAbiMarker as Arc59InboxAbi>::arc59_claim)
}
#[inline(always)]
#[allow(non_snake_case)]
fn INBOX_REJECT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc59InboxAbiMarker as Arc59InboxAbi>::arc59_reject)
}
#[inline(always)]
#[allow(non_snake_case)]
fn INBOX_CLAIM_ALGO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc59InboxAbiMarker as Arc59InboxAbi>::arc59_claim_algo)
}

#[puya_sdk::contract]
pub struct RewardsPlugin {
    #[state(name = "legacyRewards")]
    legacy_rewards: GlobalState<u64>,
    #[state(name = "inboxRouter")]
    inbox_router: GlobalState<u64>,
}

impl AkitaBaseState for RewardsPlugin {}

#[puya_sdk::contract]
impl RewardsPlugin {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        akitaDAO: u64,
        legacyRewards: u64,
        inboxRouter: u64,
    ) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.legacy_rewards.set(legacyRewards);
        self.inbox_router.set(inboxRouter);
    }

    fn assert_known_rewards(&self, rewardsApp: u64) {
        puya_sdk::logged_assert!(
            rewardsApp != 0
                && (rewardsApp == get_akita_app_list_field::<8>(self.akita_dao().get())
                    || rewardsApp == self.legacy_rewards.get()),
            "errRwap"
        );
    }

    #[puya_sdk::method]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(
            Some(sender),
            AppId(rewardsID).address(),
            mbrAmount + mbrCredits,
            None,
        );
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_DISBURSEMENT());
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        app_arg(reclaimTo);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method(name = "createDisbursement")]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(
            Some(sender),
            AppId(rewardsID).address(),
            mbrAmount + mbrCredits,
            None,
        );
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_LEGACY_CREATE_DISBURSEMENT());
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_EDIT_DISBURSEMENT());
        app_arg(id);
        app_arg(title);
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(note);
        submit();
    }

    #[puya_sdk::method]
    pub fn createUserAllocations(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        allocations: Array<(Address, u64)>,
        sum: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rewardsAddr = AppId(rewardsID).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_USER_ALLOCATIONS());
        app_arg(id);
        app_arg(allocations);
        submit();
    }

    #[puya_sdk::method]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rewardsAddr = AppId(rewardsID).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_asset_transfer(Some(sender), assetID, rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_ASA_USER_ALLOCATIONS());
        app_arg(id);
        app_arg(allocations);
        submit();
    }

    #[puya_sdk::method]
    pub fn finalizeDisbursement(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_FINALIZE_DISBURSEMENT());
        app_arg(id);
        submit();
    }

    #[puya_sdk::method]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rewardsAddr = AppId(rewardsID).address();
        let costs = rewards_mbr(String::empty(), String::empty());
        let mbrAmount = costs.disbursements + costs.userAllocations * allocations.len();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(Some(sender), rewardsAddr, mbrAmount + sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_INSTANT_DISBURSEMENT());
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(allocations);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rewardsAddr = AppId(rewardsID).address();
        let costs = rewards_mbr(String::empty(), String::empty());
        let mbrAmount = costs.disbursements + costs.userAllocations * allocations.len();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        begin_payment(Some(sender), rewardsAddr, mbrAmount, None);
        next_asset_transfer(Some(sender), assetID, rewardsAddr, sum, None);
        next_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CREATE_INSTANT_ASA_DISBURSEMENT());
        app_arg(timeToUnlock);
        app_arg(expiration);
        app_arg(allocations);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
    pub fn claimRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewards: Array<(u64, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_CLAIM_REWARDS());
        app_arg(rewards);
        submit();
    }

    #[puya_sdk::method]
    pub fn reclaimRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        reclaims: Array<(Address, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let rewardsID = get_akita_app_list_field::<8>(self.akita_dao().get());
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), rewardsID, Some(rekeyTo));
        app_selector(REWARDS_RECLAIM_REWARDS());
        app_arg(id);
        app_arg(reclaims);
        submit();
    }

    #[puya_sdk::method]
    pub fn claimLegacyRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        rewards: Array<(u64, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let legacy = self.legacy_rewards.get();
        puya_sdk::logged_assert!(legacy != 0, "errRwap");
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), legacy, Some(rekeyTo));
        app_selector(REWARDS_CLAIM_REWARDS());
        app_arg(rewards);
        submit();
    }

    #[puya_sdk::method]
    pub fn reclaimLegacyRewards(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        reclaims: Array<(Address, u64)>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let legacy = self.legacy_rewards.get();
        puya_sdk::logged_assert!(legacy != 0, "errRwap");
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), legacy, Some(rekeyTo));
        app_selector(REWARDS_RECLAIM_REWARDS());
        app_arg(id);
        app_arg(reclaims);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(REWARDS_WITHDRAW_MBR_CREDITS());
        app_arg(id);
        app_arg(amount);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(REWARDS_CLOSE_DISBURSEMENT());
        app_arg(id);
        submit();
    }

    #[puya_sdk::method]
    pub fn claimInbox(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        if !sender.is_opted_in_asset(AssetId(asset)) {
            begin_asset_transfer(Some(sender), asset, sender, 0, None);
            submit();
        }
        let inbox = self.inbox_router.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_CLAIM());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn rejectInbox(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let inbox = self.inbox_router.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_REJECT());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn claimInboxAlgo(&self, wallet: u64, rekeyBack: bool) {
        let sender = get_controlled_spending_account(wallet);
        let inbox = self.inbox_router.get();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), inbox, Some(rekeyTo));
        app_selector(INBOX_CLAIM_ALGO());
        submit();
    }

}

impl AkitaBase for RewardsPlugin {}
impl BaseRewards for RewardsPlugin {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc59InboxAbi {
    #[puya_sdk::method(name = "arc59_claim")]
    fn arc59_claim(&self, arg0: u64);
    #[puya_sdk::method(name = "arc59_reject")]
    fn arc59_reject(&self, arg0: u64);
    #[puya_sdk::method(name = "arc59_claimAlgo")]
    fn arc59_claim_algo(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct Arc59InboxAbiMarker;
impl Arc59InboxAbi for Arc59InboxAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RewardsAbi {
    #[puya_sdk::method(name = "createDisbursement")]
    fn create_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: u64, arg3: u64, arg4: puya_sdk::String, arg5: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "editDisbursement")]
    fn edit_disbursement(&self, arg0: u64, arg1: puya_sdk::String, arg2: u64, arg3: u64, arg4: puya_sdk::String);
    #[puya_sdk::method(name = "createUserAllocations")]
    fn create_user_allocations(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "createAsaUserAllocations")]
    fn create_asa_user_allocations(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: u64, arg2: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "finalizeDisbursement")]
    fn finalize_disbursement(&self, arg0: u64);
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>) -> u64;
    #[puya_sdk::method(name = "createInstantAsaDisbursement")]
    fn create_instant_asa_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>) -> u64;
    #[puya_sdk::method(name = "claimRewards")]
    fn claim_rewards(&self, arg0: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "reclaimRewards")]
    fn reclaim_rewards(&self, arg0: u64, arg1: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "withdrawMbrCredits")]
    fn withdraw_mbr_credits(&self, arg0: u64, arg1: u64);
    #[puya_sdk::method(name = "closeDisbursement")]
    fn close_disbursement(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct RewardsAbiMarker;
impl RewardsAbi for RewardsAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RewardsLegacyAbi {
    #[puya_sdk::method(name = "createDisbursement")]
    fn create_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: u64, arg3: u64, arg4: puya_sdk::String) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct RewardsLegacyAbiMarker;
impl RewardsLegacyAbi for RewardsLegacyAbiMarker {}

