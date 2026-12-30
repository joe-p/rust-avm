//! Shared constants, ARC-4 structs, ARC-28 events and helpers for the xGov parity ports
//! (`common/abi_types.py`, `errors/std_errors.py`, proposal/registry/council config, enums
//! and constants).

#![allow(dead_code)]

use puya_sdk::arc4;
use puya_sdk::{Address, Bytes, FixedArray, FixedBytes, GlobalState, String, assert, intrinsics};

// ============================================================================
// ABI type aliases
// ============================================================================

pub type TimeStamp = u64;
pub type MicroAlgo = u64;
pub type Error = String;

/// ARC-4 `byte[32]` (`arc4.StaticArray[arc4.Byte, 32]` in Python).
pub type Bytes32 = FixedBytes<32>;

/// ARC-4 `byte[0]` (`arc4.StaticArray[arc4.Byte, 0]`), used as an empty box value.
pub type Empty = FixedBytes<0>;

// ============================================================================
// Global-state schema sizes
// ============================================================================

// proposal/config.py
pub const PROPOSAL_GLOBAL_BYTES: u64 = 3;
pub const PROPOSAL_GLOBAL_UINTS: u64 = 27;
pub const LOCAL_BYTES: u64 = 0;
pub const LOCAL_UINTS: u64 = 0;

// xgov_registry/config.py
// Total of 64 (max out global state) to allow updates of the contract without breaking.
pub const REGISTRY_GLOBAL_BYTES: u64 = 28;
pub const REGISTRY_GLOBAL_UINTS: u64 = 36;

// council/config.py
pub const COUNCIL_GLOBAL_BYTES: u64 = 0;
pub const COUNCIL_GLOBAL_UINTS: u64 = 2;

// ============================================================================
// Global-state keys
// ============================================================================

// proposal/config.py (global bytes)
pub const GS_KEY_PROPOSER: &[u8] = b"proposer";
pub const GS_KEY_TITLE: &[u8] = b"title";

// proposal/config.py (global uints)
pub const GS_KEY_REGISTRY_APP_ID: &[u8] = b"registry_app_id";
pub const GS_KEY_METADATA_UPLOADED: &[u8] = b"metadata_uploaded";
pub const GS_KEY_OPEN_TS: &[u8] = b"open_timestamp";
pub const GS_KEY_SUBMISSION_TS: &[u8] = b"submission_timestamp";
pub const GS_KEY_VOTE_OPEN_TS: &[u8] = b"vote_opening_timestamp";
pub const GS_KEY_STATUS: &[u8] = b"status";
pub const GS_KEY_FINALIZED: &[u8] = b"finalized";
pub const GS_KEY_FUNDING_CATEGORY: &[u8] = b"funding_category";
pub const GS_KEY_FOCUS: &[u8] = b"focus";
pub const GS_KEY_FUNDING_TYPE: &[u8] = b"funding_type";
pub const GS_KEY_REQUESTED_AMOUNT: &[u8] = b"requested_amount";
pub const GS_KEY_LOCKED_AMOUNT: &[u8] = b"locked_amount";
pub const GS_KEY_QUORUM_THRESHOLD: &[u8] = b"quorum_threshold";
pub const GS_KEY_WEIGHTED_QUORUM_THRESHOLD: &[u8] = b"weighted_quorum_threshold";
pub const GS_KEY_DISCUSSION_DURATION: &[u8] = b"discussion_duration";
pub const GS_KEY_VOTING_DURATION: &[u8] = b"voting_duration";
pub const GS_KEY_ASSIGNED_MEMBERS: &[u8] = b"assigned_members";
pub const GS_KEY_ASSIGNED_VOTES: &[u8] = b"assigned_votes";
pub const GS_KEY_VOTED_MEMBERS: &[u8] = b"voted_members";
pub const GS_KEY_BOYCOTTED_MEMBERS: &[u8] = b"boycotted_members";
pub const GS_KEY_APPROVALS: &[u8] = b"approvals";
pub const GS_KEY_REJECTIONS: &[u8] = b"rejections";
pub const GS_KEY_NULLS: &[u8] = b"nulls";

