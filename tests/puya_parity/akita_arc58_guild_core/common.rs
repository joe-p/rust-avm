//! Shared constants, ARC-4 structs, selectors and helpers for the Akita ARC-58 Guild and
//! GuildFactory ports (`arc58/guilds/core` and `arc58/guilds/factory`).

#![allow(dead_code)]
#![allow(non_snake_case)]

use puya_sdk::gtxn::{AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, arc4, assert, global, intrinsics, itxn, logged_assert, selector, tx,
};

// ============================================================================
// Guild constants (arc58/guilds/core/constants.ts)
// ============================================================================

pub const GUILD_NUM_GLOBAL_BYTES: u64 = 24;
pub const GUILD_NUM_GLOBAL_UINTS: u64 = 12;

pub const GS_KEY_STATE: &str = "state";
pub const GS_KEY_CONSENSUS: &str = "consensus";
pub const GS_KEY_CREATOR: &str = "creator";
pub const GS_KEY_WALLET: &str = "wallet";
pub const GS_KEY_WALLET_FACTORY: &str = "wallet_factory";
pub const GS_KEY_PROPOSAL_ACTION_LIMIT: &str = "proposal_action_limit";
pub const GS_KEY_PROPOSAL_ID: &str = "proposal_id";
pub const GS_KEY_PLUGIN_SET_LOCKED: &str = "plugins_locked";
pub const GS_KEY_RESERVED: &str = "reserved";
pub const GS_KEY_UPGRADE_APP_PS: &str = "upgrade_app_ps";
pub const GS_KEY_ADD_PLUGIN_PS: &str = "add_plugin_ps";
pub const GS_KEY_REMOVE_EXECUTION_PS: &str = "remove_execution_ps";
pub const GS_KEY_REMOVE_PLUGIN_PS: &str = "remove_plugin_ps";
pub const GS_KEY_ADD_ALLOWANCES_PS: &str = "add_allowances_ps";
pub const GS_KEY_REMOVE_ALLOWANCES_PS: &str = "remove_allowances_ps";
pub const GS_KEY_NEW_ESCROW_PS: &str = "new_escrow_ps";
pub const GS_KEY_TOGGLE_ESCROW_PS: &str = "toggle_escrow_ps";
pub const GS_KEY_UPDATE_GUILD_PS: &str = "update_guild_ps";
pub const GS_KEY_FEE_ASSET: &str = "fee_asset";
pub const GS_KEY_VERSION: &str = "version";

pub const BOX_PREFIX_PLUGINS: &str = "g";
pub const BOX_PREFIX_PROPOSALS: &str = "l";
pub const BOX_PREFIX_EXECUTIONS: &str = "x";
pub const BOX_PREFIX_CONSENSUS_ACTIONS: &str = "c";
pub const BOX_PREFIX_FEE_TOKEN_RESERVES: &str = "f";
pub const CONSENSUS_BOX_PREFIX_VOTES: &str = "v";

pub const MAX_GUILD_VOTING_DURATION: u64 = 31_536_000;
pub const MAX_GUILD_PROPOSAL_ACTIONS: u64 = 12;
pub const MAX_GUILD_PROPOSAL_POWER: u64 = 1_000;

pub const GUILD_PLUGIN_MBR: u64 = 26_900;
pub const MIN_GUILD_PROPOSAL_MBR: u64 = 76_900;
pub const MIN_GUILD_PROPOSAL_ACTION_MBR: u64 = 7;
pub const GUILD_VOTE_MBR: u64 = 22_500;
pub const GUILD_CONSENSUS_BALLOT_MBR: u64 = 35_300;
pub const GUILD_EXECUTION_MBR: u64 = 22_100;
pub const GUILD_CONSENSUS_ACTION_SETTINGS_MBR: u64 = 25_300;
pub const GUILD_FEE_TOKEN_RESERVE_MBR: u64 = 9_300;

pub const BOX_COST_PER_BYTE: u64 = 400;
pub const ONE_HUNDRED_PERCENT: u64 = 100_000;
pub const MAX_UINT64: u64 = u64::MAX;

