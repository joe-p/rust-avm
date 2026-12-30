//! Shared constants, ARC-4 structs, events, selectors and helpers for the Akita ARC-58
//! DAO / social-claim parity ports.

#![allow(dead_code, non_snake_case)]

use puya_sdk::{
    Address, AppId, Array, Bytes, FixedBytes, String, assert, global, intrinsics, ops,
};

// ============================================================================
// Primitive / tuple type aliases
// ============================================================================

pub type MethodRestriction = (FixedBytes<4>, u64);
pub type AddAllowanceInfo = (u64, u8, u64, u64, u64, bool);
pub type EscrowReclaim = (u64, u64, bool);
pub type ProposalAction = (u8, Bytes);
pub type Split = ((u64, String), u8, u64);
pub type PayParams = (Address, u64, u64);
pub type EscrowInfo = (u64, Address, bool);
pub type ExecutionInfo = (Array<FixedBytes<32>>, u64, u64);
pub type PluginInfo = (
    u64,
    u8,
    u64,
    u64,
    Array<(FixedBytes<4>, u64, u64)>,
    bool,
    bool,
    bool,
    bool,
    bool,
    u64,
    u64,
);
pub type AllowanceInfo = (u8, u64, u64, u64, u64, u64, u64, bool);

// ============================================================================
// AkitaDAO constants (`arc58/dao/constants.ts`)
// ============================================================================

pub const AKITA_DAO_NUM_GLOBAL_BYTES: u64 = 59;
pub const AKITA_DAO_NUM_GLOBAL_UINTS: u64 = 5;
pub const GLOBAL_STATE_KEY_VERSION: &str = "version";

pub const AKITA_DAO_GS_KEY_INITIALIZED: &str = "initialized";
pub const AKITA_DAO_GS_KEY_CONTENT_POLICY: &str = "content_policy";
pub const AKITA_DAO_GS_KEY_WALLET: &str = "wallet";
pub const AKITA_DAO_GS_KEY_PROPOSAL_ACTION_LIMIT: &str = "proposal_action_limit";
pub const AKITA_DAO_GS_KEY_MIN_REWARDS_IMPACT: &str = "min_rewards_impact";
pub const AKITA_DAO_GS_KEY_AKITA_APP_LIST: &str = "aal";
pub const AKITA_DAO_GS_KEY_AKITA_SOCIAL_APP_LIST: &str = "sal";
pub const AKITA_DAO_GS_KEY_PLUGIN_APP_LIST: &str = "pal";
pub const AKITA_DAO_GS_KEY_OTHER_APP_LIST: &str = "oal";
pub const AKITA_DAO_GS_KEY_WALLET_FEES: &str = "wallet_fees";
pub const AKITA_DAO_GS_KEY_GUILD_FEES: &str = "guild_fees";
pub const AKITA_DAO_GS_KEY_SOCIAL_FEES: &str = "social_fees";
pub const AKITA_DAO_GS_KEY_STAKING_FEES: &str = "staking_fees";
pub const AKITA_DAO_GS_KEY_SUBSCRIPTION_FEES: &str = "subscription_fees";
pub const AKITA_DAO_GS_KEY_SWAP_FEES: &str = "swap_fees";
pub const AKITA_DAO_GS_KEY_NFT_FEES: &str = "nft_fees";
pub const AKITA_DAO_GS_KEY_INFERENCE_FEES: &str = "inference_fees";
pub const AKITA_DAO_GS_KEY_AKITA_ASSETS: &str = "akita_assets";
pub const AKITA_DAO_GS_KEY_REVENUE_SPLITS: &str = "revenue_splits";
pub const AKITA_DAO_GS_KEY_UPGRADE_APP_PS: &str = "upgrade_app_ps";
pub const AKITA_DAO_GS_KEY_ADD_PLUGIN_PS: &str = "add_plugin_ps";
pub const AKITA_DAO_GS_KEY_REMOVE_PLUGIN_PS: &str = "remove_plugin_ps";
pub const AKITA_DAO_GS_KEY_REMOVE_EXECUTE_PLUGIN_PS: &str = "remove_execute_plugin_ps";
pub const AKITA_DAO_GS_KEY_ADD_ALLOWANCES_PS: &str = "add_allowance_ps";
pub const AKITA_DAO_GS_KEY_REMOVE_ALLOWANCES_PS: &str = "remove_allowance_ps";
pub const AKITA_DAO_GS_KEY_NEW_ESCROW_PS: &str = "new_escrow_ps";
pub const AKITA_DAO_GS_KEY_TOGGLE_ESCROW_LOCK_PS: &str = "toggle_escrow_lock_ps";
pub const AKITA_DAO_GS_KEY_UPDATE_FIELDS_PS: &str = "update_fields_ps";
pub const AKITA_DAO_GS_KEY_PROPOSAL_ID: &str = "proposal_id";
pub const AKITA_DAO_GS_KEY_BOOTSTRAP_KEY_COUNT: &str = "bootstrap_key_count";