// xgov_registry/config.py (global state keys)
pub const GS_KEY_XGOV_MANAGER: &[u8] = b"xgov_manager";
pub const GS_KEY_XGOV_SUBSCRIBER: &[u8] = b"xgov_subscriber";
pub const GS_KEY_XGOV_PAYOR: &[u8] = b"xgov_payor";
pub const GS_KEY_XGOV_COUNCIL: &[u8] = b"xgov_council";
pub const GS_KEY_KYC_PROVIDER: &[u8] = b"kyc_provider";
pub const GS_KEY_COMMITTEE_MANAGER: &[u8] = b"committee_manager";
pub const GS_KEY_XGOV_DAEMON: &[u8] = b"xgov_daemon";
pub const GS_KEY_XGOV_FEE: &[u8] = b"xgov_fee";
pub const GS_KEY_XGOVS: &[u8] = b"xgovs";
pub const GS_KEY_PAUSED_REGISTRY: &[u8] = b"paused_registry";
pub const GS_KEY_PAUSED_PROPOSALS: &[u8] = b"paused_proposals";
pub const GS_KEY_PROPOSER_FEE: &[u8] = b"proposer_fee";
pub const GS_KEY_OPEN_PROPOSAL_FEE: &[u8] = b"open_proposal_fee";
pub const GS_KEY_DAEMON_OPS_FUNDING_BPS: &[u8] = b"daemon_operation_funding_bps";
pub const GS_KEY_PROPOSAL_COMMITMENT_BPS: &[u8] = b"proposal_commitment_bps";
pub const GS_KEY_MIN_REQUESTED_AMOUNT: &[u8] = b"min_requested_amount";
pub const GS_KEY_MAX_REQUESTED_AMOUNT_SMALL: &[u8] = b"max_requested_amount_small";
pub const GS_KEY_MAX_REQUESTED_AMOUNT_MEDIUM: &[u8] = b"max_requested_amount_medium";
pub const GS_KEY_MAX_REQUESTED_AMOUNT_LARGE: &[u8] = b"max_requested_amount_large";
pub const GS_KEY_DISCUSSION_DURATION_SMALL: &[u8] = b"discussion_duration_small";
pub const GS_KEY_DISCUSSION_DURATION_MEDIUM: &[u8] = b"discussion_duration_medium";
pub const GS_KEY_DISCUSSION_DURATION_LARGE: &[u8] = b"discussion_duration_large";
pub const GS_KEY_DISCUSSION_DURATION_XLARGE: &[u8] = b"discussion_duration_xlarge";
pub const GS_KEY_VOTING_DURATION_SMALL: &[u8] = b"voting_duration_small";
pub const GS_KEY_VOTING_DURATION_MEDIUM: &[u8] = b"voting_duration_medium";
pub const GS_KEY_VOTING_DURATION_LARGE: &[u8] = b"voting_duration_large";
pub const GS_KEY_VOTING_DURATION_XLARGE: &[u8] = b"voting_duration_xlarge";
pub const GS_KEY_QUORUM_SMALL: &[u8] = b"quorum_small";
/// No longer used.
pub const GS_KEY_QUORUM_MEDIUM: &[u8] = b"quorum_medium";
pub const GS_KEY_QUORUM_LARGE: &[u8] = b"quorum_large";
pub const GS_KEY_WEIGHTED_QUORUM_SMALL: &[u8] = b"weighted_quorum_small";
/// No longer used.
pub const GS_KEY_WEIGHTED_QUORUM_MEDIUM: &[u8] = b"weighted_quorum_medium";
pub const GS_KEY_WEIGHTED_QUORUM_LARGE: &[u8] = b"weighted_quorum_large";
pub const GS_KEY_OUTSTANDING_FUNDS: &[u8] = b"outstanding_funds";
pub const GS_KEY_PENDING_PROPOSALS: &[u8] = b"pending_proposals";
pub const GS_KEY_REQUEST_ID: &[u8] = b"request_id";
pub const GS_KEY_COMMITTEE_ID: &[u8] = b"committee_id";
pub const GS_KEY_COMMITTEE_MEMBERS: &[u8] = b"committee_members";
pub const GS_KEY_COMMITTEE_VOTES: &[u8] = b"committee_votes";
pub const GS_KEY_MAX_COMMITTEE_SIZE: &[u8] = b"max_committee_size";

// xgov_registry/config.py (keys initialized after MainNet deployment)
pub const GS_KEY_ABSENCE_TOLERANCE: &[u8] = b"absence_tolerance";
pub const GS_KEY_GOVERNANCE_PERIOD: &[u8] = b"governance_period";
pub const GS_KEY_COMMITTEE_GRACE_PERIOD: &[u8] = b"committee_grace_period";
pub const GS_KEY_COMMITTEE_LAST_ANCHOR: &[u8] = b"committee_last_anchor";

// council/config.py
pub const GS_KEY_MEMBER_COUNT: &[u8] = b"member_count";

// ============================================================================
// Box prefixes / keys
// ============================================================================

// proposal/config.py
pub const VOTER_BOX_KEY_PREFIX: &[u8] = b"V";
pub const METADATA_BOX_KEY: &[u8] = b"M";

// xgov_registry/config.py
pub const PROPOSAL_APPROVAL_PROGRAM_BOX: &[u8] = b"pa";
pub const XGOV_BOX_MAP_PREFIX: &[u8] = b"x";
pub const REQUEST_BOX_MAP_PREFIX: &[u8] = b"r";
pub const REQUEST_UNSUBSCRIBE_BOX_MAP_PREFIX: &[u8] = b"ru";
pub const PROPOSER_BOX_MAP_PREFIX: &[u8] = b"p";

// council/config.py
pub const MEMBERS_KEY_PREFIX: &[u8] = b"M";
pub const VOTES_KEY_PREFIX: &[u8] = b"V";
pub const MEMBER_BOX_KEY_SIZE: u64 = 33; // 1 byte for prefix + 32 bytes for address
pub const MEMBER_BOX_VALUE_SIZE: u64 = 0;
pub const VOTES_BOX_KEY_SIZE: u64 = 9; // 1 byte for prefix + 8 bytes for proposal ID

// ============================================================================
// Numeric constants
// ============================================================================

// proposal/constants.py
pub const COMMITTEE_ID_LENGTH: u64 = 32;
pub const TITLE_MAX_BYTES: u64 = 123;
pub const BPS: u64 = 10_000;