// lifecycle states
pub const GUILD_STATE_DRAFT: u64 = 0;
pub const GUILD_STATE_PARTIALLY_INITIALIZED: u64 = 1;
pub const GUILD_STATE_FULLY_INITIALIZED: u64 = 2;

// proposal statuses
pub const PROPOSAL_STATUS_DRAFT: u8 = 0;
pub const PROPOSAL_STATUS_INVALID: u8 = 10;
pub const PROPOSAL_STATUS_VOTING: u8 = 20;
pub const PROPOSAL_STATUS_REJECTED: u8 = 30;
pub const PROPOSAL_STATUS_APPROVED: u8 = 40;
pub const PROPOSAL_STATUS_EXECUTED: u8 = 50;

// vote types
pub const GUILD_VOTE_APPROVE: u8 = 10;
pub const GUILD_VOTE_REJECT: u8 = 20;
pub const GUILD_VOTE_ABSTAIN: u8 = 30;

// action types
pub const GUILD_ACTION_UPGRADE_APP: u8 = 10;
pub const GUILD_ACTION_ADD_PLUGIN: u8 = 20;
pub const GUILD_ACTION_ADD_NAMED_PLUGIN: u8 = 21;
pub const GUILD_ACTION_SET_PLUGIN_SETTINGS: u8 = 22;
pub const GUILD_ACTION_EXECUTE_PLUGIN: u8 = 30;
pub const GUILD_ACTION_REMOVE_EXECUTION: u8 = 31;
pub const GUILD_ACTION_REMOVE_PLUGIN: u8 = 40;
pub const GUILD_ACTION_REMOVE_NAMED_PLUGIN: u8 = 41;
pub const GUILD_ACTION_ADD_ALLOWANCES: u8 = 50;
pub const GUILD_ACTION_REMOVE_ALLOWANCES: u8 = 60;
pub const GUILD_ACTION_NEW_ESCROW: u8 = 70;
pub const GUILD_ACTION_TOGGLE_ESCROW_LOCK: u8 = 71;
pub const GUILD_ACTION_RECLAIM: u8 = 72;
pub const GUILD_ACTION_DELETE_ESCROW: u8 = 73;
pub const GUILD_ACTION_SET_PROPOSAL_SETTINGS: u8 = 80;
pub const GUILD_ACTION_SET_PROPOSAL_ACTION_LIMIT: u8 = 81;
pub const GUILD_ACTION_NEW_WALLET: u8 = 82;
pub const GUILD_ACTION_CONSENSUS: u8 = 83;
pub const GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS: u8 = 84;
pub const GUILD_ACTION_SET_FEE_ASSET: u8 = 85;
pub const GUILD_ACTION_UPDATE_WALLET: u8 = 90;
pub const GUILD_ACTION_CHANGE_ADMIN: u8 = 91;
pub const GUILD_ACTION_FULLY_INITIALIZE: u8 = 100;
pub const GUILD_ACTION_LOCK_PLUGIN_SET: u8 = 110;

pub const DELEGATION_TYPE_SELF: u8 = 1;

// ============================================================================
// Factory constants (arc58/guilds/factory/constants.ts & utils/constants)
// ============================================================================

pub const FACTORY_GLOBAL_STATE_MAX_BYTES: u64 = 56;
pub const FACTORY_GLOBAL_STATE_MAX_UINTS: u64 = 8;
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;
pub const GUILD_FACTORY_GUILD_PROGRAM_KEY: &str = "guild";
pub const GUILD_FACTORY_BOX_PREFIX_PROGRAMS: &str = "p";
pub const MAX_GUILD_PROGRAM_NAME_BYTES: u64 = 63;
pub const PROGRAM_UPLOAD_CHUNK_SIZE: u64 = 2_000;
pub const MAX_GUILD_APPROVAL_PROGRAM_SIZE: u64 = 16_372;
pub const GUILD_FACTORY_PUSH_CHUNK_SIZE: u64 = 2_032;

