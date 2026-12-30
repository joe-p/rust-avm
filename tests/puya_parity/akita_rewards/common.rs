//! Shared constants, ARC-4 types and helpers for the Akita `Rewards` port
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/rewards/*.ts` and
//! `utils/functions.ts` / `utils/constants/index.ts` / `utils/errors.ts`).

#![allow(dead_code, non_snake_case)]

use avm_sdk::arc4::AbiAssetTransfer;
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTxn, TransactionBase};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, GlobalState, String, crypto, global, intrinsics, tx,
};

// ============================================================================
// Constants (`rewards/constants.ts`, `utils/constants/index.ts`)
// ============================================================================

pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;
pub const BOX_COST_PER_BYTE: u64 = 400;
pub const PAYER_RECORD_MBR: u64 = 28_500;

// Box prefixes / state keys (`rewards/constants.ts`).
pub const REWARDS_GLOBAL_STATE_KEY_DISBURSEMENT_ID: &[u8] = b"disbursement_id";
pub const REWARDS_BOX_PREFIX_DISBURSEMENTS: &[u8] = b"d";
pub const REWARDS_BOX_PREFIX_USER_ALLOCATIONS: &[u8] = b"u";
pub const GLOBAL_STATE_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GLOBAL_STATE_KEY_VERSION: &[u8] = b"version";
pub const AKITA_DAO_WALLET_KEY: &[u8] = b"wallet";

// ============================================================================
// ARC-65 error codes (`rewards/errors.ts`, `utils/errors.ts`, `smart_contracts/errors.ts`)
// ============================================================================

pub const ERR_INVALID_PAYMENT: &str = "errIpay";
pub const ERR_INVALID_TRANSFER: &str = "errIxfr";
pub const ERR_PLUGIN_DOES_NOT_CONTROL_WALLET: &str = "errPncw";
pub const ERR_TOKEN_ALLOCATION_BOX_ALREADY_EXISTS: &str = "errTabe";
pub const ERR_TOKEN_ALLOCATION_BOX_DOES_NOT_EXIST: &str = "errTbne";
pub const ERR_YOU_ARE_NOT_THE_CREATOR: &str = "errYncr";
pub const ERR_APP_NOT_OPTED_INTO_ASSET: &str = "errAnoi";
pub const ERR_DISBURSEMENT_DOES_NOT_EXIST: &str = "errDbne";
pub const ERR_DISBURSEMENT_ALREADY_FINAL: &str = "errDbaf";
pub const ERR_DISBURSEMENT_LOCKED: &str = "errDblk";
pub const ERR_DISBURSEMENT_FULLY_DISTRIBUTED: &str = "errDbfd";
pub const ERR_DISBURSEMENT_NOT_EXPIRED: &str = "errDbnx";
pub const ERR_INVALID_DISBURSEMENT_UNLOCK_TIME: &str = "errIdut";
pub const ERR_INVALID_DISBURSEMENT_EXPIRATION_TIME: &str = "errIdxt";
pub const ERR_DISBURSEMENTS_CANNOT_BE_EMPTY: &str = "errDbem";
pub const ERR_DISBURSEMENTS_MUST_HAVE_ALLOCATIONS: &str = "errDbma";
pub const ERR_ALLOCATION_ALREADY_EXISTS: &str = "errAlae";
pub const ERR_ALLOCATION_DOES_NOT_EXIST: &str = "errAlne";
pub const ERR_INVALID_SUM: &str = "errIsum";
pub const ERR_INVALID_MBR_AMOUNT: &str = "errImbr";
pub const ERR_DISBURSEMENT_NOT_FINAL: &str = "errDbnl";
pub const ERR_DISBURSEMENT_NOT_EMPTY: &str = "errDbny";
pub const ERR_INVALID_GROUP_INDEX: &str = "errIgix";
pub const ERR_INVALID_CLOSE_TO: &str = "errIcto";
pub const ERR_DISBURSEMENT_NOT_SWEEPABLE: &str = "errDbns";
pub const ERR_RECLAIM_TARGET_NOT_OPTED_IN: &str = "errRcoi";

// Shared utility error codes (`utils/errors.ts`, `errors.ts`).
pub const ERR_INVALID_PAYMENT_AMOUNT: &str = "errIpma";
pub const ERR_INVALID_PAYMENT_RECEIVER: &str = "errIpmr";
pub const ERR_INVALID_PAYMENT_SENDER: &str = "errIpms";
pub const ERR_PAYER_ONLY: &str = "errIpyr";
pub const ERR_CLOSE_FORBIDDEN: &str = "errNcls";
pub const ERR_REKEY_FORBIDDEN: &str = "errNrky";
pub const ERR_CLAWBACK_FORBIDDEN: &str = "errNclw";
pub const ERR_INVALID_ASSET_AMOUNT: &str = "errIaam";
pub const ERR_INVALID_ASSET_RECEIVER: &str = "errIare";
pub const ERR_INVALID_ASSET: &str = "errIast";
pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";

// ============================================================================
// ARC-4 types (`rewards/types.ts`)
// ============================================================================

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
#[allow(non_snake_case)]
pub struct DisbursementDetails {
    /// the creator of the disbursement
    pub creator: Address,
    /// the disbursement status
    pub finalized: bool,
    /// the disbursement title
    pub title: String,
    /// the amount of tokens to distribute
    pub amount: u64,
    /// the unix timestamp of the disbursement
    pub timeToUnlock: u64,
    /// the expiration time as a unix timestamp
    pub expiration: u64,
    /// the number of users with allocations
    pub allocations: u64,
    /// the amount already distributed from this allocation
    pub distributed: u64,
    /// MBR credits available for creating allocation boxes or withdrawing released MBR
    pub mbrCredits: u64,
    /// where `sweepExpired` sends what is left after expiration; zero = not sweepable
    pub reclaimTo: Address,
    /// notes
    pub note: String,
}

/// `UserAllocationsKey`: key of the user-allocation box map.
/// Field order is significant (ARC-4 encoding: address || asset || disbursementID).
#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
#[allow(non_snake_case)]
pub struct UserAllocationsKey {
    /// the address of the account
    pub address: Address,
    /// the asset id being distributed
    pub asset: u64,
    /// the disbursement id
    pub disbursementID: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
#[allow(non_snake_case)]
pub struct RewardsMBRData {
    pub disbursements: u64,
    pub userAllocations: u64,
}

/// `UserAllocation` is `(address, uint64)` in the ARC-56 ABI.
pub type UserAllocation = (Address, u64);
/// `ClaimDetails` is `(uint64, uint64)` in the ARC-56 ABI.
pub type ClaimDetails = (u64, u64);
/// `AllocationReclaimDetails` is `(address, uint64)` in the ARC-56 ABI.
pub type AllocationReclaimDetails = (Address, u64);

// ============================================================================
// Shared helpers (`utils/functions.ts`, `rewards/contract.algo.ts`)
// ============================================================================

/// Box MBR of a disbursement whose title and note have these lengths.
#[inline(always)]
pub fn disbursement_box_mbr(title_length: u64, note_length: u64) -> u64 {
    MIN_DISBURSEMENTS_MBR + (BOX_COST_PER_BYTE * (title_length + note_length))
}

/// Assert a grouped payment is a plain transfer: no close-out and no rekey.
pub fn assert_plain_payment(txn: PaymentTxn) {
    avm_sdk::logged_assert!(
        txn.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    avm_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

/// Assert a grouped payment is exactly `amount` µALGO to `receiver`, from any payer.
pub fn assert_exact_payment(txn: PaymentTxn, receiver: Address, amount: u64) {
    assert_plain_payment(txn);
    avm_sdk::logged_assert!(txn.receiver() == receiver, "errIpmr");
    avm_sdk::logged_assert!(txn.amount() == amount, "errIpma");
}

/// Assert a grouped payment is a plain transfer from `sender`.
pub fn assert_safe_payment(txn: PaymentTxn, sender: Address) {
    avm_sdk::logged_assert!(txn.sender() == sender, "errIpms");
    avm_sdk::logged_assert!(
        txn.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    avm_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

/// Assert a grouped payment is exactly `amount` µALGO from `sender` to `receiver`.
pub fn assert_bound_payment(txn: PaymentTxn, sender: Address, receiver: Address, amount: u64) {
    assert_safe_payment(txn, sender);
    avm_sdk::logged_assert!(txn.receiver() == receiver, "errIpmr");
    avm_sdk::logged_assert!(txn.amount() == amount, "errIpma");
}

/// Assert a grouped asset transfer is a plain transfer from `sender`.
pub fn assert_safe_asset_transfer(txn: AssetTransferTxn, sender: Address) {
    avm_sdk::logged_assert!(txn.sender() == sender, "errIpms");
    avm_sdk::logged_assert!(
        txn.asset_sender() == global::zero_address(),
        "errNclw"
    );
    avm_sdk::logged_assert!(
        txn.asset_close_to() == global::zero_address(),
        "errNcls"
    );
    avm_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

/// Assert a grouped asset transfer moves exactly `amount` of `asset` from `sender` to `receiver`.
pub fn assert_bound_asset_transfer(
    txn: AssetTransferTxn,
    sender: Address,
    receiver: Address,
    asset: AssetId,
    amount: u64,
) {
    assert_safe_asset_transfer(txn, sender);
    avm_sdk::logged_assert!(txn.asset_receiver() == receiver, "errIare");
    avm_sdk::logged_assert!(txn.xfer_asset() == asset, "errIast");
    avm_sdk::logged_assert!(txn.asset_amount() == amount, "errIaam");
}

// --- Sponsored storage (`utils/functions.ts`) --------------------------------

/// The box key of the payer record kept beside `record`.
#[inline(always)]
pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_str("$").concat(crypto::sha256(record))
}

/// What a payer adds to a storage deposit to be remembered: nothing when the payer is the owner.
#[inline(always)]
pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

/// Remember that `payer` funded `record` for `owner`. Nothing is stored when they are the same account.
pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

/// Who funded `record`: the recorded payer, or `owner` when nobody else paid. The record is kept.
pub fn payer_of(record: Bytes, owner: Address) -> Address {
    let (payer, sponsored) = intrinsics::box_get(payer_record_key(record));
    if sponsored {
        Address::from_bytes_unchecked(payer)
    } else {
        owner
    }
}

/// A closed (zero-balance) account cannot receive less than the base minimum balance.
pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

/// Release the storage deposit `amount` held for `record`: forget its payer and return who to pay
/// and how much.
pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    intrinsics::box_del(key);
    let total = amount + PAYER_RECORD_MBR;
    let payer_addr = Address::from_bytes_unchecked(payer);
    let receiver = if can_receive_algo(payer_addr, total) {
        payer_addr
    } else {
        owner
    };
    (receiver, total)
}

// ============================================================================
// Shared Akita base state and interfaces
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`): shared by all Akita
/// contracts in this group through `#[avm_sdk::contract_state]` + `#[flatten]`.
#[avm_sdk::contract_state]
pub struct AkitaBaseState {
    /// the current version of the contract
    #[state(key = "version")]
    pub version: GlobalState<String>,
    /// the app ID of the Akita DAO
    #[state(key = "akita_dao")]
    pub akitaDAO: GlobalState<AppId>,
}

/// `AkitaBaseContract` methods; default bodies reach the flattened `AkitaBaseState` via `Deref`.
#[avm_sdk::interface]
pub trait AkitaBase: core::ops::Deref<Target = AkitaBaseState> {
    #[avm_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == self.getAkitaDAOWallet().address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    fn opUp(&self) {}

    fn getAkitaDAOWallet(&self) -> AppId {
        let dao = self.akitaDAO.value();
        let (wallet_id, _) = intrinsics::app_global_get_ex_u64(
            dao.0,
            Bytes::from_slice(AKITA_DAO_WALLET_KEY),
        );
        AppId(wallet_id)
    }
}

/// `BaseRewards` MBR calculation shared across Akita rewards contracts.
#[avm_sdk::interface]
pub trait BaseRewards {
    #[avm_sdk::method(readonly)]
    fn mbr(&self, title: String, note: String) -> RewardsMBRData {
        RewardsMBRData {
            disbursements: MIN_DISBURSEMENTS_MBR
                + (BOX_COST_PER_BYTE * (title.len() + note.len())),
            userAllocations: USER_ALLOCATION_MBR,
        }
    }
}

/// `ContractWithOptIn` opt-in flow shared across Akita contracts.
#[avm_sdk::interface]
pub trait ContractWithOptIn {
    #[avm_sdk::method]
    fn optIn(&self, payment: PaymentTxn, asset: u64) {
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