pub const AKITA_DAO_BOX_PROPOSALS: &[u8] = b"l";
pub const AKITA_DAO_BOX_PROPOSAL_VOTES: &[u8] = b"v";
pub const AKITA_DAO_BOX_VOTE_RECEIPTS: &[u8] = b"w";
pub const AKITA_DAO_BOX_PARTICIPATION: &[u8] = b"r";
pub const AKITA_DAO_BOX_EXECUTIONS: &[u8] = b"x";
pub const AKITA_DAO_BOX_TALLIES: &[u8] = b"t";
pub const AKITA_DAO_BOX_BOOTSTRAP_KEYS: &[u8] = b"b";
pub const AKITA_DAO_BOX_UPGRADE_LEASES: &[u8] = b"u";
pub const AKITA_DAO_BOX_BOOTSTRAP_GRANTS: &[u8] = b"g";

pub const ABSTRACT_ACCOUNT_BOX_PREFIX_PLUGINS: &[u8] = b"p";
pub const ABSTRACT_ACCOUNT_BOX_PREFIX_EXECUTIONS: &[u8] = b"x";
pub const ABSTRACT_ACCOUNT_GS_KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";

pub const METHOD_RESTRICTION_BYTE_LENGTH: u64 = 20;

pub const MIN_DAO_PLUGIN_MBR: u64 = 23_700;
pub const MIN_DAO_PROPOSAL_MBR: u64 = 54_500;
pub const MIN_DAO_PROPOSAL_ACTION_MBR: u64 = 7;
pub const DAO_PROPOSAL_VOTES_MBR: u64 = 2_500 + 400 * (41 + 17);
pub const DAO_LEGACY_PROPOSAL_VOTES_MBR: u64 = 2_500 + 400 * (41 + 9);
pub const DAO_PARTICIPATION_MBR: u64 = 2_500 + 400 * (33 + 24);
pub const DAO_EXECUTION_MBR: u64 = 22_100;
pub const DAO_PROPOSAL_TALLY_MBR: u64 = 2_500 + 400 * (9 + 48);
pub const DAO_BOOTSTRAP_KEY_MBR: u64 = 2_500 + 400 * (33 + 8);
pub const DAO_UPGRADE_LEASE_MBR: u64 = 2_500 + 400 * (9 + 2 + 40);
pub const MAX_BOOTSTRAP_KEY_ROUNDS: u64 = 10_000;
pub const MAX_GOVERNANCE_LOCK_DAYS: u64 = 365;
pub const PROPOSAL_EXECUTION_WINDOW: u64 = 3_888_000;
pub const MAX_PROPOSAL_POWER: u64 = 1_000_000_000_000_000;

// Shared utils/constants
pub const BOX_COST_PER_BYTE: u64 = 400;
pub const ONE_DAY: u64 = 86_400;
pub const ONE_WEEK: u64 = 604_800;
pub const DIVISOR: u64 = 100_000;
pub const ONE_HUNDRED_PERCENT: u64 = 100_000;
pub const PAYER_BOX_PREFIX: &[u8] = b"$";
pub const PAYER_RECORD_MBR: u64 = 28_500;

// DAO state / status / action / vote enum values
pub const DAO_STATE_DRAFT: u8 = 0;
pub const DAO_STATE_PARTIALLY_INITIALIZED: u8 = 1;
pub const DAO_STATE_FULLY_INITIALIZED: u8 = 2;

pub const PROPOSAL_STATUS_DRAFT: u8 = 0;
pub const PROPOSAL_STATUS_INVALID: u8 = 10;
pub const PROPOSAL_STATUS_VOTING: u8 = 20;
pub const PROPOSAL_STATUS_REJECTED: u8 = 30;
pub const PROPOSAL_STATUS_APPROVED: u8 = 40;
pub const PROPOSAL_STATUS_EXECUTED: u8 = 50;