// xgov_registry/constants.py
pub const ACCOUNT_MBR: u64 = 100_000; // 0.1 ALGO in microAlgos
pub const MAX_PAGES_PER_APP: u64 = 4;
pub const MAX_GLOBAL_STATE_ENTRIES: u64 = 64;
pub const MAX_BOX_SIZE: u64 = 32_768; // 32 KiB in bytes
pub const MAX_BOX_KEY_SIZE: u64 = 64; // 64 bytes
pub const PER_PAGE_MBR: u64 = 100_000;
pub const PER_BYTE_SLICE_ENTRY_MBR: u64 = 50_000;
pub const PER_BOX_MBR: u64 = 2_500;
pub const PER_BYTE_IN_BOX_MBR: u64 = 400;
pub const MAX_MBR_PER_APP: u64 =
    MAX_PAGES_PER_APP * PER_PAGE_MBR + MAX_GLOBAL_STATE_ENTRIES * PER_BYTE_SLICE_ENTRY_MBR;
pub const MAX_MBR_PER_BOX: u64 =
    (MAX_BOX_SIZE + MAX_BOX_KEY_SIZE) * PER_BYTE_IN_BOX_MBR + PER_BOX_MBR;
pub const BYTES_PER_APP_PAGE: u64 = 2048;
pub const PROPOSAL_APPROVAL_PAGES: u64 = 2;
pub const MAX_APP_TOTAL_ARG_LEN: u64 = 2048;
pub const METHOD_SELECTOR_LENGTH: u64 = 4;
pub const UINT64_LENGTH: u64 = 8;
pub const DYNAMIC_BYTE_ARRAY_LENGTH_OVERHEAD: u64 = 2;

// xgov_registry/config.py parameters
pub const ALGO_TO_MICROALGO: u64 = 1_000_000;
pub const PERC_TO_BPS: u64 = 100;
pub const WEEKS_TO_SECONDS: u64 = 7 * 24 * 3_600;

// Fees
pub const XGOV_FEE: u64 = 1 * ALGO_TO_MICROALGO; // 1 ALGO
pub const PROPOSER_FEE: u64 = 100 * ALGO_TO_MICROALGO; // 100 ALGO
pub const OPEN_PROPOSAL_FEE: u64 = 100 * ALGO_TO_MICROALGO; // 100 ALGO

// Commissions
pub const DAEMON_OPS_FUNDING_BPS: u64 = 5 * PERC_TO_BPS; // 5%
pub const PROPOSAL_COMMITMENT_BPS: u64 = 3 * PERC_TO_BPS; // 3%

// Amounts
pub const MIN_REQUESTED_AMOUNT: u64 = 2_500 * ALGO_TO_MICROALGO; // 2,500 ALGO
pub const MAX_REQUESTED_AMOUNT_SMALL: u64 = 25_000 * ALGO_TO_MICROALGO; // 25,000 ALGO
pub const MAX_REQUESTED_AMOUNT_MEDIUM: u64 = 100_000 * ALGO_TO_MICROALGO; // 100,000 ALGO
pub const MAX_REQUESTED_AMOUNT_LARGE: u64 = 200_000 * ALGO_TO_MICROALGO; // 200,000 ALGO

// Durations
pub const DISCUSSION_DURATION_SMALL: u64 = 3 * WEEKS_TO_SECONDS; // 3 weeks
pub const DISCUSSION_DURATION_MEDIUM: u64 = 3 * WEEKS_TO_SECONDS; // 3 weeks
pub const DISCUSSION_DURATION_LARGE: u64 = 3 * WEEKS_TO_SECONDS; // 3 weeks
pub const DISCUSSION_DURATION_XLARGE: u64 = 4 * WEEKS_TO_SECONDS; // 4 weeks
pub const VOTING_DURATION_SMALL: u64 = 1 * WEEKS_TO_SECONDS; // 1 week
pub const VOTING_DURATION_MEDIUM: u64 = 1 * WEEKS_TO_SECONDS; // 1 week
pub const VOTING_DURATION_LARGE: u64 = 2 * WEEKS_TO_SECONDS; // 2 weeks
pub const VOTING_DURATION_XLARGE: u64 = 4 * WEEKS_TO_SECONDS; // 4 weeks

// Quorums
pub const QUORUM_SMALL: u64 = 30 * PERC_TO_BPS; // 30%
/// No longer used.
pub const QUORUM_MEDIUM: u64 = 0;
pub const QUORUM_LARGE: u64 = 70 * PERC_TO_BPS; // 70%
pub const WEIGHTED_QUORUM_SMALL: u64 = 50 * PERC_TO_BPS; // 50%
/// No longer used.
pub const WEIGHTED_QUORUM_MEDIUM: u64 = 0;
pub const WEIGHTED_QUORUM_LARGE: u64 = 70 * PERC_TO_BPS; // 70%

// Absenteeism
pub const ABSENCE_TOLERANCE: u64 = 5;

// Committee
pub const GOVERNANCE_PERIOD: u64 = 1_000_000; // blocks
pub const COMMITTEE_GRACE_PERIOD: u64 = 10_000; // blocks

// ============================================================================
// Proposal enums
// ============================================================================