pub const GS_KEY_CHILD_CONTRACT_VERSION: &str = "child_contract_version";
pub const GS_KEY_CONSENSUS_FACTORY: &str = "consensus_factory";
pub const GS_KEY_AKITA_ESCROW: &str = "akita_escrow";
pub const GS_KEY_AKITA_DAO: &str = "akita_dao";
pub const GS_KEY_DAO_WALLET: &str = "wallet";
pub const GS_KEY_DAO_APP_LIST: &str = "aal";
pub const GS_KEY_DAO_PLUGIN_APP_LIST: &str = "pal";
pub const GS_KEY_DAO_GUILD_FEES: &str = "guild_fees";
pub const GS_KEY_WALLET_CONTROLLED_ADDRESS: &str = "controlled_address";

/// Compiled clear-state program of the Guild create stub (AVM 13 `pushint 1; return`).
pub const STUB_CLEAR_PROGRAM: &[u8] = &[0x0d, 0x81, 0x01, 0x43];

// ============================================================================
// Error codes
// ============================================================================

pub const ERR_GUILD_FACTORY_ONLY: &str = "errGfac";
pub const ERR_GUILD_CREATOR_ONLY: &str = "errGcrt";
pub const ERR_GUILD_DRAFT_ONLY: &str = "errGdrf";
pub const ERR_GUILD_NOT_ACTIVE: &str = "errGact";
pub const ERR_GUILD_ALREADY_INITIALIZED: &str = "errGini";
pub const ERR_GUILD_WALLET_REQUIRED: &str = "errGwlr";
pub const ERR_GUILD_WALLET_ALREADY_SET: &str = "errGwst";
pub const ERR_GUILD_INVALID_WALLET: &str = "errGwlk";
pub const ERR_GUILD_INVALID_WALLET_FACTORY: &str = "errGwlf";
pub const ERR_GUILD_PLUGIN_SET_LOCKED: &str = "errGplk";
pub const ERR_GUILD_INVALID_SETTINGS: &str = "errGset";
pub const ERR_GUILD_INVALID_VERSION: &str = "errGver";
pub const ERR_GUILD_INVALID_TYPE: &str = "errGtyp";
pub const ERR_GUILD_INVALID_PAYMENT: &str = "errGpay";
pub const ERR_GUILD_PAYER_ONLY: &str = "errGpyr";
pub const ERR_GUILD_INVALID_ACTION: &str = "errGacn";
pub const ERR_GUILD_TOO_MANY_ACTIONS: &str = "errGmax";
pub const ERR_GUILD_INVALID_CONSENSUS: &str = "errGcns";
pub const ERR_GUILD_INVALID_CONSENSUS_ACTION: &str = "errGcac";
pub const ERR_GUILD_INVALID_ADMIN: &str = "errGadm";
pub const ERR_GUILD_INVALID_PROPOSAL: &str = "errGprp";
pub const ERR_GUILD_INVALID_PROPOSAL_STATE: &str = "errGpst";
pub const ERR_GUILD_FEE_ASSET_CHANGED: &str = "errGfas";
pub const ERR_GUILD_INVALID_VOTE: &str = "errGvot";
pub const ERR_GUILD_ALREADY_VOTED: &str = "errGavt";
pub const ERR_GUILD_VOTE_MISSING: &str = "errGvmg";
pub const ERR_GUILD_NO_GOVERNANCE_POWER: &str = "errGpwr";
pub const ERR_GUILD_VOTING_OPEN: &str = "errGopn";
pub const ERR_GUILD_UNSAFE_SNAPSHOT: &str = "errGsnp";
pub const ERR_GUILD_INVALID_MEMBER: &str = "errGmem";
pub const ERR_GUILD_INVALID_THRESHOLD: &str = "errGthr";
pub const ERR_GUILD_MEMBER_EXISTS: &str = "errGmex";
pub const ERR_GUILD_MEMBER_MISSING: &str = "errGmmi";
pub const ERR_GUILD_TOO_MANY_MEMBERS: &str = "errGmlm";
pub const ERR_GUILD_MEMBERSHIP_LOCKED: &str = "errGmlk";
pub const ERR_GUILD_INVALID_WEIGHT: &str = "errGwgt";
pub const ERR_GUILD_LOCKOUT: &str = "errGlko";
pub const ERR_GUILD_INVALID_ASSET: &str = "errGast";
pub const ERR_GUILD_INVALID_STAKING: &str = "errGstk";
pub const ERR_GUILD_INVALID_SUBSCRIPTION: &str = "errGsub";
pub const ERR_GUILD_OFFERING_EXISTS: &str = "errGoex";
pub const ERR_GUILD_OFFERING_MISSING: &str = "errGomi";