pub const PROPOSAL_ACTION_TYPE_UPGRADE_APP: u8 = 10;
pub const PROPOSAL_ACTION_TYPE_ADD_PLUGIN: u8 = 20;
pub const PROPOSAL_ACTION_TYPE_ADD_NAMED_PLUGIN: u8 = 21;
pub const PROPOSAL_ACTION_TYPE_EXECUTE_PLUGIN: u8 = 30;
pub const PROPOSAL_ACTION_TYPE_REMOVE_EXECUTE_PLUGIN: u8 = 31;
pub const PROPOSAL_ACTION_TYPE_REMOVE_PLUGIN: u8 = 40;
pub const PROPOSAL_ACTION_TYPE_REMOVE_NAMED_PLUGIN: u8 = 41;
pub const PROPOSAL_ACTION_TYPE_ADD_ALLOWANCES: u8 = 50;
pub const PROPOSAL_ACTION_TYPE_REMOVE_ALLOWANCES: u8 = 60;
pub const PROPOSAL_ACTION_TYPE_NEW_ESCROW: u8 = 70;
pub const PROPOSAL_ACTION_TYPE_TOGGLE_ESCROW_LOCK: u8 = 71;
pub const PROPOSAL_ACTION_TYPE_RECLAIM: u8 = 72;
pub const PROPOSAL_ACTION_TYPE_DELETE_ESCROW: u8 = 73;
pub const PROPOSAL_ACTION_TYPE_UPDATE_FIELDS: u8 = 80;
pub const PROPOSAL_ACTION_TYPE_UPDATE_WALLET: u8 = 90;
pub const PROPOSAL_ACTION_TYPE_CHANGE_ADMIN: u8 = 91;

pub const PROPOSAL_VOTE_TYPE_APPROVE: u8 = 10;
pub const PROPOSAL_VOTE_TYPE_REJECT: u8 = 20;
pub const PROPOSAL_VOTE_TYPE_ABSTAIN: u8 = 30;

// ============================================================================
// ARC-65 error codes (DAO + shared utils)
// ============================================================================

pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_PAYMENT: &str = "errIpay";
pub const ERR_FORBIDDEN: &str = "errForb";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_WALLET_ALREADY_SETUP: &str = "errWsup";
pub const ERR_EXECUTION_KEY_NOT_FOUND: &str = "errNexk";
pub const ERR_ALLOWANCE_ALREADY_EXISTS: &str = "errEalw";
pub const ERR_ALLOWANCE_DOES_NOT_EXIST: &str = "errNalw";
pub const ERR_ESCROW_ALREADY_EXISTS: &str = "errEesc";
pub const ERR_ESCROW_DOES_NOT_EXIST: &str = "errNesc";
pub const ERR_DAO_NOT_INITIALIZED: &str = "errNinit";
pub const ERR_EMPTY_ACTION_LIST: &str = "errNact";
pub const ERR_INCORRECT_SENDER: &str = "errIsnd";
pub const ERR_INSUFFICIENT_PROPOSAL_THRESHOLD: &str = "errLpow";
pub const ERR_INVALID_PROPOSAL_ACTION: &str = "errIact";
pub const ERR_INVALID_PROPOSAL_STATE: &str = "errIpst";
pub const ERR_PAYMENT_NOT_REQUIRED: &str = "errNpay";
pub const ERR_PAYMENT_REQUIRED: &str = "errRpay";
pub const ERR_PROPOSAL_DOES_NOT_EXIST: &str = "errNprp";
pub const ERR_PROPOSAL_VOTE_NOT_FOUND: &str = "errNpvt";
pub const ERR_TOO_MANY_ACTIONS: &str = "errMxac";
pub const ERR_VOTING_DURATION_NOT_MET: &str = "errVdur";
pub const ERR_VOTING_PARTICIPATION_NOT_MET: &str = "errVprt";
pub const ERR_ALREADY_INITIALIZED: &str = "errInit";
pub const ERR_VERSION_CANNOT_BE_EMPTY: &str = "errIver";

// Validator errors
pub const ERR_ACTION_LIMIT_MUST_BE_GREATER_THAN_ZERO: &str = "errAlz0";
pub const ERR_ALLOWANCE_LIST_EMPTY: &str = "errLemp";
pub const ERR_INVALID_CID: &str = "errIcid";
pub const ERR_INVALID_DURATION: &str = "errIdur";
pub const ERR_INVALID_MAX_APPROVAL: &str = "errImxa";
pub const ERR_INVALID_MAX_PARTICIPATION: &str = "errImxp";
pub const ERR_INVALID_MIN_PARTICIPATION: &str = "errImnp";
pub const ERR_INVALID_MAX_POWER: &str = "errImxw";
pub const ERR_INVALID_MIN_APPROVAL: &str = "errImna";
pub const ERR_INVALID_MIN_POWER: &str = "errImnw";
pub const ERR_INVALID_MINIMUM_REWARDS_IMPACT: &str = "errImri";
pub const ERR_INVALID_PROPOSAL_ACTION_LIMIT: &str = "errIpal";
pub const ERR_MIN_REWARDS_IMPACT_MUST_BE_GREATER_THAN_ZERO: &str = "errMri0";
pub const ERR_MIN_REWARDS_IMPACT_MUST_BE_LESS_THAN_OR_EQUAL_1000S: &str = "errMri1k";
pub const ERR_NOT_EXECUTABLE_PLUGIN: &str = "errNexe";
pub const ERR_PLUGIN_ALREADY_EXISTS: &str = "errEplg";
pub const ERR_PLUGIN_DOES_NOT_EXIST: &str = "errNplg";
pub const ERR_PLUGIN_EXPIRED: &str = "errPexp";
pub const ERR_UPGRADE_NO_GROUPS: &str = "errNgrp";
pub const ERR_INVALID_FIRST_VALID: &str = "errIfv";
pub const ERR_INVALID_LAST_VALID: &str = "errIlv";
pub const ERR_UNKNOWN_FIELD: &str = "errUfld";
pub const ERR_RECLAIM_LIST_EMPTY: &str = "errRemp";
pub const ERR_INVALID_ADMIN: &str = "errIadm";