// Proposal Status
pub const STATUS_EMPTY: u64 = 0;
pub const STATUS_DRAFT: u64 = 10;
pub const STATUS_SUBMITTED: u64 = 20;
pub const STATUS_VOTING: u64 = 25;
pub const STATUS_APPROVED: u64 = 30;
pub const STATUS_REJECTED: u64 = 40;
pub const STATUS_REVIEWED: u64 = 45;
pub const STATUS_FUNDED: u64 = 50;
pub const STATUS_BLOCKED: u64 = 60;

// Proposal Category
pub const FUNDING_CATEGORY_NULL: u64 = 0;
pub const FUNDING_CATEGORY_SMALL: u64 = 10;
pub const FUNDING_CATEGORY_MEDIUM: u64 = 20;
pub const FUNDING_CATEGORY_LARGE: u64 = 30;

// Funding Type
pub const FUNDING_NULL: u64 = 0;
pub const FUNDING_PROACTIVE: u64 = 10;
pub const FUNDING_RETROACTIVE: u64 = 20;

// Focus
pub const FOCUS_NULL: u64 = 0;
pub const FOCUS_DEFI: u64 = 10;
pub const FOCUS_EDUCATION: u64 = 20;
pub const FOCUS_LIBRARIES: u64 = 30;
pub const FOCUS_NFT: u64 = 40;
pub const FOCUS_TOOLING: u64 = 50;
pub const FOCUS_SAAS: u64 = 60;
pub const FOCUS_OTHER: u64 = 70;

// ============================================================================
// ARC-65 error messages (`errors/std_errors.py`)
// ============================================================================

pub const ARC_65_PREFIX: &str = "ERR:";

// These constants hold the bare message (without the `ERR:` prefix), mirroring
// `std_errors.py`. Use `error_string(ERR_*)` to build a returned `type.Error`.
pub const ERR_WRONG_GLOBAL_BYTES: &str = "Wrong Global Bytes allocation";
pub const ERR_WRONG_GLOBAL_UINTS: &str = "Wrong Global UInts allocation";
pub const ERR_WRONG_LOCAL_BYTES: &str = "Wrong Local Bytes allocation";
pub const ERR_WRONG_LOCAL_UINTS: &str = "Wrong Local UInts allocation";

pub const ERR_WRONG_ON_COMPLETE: &str = "Wrong On Complete Action";

pub const ERR_UNAUTHORIZED: &str = "Unauthorized";
pub const ERR_INACTIVE_FUND: &str = "Opt-In Fund is Inactive";

pub const ERR_WRONG_CID_LENGTH: &str = "Wrong CID length";
pub const ERR_WRONG_TITLE_LENGTH: &str = "Wrong Title length";
pub const ERR_WRONG_FUNDING_TYPE: &str = "Wrong Funding Type";
pub const ERR_WRONG_MIN_REQUESTED_AMOUNT: &str =
    "Requested amount is less than the minimum requested amount";
pub const ERR_WRONG_MAX_REQUESTED_AMOUNT: &str =
    "Requested amount is more than the maximum requested amount";
pub const ERR_WRONG_LOCKED_AMOUNT: &str = "Locked amount is incorrect";
pub const ERR_WRONG_SENDER: &str = "Wrong Sender";
pub const ERR_WRONG_RECEIVER: &str = "Wrong Receiver";

pub const ERR_KYC_NOT_VERIFIED: &str = "KYC is not verified";
pub const ERR_WRONG_PROPOSAL_STATUS: &str = "Wrong Proposal Status or finalized";

pub const ERR_TOO_EARLY: &str = "Too early";

pub const ERR_MISSING_CONFIG: &str = "Missing Config";
pub const ERR_MISSING_METADATA: &str = "Missing Metadata";
pub const ERR_MISSING_KEY: &str = "Missing key in state";

pub const ERR_PENDING_PROPOSALS: &str = "Pending proposals";
pub const ERR_WRONG_PAYMENT_AMOUNT: &str = "Wrong payment amount";
pub const ERR_INVALID_PAYMENT: &str = "Invalid payment";
pub const ERR_INSUFFICIENT_FUNDS: &str = "Insufficient funds";

pub const ERR_ALREADY_ACTIVE_PROPOSAL: &str = "Proposer already has an active proposal";
pub const ERR_INSUFFICIENT_FEE: &str = "Insufficient fee";
pub const ERR_WRONG_PAYMENT: &str = "Wrong payment";
pub const ERR_INVALID_PROPOSAL: &str = "Invalid proposal";
pub const ERR_PROPOSAL_WAS_NOT_REVIEWED: &str = "Proposal was not reviewed";
pub const ERR_WRONG_PROPOSER: &str = "Wrong proposer";
pub const ERR_INVALID_KYC: &str = "Invalid KYC";
pub const ERR_EXPIRED_KYC: &str = "Expired KYC";
pub const ERR_INSUFFICIENT_TREASURY_FUNDS: &str = "Insufficient treasury funds";
pub const ERR_ALREADY_PROPOSER: &str = "Already a proposer";
pub const ERR_ALREADY_XGOV: &str = "Already an xGov";
pub const ERR_NOT_XGOV: &str = "Not an xGov";
pub const ERR_INVALID_VOTE: &str = "Invalid vote";
pub const ERR_MUST_BE_XGOV_OR_VOTING_ADDRESS: &str = "Must be xgov or voting address";
pub const ERR_PROPOSER_DOES_NOT_EXIST: &str = "Proposer does not exist";
pub const ERR_WRONG_COMMITTEE_MEMBERS: &str = "Wrong Committee Members";
pub const ERR_WRONG_COMMITTEE_VOTES: &str = "Wrong Committee Votes";
pub const ERR_COMMITTEE_STALE: &str = "Committee is stale";
pub const ERR_VOTER_ALREADY_ASSIGNED: &str = "Voter Already Assigned";
pub const ERR_VOTING_POWER_MISMATCH: &str = "Voting Power Mismatch";
pub const ERR_VOTING_PERIOD_EXPIRED: &str = "Voting Period Expired";
pub const ERR_INVALID_VOTING_POWER: &str = "Invalid Voting Power";
pub const ERR_VOTING_ONGOING: &str = "Voting Ongoing";

