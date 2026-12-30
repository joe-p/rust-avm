//! Port of Akita's `Rewards`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/rewards/*.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiPayment};
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTxn, TransactionBase};
use avm_sdk::{
    Address, AppId, Array, AssetId, BoxMap, Bytes, GlobalState, String, TxnType, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Rewards",
    state_totals(global_uints = 2, global_bytes = 1, local_uints = 0, local_bytes = 0)
)]
pub struct Rewards {
    // GLOBAL STATE
    /// the disbursement id cursor
    #[state(key = "disbursement_id")]
    disbursementID: GlobalState<u64>,
    /// the current version of the contract
    #[state(key = "version")]
    version: GlobalState<String>,
    /// the app ID of the Akita DAO
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,

    // BOXES
    /// the disbursement map of tokens; key = uint64 disbursement id
    #[state(key_prefix = "d")]
    disbursements: BoxMap<u64, DisbursementDetails>,
    /// the user allocations of disbursements; key = UserAllocationsKey
    #[state(key_prefix = "u")]
    userAllocations: BoxMap<UserAllocationsKey, u64>,
}

#[avm_sdk::contract(name = "Rewards")]
impl Rewards {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.disbursementID.set(1);
    }

    // PRIVATE METHODS ------------------------------------------------------------------------------

    fn getAkitaDAOWallet(&self) -> AppId {
        let dao = self.akitaDAO.value();
        let (wallet_id, _) = intrinsics::app_global_get_ex_u64(
            dao.0,
            Bytes::from_slice(AKITA_DAO_WALLET_KEY),
        );
        AppId(wallet_id)
    }

    fn newDisbursementID(&self) -> u64 {
        let id = self.disbursementID.value();
        self.disbursementID.set(id + 1);
        id
    }

    fn addMbrCredit(&self, id: u64, amount: u64) {
        let field = self.disbursements.box_at(id).field_mbrCredits();
        field.set(field.get() + amount);
    }

    /// Remembers who funds disbursement `id` when it is not the creator (the caller).
    fn sponsor(&self, id: u64, payer: Address) -> u64 {
        record_payer(self.disbursements.box_key(id), payer, tx::sender());
        sponsor_cost(payer, tx::sender())
    }

    fn useMbrCredit(&self, id: u64, amount: u64) {
        let field = self.disbursements.box_at(id).field_mbrCredits();
        avm_sdk::logged_assert!(field.get() >= amount, "errImbr");
        field.set(field.get() - amount);
    }

    /// Credits held by allocation boxes are `allocations * UserAllocationMBR`; a deleted box releases one.
    fn refundAllocationMbr(&self, id: u64) {
        self.addMbrCredit(id, USER_ALLOCATION_MBR);
    }

    /// `0` = no unlock delay; otherwise it must not be in the past.
    fn assertValidUnlock(&self, timeToUnlock: u64) {
        avm_sdk::logged_assert!(
            timeToUnlock >= global::latest_timestamp() || timeToUnlock == 0,
            "errIdut"
        );
    }

    /// `0` = never expires; otherwise at least a minute in the future.
    fn assertValidExpiration(&self, expiration: u64) {
        avm_sdk::logged_assert!(
            expiration >= global::latest_timestamp() + 60 || expiration == 0,
            "errIdxt"
        );
    }

    /// Writes one allocation. A repeated address tops up its existing box instead of failing.
    fn writeAllocation(&self, id: u64, address: Address, asset: u64, amount: u64) -> u64 {
        if amount == 0 {
            return 0;
        }

        let key = UserAllocationsKey {
            address,
            asset,
            disbursementID: id,
        };
        let (previous, exists) = self.userAllocations.maybe(key);

        let amount_field = self.disbursements.box_at(id).field_amount();
        amount_field.set(amount_field.get() + amount);

        if exists {
            self.userAllocations.set(key, previous + amount);
            return 0;
        }

        self.userAllocations.set(key, amount);
        let allocations_field = self.disbursements.box_at(id).field_allocations();
        allocations_field.set(allocations_field.get() + 1);
        1
    }

    /// Grouped asset transfer into this app from the caller: no clawback source, no rekey, and a
    /// close-out (if any) only to this app.
    fn assertInboundAssetTransfer(&self, assetXfer: AssetTransferTxn, amount: u64) {
        avm_sdk::logged_assert!(assetXfer.sender() == tx::sender(), "errIxfr");
        avm_sdk::logged_assert!(
            assetXfer.asset_sender() == global::zero_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(
            assetXfer.rekey_to() == global::zero_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(
            assetXfer.asset_close_to() == global::zero_address()
                || assetXfer.asset_close_to() == global::current_application_address(),
            "errIcto"
        );
        avm_sdk::logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(assetXfer.asset_amount() == amount, "errIxfr");
    }

    /// Deletes a disbursement with no outstanding allocations and returns the MBR its box held plus
    /// the remaining MBR credits.
    fn deleteDisbursement(&self, id: u64) -> u64 {
        let d = self.disbursements.get(id);
        let released =
            disbursement_box_mbr(d.title.len(), d.note.len()) + d.mbrCredits;
        let _ = self.disbursements.delete(id);
        released
    }

    /// Writes a finalized instant disbursement of `asset`.
    fn newInstantDisbursement(
        &self,
        asset: u64,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<UserAllocation>,
        reclaimTo: Address,
    ) -> (u64, u64, u64) {
        avm_sdk::logged_assert!(
            allocations.len() > 0,
            "errDbma"
        );
        self.assertValidUnlock(timeToUnlock);
        self.assertValidExpiration(expiration);

        let id = self.newDisbursementID();

        let allocationsMbr = USER_ALLOCATION_MBR * allocations.len();
        let mbrAmount = MIN_DISBURSEMENTS_MBR + allocationsMbr;

        self.disbursements.set(
            id,
            DisbursementDetails {
                creator: tx::sender(),
                finalized: true,
                title: String::empty(),
                amount: 0,
                timeToUnlock,
                expiration,
                allocations: 0,
                distributed: 0,
                mbrCredits: allocationsMbr,
                reclaimTo,
                note: String::empty(),
            },
        );

        let mut sum = 0u64;
        let mut newBoxes = 0u64;
        let len = allocations.len();
        let mut i = 0u64;
        while i < len {
            let (address, amount) = allocations.get(i);
            newBoxes += self.writeAllocation(id, address, asset, amount);
            sum += amount;
            i += 1;
        }
        self.useMbrCredit(id, USER_ALLOCATION_MBR * newBoxes);

        (id, sum, mbrAmount)
    }

    fn newDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
        reclaimTo: Address,
    ) -> u64 {
        let id = self.newDisbursementID();

        let costs = self.mbr(title, note);
        let mbrAmount = costs.disbursements;

        // Anyone may fund the storage. Any surplus becomes MBR credit, which returns to whoever paid.
        let sponsor = self.sponsor(id, mbrPayment.sender());
        assert_plain_payment(mbrPayment);
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            mbrPayment.amount() >= mbrAmount + sponsor,
            "errIpay"
        );

        self.disbursements.set(
            id,
            DisbursementDetails {
                creator: tx::sender(),
                finalized: false,
                title,
                amount: 0,
                timeToUnlock,
                expiration,
                allocations: 0,
                distributed: 0,
                mbrCredits: mbrPayment.amount() - mbrAmount - sponsor,
                reclaimTo,
                note,
            },
        );

        id
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(AppId(akitaDAO));
    }

    // REWARDS METHODS ------------------------------------------------------------------------------

    #[avm_sdk::method]
    pub fn fundMbrCredits(&self, id: u64, payment: PaymentTxn) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");
        avm_sdk::logged_assert!(
            self.disbursements.box_at(id).field_creator().get() == tx::sender(),
            "errYncr"
        );
        let record = self.disbursements.box_key(id);
        avm_sdk::logged_assert!(
            payment.sender() == payer_of(record, tx::sender()),
            "errIpyr"
        );
        assert_plain_payment(payment);
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(payment.amount() > 0, "errIpay");

        self.addMbrCredit(id, payment.amount());
    }

    #[avm_sdk::method]
    pub fn withdrawMbrCredits(&self, id: u64, amount: u64) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");
        avm_sdk::logged_assert!(
            self.disbursements.box_at(id).field_creator().get() == tx::sender(),
            "errYncr"
        );
        avm_sdk::logged_assert!(amount > 0, "errImbr");
        let credits = self.disbursements.box_at(id).field_mbrCredits();
        avm_sdk::logged_assert!(credits.get() >= amount, "errImbr");
        credits.set(credits.get() - amount);

        // credits go back to whoever funded the disbursement (the creator, unless someone else paid)
        let payer = payer_of(self.disbursements.box_key(id), tx::sender());
        let receiver = if can_receive_algo(payer, amount) {
            payer
        } else {
            tx::sender()
        };
        AbiPayment::new(receiver, amount).submit();
    }

    /// Opens a draft disbursement; allocations follow in batches, then `finalizeDisbursement`.
    #[avm_sdk::method]
    pub fn createDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
        reclaimTo: Address,
    ) -> u64 {
        self.newDisbursement(
            mbrPayment,
            title,
            timeToUnlock,
            expiration,
            note,
            reclaimTo,
        )
    }

    /// The pre-reclaim-target selector: `createDisbursement` with no reclaim target.
    #[avm_sdk::method(name = "createDisbursement")]
    pub fn legacyCreateDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
    ) -> u64 {
        self.newDisbursement(
            mbrPayment,
            title,
            timeToUnlock,
            expiration,
            note,
            global::zero_address(),
        )
    }

    #[avm_sdk::method]
    pub fn editDisbursement(
        &self,
        id: u64,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
    ) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");

        let d = self.disbursements.get(id);
        avm_sdk::logged_assert!(tx::sender() == d.creator, "errYncr");
        avm_sdk::logged_assert!(d.finalized == false, "errDbaf");

        // The box grows or shrinks with the strings; charge or release that MBR against the
        // creator's credits so this app never funds (or keeps) the difference.
        let oldMbr = disbursement_box_mbr(d.title.len(), d.note.len());
        let newMbr = disbursement_box_mbr(title.len(), note.len());
        let mut newCredits = d.mbrCredits;
        if newMbr > oldMbr {
            let delta = newMbr - oldMbr;
            avm_sdk::logged_assert!(newCredits >= delta, "errImbr");
            newCredits -= delta;
        } else if oldMbr > newMbr {
            newCredits += oldMbr - newMbr;
        }

        self.disbursements.modify(id, move |mut cur| {
            cur.mbrCredits = newCredits;
            cur.title = title;
            cur.timeToUnlock = timeToUnlock;
            cur.expiration = expiration;
            cur.note = note;
            cur
        });
    }

    #[avm_sdk::method]
    pub fn createUserAllocations(
        &self,
        payment: PaymentTxn,
        id: u64,
        allocations: Array<UserAllocation>,
    ) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");

        let d = self.disbursements.get(id);
        avm_sdk::logged_assert!(tx::sender() == d.creator, "errYncr");
        avm_sdk::logged_assert!(!d.finalized, "errDbaf");

        let mut sum = 0u64;
        let mut newBoxes = 0u64;
        let len = allocations.len();
        let mut i = 0u64;
        while i < len {
            let (address, amount) = allocations.get(i);
            newBoxes += self.writeAllocation(id, address, 0, amount);
            sum += amount;
            i += 1;
        }

        self.useMbrCredit(id, USER_ALLOCATION_MBR * newBoxes);

        assert_bound_payment(
            payment,
            tx::sender(),
            global::current_application_address(),
            sum,
        );
    }

    #[avm_sdk::method]
    pub fn createAsaUserAllocations(
        &self,
        assetXfer: AssetTransferTxn,
        id: u64,
        allocations: Array<UserAllocation>,
    ) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");

        let d = self.disbursements.get(id);
        avm_sdk::logged_assert!(tx::sender() == d.creator, "errYncr");
        avm_sdk::logged_assert!(!d.finalized, "errDbaf");

        let asset = assetXfer.xfer_asset();
        let asset_id = asset.id();
        let mut matchSum = 0u64;
        let mut newBoxes = 0u64;
        let len = allocations.len();
        let mut i = 0u64;
        while i < len {
            let (address, amount) = allocations.get(i);
            newBoxes += self.writeAllocation(id, address, asset_id, amount);
            matchSum += amount;
            i += 1;
        }

        self.useMbrCredit(id, USER_ALLOCATION_MBR * newBoxes);

        assert_bound_asset_transfer(
            assetXfer,
            tx::sender(),
            global::current_application_address(),
            asset,
            matchSum,
        );
    }

    /// Creates and finalizes a multi-ASA disbursement funded by the `allocations.length + 1`
    /// transactions immediately before this call.
    #[avm_sdk::method]
    pub fn createAsaDisbursementFromGroup(
        &self,
        mbrPaymentIndex: u64,
        assetTransferStartIndex: u64,
        title: String,
        timeToUnlock: u64,
        expiration: u64,
        note: String,
        allocations: Array<UserAllocation>,
    ) -> u64 {
        let count = allocations.len();
        avm_sdk::logged_assert!(count > 0, "errDbma");
        avm_sdk::logged_assert!(tx::group_index() > count, "errIgix");
        avm_sdk::logged_assert!(
            assetTransferStartIndex == tx::group_index() - count,
            "errIgix"
        );
        avm_sdk::logged_assert!(
            mbrPaymentIndex == assetTransferStartIndex - 1,
            "errIgix"
        );

        self.assertValidUnlock(timeToUnlock);
        self.assertValidExpiration(expiration);

        let id = self.newDisbursementID();
        let payment = PaymentTxn::from_group_index(mbrPaymentIndex);

        let costs = self.mbr(title, note);
        let disbursementMbrAmount = costs.disbursements;
        let allocationMbrAmount = costs.userAllocations * count;

        // exact: no surplus may turn into withdrawable credit
        assert_exact_payment(
            payment,
            global::current_application_address(),
            disbursementMbrAmount + allocationMbrAmount + self.sponsor(id, payment.sender()),
        );

        self.disbursements.set(
            id,
            DisbursementDetails {
                creator: tx::sender(),
                finalized: false,
                title,
                amount: 0,
                timeToUnlock,
                expiration,
                allocations: 0,
                distributed: 0,
                mbrCredits: allocationMbrAmount,
                reclaimTo: global::zero_address(),
                note,
            },
        );

        let mut newBoxes = 0u64;
        let mut i = 0u64;
        while i < count {
            let assetXfer =
                AssetTransferTxn::from_group_index(assetTransferStartIndex + i);
            let (address, amount) = allocations.get(i);
            avm_sdk::logged_assert!(amount > 0, "errDbem");
            assert_bound_asset_transfer(
                assetXfer,
                tx::sender(),
                global::current_application_address(),
                assetXfer.xfer_asset(),
                amount,
            );
            newBoxes += self.writeAllocation(
                id,
                address,
                assetXfer.xfer_asset().id(),
                amount,
            );
            i += 1;
        }

        self.useMbrCredit(id, USER_ALLOCATION_MBR * newBoxes);

        avm_sdk::logged_assert!(
            self.disbursements.box_at(id).field_amount().get() > 0,
            "errDbem"
        );
        avm_sdk::logged_assert!(
            self.disbursements.box_at(id).field_allocations().get() > 0,
            "errDbma"
        );

        self.disbursements.box_at(id).field_finalized().set(true);

        id
    }

    #[avm_sdk::method]
    pub fn finalizeDisbursement(&self, id: u64) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");

        let d = self.disbursements.get(id);
        avm_sdk::logged_assert!(tx::sender() == d.creator, "errYncr");
        avm_sdk::logged_assert!(!d.finalized, "errDbaf");
        self.assertValidUnlock(d.timeToUnlock);
        self.assertValidExpiration(d.expiration);
        avm_sdk::logged_assert!(d.amount > 0, "errDbem");
        avm_sdk::logged_assert!(
            d.allocations > 0,
            "errDbma"
        );

        self.disbursements.box_at(id).field_finalized().set(true);
    }

    /// Instant ALGO disbursement.
    #[avm_sdk::method]
    pub fn createInstantDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<UserAllocation>,
        reclaimTo: Address,
    ) -> u64 {
        let (id, sum, mbrAmount) =
            self.newInstantDisbursement(0, timeToUnlock, expiration, allocations, reclaimTo);
        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            mbrAmount + sum + self.sponsor(id, mbrPayment.sender()),
        );
        id
    }

    /// The pre-reclaim-target selector: `createInstantDisbursement` with no reclaim target.
    #[avm_sdk::method(name = "createInstantDisbursement")]
    pub fn legacyCreateInstantDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<UserAllocation>,
    ) -> u64 {
        let (id, sum, mbrAmount) = self.newInstantDisbursement(
            0,
            timeToUnlock,
            expiration,
            allocations,
            global::zero_address(),
        );
        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            mbrAmount + sum + self.sponsor(id, mbrPayment.sender()),
        );
        id
    }

    /// Instant ASA disbursement; same rules as `createInstantDisbursement`.
    #[avm_sdk::method]
    pub fn createInstantAsaDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<UserAllocation>,
        reclaimTo: Address,
    ) -> u64 {
        let (id, sum, mbrAmount) = self.newInstantDisbursement(
            assetXfer.xfer_asset().id(),
            timeToUnlock,
            expiration,
            allocations,
            reclaimTo,
        );
        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            mbrAmount + self.sponsor(id, mbrPayment.sender()),
        );
        self.assertInboundAssetTransfer(assetXfer, sum);
        id
    }

    /// The pre-reclaim-target selector: `createInstantAsaDisbursement` with no reclaim target.
    #[avm_sdk::method(name = "createInstantAsaDisbursement")]
    pub fn legacyCreateInstantAsaDisbursement(
        &self,
        mbrPayment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        timeToUnlock: u64,
        expiration: u64,
        allocations: Array<UserAllocation>,
    ) -> u64 {
        let (id, sum, mbrAmount) = self.newInstantDisbursement(
            assetXfer.xfer_asset().id(),
            timeToUnlock,
            expiration,
            allocations,
            global::zero_address(),
        );
        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            mbrAmount + self.sponsor(id, mbrPayment.sender()),
        );
        self.assertInboundAssetTransfer(assetXfer, sum);
        id
    }

    #[avm_sdk::method]
    pub fn claimRewards(&self, rewards: Array<ClaimDetails>) {
        let len = rewards.len();
        let mut i = 0u64;
        while i < len {
            let (rewardID, asset) = rewards.get(i);
            avm_sdk::logged_assert!(
                self.disbursements.exists(rewardID),
                "errDbne"
            );

            let d = self.disbursements.get(rewardID);
            avm_sdk::logged_assert!(d.finalized, "errDbnl");
            avm_sdk::logged_assert!(
                d.timeToUnlock <= global::latest_timestamp(),
                "errDblk"
            );
            // expiration 0 = never expires
            avm_sdk::logged_assert!(
                d.expiration == 0 || d.expiration >= global::latest_timestamp(),
                "errDblk"
            );
            avm_sdk::logged_assert!(d.amount > d.distributed, "errDbfd");

            let key = UserAllocationsKey {
                address: tx::sender(),
                asset,
                disbursementID: rewardID,
            };
            avm_sdk::logged_assert!(
                self.userAllocations.exists(key),
                "errAlne"
            );
            let userAllocation = self.userAllocations.get(key);

            let allocations = self.disbursements.box_at(rewardID).field_allocations();
            allocations.set(allocations.get() - 1);
            let distributed = self.disbursements.box_at(rewardID).field_distributed();
            distributed.set(distributed.get() + userAllocation);
            let _ = self.userAllocations.delete(key);
            self.refundAllocationMbr(rewardID);

            if asset != 0 {
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_asset_receiver(tx::sender());
                itxn::field_asset_amount(userAllocation);
                itxn::field_xfer_asset(AssetId(asset));
                itxn::field_note(d.note.as_bytes());
                itxn::field_fee(0);
                itxn::submit();
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_receiver(tx::sender());
                itxn::field_amount(userAllocation);
                itxn::field_note(d.note.as_bytes());
                itxn::field_fee(0);
                itxn::submit();
            }
            i += 1;
        }
    }

    #[avm_sdk::method]
    pub fn reclaimRewards(&self, id: u64, reclaims: Array<AllocationReclaimDetails>) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");
        let d = self.disbursements.get(id);

        avm_sdk::logged_assert!(d.creator == tx::sender(), "errYncr");
        avm_sdk::logged_assert!(d.finalized, "errDbnl");
        // a never-expiring (0) disbursement can never be reclaimed
        avm_sdk::logged_assert!(
            d.expiration != 0 && d.expiration < global::latest_timestamp(),
            "errDbnx"
        );

        let len = reclaims.len();
        let mut i = 0u64;
        while i < len {
            let (address, asset) = reclaims.get(i);
            let key = UserAllocationsKey {
                address,
                asset,
                disbursementID: id,
            };
            avm_sdk::logged_assert!(
                self.userAllocations.exists(key),
                "errAlne"
            );
            let userAllocation = self.userAllocations.get(key);

            let allocations = self.disbursements.box_at(id).field_allocations();
            allocations.set(allocations.get() - 1);
            let amount_field = self.disbursements.box_at(id).field_amount();
            amount_field.set(amount_field.get() - userAllocation);
            let _ = self.userAllocations.delete(key);
            self.refundAllocationMbr(id);

            if asset != 0 {
                AbiAssetTransfer::new(AssetId(asset), d.creator, userAllocation).submit();
            } else {
                AbiPayment::new(d.creator, userAllocation).submit();
            }
            i += 1;
        }
    }

    /// Permissionless sweep of an expired disbursement that has a reclaim target.
    #[avm_sdk::method]
    pub fn sweepExpired(&self, id: u64, reclaims: Array<AllocationReclaimDetails>) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");
        let d = self.disbursements.get(id);
        let finalized = d.finalized;
        let expiration = d.expiration;
        let reclaimTo = d.reclaimTo;
        avm_sdk::logged_assert!(
            reclaimTo != global::zero_address(),
            "errDbns"
        );
        avm_sdk::logged_assert!(finalized, "errDbnl");
        avm_sdk::logged_assert!(
            expiration != 0 && expiration < global::latest_timestamp(),
            "errDbnx"
        );

        // Reward amounts go to the reclaim target. Storage goes back to whoever funded the
        // disbursement: a recorded payer, or the reclaim target when the creator paid for it.
        let mut algoAmount = 0u64;
        let mut storage = 0u64;
        let len = reclaims.len();
        let mut i = 0u64;
        while i < len {
            let (address, asset) = reclaims.get(i);
            let key = UserAllocationsKey {
                address,
                asset,
                disbursementID: id,
            };
            let (userAllocation, exists) = self.userAllocations.maybe(key);
            if exists {
                let allocations = self.disbursements.box_at(id).field_allocations();
                allocations.set(allocations.get() - 1);
                let amount_field = self.disbursements.box_at(id).field_amount();
                amount_field.set(amount_field.get() - userAllocation);
                let _ = self.userAllocations.delete(key);
                storage += USER_ALLOCATION_MBR;

                if asset == 0 {
                    algoAmount += userAllocation;
                } else {
                    avm_sdk::logged_assert!(
                        reclaimTo.is_opted_in_asset(AssetId(asset)),
                        "errRcoi"
                    );
                    AbiAssetTransfer::new(AssetId(asset), reclaimTo, userAllocation).submit();
                }
            }
            i += 1;
        }

        let record = self.disbursements.box_key(id);
        let mut funder = payer_of(record, reclaimTo);
        if self.disbursements.box_at(id).field_allocations().get() == 0 {
            let released = storage + self.deleteDisbursement(id);
            let (receiver, total) = release_deposit(record, reclaimTo, released);
            funder = receiver;
            storage = total;
        }
        if funder == reclaimTo || !can_receive_algo(funder, storage) {
            algoAmount += storage;
        } else if storage > 0 {
            AbiPayment::new(funder, storage).submit();
        }

        if algoAmount > 0 {
            AbiPayment::new(reclaimTo, algoAmount).submit();
        }
    }

    /// Deletes a disbursement with no outstanding allocations and refunds its box MBR and any
    /// remaining MBR credits to whoever funded it.
    #[avm_sdk::method]
    pub fn closeDisbursement(&self, id: u64) {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");
        let d = self.disbursements.get(id);
        avm_sdk::logged_assert!(d.creator == tx::sender(), "errYncr");
        avm_sdk::logged_assert!(d.allocations == 0, "errDbny");

        let released = self.deleteDisbursement(id);
        let record = self.disbursements.box_key(id);
        let (receiver, amount) = release_deposit(record, d.creator, released);
        AbiPayment::new(receiver, amount).submit();
    }

    // READ ONLY METHODS ----------------------------------------------------------------------------

    #[avm_sdk::method(readonly)]
    pub fn allocationMbrCreditShortfall(&self, id: u64, allocationCount: u64) -> u64 {
        avm_sdk::logged_assert!(self.disbursements.exists(id), "errDbne");

        let mbrAmount = USER_ALLOCATION_MBR * allocationCount;
        let credits = self.disbursements.box_at(id).field_mbrCredits().get();
        if credits >= mbrAmount {
            return 0;
        }

        mbrAmount - credits
    }

    // AKITA BASE CONTRACT METHODS ----------------------------------------------------------------

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == self.getAkitaDAOWallet().address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

    // BASE REWARDS & OPT-IN METHODS --------------------------------------------------------------

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self, title: String, note: String) -> RewardsMBRData {
        RewardsMBRData {
            disbursements: MIN_DISBURSEMENTS_MBR
                + (BOX_COST_PER_BYTE * (title.len() + note.len())),
            userAllocations: USER_ALLOCATION_MBR,
        }
    }

    #[avm_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        avm_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpma"
        );

        AbiAssetTransfer::new(AssetId(asset), global::current_application_address(), 0).submit();
    }
}