// Audit 2026-10 remediation
pub const ERR_BOOTSTRAP_FORBIDDEN: &str = "errBsfb";
pub const ERR_BOOTSTRAP_EXPIRED: &str = "errBsex";
pub const ERR_BOOTSTRAP_KEYS_OUTSTANDING: &str = "errBsko";
pub const ERR_BOOTSTRAP_KEY_ACTIVE: &str = "errBska";
pub const ERR_EXECUTION_KEY_REUSED: &str = "errExkr";
pub const ERR_VOTES_OUTSTANDING: &str = "errVout";
pub const ERR_CHANGE_ADMIN_NOT_LAST: &str = "errCanl";
pub const ERR_NO_VOTING_POWER: &str = "errNpow";
pub const ERR_INVALID_FIELD_VALUE: &str = "errIfvl";
pub const ERR_PROPOSAL_EXPIRED: &str = "errPrex";
pub const ERR_GOVERNANCE_NOT_READY: &str = "errGnrd";

// utils/errors
pub const ERR_INVALID_PAYMENT_AMOUNT: &str = "errIpma";
pub const ERR_INVALID_PAYMENT_RECEIVER: &str = "errIpmr";
pub const ERR_INVALID_PAYMENT_SENDER: &str = "errIpms";
pub const ERR_PAYER_ONLY: &str = "errIpyr";
pub const ERR_INVALID_PERCENTAGE: &str = "errIpct";
pub const ERR_INVALID_PERCENTAGE_OF_ARGS: &str = "errIpoa";

// ============================================================================
// SocialClaim constants and errors
// ============================================================================

pub const SOCIAL_CLAIM_ATTESTATION_DOMAIN: &str = "akita/social-claim/v1";
pub const SOCIAL_CLAIM_MIN_TTL: u64 = 86_400;
pub const SOCIAL_CLAIM_MAX_TTL: u64 = 365 * 86_400;
pub const SOCIAL_CLAIM_VERIFY_BUDGET: u64 = 2_400;
pub const SOCIAL_CLAIM_SUBJECT_MBR: u64 = 18_900;
pub const SOCIAL_CLAIM_GIFT_MBR: u64 = 41_300;

pub const ERR_SOCIAL_CLAIM_INVALID_WELCOME: &str = "socialClaimInvalidWelcome";
pub const ERR_SOCIAL_CLAIM_INVALID_PAY: &str = "socialClaimInvalidPay";
pub const ERR_SOCIAL_CLAIM_INVALID_MANAGER: &str = "socialClaimInvalidManager";
pub const ERR_SOCIAL_CLAIM_MANAGER_ONLY: &str = "socialClaimManagerOnly";
pub const ERR_SOCIAL_CLAIM_NOT_WELCOME: &str = "socialClaimNotWelcome";
pub const ERR_SOCIAL_CLAIM_NOT_NO_OP: &str = "socialClaimNotNoOp";
pub const ERR_SOCIAL_CLAIM_NOT_SEND_TO_ANYONE: &str = "socialClaimNotSendToAnyone";
pub const ERR_SOCIAL_CLAIM_ADMIN_NOT_THIS_APP: &str = "socialClaimAdminNotThisApp";
pub const ERR_SOCIAL_CLAIM_ALREADY_PENDING: &str = "socialClaimAlreadyPending";
pub const ERR_SOCIAL_CLAIM_ALREADY_CLAIMED: &str = "socialClaimAlreadyClaimed";
pub const ERR_SOCIAL_CLAIM_NOT_PAY: &str = "socialClaimNotPay";
pub const ERR_SOCIAL_CLAIM_NOT_PENDING: &str = "socialClaimNotPending";
pub const ERR_SOCIAL_CLAIM_NOT_ONE_PAYMENT: &str = "socialClaimNotOnePayment";
pub const ERR_SOCIAL_CLAIM_WRONG_RECEIVER: &str = "socialClaimWrongReceiver";
pub const ERR_SOCIAL_CLAIM_EMPTY_GIFT: &str = "socialClaimEmptyGift";
pub const ERR_SOCIAL_CLAIM_INVALID_TTL: &str = "socialClaimInvalidTtl";
pub const ERR_SOCIAL_CLAIM_SENDER_NOT_WALLET: &str = "socialClaimSenderNotWallet";
pub const ERR_SOCIAL_CLAIM_ATTESTATION_EXPIRED: &str = "socialClaimAttestationExpired";
pub const ERR_SOCIAL_CLAIM_INVALID_NEW_ADMIN: &str = "socialClaimInvalidNewAdmin";
pub const ERR_SOCIAL_CLAIM_BAD_ATTESTATION: &str = "socialClaimBadAttestation";
pub const ERR_SOCIAL_CLAIM_NO_GIFT: &str = "socialClaimNoGift";
pub const ERR_SOCIAL_CLAIM_NOT_EXPIRED: &str = "socialClaimNotExpired";
pub const ERR_SOCIAL_CLAIM_STILL_PENDING: &str = "socialClaimStillPending";
pub const ERR_SOCIAL_CLAIM_INVALID_STORAGE_PAYMENT: &str = "socialClaimInvalidStoragePayment";
pub const ERR_SOCIAL_CLAIM_BAD_POSITION: &str = "socialClaimBadPosition";