pub const ERR_VOTER_NOT_FOUND: &str = "Voter not found";
pub const ERR_VOTER_ALREADY_VOTED: &str = "Voter already voted";
pub const ERR_VOTES_INVALID: &str = "Votes invalid";
pub const ERR_VOTERS_ASSIGNED: &str = "There are voters assigned to this proposal";

pub const ERR_EMPTY_PAYLOAD: &str = "Empty payload";

pub const ERR_PAUSED_REGISTRY: &str = "Registry's non-admin methods are paused";
pub const ERR_PAUSED_PROPOSALS: &str = "Creation of proposals is paused";

pub const ERR_WRONG_APP_ID: &str = "Wrong App ID";
pub const ERR_WRONG_METHOD_CALL: &str = "Wrong Method Call";

pub const ERR_COMMITTEE_SIZE_TOO_LARGE: &str = "Committee size is too large";

pub const ERR_INVALID_OPEN_PROPOSAL_FEE: &str = "Invalid open proposal fee";

pub const ERR_INVALID_REGISTRY_ID: &str = "Invalid registry ID";

pub const ERR_INCONSISTENT_REQUESTED_AMOUNT_CONFIG: &str = "Inconsistent requested amount config";
pub const ERR_INCONSISTENT_DISCUSSION_DURATION_CONFIG: &str =
    "Inconsistent discussion duration config";
pub const ERR_INCONSISTENT_VOTING_DURATION_CONFIG: &str = "Inconsistent voting duration config";
pub const ERR_INCONSISTENT_QUORUM_CONFIG: &str = "Inconsistent quorum config";
pub const ERR_INCONSISTENT_WEIGHTED_QUORUM_CONFIG: &str = "Inconsistent weighted quorum config";

pub const ERR_INVALID_XGOV_FEE: &str = "Invalid xGov fee";

pub const ERR_INVALID_PROPOSER_FEE: &str = "Invalid proposer fee";
pub const ERR_INVALID_PROPOSAL_APPROVAL_PROGRAM_SIZE: &str =
    "Invalid proposal approval program size";
pub const ERR_MISSING_PROPOSAL_APPROVAL_PROGRAM: &str = "Missing proposal approval program";