pub const ERR_GUILD_FACTORY_GUILD_FEES_UNSET: &str = "errGfgf";
pub const ERR_GUILD_FACTORY_INVALID_CONFIG: &str = "errGfcf";
pub const ERR_GUILD_FACTORY_INVALID_VERSION: &str = "errGfvr";
pub const ERR_GUILD_FACTORY_INVALID_TYPE: &str = "errGfty";
pub const ERR_GUILD_FACTORY_PROGRAM_EXISTS: &str = "errGfex";
pub const ERR_GUILD_FACTORY_INVALID_PAYMENT: &str = "errGfpy";

pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_CONTRACT_NOT_SET: &str = "errCnst";
pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";

pub const PAYER_BOX_PREFIX: &str = "$";
pub const PAYER_RECORD_MBR: u64 = 28_500;

// ============================================================================
// ARC-4 structs (stable fields/order)
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildProposalSettings {
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildProposalSettingsConfig {
    pub upgradeApp: GuildProposalSettings,
    pub addPlugin: GuildProposalSettings,
    pub removeExecution: GuildProposalSettings,
    pub removePlugin: GuildProposalSettings,
    pub addAllowances: GuildProposalSettings,
    pub removeAllowances: GuildProposalSettings,
    pub newEscrow: GuildProposalSettings,
    pub toggleEscrowLock: GuildProposalSettings,
    pub updateGuild: GuildProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildBaseConfig {
    pub proposalActionLimit: u64,
    pub proposalSettings: GuildProposalSettingsConfig,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildProposal {
    pub status: u8,
    pub cid: FixedBytes<36>,
    pub creator: Address,
    pub payer: Address,
    pub feeTokenPayer: Address,
    pub votingTs: u64,
    pub created: u64,
    pub feesPaid: u64,
    pub feeAsset: u64,
    pub feeTokensPaid: u64,
    pub actions: DynamicArray<(u8, Bytes)>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildConsensusRequirements {
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildVoteTotals {
    pub approvals: u64,
    pub rejections: u64,
    pub abstains: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildConsensusBallot {
    pub resolved: bool,
    pub approved: bool,
    pub votingEnd: u64,
    pub eligiblePower: u64,
    pub voteCount: u64,
    pub requirements: GuildConsensusRequirements,
    pub votes: GuildVoteTotals,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildConsensusResult {
    pub approved: bool,
    pub approvals: u64,
    pub rejections: u64,
    pub abstains: u64,
    pub eligiblePower: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildExecutionMetadata {
    pub proposalID: u64,
    pub index: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildPluginKey {
    pub plugin: u64,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildProposalCostInfo {
    pub total: u64,
    pub mbr: u64,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
    pub feeAsset: u64,
}

// Factory / shared structs
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: AppId,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildDeployment {
    pub guild: AppId,
    pub consensus: AppId,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildFees {
    pub createFee: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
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
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WalletPluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MethodRestriction {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AddAllowanceInfo {
    pub asset: u64,
    pub r#type: u8,
    pub amount: u64,
    pub max: u64,
    pub interval: u64,
    pub useRounds: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowReclaim {
    pub asset: u64,
    pub amount: u64,
    pub closeOut: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInstall {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub admin: bool,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub defaultToEscrow: bool,
}

// Internal proposal action payloads (decoded from opaque action data bytes)
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalUpgradeApp {
    pub app: u64,
    pub executionKey: FixedBytes<32>,
    pub groups: DynamicArray<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalAddPlugin {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub defaultToEscrow: bool,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
    pub allowances: DynamicArray<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalAddNamedPlugin {
    pub name: String,
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub defaultToEscrow: bool,
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
    pub allowances: DynamicArray<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalExecution {
    pub plugin: u64,
    pub escrow: String,
    pub executionKey: FixedBytes<32>,
    pub groups: DynamicArray<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalRemoveExecution {
    pub executionKey: FixedBytes<32>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalRemovePlugin {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalRemoveNamedPlugin {
    pub name: String,
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalAddAllowances {
    pub escrow: String,
    pub allowances: DynamicArray<AddAllowanceInfo>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalRemoveAllowances {
    pub escrow: String,
    pub assets: DynamicArray<u64>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalNewEscrow {
    pub escrow: String,
    pub address: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalToggleEscrowLock {
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalReclaim {
    pub escrow: String,
    pub reclaims: DynamicArray<EscrowReclaim>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalDeleteEscrow {
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSetSettings {
    pub actionType: u8,
    pub settings: GuildProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSetActionLimit {
    pub limit: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalNewWallet {
    pub nickname: String,
    pub salt: FixedBytes<32>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSetPluginSettings {
    pub plugin: u64,
    pub escrow: String,
    pub settings: GuildProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalConsensusActionSettings {
    pub code: u64,
    pub settings: GuildProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalChangeAdmin {
    pub admin: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSetFeeAsset {
    pub asset: u64,
}

// ============================================================================
// External ARC-4 selectors
// ============================================================================

pub const SEL_CONSENSUS_VALIDATE_SETTINGS: &[u8; 4] =
    selector!("validateSettings((uint64,uint64,uint64,uint64,uint64,uint64))void");
pub const SEL_CONSENSUS_BALLOT_MBR: &[u8; 4] = selector!("ballotMbr()uint64");
pub const SEL_CONSENSUS_GET_BALLOT: &[u8; 4] =
    selector!("getBallot(uint64)(bool,bool,uint64,uint64,uint64,(uint64,uint64,uint64),(uint64,uint64,uint64))");
pub const SEL_CONSENSUS_CLEANUP_BALLOT: &[u8; 4] = selector!("cleanupBallot(uint64,address[])uint64");
pub const SEL_CONSENSUS_VOTE_MBR: &[u8; 4] = selector!("voteMbr()uint64");
pub const SEL_CONSENSUS_CONFIGURATION_MBR: &[u8; 4] = selector!("configurationMbr(byte[])uint64");
pub const SEL_CONSENSUS_CONFIGURE: &[u8; 4] = selector!("configure(pay,byte[])void");
pub const SEL_CONSENSUS_PROPOSAL_POWER: &[u8; 4] =
    selector!("proposalPower(address,byte[],uint64)uint64");
pub const SEL_CONSENSUS_VALIDATE_ACTIVATION: &[u8; 4] = selector!("validateActivation()void");
pub const SEL_CONSENSUS_OPEN_PROPOSAL: &[u8; 4] =
    selector!("openProposal(pay,uint64,uint64,(uint64,uint64,uint64))void");
pub const SEL_CONSENSUS_VOTE: &[u8; 4] = selector!("vote(pay,address,uint64,uint8,byte[])void");
pub const SEL_CONSENSUS_HAS_VOTED: &[u8; 4] = selector!("hasVoted(uint64,address)bool");
pub const SEL_CONSENSUS_RESOLVE_PROPOSAL: &[u8; 4] =
    selector!("resolveProposal(uint64)(bool,uint64,uint64,uint64,uint64)");
pub const SEL_CONSENSUS_ACTION_MBR: &[u8; 4] = selector!("consensusActionMbr(byte[])uint64");
pub const SEL_CONSENSUS_APPLY_ACTION: &[u8; 4] =
    selector!("applyConsensusAction(pay,uint64,byte[])void");

pub const SEL_ACCOUNT_GET_ADMIN: &[u8; 4] = selector!("arc58_getAdmin()address");
pub const SEL_ACCOUNT_REKEY_TO: &[u8; 4] = selector!("arc58_rekeyTo(address,bool)void");
pub const SEL_ACCOUNT_ADD_NAMED_PLUGIN: &[u8; 4] =
    selector!("arc58_addNamedPlugin(string,uint64,address,string,bool,uint8,uint64,uint64,(byte[4],uint64)[],bool,bool,bool,bool,bool)void");
pub const SEL_ACCOUNT_ADD_PLUGIN: &[u8; 4] =
    selector!("arc58_addPlugin(uint64,address,string,bool,uint8,uint64,uint64,(byte[4],uint64)[],bool,bool,bool,bool,bool)void");
pub const SEL_ACCOUNT_ADD_ALLOWANCES: &[u8; 4] =
    selector!("arc58_addAllowances(string,(uint64,uint8,uint64,uint64,uint64,bool)[])void");
pub const SEL_ACCOUNT_GET_NAMED_PLUGIN_KEY: &[u8; 4] =
    selector!("arc58_getNamedPluginKey(string)(uint64,address,string)");
pub const SEL_ACCOUNT_REMOVE_NAMED_PLUGIN: &[u8; 4] =
    selector!("arc58_removeNamedPlugin(string)void");
pub const SEL_ACCOUNT_REMOVE_PLUGIN: &[u8; 4] =
    selector!("arc58_removePlugin(uint64,address,string)void");
pub const SEL_ACCOUNT_ADD_EXECUTION_KEY: &[u8; 4] =
    selector!("arc58_addExecutionKey(byte[32],byte[32][],uint64,uint64)void");
pub const SEL_ACCOUNT_REMOVE_EXECUTION_KEY: &[u8; 4] =
    selector!("arc58_removeExecutionKey(byte[32])void");
pub const SEL_ACCOUNT_REMOVE_ALLOWANCES: &[u8; 4] =
    selector!("arc58_removeAllowances(string,uint64[])void");
pub const SEL_ACCOUNT_NEW_ESCROW: &[u8; 4] = selector!("arc58_newEscrow(string,address)uint64");
pub const SEL_ACCOUNT_TOGGLE_ESCROW_LOCK: &[u8; 4] =
    selector!("arc58_toggleEscrowLock(string)(uint64,address,bool)");
pub const SEL_ACCOUNT_RECLAIM: &[u8; 4] =
    selector!("arc58_reclaim(string,(uint64,uint64,bool)[])void");
pub const SEL_ACCOUNT_DELETE_ESCROW: &[u8; 4] = selector!("arc58_deleteEscrow(string)void");
pub const SEL_ACCOUNT_CHANGE_ADMIN: &[u8; 4] = selector!("arc58_changeAdmin(address)void");

pub const SEL_ACCOUNT_FACTORY_NEW_ACCOUNT: &[u8; 4] =
    selector!("newAccount(pay,address,address,string,address,byte[32],string,bool,uint64,uint64[],(uint64,address,string,bool,uint8,uint64,uint64,(byte[4],uint64)[],bool,bool,bool,bool,bool)[])uint64");
pub const SEL_ACCOUNT_FACTORY_COST: &[u8; 4] = selector!("cost()uint64");
pub const SEL_ACCOUNT_FACTORY_UPDATE_WALLET: &[u8; 4] = selector!("updateWallet(uint64)void");

pub const SEL_CONSENSUS_FACTORY_COST: &[u8; 4] = selector!("cost(string)uint64");
pub const SEL_CONSENSUS_FACTORY_NEW_CONSENSUS: &[u8; 4] =
    selector!("newConsensus(pay,string,byte[])uint64");
pub const SEL_CONSENSUS_BIND_GUILD: &[u8; 4] = selector!("bindGuild(uint64)void");
pub const SEL_INIT_PROGRAM: &[u8; 4] = selector!("initProgram(pay,string,uint64)void");
pub const SEL_INIT_BOXED_CONTRACT: &[u8; 4] =
    selector!("initBoxedContract(string,uint64)void");
pub const SEL_LOAD_PROGRAM: &[u8; 4] = selector!("loadProgram(uint64,byte[])void");
pub const SEL_LOAD_BOXED_CONTRACT: &[u8; 4] =
    selector!("loadBoxedContract(uint64,byte[])void");
pub const SEL_UPDATE_GUILD: &[u8; 4] = selector!("update(string)void");
pub const SEL_CREATE_GUILD: &[u8; 4] = selector!(
    "create(string,address,uint64,uint64,(uint64,((uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64),(uint64,uint64,uint64,uint64,uint64,uint64))))void"
);

// ============================================================================
// Local SDK intrinsic stubs / helpers
// ============================================================================

#[puya_sdk::intrinsic("global_group_id")]
pub fn global_group_id() -> Bytes {
    unreachable!()
}

pub fn inner_pay(receiver: Address, amount: u64) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
    intrinsics::itxn_field_receiver(receiver);
    intrinsics::itxn_field_amount(amount);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

pub fn inner_asset_transfer(asset: AssetId, receiver: Address, amount: u64) {
    intrinsics::itxn_begin();
    intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
    intrinsics::itxn_field_xfer_asset(asset);
    intrinsics::itxn_field_asset_receiver(receiver);
    intrinsics::itxn_field_asset_amount(amount);
    intrinsics::itxn_field_fee(0);
    intrinsics::itxn_submit();
}

pub fn can_receive(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= puya_sdk::global::min_balance()
}

pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_str(PAYER_BOX_PREFIX).concat(intrinsics::sha256(record))
}

pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

pub fn release_payer(record: Bytes, owner: Address) -> Address {
    let key = payer_record_key(record);
    let (payer, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return owner;
    }
    let _ = intrinsics::box_del(key);
    Address::from_bytes(payer)
}


// ============================================================================
// Shared guild factory contract traits
// ============================================================================

/// `AkitaBaseContract` storage: shared by Akita contracts through a state trait.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<AppId>;
}

/// `AkitaBaseFeeGeneratorContract` storage: Akita base plus the configured fee escrow.
#[puya_sdk::contract]
pub trait FeeGeneratorState: AkitaBaseState {
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    fn akita_dao_escrow(&self) -> GlobalState<EscrowConfig>;
}

/// `GuildProgramRegistry` storage: shared by guild factory contracts.
#[puya_sdk::contract]
pub trait ProgramRegistryState {
    #[state(key_prefix = "p")]
    fn programs(&self) -> BoxMap<String, Bytes>;
}

/// Shared program-registry helpers and ABI methods.
#[puya_sdk::contract]
pub trait ProgramRegistryBase: ProgramRegistryState {
    fn validate_program_name(&self, name: String) {
        logged_assert!(
            !name.is_empty() && name.as_bytes().len() <= MAX_GUILD_PROGRAM_NAME_BYTES,
            "errGfty"
        );
    }

    fn require_program(&self, name: String) {
        self.validate_program_name(name);
        logged_assert!(self.programs().exists(name), "errCnst");
    }

    fn program_chunk(&self, name: String, offset: u64) -> Bytes {
        self.require_program(name);
        let len = self.programs().length(name);
        if offset >= len {
            return Bytes::empty();
        }
        let remaining = len - offset;
        let chunk_len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
            MAX_AVM_BYTE_ARRAY_LENGTH
        } else {
            remaining
        };
        self.programs().box_at(name).extract(offset, chunk_len)
    }

    fn pages_count(&self, approval_size: u64, clear_size: u64) -> u64 {
        (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE
    }

    fn initialize_program(&self, mbrPayment: PaymentTxn, programName: String, size: u64) {
        self.validate_program_name(programName);
        logged_assert!(
            size > 0 && size <= MAX_GUILD_APPROVAL_PROGRAM_SIZE,
            "errGfcf"
        );
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == self.program_funding(programName, size),
            "errGfpy"
        );

        let chunks: u64 = (size + PROGRAM_UPLOAD_CHUNK_SIZE - 1) / PROGRAM_UPLOAD_CHUNK_SIZE;
        logged_assert!(
            tx::group_index() + chunks < global::group_size(),
            "errIcor"
        );
        let mut i = 0u64;
        while i < chunks {
            let txn = Transaction::from_group_index(tx::group_index() + i + 1);
            let remaining: u64 = size - i * PROGRAM_UPLOAD_CHUNK_SIZE;
            let chunkSize: u64 = if remaining > PROGRAM_UPLOAD_CHUNK_SIZE {
                PROGRAM_UPLOAD_CHUNK_SIZE
            } else {
                remaining
            };
            logged_assert!(
                txn.type_enum() == TxnType::ApplicationCall as u64
                    && txn.application_id() == global::current_application_id()
                    && txn.on_completion() == OnCompletion::NoOp as u64
                    && txn.sender() == tx::sender()
                    && txn.num_app_args() == 3
                    && txn.app_args(0) == Bytes::from_slice(SEL_LOAD_PROGRAM)
                    && txn.app_args(1).as_u64() == i * PROGRAM_UPLOAD_CHUNK_SIZE
                    && txn.app_args(2).len() == chunkSize + 2,
                "errIcor"
            );
            i += 1;
        }
        if self.programs().exists(programName) {
            self.programs().box_at(programName).resize(size);
        } else {
            let _ = self.programs().box_at(programName).create_with_size(size);
        }
    }

    #[puya_sdk::method(name = "loadProgram")]
    fn load_program(&self, offset: u64, data: Bytes) {
        logged_assert!(
            offset % PROGRAM_UPLOAD_CHUNK_SIZE == 0,
            "errIcor"
        );
        let previousCalls: u64 = offset / PROGRAM_UPLOAD_CHUNK_SIZE + 1;
        logged_assert!(
            tx::group_index() >= previousCalls,
            "errIcor"
        );
        let txn = Transaction::from_group_index(tx::group_index() - previousCalls);
        logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.sender() == tx::sender()
                && txn.num_app_args() == 3
                && txn.app_args(0) == Bytes::from_slice(SEL_INIT_PROGRAM),
            "errIcor"
        );
        let name = arc4::decode::<String>(txn.app_args(1));
        self.require_program(name);
        logged_assert!(
            self.programs().length(name) == txn.app_args(2).as_u64(),
            "errGfcf"
        );
        self.programs().box_at(name).replace(offset, data);
    }

    #[puya_sdk::method(name = "programMbr", readonly)]
    fn program_mbr(&self, programName: String, size: u64) -> u64 {
        self.validate_program_name(programName);
        2_500 + 400 * (1 + programName.as_bytes().len() + size)
    }

    #[puya_sdk::method(name = "programFunding", readonly)]
    fn program_funding(&self, programName: String, size: u64) -> u64 {
        let requested = self.program_mbr(programName, size);
        if !self.programs().exists(programName) {
            return requested;
        }
        let current = self.program_mbr(programName, self.programs().length(programName));
        if requested > current {
            requested - current
        } else {
            0
        }
    }
}

/// `AkitaBaseFeeGeneratorContract` methods: fee escrow update shared with guild factory.
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState + AkitaBase {
    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }
}

/// `AkitaBaseContract` / `UpgradeableAkitaBaseContract` methods.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    fn get_akita_dao_wallet(&self) -> AppId {
        let (walletID, _) = intrinsics::app_global_get_ex_u64(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_WALLET),
        );
        AppId(walletID)
    }

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let (plugins, _) = intrinsics::app_global_get_ex_bytes(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_PLUGIN_APP_LIST),
        );
        let pluginList = arc4::decode::<PluginAppList>(plugins);
        logged_assert!(
            global::caller_application_id().0 == pluginList.update,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: AppId) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}