// ============================================================================
// ARC-4 structs (DAO)
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalSettings {
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AkitaAppList {
    pub staking: u64,
    pub rewards: u64,
    pub pool: u64,
    pub prizeBox: u64,
    pub subscriptions: u64,
    pub gate: u64,
    pub auction: u64,
    pub hyperSwap: u64,
    pub raffle: u64,
    pub metaMerkles: u64,
    pub marketplace: u64,
    pub wallet: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct OtherAppList {
    pub vrfBeacon: u64,
    pub nfdRegistry: u64,
    pub assetInbox: u64,
    pub escrow: u64,
    pub poll: u64,
    pub akitaNfd: u64,
    pub daoProposalValidator: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct WalletFees {
    pub createFee: u64,
    pub referrerPercentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildFees {
    pub createFee: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct SocialFees {
    pub postFee: u64,
    pub reactFee: u64,
    pub impactTaxMin: u64,
    pub impactTaxMax: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct StakingFees {
    pub creationFee: u64,
    pub impactTaxMin: u64,
    pub impactTaxMax: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct SubscriptionFees {
    pub serviceCreationFee: u64,
    pub paymentPercentage: u64,
    pub triggerPercentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct NFTFees {
    pub marketplaceSalePercentageMin: u64,
    pub marketplaceSalePercentageMax: u64,
    pub marketplaceComposablePercentage: u64,
    pub marketplaceRoyaltyDefaultPercentage: u64,
    pub shuffleSalePercentage: u64,
    pub omnigemSaleFee: u64,
    pub auctionCreationFee: u64,
    pub auctionSaleImpactTaxMin: u64,
    pub auctionSaleImpactTaxMax: u64,
    pub auctionComposablePercentage: u64,
    pub auctionRafflePercentage: u64,
    pub raffleCreationFee: u64,
    pub raffleSaleImpactTaxMin: u64,
    pub raffleSaleImpactTaxMax: u64,
    pub raffleComposablePercentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct SwapFees {
    pub impactTaxMin: u64,
    pub impactTaxMax: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct InferenceFees {
    pub chargePercentage: u64,
    pub providerBond: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AkitaAssets {
    pub akta: u64,
    pub bones: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AkitaDAOApps {
    pub staking: u64,
    pub rewards: u64,
    pub pool: u64,
    pub prizeBox: u64,
    pub subscriptions: u64,
    pub gate: u64,
    pub auction: u64,
    pub hyperSwap: u64,
    pub raffle: u64,
    pub metaMerkles: u64,
    pub marketplace: u64,
    pub akitaNfd: u64,
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
    pub vrfBeacon: u64,
    pub nfdRegistry: u64,
    pub assetInbox: u64,
    pub wallet: u64,
    pub escrow: u64,
    pub poll: u64,
    pub daoProposalValidator: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AkitaDAOFees {
    pub walletCreateFee: u64,
    pub walletReferrerPercentage: u64,
    pub postFee: u64,
    pub reactFee: u64,
    pub impactTaxMin: u64,
    pub impactTaxMax: u64,
    pub poolCreationFee: u64,
    pub poolImpactTaxMin: u64,
    pub poolImpactTaxMax: u64,
    pub subscriptionServiceCreationFee: u64,
    pub subscriptionPaymentPercentage: u64,
    pub subscriptionTriggerPercentage: u64,
    pub marketplaceSalePercentageMin: u64,
    pub marketplaceSalePercentageMax: u64,
    pub marketplaceComposablePercentage: u64,
    pub marketplaceRoyaltyDefaultPercentage: u64,
    pub shuffleSalePercentage: u64,
    pub omnigemSaleFee: u64,
    pub auctionCreationFee: u64,
    pub auctionSaleImpactTaxMin: u64,
    pub auctionSaleImpactTaxMax: u64,
    pub auctionComposablePercentage: u64,
    pub auctionRafflePercentage: u64,
    pub raffleCreationFee: u64,
    pub raffleSaleImpactTaxMin: u64,
    pub raffleSaleImpactTaxMax: u64,
    pub raffleComposablePercentage: u64,
    pub swapFeeImpactTaxMin: u64,
    pub swapFeeImpactTaxMax: u64,
    pub swapComposablePercentage: u64,
    pub swapLiquidityPercentage: u64,
    pub krbyPercentage: u64,
    pub moderatorPercentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct Object752A5B25 {
    pub upgradeApp: ProposalSettings,
    pub addPlugin: ProposalSettings,
    pub removeExecutePlugin: ProposalSettings,
    pub removePlugin: ProposalSettings,
    pub addAllowance: ProposalSettings,
    pub removeAllowance: ProposalSettings,
    pub newEscrow: ProposalSettings,
    pub toggleEscrowLock: ProposalSettings,
    pub updateFields: ProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct DAOPluginKey {
    pub plugin: u64,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ExecutionMetadata {
    pub proposalID: u64,
    pub index: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GovernanceParticipation {
    pub lastVotedTs: u64,
    pub lastProposalID: u64,
    pub votes: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalVoteTotals {
    pub approvals: u64,
    pub rejections: u64,
    pub abstains: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalVoteKey {
    pub proposalID: u64,
    pub voter: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalVoteInfo {
    pub r#type: u8,
    pub power: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalVoteReceipt {
    pub r#type: u8,
    pub power: u64,
    pub weight: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalTally {
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub voteCount: u64,
    pub locked: u64,
    pub weight: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct UpgradeLease {
    pub lease: FixedBytes<32>,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalDetails {
    pub status: u8,
    pub cid: FixedBytes<36>,
    pub votes: ProposalVoteTotals,
    pub creator: Address,
    pub votingTs: u64,
    pub created: u64,
    pub feesPaid: u64,
    pub actions: Array<ProposalAction>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalCostInfo {
    pub total: u64,
    pub mbr: u64,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalUpgradeApp {
    pub app: u64,
    pub executionKey: FixedBytes<32>,
    pub groups: Array<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalAddPlugin {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: Array<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub defaultToEscrow: bool,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub sourceLink: String,
    pub allowances: Array<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalAddNamedPlugin {
    pub name: String,
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: Array<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub defaultToEscrow: bool,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub sourceLink: String,
    pub allowances: Array<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalExecutePlugin {
    pub plugin: u64,
    pub escrow: String,
    pub executionKey: FixedBytes<32>,
    pub groups: Array<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalExecuteNamedPlugin {
    pub name: String,
    pub executionKey: FixedBytes<32>,
    pub groups: Array<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalRemoveExecutePlugin {
    pub executionKey: FixedBytes<32>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalRemovePlugin {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalRemoveNamedPlugin {
    pub name: String,
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalAddAllowances {
    pub escrow: String,
    pub allowances: Array<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalRemoveAllowances {
    pub escrow: String,
    pub assets: Array<u64>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalNewEscrow {
    pub escrow: String,
    pub address: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalToggleEscrowLock {
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalReclaim {
    pub escrow: String,
    pub reclaims: Array<EscrowReclaim>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalDeleteEscrow {
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalChangeAdmin {
    pub admin: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ProposalUpdateField {
    pub field: String,
    pub value: Bytes,
}

/// Internal-only ARC-4 struct matching the factory `PluginInstall` tuple. It is never exposed in
/// the DAO's ABI/state, but lets us pass an empty `PluginInstall[]` to `newAccount`.
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginInstall {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub admin: bool,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: Array<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub defaultToEscrow: bool,
}

// ============================================================================
// SocialClaim structs / events
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GiftKey {
    pub subject: FixedBytes<32>,
    pub senderWallet: u64,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct Gift {
    pub amount: u64,
    pub expiry: u64,
    pub payer: Address,
}

#[puya_sdk::event]
#[derive(Copy, Clone)]
pub struct SocialClaimBound {
    pub subject: FixedBytes<32>,
    pub wallet: u64,
    pub senderWallet: u64,
    pub asset: u64,
    pub amount: u64,
    pub expiry: u64,
}

#[puya_sdk::event]
#[derive(Copy, Clone)]
pub struct SocialClaimContributed {
    pub subject: FixedBytes<32>,
    pub wallet: u64,
    pub senderWallet: u64,
    pub asset: u64,
    pub amount: u64,
    pub expiry: u64,
}

#[puya_sdk::event]
#[derive(Copy, Clone)]
pub struct SocialClaimClaimed {
    pub subject: FixedBytes<32>,
    pub wallet: u64,
    pub newAdmin: Address,
}

#[puya_sdk::event]
#[derive(Copy, Clone)]
pub struct SocialClaimRefunded {
    pub subject: FixedBytes<32>,
    pub wallet: u64,
    pub senderWallet: u64,
    pub asset: u64,
    pub amount: u64,
    pub refundedTo: Address,
}

#[puya_sdk::event]
#[derive(Copy, Clone)]
pub struct SocialClaimDropped {
    pub subject: FixedBytes<32>,
    pub wallet: u64,
    pub senderWallet: u64,
    pub asset: u64,
    pub amount: u64,
}

// ============================================================================
// Cross-contract method selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_VALIDATE_ACTIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaArc58DaoCommonAbiMarker as AkitaArc58DaoCommonAbi>::validate_actions)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_GET_INFO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_info)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_GET_TOTALS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_totals)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_ADD_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_add_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_ADD_NAMED_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_add_named_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_ADD_ALLOWANCES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_add_allowances)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REMOVE_ALLOWANCES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_remove_allowances)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_NAMED_PLUGIN_KEY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_named_plugin_key)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REMOVE_NAMED_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_remove_named_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REMOVE_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_remove_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_NEW_ESCROW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_new_escrow)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_TOGGLE_ESCROW_LOCK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_toggle_escrow_lock)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_RECLAIM() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_reclaim)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_DELETE_ESCROW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_delete_escrow)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_CHANGE_ADMIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_change_admin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_ADD_EXECUTION_KEY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_add_execution_key)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REMOVE_EXECUTION_KEY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_remove_execution_key)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_EXECUTIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_executions)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_PLUGINS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_plugins)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_NAMED_PLUGINS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_named_plugins)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_ESCROWS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_ALLOWANCES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_allowances)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REKEY_TO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_FACTORY_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_FACTORY_NEW_ACCOUNT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::new_account)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_FACTORY_UPDATE_WALLET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::update_wallet)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_WELCOME_SEND_TO_ANYONE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<WelcomeAbiMarker as WelcomeAbi>::send_to_anyone)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_PAY_PAY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PayAbiMarker as PayAbi>::pay)
}

// ============================================================================
// Shared helpers (`utils/functions.ts`)
// ============================================================================

pub fn app_address(app_id: u64) -> Address {
    let preimage = Bytes::from_slice(b"appID").concat(Bytes::from_u64(app_id));
    Address::from_bytes_unchecked(intrinsics::sha512_256(preimage))
}

pub fn is_akita_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address(wallet_factory)
}

pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(PAYER_BOX_PREFIX).concat(intrinsics::sha256(record))
}

pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

pub fn payer_of(record: Bytes, owner: Address) -> Address {
    let (payer, sponsored) = intrinsics::box_get(payer_record_key(record));
    if sponsored {
        Address::from_bytes_unchecked(payer)
    } else {
        owner
    }
}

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

pub fn wide_ratio(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, c);
    assert(q_hi == 0);
    q_lo
}

pub fn calc_percent(a: u64, p: u64) -> u64 {
    puya_sdk::logged_assert!(p <= DIVISOR, "errIpct");
    wide_ratio(a, p, DIVISOR)
}

pub fn percentage_of(a: u64, b: u64) -> u64 {
    puya_sdk::logged_assert!(a < b, "errIpoa");
    wide_ratio(a, DIVISOR, b)
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaArc58DaoCommonAbi {
    #[puya_sdk::method(name = "validateActions")]
    fn validate_actions(&self, arg0: u64, arg1: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaArc58DaoCommonAbiMarker;
impl AkitaArc58DaoCommonAbi for AkitaArc58DaoCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_addPlugin")]
    fn arc58_add_plugin(&self, arg0: u64, arg1: puya_sdk::Address, arg2: puya_sdk::String, arg3: bool, arg4: u8, arg5: u64, arg6: u64, arg7: puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64)>, arg8: bool, arg9: bool, arg10: bool, arg11: bool, arg12: bool);
    #[puya_sdk::method(name = "arc58_addNamedPlugin")]
    fn arc58_add_named_plugin(&self, arg0: puya_sdk::String, arg1: u64, arg2: puya_sdk::Address, arg3: puya_sdk::String, arg4: bool, arg5: u8, arg6: u64, arg7: u64, arg8: puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64)>, arg9: bool, arg10: bool, arg11: bool, arg12: bool, arg13: bool);
    #[puya_sdk::method(name = "arc58_addAllowances")]
    fn arc58_add_allowances(&self, arg0: puya_sdk::String, arg1: puya_sdk::DynamicArray<(u64, u8, u64, u64, u64, bool)>);
    #[puya_sdk::method(name = "arc58_removeAllowances")]
    fn arc58_remove_allowances(&self, arg0: puya_sdk::String, arg1: puya_sdk::DynamicArray<u64>);
    #[puya_sdk::method(name = "arc58_getNamedPluginKey")]
    fn arc58_get_named_plugin_key(&self, arg0: puya_sdk::String) -> (u64, puya_sdk::Address, puya_sdk::String);
    #[puya_sdk::method(name = "arc58_removeNamedPlugin")]
    fn arc58_remove_named_plugin(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "arc58_removePlugin")]
    fn arc58_remove_plugin(&self, arg0: u64, arg1: puya_sdk::Address, arg2: puya_sdk::String);
    #[puya_sdk::method(name = "arc58_newEscrow")]
    fn arc58_new_escrow(&self, arg0: puya_sdk::String, arg1: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "arc58_toggleEscrowLock")]
    fn arc58_toggle_escrow_lock(&self, arg0: puya_sdk::String) -> (u64, puya_sdk::Address, bool);
    #[puya_sdk::method(name = "arc58_reclaim")]
    fn arc58_reclaim(&self, arg0: puya_sdk::String, arg1: puya_sdk::DynamicArray<(u64, u64, bool)>);
    #[puya_sdk::method(name = "arc58_deleteEscrow")]
    fn arc58_delete_escrow(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "arc58_changeAdmin")]
    fn arc58_change_admin(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "arc58_addExecutionKey")]
    fn arc58_add_execution_key(&self, arg0: puya_sdk::FixedBytes<32>, arg1: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg2: u64, arg3: u64);
    #[puya_sdk::method(name = "arc58_removeExecutionKey")]
    fn arc58_remove_execution_key(&self, arg0: puya_sdk::FixedBytes<32>);
    #[puya_sdk::method(name = "arc58_getExecutions")]
    fn arc58_get_executions(&self, arg0: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>) -> puya_sdk::DynamicArray<(puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, u64, u64)>;
    #[puya_sdk::method(name = "arc58_getPlugins")]
    fn arc58_get_plugins(&self, arg0: puya_sdk::DynamicArray<(u64, puya_sdk::Address, puya_sdk::String)>) -> puya_sdk::DynamicArray<(u64, u8, u64, u64, puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64, u64)>, bool, bool, bool, bool, bool, u64, u64)>;
    #[puya_sdk::method(name = "arc58_getNamedPlugins")]
    fn arc58_get_named_plugins(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, u8, u64, u64, puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64, u64)>, bool, bool, bool, bool, bool, u64, u64)>;
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
    #[puya_sdk::method(name = "arc58_getAllowances")]
    fn arc58_get_allowances(&self, arg0: puya_sdk::String, arg1: puya_sdk::DynamicArray<u64>) -> puya_sdk::DynamicArray<(u8, u64, u64, u64, u64, u64, u64, bool)>;
    #[puya_sdk::method(name = "arc58_rekeyTo")]
    fn arc58_rekey_to(&self, arg0: puya_sdk::Address, arg1: bool);
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait FactoryAbi {
    #[puya_sdk::method(name = "cost")]
    fn cost(&self) -> u64;
    #[puya_sdk::method(name = "newAccount")]
    fn new_account(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address, arg2: puya_sdk::Address, arg3: puya_sdk::String, arg4: puya_sdk::Address, arg5: puya_sdk::FixedBytes<32>, arg6: puya_sdk::String, arg7: bool, arg8: u64, arg9: puya_sdk::DynamicArray<u64>, arg10: puya_sdk::DynamicArray<PluginInstall>) -> u64;
    #[puya_sdk::method(name = "updateWallet")]
    fn update_wallet(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct FactoryAbiMarker;
impl FactoryAbi for FactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PayAbi {
    #[puya_sdk::method(name = "pay")]
    fn pay(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<(puya_sdk::Address, u64, u64)>);
}

#[allow(dead_code, non_camel_case_types)]
struct PayAbiMarker;
impl PayAbi for PayAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingAbi {
    #[puya_sdk::method(name = "getInfo")]
    fn get_info(&self, arg0: puya_sdk::Address, arg1: (u64, u8)) -> (u64, u64, u64, u64);
    #[puya_sdk::method(name = "getTotals")]
    fn get_totals(&self, arg0: puya_sdk::DynamicArray<u64>) -> puya_sdk::DynamicArray<(u64, u64, u64)>;
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait WelcomeAbi {
    #[puya_sdk::method(name = "sendToAnyone")]
    fn send_to_anyone(&self, arg0: u64, arg1: bool, arg2: puya_sdk::Address, arg3: puya_sdk::String, arg4: puya_sdk::FixedBytes<32>, arg5: bool, arg6: u64, arg7: u64, arg8: u64) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct WelcomeAbiMarker;
impl WelcomeAbi for WelcomeAbiMarker {}