// ============================================================================
// Shared ARC-4 structs (`common/abi_types.py`)
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct CommitteeMember {
    pub address: Address,
    pub voting_power: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct CouncilVote {
    pub address: Address,
    pub block: bool,
}

pub type CouncilVotingBox = puya_sdk::DynamicArray<CouncilVote>;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposalTypedGlobalState {
    pub proposer: Address,
    pub registry_app_id: u64,
    pub title: String,
    pub open_ts: u64,
    pub submission_ts: u64,
    pub vote_open_ts: u64,
    pub status: u64,
    pub finalized: bool,
    pub funding_category: u64,
    pub focus: arc4::UInt8,
    pub funding_type: u64,
    pub requested_amount: u64,
    pub locked_amount: u64,
    pub committee_id: Bytes32,
    pub committee_members: u64,
    pub committee_votes: u64,
    pub voted_members: u64,
    pub boycotted_members: u64,
    pub approvals: u64,
    pub rejections: u64,
    pub nulls: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TypedGlobalState {
    pub paused_registry: bool,
    pub paused_proposals: bool,
    pub xgov_manager: Address,
    pub xgov_payor: Address,
    pub xgov_council: Address,
    pub xgov_subscriber: Address,
    pub kyc_provider: Address,
    pub committee_manager: Address,
    pub xgov_daemon: Address,
    pub xgov_fee: u64,
    pub proposer_fee: u64,
    pub open_proposal_fee: u64,
    pub daemon_ops_funding_bps: u64,
    pub proposal_commitment_bps: u64,
    pub min_requested_amount: u64,
    pub max_requested_amount: FixedArray<u64, 3>,
    pub discussion_duration: FixedArray<u64, 4>,
    pub voting_duration: FixedArray<u64, 4>,
    pub quorum: FixedArray<u64, 3>,
    pub weighted_quorum: FixedArray<u64, 3>,
    pub outstanding_funds: u64,
    pub pending_proposals: u64,
    pub committee_id: Bytes32,
    pub committee_members: u64,
    pub committee_votes: u64,
    pub absence_tolerance: u64,
    pub governance_period: u64,
    pub committee_grace_period: u64,
    pub committee_last_anchor: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovRegistryConfig {
    pub xgov_fee: u64,
    pub proposer_fee: u64,
    pub open_proposal_fee: u64,
    pub daemon_ops_funding_bps: u64,
    pub proposal_commitment_bps: u64,
    pub min_requested_amount: u64,
    pub max_requested_amount: FixedArray<u64, 3>,
    pub discussion_duration: FixedArray<u64, 4>,
    pub voting_duration: FixedArray<u64, 4>,
    pub quorum: FixedArray<u64, 3>,
    pub weighted_quorum: FixedArray<u64, 3>,
    pub absence_tolerance: u64,
    pub governance_period: u64,
    pub committee_grace_period: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovSubscribeRequestBoxValue {
    pub xgov_addr: Address,
    pub owner_addr: Address,
    pub relation_type: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposerBoxValue {
    pub active_proposal: bool,
    pub kyc_status: bool,
    pub kyc_expiring: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovBoxValue {
    pub voting_address: Address,
    pub tolerated_absences: u64,
    pub last_vote_timestamp: u64,
    pub subscription_round: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VotingState {
    pub quorum_voters: arc4::UInt32,
    pub weighted_quorum_votes: arc4::UInt32,
    pub total_voters: arc4::UInt32,
    pub total_boycott: arc4::UInt32,
    pub total_approvals: arc4::UInt32,
    pub total_rejections: arc4::UInt32,
    pub total_nulls: arc4::UInt32,
    pub quorum_reached: bool,
    pub weighted_quorum_reached: bool,
    pub majority_approved: bool,
    pub plebiscite: bool,
}

// ============================================================================
// Shared registry configuration state (`xgov_registry/config.py`)
//
// The exact 32 global-state fields shared by `XGovRegistry` and `XgovRegistryMock`.
// Both contracts retain `key_type = "AVMBytes"`; keys/value types match the
// reference `config.py` declarations.
// ============================================================================

#[puya_sdk::contract]
pub trait XgovRegistryConfigState {
    // Role-Based Access Control (RBAC)
    fn xgov_council(&self) -> GlobalState<Address>;
    fn xgov_daemon(&self) -> GlobalState<Address>;

    // Registry Control States
    fn paused_registry(&self) -> GlobalState<bool>;
    fn paused_proposals(&self) -> GlobalState<bool>;

    // Fees
    fn open_proposal_fee(&self) -> GlobalState<u64>;
    #[state(key = "daemon_operation_funding_bps")]
    fn daemon_ops_funding_bps(&self) -> GlobalState<u64>;
    fn proposal_commitment_bps(&self) -> GlobalState<u64>;

    // Requested Amount Limits
    fn min_requested_amount(&self) -> GlobalState<u64>;
    fn max_requested_amount_small(&self) -> GlobalState<u64>;
    fn max_requested_amount_medium(&self) -> GlobalState<u64>;
    fn max_requested_amount_large(&self) -> GlobalState<u64>;

    // Time Limits
    fn discussion_duration_small(&self) -> GlobalState<u64>;
    fn discussion_duration_medium(&self) -> GlobalState<u64>;
    fn discussion_duration_large(&self) -> GlobalState<u64>;
    fn discussion_duration_xlarge(&self) -> GlobalState<u64>;
    fn voting_duration_small(&self) -> GlobalState<u64>;
    fn voting_duration_medium(&self) -> GlobalState<u64>;
    fn voting_duration_large(&self) -> GlobalState<u64>;
    fn voting_duration_xlarge(&self) -> GlobalState<u64>;

    // xGov Committee
    #[state(value_type = "byte[32]")]
    fn committee_id(&self) -> GlobalState<Bytes32>;
    fn committee_members(&self) -> GlobalState<u64>;
    fn committee_votes(&self) -> GlobalState<u64>;

    // Quorums
    fn quorum_small(&self) -> GlobalState<u64>;
    fn quorum_medium(&self) -> GlobalState<u64>;
    fn quorum_large(&self) -> GlobalState<u64>;

    // Weighted Quorums
    fn weighted_quorum_small(&self) -> GlobalState<u64>;
    fn weighted_quorum_medium(&self) -> GlobalState<u64>;
    fn weighted_quorum_large(&self) -> GlobalState<u64>;

    // New Variables (introduced after MainNet deployment)
    fn absence_tolerance(&self) -> GlobalState<u64>;
    fn governance_period(&self) -> GlobalState<u64>;
    fn committee_grace_period(&self) -> GlobalState<u64>;
    fn committee_last_anchor(&self) -> GlobalState<u64>;
}

// ============================================================================
// XGovRegistryInterface (puyapy `smart_contracts/interfaces/xgov_registry.py`)
//
// Shared contract-trait definition for registry implementations and mocks. The
// `#[puya_sdk::contract]` macro supplies default stubs, dispatch, selectors and ARC-56
// metadata; contracts override custom behavior in a normal trait impl and are discovered
// dispatch with `#[puya_sdk::contract]`.
// ============================================================================

#[puya_sdk::contract]
pub trait XGovRegistryInterface {
    #[puya_sdk::method(create = "require")]
    fn create(&self);

    #[puya_sdk::method]
    fn init_proposal_contract(&self, size: u64);

    #[puya_sdk::method]
    fn load_proposal_contract(&self, offset: u64, data: Bytes);

    #[puya_sdk::method]
    fn delete_proposal_contract_box(&self);

    #[puya_sdk::method]
    fn pause_registry(&self);

    #[puya_sdk::method]
    fn pause_proposals(&self);

    #[puya_sdk::method]
    fn resume_registry(&self);

    #[puya_sdk::method]
    fn resume_proposals(&self);

    #[puya_sdk::method]
    fn set_xgov_manager(&self, manager: Address);

    #[puya_sdk::method]
    fn set_payor(&self, payor: Address);

    #[puya_sdk::method]
    fn set_xgov_council(&self, council: Address);

    #[puya_sdk::method]
    fn set_xgov_subscriber(&self, subscriber: Address);

    #[puya_sdk::method]
    fn set_kyc_provider(&self, provider: Address);

    #[puya_sdk::method]
    fn set_committee_manager(&self, manager: Address);

    #[puya_sdk::method]
    fn set_xgov_daemon(&self, xgov_daemon: Address);

    #[puya_sdk::method]
    fn config_xgov_registry(&self, config: XGovRegistryConfig);

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    fn update_xgov_registry(&self);

    #[puya_sdk::method]
    fn subscribe_xgov(&self, voting_address: Address, payment: puya_sdk::gtxn::PaymentTransaction);

    #[puya_sdk::method]
    fn unsubscribe_xgov(&self);

    #[puya_sdk::method]
    fn unsubscribe_absentee(&self, xgov_address: Address);

    #[puya_sdk::method]
    fn approve_subscribe_xgov(&self, request_id: u64);

    #[puya_sdk::method]
    fn reject_subscribe_xgov(&self, request_id: u64);

    #[puya_sdk::method]
    fn request_subscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: puya_sdk::gtxn::PaymentTransaction,
    );

    #[puya_sdk::method]
    fn request_unsubscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: puya_sdk::gtxn::PaymentTransaction,
    );

    #[puya_sdk::method]
    fn approve_unsubscribe_xgov(&self, request_id: u64);

    #[puya_sdk::method]
    fn reject_unsubscribe_xgov(&self, request_id: u64);

    #[puya_sdk::method]
    fn set_voting_account(&self, xgov_address: Address, voting_address: Address);

    #[puya_sdk::method]
    fn subscribe_proposer(&self, payment: puya_sdk::gtxn::PaymentTransaction);

    #[puya_sdk::method]
    fn set_proposer_kyc(&self, proposer: Address, kyc_status: bool, kyc_expiring: u64);

    #[puya_sdk::method]
    fn declare_committee(&self, committee_id: Bytes32, size: u64, votes: u64);

    #[puya_sdk::method]
    fn open_proposal(&self, payment: puya_sdk::gtxn::PaymentTransaction) -> u64;

    #[puya_sdk::method]
    fn vote_proposal(
        &self,
        proposal_id: u64,
        xgov_address: Address,
        approval_votes: u64,
        rejection_votes: u64,
    );

    #[puya_sdk::method]
    fn unassign_absentee_from_proposal(&self, proposal_id: u64, absentees: puya_sdk::Array<Address>);

    #[puya_sdk::method]
    fn pay_grant_proposal(&self, proposal_id: u64);

    #[puya_sdk::method]
    fn finalize_proposal(&self, proposal_id: u64);

    #[puya_sdk::method]
    fn drop_proposal(&self, proposal_id: u64);

    #[puya_sdk::method]
    fn deposit_funds(&self, payment: puya_sdk::gtxn::PaymentTransaction);

    #[puya_sdk::method]
    fn withdraw_funds(&self, amount: u64);

    #[puya_sdk::method]
    fn withdraw_available_funds(&self, amount: u64);

    #[puya_sdk::method(readonly)]
    fn get_available_funds(&self) -> u64;

    #[puya_sdk::method(readonly)]
    fn get_state(&self) -> TypedGlobalState;

    #[puya_sdk::method(readonly)]
    fn get_xgov_box(&self, xgov_address: Address) -> ((Address, u64, u64, u64), bool);

    #[puya_sdk::method(readonly)]
    fn get_proposer_box(&self, proposer_address: Address) -> ((bool, bool, u64), bool);

    #[puya_sdk::method(readonly)]
    fn get_request_box(&self, request_id: u64) -> ((Address, Address, u64), bool);

    #[puya_sdk::method(readonly)]
    fn get_request_unsubscribe_box(&self, request_id: u64) -> ((Address, Address, u64), bool);

    #[puya_sdk::method]
    fn is_proposal(&self, proposal_id: u64);

    #[puya_sdk::method]
    fn create_empty_proposal(&self, proposer: Address) -> u64;

    #[puya_sdk::method]
    fn op_up(&self);
}

// ============================================================================
// Cross-contract method selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn IS_PROPOSAL_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::is_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn REVIEW_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::review)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn VOTE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::vote)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn UNASSIGN_ABSENTEES_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::unassign_absentees)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn FUND_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::fund)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn FINALIZE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::finalize)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn DROP_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::drop)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SUBSCRIBE_XGOV_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::subscribe_xgov)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn UNSUBSCRIBE_XGOV_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<XgovCommonAbiMarker as XgovCommonAbi>::unsubscribe_xgov)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn PROPOSAL_CREATE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ProposalAbiMarker as ProposalAbi>::create)
}

/// The Proposal port's clear-state program (base64 `CoEBQw==` from the artifact).
pub const PROPOSAL_CLEAR_STATE_PROGRAM: [u8; 4] = [0x0a, 0x81, 0x01, 0x43];

// ============================================================================
// Helpers
// ============================================================================

/// Reads a `u64` from the registry contract's global state, asserting it exists
/// (matching `get_uint_from_registry_config`'s `MISSING_CONFIG` behavior).
#[inline(always)]
pub fn registry_u64(registry_app_id: u64, key: &[u8]) -> u64 {
    let (value, exists) =
        intrinsics::app_global_get_ex_u64(registry_app_id, Bytes::from_slice(key));
    assert(exists);
    value
}

/// Reads a `bytes` value from the registry contract's global state, asserting it exists
/// (matching `get_bytes_from_registry_config`'s `MISSING_CONFIG` behavior).
#[inline(always)]
pub fn registry_bytes(registry_app_id: u64, key: &[u8]) -> Bytes {
    let (value, exists) =
        intrinsics::app_global_get_ex_bytes(registry_app_id, Bytes::from_slice(key));
    assert(exists);
    value
}

/// Builds an ARC-65 error string (`"ERR:" + msg`) for a `type.Error` return value.
#[inline(always)]
pub fn error_string(msg: &str) -> String {
    arc4::arc65_error(msg)
}

pub use puya_sdk::arc4::{arc65_error_tail, is_arc65_error};

// ============================================================================
// ARC-28 events (`common/abi_types.py`)
// ============================================================================

// Event definitions from the shared xGov ABI are scoped per-contract by ARC-56
// emission: contracts only list events their methods declare or emit.

/// The Proposal has been opened.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Opened {
    pub funding_type: arc4::UInt8,
    pub requested_amount: u64,
    pub category: arc4::UInt8,
    pub round: u64,
}

/// The Proposal has been submitted for voting.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Submitted {
    pub vote_opening: u64,
    pub vote_closing: u64,
    pub quorum_voters: arc4::UInt32,
    pub weighted_quorum_votes: arc4::UInt32,
    pub round: u64,
}

/// A vote has been cast on the Proposal.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Vote {
    pub xgov: Address,
    pub approvals: arc4::UInt32,
    pub rejections: arc4::UInt32,
    pub nulls: arc4::UInt32,
    pub boycotted: bool,
    pub total_voters: arc4::UInt32,
    pub total_boycott: arc4::UInt32,
    pub total_approvals: arc4::UInt32,
    pub total_rejections: arc4::UInt32,
    pub total_nulls: arc4::UInt32,
    pub round: u64,
}

/// The vote has been scrutinized.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Scrutiny {
    pub approved: bool,
    pub plebiscite: bool,
    pub round: u64,
}

/// The xGov Council has reviewed the Proposal.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Review {
    pub veto: bool,
    pub round: u64,
}

/// An xGov subscribed (either through self-onboarding or managed onboarding).
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovSubscribed {
    pub xgov: Address,
    pub delegate: Address,
    pub round: u64,
}

/// An xGov unsubscribed (either through self-onboarding or managed onboarding).
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovUnsubscribed {
    pub xgov: Address,
    pub round: u64,
}

/// A Proposer subscribed.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposerSubscribed {
    pub proposer: Address,
    pub round: u64,
}

/// A Proposer KYC status update.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposerKYC {
    pub proposer: Address,
    pub valid_kyc: bool,
    pub round: u64,
}

/// A new xGov Committee has been elected.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NewCommittee {
    pub committee_id: Bytes32,
    pub size: u32,
    pub votes: u32,
    pub round: u64,
}

/// A new Proposal has been opened.
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NewProposal {
    pub proposal_id: u64,
    pub proposer: Address,
    pub round: u64,
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ProposalAbi {
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct ProposalAbiMarker;
impl ProposalAbi for ProposalAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait XgovCommonAbi {
    #[puya_sdk::method(name = "is_proposal")]
    fn is_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "review")]
    fn review(&self, arg0: bool);
    #[puya_sdk::method(name = "vote")]
    fn vote(&self, arg0: puya_sdk::Address, arg1: u64, arg2: u64) -> puya_sdk::String;
    #[puya_sdk::method(name = "unassign_absentees")]
    fn unassign_absentees(&self, arg0: puya_sdk::DynamicArray<puya_sdk::Address>) -> puya_sdk::String;
    #[puya_sdk::method(name = "fund")]
    fn fund(&self) -> puya_sdk::String;
    #[puya_sdk::method(name = "finalize")]
    fn finalize(&self) -> puya_sdk::String;
    #[puya_sdk::method(name = "drop")]
    fn drop(&self) -> puya_sdk::String;
    #[puya_sdk::method(name = "subscribe_xgov")]
    fn subscribe_xgov(&self, arg0: puya_sdk::Address, arg1: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "unsubscribe_xgov")]
    fn unsubscribe_xgov(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct XgovCommonAbiMarker;
impl XgovCommonAbi for XgovCommonAbiMarker {}

