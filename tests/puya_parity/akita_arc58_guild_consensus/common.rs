//! Shared constants, ARC-4 types, and base logic for the Akita ARC-58 guild consensus ports
//! (`arc58/guilds/consensus/{base.ts,fixed-signers,locked-token,subscriptions}` and
//! `arc58/guilds/{core,consensus/core}` constants/errors/types).

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiPayment};
use puya_sdk::gtxn::{PaymentTransaction, Transaction};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, BoxMap, Bytes, FixedBytes, GlobalState, OnCompletion,
    StorageKey, String, TxnType, global, intrinsics, ops, tx,
};

// ============================================================================
// Schema / limits / MBR
// ============================================================================

pub const GUILD_CONSENSUS_GLOBAL_BYTES: u64 = 8;
pub const GUILD_CONSENSUS_GLOBAL_UINTS: u64 = 12;

pub const MAX_GUILD_VOTING_DURATION: u64 = 31_536_000;
pub const MAX_GUILD_PROPOSAL_POWER: u64 = 1_000;
pub const ONE_HUNDRED_PERCENT: u64 = 100_000;
pub const ONE_DAY: u64 = 86_400;
pub const ONE_WEEK: u64 = 604_800;
pub const ONE_YEAR: u64 = 31_536_000;
pub const ONE_YEAR_IN_DAYS: u64 = 365;
pub const MAX_UINT64: u64 = u64::MAX;

pub const GUILD_VOTE_MBR: u64 = 22_500;
pub const GUILD_CONSENSUS_BALLOT_MBR: u64 = 35_300;

pub const FIXED_SIGNER_MEMBER_MBR: u64 = 25_300;
pub const FIXED_SIGNER_HISTORY_MBR: u64 = 25_300;
pub const FIXED_SIGNER_SNAPSHOT_MBR: u64 = 9_700;
pub const FIXED_SIGNER_WEIGHT_SLOT_MBR: u64 = 3_200;
pub const FIXED_SIGNER_WEIGHTS_BOX_MBR: u64 = 2_900;
pub const MAX_FIXED_SIGNER_MEMBERS: u64 = 256;

pub const SUBSCRIPTION_OFFERING_MBR: u64 = 12_500;
pub const SUBSCRIPTION_OFFERING_HISTORY_MBR: u64 = 15_700;
pub const SUBSCRIPTION_SNAPSHOT_MBR: u64 = 12_500;
pub const SUBSCRIPTION_WEIGHT_SLOT_MBR: u64 = 3_200;
pub const SUBSCRIPTION_WEIGHTS_BOX_MBR: u64 = 2_900;
pub const MAX_SUBSCRIPTION_OFFERINGS: u64 = 64;

pub const MAX_LOCKED_TOKEN_DECIMALS: u64 = 19;

pub const WEIGHT_MODE_EQUAL: u64 = 1;
pub const WEIGHT_MODE_ASSIGNED: u64 = 2;

pub const VOTE_APPROVE: u64 = 10;
pub const VOTE_REJECT: u64 = 20;
pub const VOTE_ABSTAIN: u64 = 30;

pub const FIXED_SIGNER_ACTION_ADD_MEMBERS: u64 = 1;
pub const FIXED_SIGNER_ACTION_REMOVE_MEMBER: u64 = 2;
pub const FIXED_SIGNER_ACTION_SET_MEMBER_WEIGHT: u64 = 3;
pub const FIXED_SIGNER_ACTION_SET_THRESHOLD: u64 = 4;
pub const FIXED_SIGNER_ACTION_SET_WEIGHT_MODE: u64 = 5;
pub const FIXED_SIGNER_ACTION_LOCK_MEMBERSHIP: u64 = 6;

pub const LOCKED_TOKEN_ACTION_SET_MINIMUM_APPROVALS: u64 = 1;

pub const SUBSCRIPTION_ACTION_ADD_OFFERINGS: u64 = 1;
pub const SUBSCRIPTION_ACTION_SET_OFFERING_WEIGHT: u64 = 2;
pub const SUBSCRIPTION_ACTION_REMOVE_OFFERING: u64 = 3;
pub const SUBSCRIPTION_ACTION_SET_MINIMUM_APPROVALS: u64 = 4;

pub const STAKING_TYPE_LOCK: u64 = 40;

// Factory constants (`utils/constants/index.ts`, `arc58/guilds/factory/constants.ts`).
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const FACTORY_GLOBAL_STATE_MAX_BYTES: u64 = 56;
pub const FACTORY_GLOBAL_STATE_MAX_UINTS: u64 = 8;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;
pub const MAX_GUILD_PROGRAM_NAME_BYTES: u64 = 63;
pub const PROGRAM_UPLOAD_CHUNK_SIZE: u64 = 2_000;
pub const MAX_GUILD_APPROVAL_PROGRAM_SIZE: u64 = 16_372;

// ============================================================================
// Global-state / box keys
// ============================================================================

pub const GS_KEY_GUILD: &[u8] = b"guild";
pub const GS_KEY_ACTIVE_BALLOTS: &[u8] = b"active_ballots";
pub const GS_KEY_ACTIVATED: &[u8] = b"activated";

pub const GS_KEY_THRESHOLD: &[u8] = b"signer_threshold";
pub const GS_KEY_MEMBER_COUNT: &[u8] = b"member_count";
pub const GS_KEY_ELIGIBLE_POWER: &[u8] = b"member_power";
pub const GS_KEY_MEMBERSHIP_LOCKED: &[u8] = b"members_locked";
pub const GS_KEY_WEIGHT_MODE: &[u8] = b"weight_mode";
pub const GS_KEY_MEMBERSHIP_EPOCH: &[u8] = b"membership_epoch";
pub const GS_KEY_MAXIMUM_MEMBER_WEIGHT: &[u8] = b"maximum_member_weight";

pub const GS_KEY_STAKING: &[u8] = b"staking_app";
pub const GS_KEY_VOTING_ASSET: &[u8] = b"voting_asset";
pub const GS_KEY_LOCK_MINIMUM_APPROVALS: &[u8] = b"lock_approvals";
pub const GS_KEY_VOTING_UNIT: &[u8] = b"voting_unit";

pub const GS_KEY_SUBSCRIPTIONS: &[u8] = b"subscriptions_app";
pub const GS_KEY_SUB_MINIMUM_APPROVALS: &[u8] = b"sub_approvals";
pub const GS_KEY_OFFERING_COUNT: &[u8] = b"offering_count";
pub const GS_KEY_OFFERING_EPOCH: &[u8] = b"offering_epoch";
pub const GS_KEY_MAXIMUM_WEIGHT: &[u8] = b"max_offering_weight";

pub const GS_KEY_GUILD_CONSENSUS: &[u8] = b"consensus";
pub const GS_KEY_GUILD_WALLET: &[u8] = b"wallet";

pub const GS_KEY_UPGRADE_APP_PS: &[u8] = b"upgrade_app_ps";
pub const GS_KEY_ADD_PLUGIN_PS: &[u8] = b"add_plugin_ps";
pub const GS_KEY_REMOVE_EXECUTION_PS: &[u8] = b"remove_execution_ps";
pub const GS_KEY_REMOVE_PLUGIN_PS: &[u8] = b"remove_plugin_ps";
pub const GS_KEY_ADD_ALLOWANCES_PS: &[u8] = b"add_allowances_ps";
pub const GS_KEY_REMOVE_ALLOWANCES_PS: &[u8] = b"remove_allowances_ps";
pub const GS_KEY_NEW_ESCROW_PS: &[u8] = b"new_escrow_ps";
pub const GS_KEY_TOGGLE_ESCROW_LOCK_PS: &[u8] = b"toggle_escrow_ps";
pub const GS_KEY_UPDATE_GUILD_PS: &[u8] = b"update_guild_ps";

pub const BOX_PREFIX_MEMBERS: &[u8] = b"m";
pub const BOX_PREFIX_BALLOTS: &[u8] = b"b";
pub const BOX_PREFIX_VOTES: &[u8] = b"v";
pub const BOX_PREFIX_MEMBER_HISTORY: &[u8] = b"h";
pub const BOX_PREFIX_MEMBER_SNAPSHOTS: &[u8] = b"s";
pub const BOX_KEY_MEMBER_WEIGHTS: &[u8] = b"w";

pub const BOX_PREFIX_OFFERINGS: &[u8] = b"o";
pub const BOX_PREFIX_OFFERING_HISTORY: &[u8] = b"h";
pub const BOX_PREFIX_SUBSCRIPTION_SNAPSHOTS: &[u8] = b"s";
pub const BOX_KEY_OFFERING_WEIGHTS: &[u8] = b"w";

// Factory
pub const FACTORY_GUILD_PROGRAM_KEY: &[u8] = b"guild";
pub const FACTORY_BOX_PREFIX_PROGRAMS: &[u8] = b"p";
pub const AKITA_DAO_WALLET_KEY: &[u8] = b"wallet";
pub const AKITA_DAO_PLUGIN_APP_LIST_KEY: &[u8] = b"pal";

// ============================================================================
// ARC-65 error codes
// ============================================================================

pub const ERR_GUILD_FACTORY_ONLY: &str = "errGfac";
pub const ERR_GUILD_INVALID_CONSENSUS_ACTION: &str = "errGcac";
pub const ERR_GUILD_INVALID_PAYMENT: &str = "errGpay";
pub const ERR_GUILD_INVALID_PROPOSAL: &str = "errGprp";
pub const ERR_GUILD_INVALID_PROPOSAL_STATE: &str = "errGpst";
pub const ERR_GUILD_INVALID_SETTINGS: &str = "errGset";
pub const ERR_GUILD_INVALID_VOTE: &str = "errGvot";
pub const ERR_GUILD_INVALID_WEIGHT: &str = "errGwgt";
pub const ERR_GUILD_NO_GOVERNANCE_POWER: &str = "errGpwr";
pub const ERR_GUILD_UNSAFE_SNAPSHOT: &str = "errGsnp";
pub const ERR_GUILD_VOTE_MISSING: &str = "errGvmg";
pub const ERR_GUILD_VOTING_OPEN: &str = "errGopn";
pub const ERR_GUILD_WALLET_ALREADY_SET: &str = "errGwst";
pub const ERR_GUILD_NOT_ACTIVE: &str = "errGact";
pub const ERR_GUILD_WALLET_REQUIRED: &str = "errGwlr";
pub const ERR_GUILD_INVALID_ACTION: &str = "errGacn";
pub const ERR_GUILD_INVALID_MEMBER: &str = "errGmem";
pub const ERR_GUILD_INVALID_THRESHOLD: &str = "errGthr";
pub const ERR_GUILD_MEMBER_EXISTS: &str = "errGmex";
pub const ERR_GUILD_MEMBER_MISSING: &str = "errGmmi";
pub const ERR_GUILD_TOO_MANY_MEMBERS: &str = "errGmlm";
pub const ERR_GUILD_MEMBERSHIP_LOCKED: &str = "errGmlk";
pub const ERR_GUILD_LOCKOUT: &str = "errGlko";
pub const ERR_GUILD_INVALID_TYPE: &str = "errGtyp";
pub const ERR_GUILD_INVALID_ASSET: &str = "errGast";
pub const ERR_GUILD_INVALID_STAKING: &str = "errGstk";
pub const ERR_GUILD_INVALID_SUBSCRIPTION: &str = "errGsub";
pub const ERR_GUILD_OFFERING_MISSING: &str = "errGomi";

pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";
pub const ERR_CONTRACT_NOT_SET: &str = "errCnst";
pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";

pub const ERR_GUILD_FACTORY_INVALID_CONFIG: &str = "errGfcf";
pub const ERR_GUILD_FACTORY_INVALID_PAYMENT: &str = "errGfpy";
pub const ERR_GUILD_FACTORY_PROGRAM_EXISTS: &str = "errGfex";
pub const ERR_GUILD_FACTORY_INVALID_TYPE: &str = "errGfty";

// ============================================================================
// ARC-4 types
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
pub struct GuildVoteKey {
    pub proposalID: u64,
    pub voter: Address,
}

#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GuildVote {
    pub r#type: arc4::UInt8,
    pub power: u64,
}

impl GuildVote {
    #[inline(always)]
    pub fn new(vote_type: arc4::UInt8, power: u64) -> Self {
        Self {
            r#type: vote_type,
            power,
        }
    }
}

impl puya_sdk::Arc4Codec for GuildVote {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 9;

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        puya_sdk::assert(bytes.len() == 9);
        Self {
            r#type: arc4::UInt8::arc4_decode(bytes.extract(0, 1)),
            power: u64::arc4_decode(bytes.extract(1, 8)),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self {
            r#type: arc4::UInt8::arc4_decode_unchecked(bytes.extract(0, 1)),
            power: bytes.extract_u64(1),
        }
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.r#type.arc4_encode().concat(self.power.arc4_encode())
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            r#type: arc4::UInt8::zero(),
            power: 0,
        }
    }
}

impl puya_sdk::Packable for GuildVote {
    const ENCODED_LEN: u64 = 9;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        <Self as Arc4Codec>::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode_unchecked(bytes)
    }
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

// --- Fixed signer types -----------------------------------------------------

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerMember {
    pub account: Address,
    pub weight: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerConsensusConfig {
    pub threshold: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerConsensusConfiguration {
    pub mode: arc4::UInt8,
    pub members: Array<FixedSignerMember>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerActionAddMembers {
    pub mode: arc4::UInt8,
    pub members: Array<FixedSignerMember>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerActionRemoveMember {
    pub member: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerActionSetMemberWeight {
    pub member: Address,
    pub weight: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerActionSetThreshold {
    pub threshold: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerActionSetWeightMode {
    pub mode: arc4::UInt8,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerMemberState {
    pub weight: u64,
    pub since: u64,
    pub slot: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerMemberHistoryKey {
    pub account: Address,
    pub since: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerMemberHistory {
    pub weight: u64,
    pub until: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedSignerMemberSnapshot {
    pub epoch: u64,
    pub mode: arc4::UInt8,
}

// --- Locked token / staking types -------------------------------------------

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeInfo {
    pub asset: u64,
    pub r#type: arc4::UInt8,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Stake {
    pub amount: u64,
    pub lastUpdate: u64,
    pub expiration: u64,
    pub weightedAge: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TotalsInfo {
    pub locked: u64,
    pub escrowed: u64,
    pub liveLockedStake: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SettingsCheck {
    pub value: u64,
    pub exists: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LockedTokenConsensusConfig {
    pub staking: u64,
    pub asset: u64,
    pub minimumApprovals: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ConsensusActionSetMinimumApprovals {
    pub minimumApprovals: u64,
}

// --- Subscription types -----------------------------------------------------

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionOffering {
    pub interval: u64,
    pub amount: u64,
    pub title: String,
    pub bannerImage: FixedBytes<36>,
    pub highlightMessage: arc4::UInt8,
    pub highlightColor: FixedBytes<3>,
    pub weight: u64,
}

pub type SubscriptionConsensusConfiguration = Array<SubscriptionOffering>;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionConsensusConfig {
    pub subscriptions: u64,
    pub minimumApprovals: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionActionSetOfferingWeight {
    pub serviceID: u64,
    pub weight: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionActionRemoveOffering {
    pub serviceID: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionOfferingState {
    pub weight: u64,
    pub since: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionOfferingHistoryKey {
    pub serviceID: u64,
    pub since: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionOfferingCheckpoint {
    pub weight: u64,
    pub until: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionBallotSnapshot {
    pub epoch: u64,
    pub openedAt: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionInfoWithExistence {
    pub exists: bool,
    pub recipient: Address,
    pub serviceID: u64,
    pub startDate: u64,
    pub amount: u64,
    pub interval: u64,
    pub asset: u64,
    pub gateID: u64,
    pub lastPayment: u64,
    pub streak: u64,
    pub escrowed: u64,
}

// ============================================================================
// Shared helpers
// ============================================================================

#[inline(always)]
pub fn payment_matches(
    payment: PaymentTransaction,
    sender: Address,
    receiver: Address,
    amount: u64,
) -> bool {
    payment.sender() == sender && payment.receiver() == receiver && payment.amount() == amount
}

#[inline(always)]
pub fn product_at_least(a: u64, b: u64, c: u64, d: u64) -> bool {
    let (ah, al) = ops::mulw(a, b);
    let (ch, cl) = ops::mulw(c, d);
    ah > ch || (ah == ch && al >= cl)
}

pub fn validate_settings_base(settings: GuildProposalSettings) {
    puya_sdk::logged_assert!(
        settings.duration > 0
            && settings.duration <= MAX_GUILD_VOTING_DURATION
            && settings.power <= MAX_GUILD_PROPOSAL_POWER
            && settings.participation <= ONE_HUNDRED_PERCENT
            && settings.approval <= ONE_HUNDRED_PERCENT
            && (settings.approval > 0 || settings.minimumApprovals > 0),
        "errGset"
    );
}

#[inline(always)]
pub fn consensus_action_code(data: Bytes) -> u64 {
    puya_sdk::logged_assert!(
        data.len() > 0,
        "errGcac"
    );
    data.get_byte(0) as u64
}

#[inline(always)]
pub fn consensus_action_payload(data: Bytes) -> Bytes {
    data.extract_from(1)
}

fn read_guild_setting(guild: AppId, key: &[u8]) -> GuildProposalSettings {
    let (encoded, exists) =
        intrinsics::app_global_get_ex_bytes(guild.0, Bytes::from_slice(key));
    puya_sdk::logged_assert!(exists, "errGset");
    GuildProposalSettings::arc4_decode(encoded)
}

pub fn read_guild_settings(guild: AppId) -> Array<GuildProposalSettings> {
    let mut settings = Array::<GuildProposalSettings>::new();
    settings.push(read_guild_setting(guild, GS_KEY_UPGRADE_APP_PS));
    settings.push(read_guild_setting(guild, GS_KEY_ADD_PLUGIN_PS));
    settings.push(read_guild_setting(guild, GS_KEY_REMOVE_EXECUTION_PS));
    settings.push(read_guild_setting(guild, GS_KEY_REMOVE_PLUGIN_PS));
    settings.push(read_guild_setting(guild, GS_KEY_ADD_ALLOWANCES_PS));
    settings.push(read_guild_setting(guild, GS_KEY_REMOVE_ALLOWANCES_PS));
    settings.push(read_guild_setting(guild, GS_KEY_NEW_ESCROW_PS));
    settings.push(read_guild_setting(guild, GS_KEY_TOGGLE_ESCROW_LOCK_PS));
    settings.push(read_guild_setting(guild, GS_KEY_UPDATE_GUILD_PS));
    settings
}

pub fn meets_requirements(
    ballot: GuildConsensusBallot,
    approvals: u64,
    rejections: u64,
    turnout: u64,
) -> bool {
    let decisive = approvals + rejections;
    approvals > 0
        && (ballot.requirements.participation == 0
            || product_at_least(
                turnout,
                ONE_HUNDRED_PERCENT,
                ballot.eligiblePower,
                ballot.requirements.participation,
            ))
        && (ballot.requirements.minimumApprovals == 0
            || approvals >= ballot.requirements.minimumApprovals)
        && (ballot.requirements.approval == 0
            || (decisive > 0
                && product_at_least(
                    approvals,
                    ONE_HUNDRED_PERCENT,
                    decisive,
                    ballot.requirements.approval,
                )))
}

pub fn decided_early(ballot: GuildConsensusBallot, approved: bool) -> bool {
    if ballot.eligiblePower == 0 {
        return false;
    }
    let approvals = ballot.votes.approvals;
    let rejections = ballot.votes.rejections;
    let abstains = ballot.votes.abstains;
    let turnout = approvals + rejections + abstains;
    let remaining = if ballot.eligiblePower > turnout {
        ballot.eligiblePower - turnout
    } else {
        0
    };
    if approved {
        return meets_requirements(ballot, approvals, rejections + remaining, turnout);
    }
    !meets_requirements(
        ballot,
        approvals + remaining,
        rejections,
        turnout + remaining,
    )
}

pub fn record_vote_impl<P: StorageKey, Q: StorageKey>(
    guild: AppId,
    ballots: BoxMap<u64, GuildConsensusBallot, P>,
    votes: BoxMap<GuildVoteKey, GuildVote, Q>,
    mbrPayment: PaymentTransaction,
    voter: Address,
    proposalID: u64,
    vote: arc4::UInt8,
    power: u64,
) {
    puya_sdk::logged_assert!(ballots.exists(proposalID), "errGprp");
    let mut ballot = ballots.get(proposalID);
    puya_sdk::logged_assert!(
        !ballot.resolved && global::latest_timestamp() <= ballot.votingEnd,
        "errGpst"
    );

    let key = GuildVoteKey { proposalID, voter };
    let changing = votes.exists(key);
    let required_amount = if changing { 0 } else { GUILD_VOTE_MBR };
    puya_sdk::logged_assert!(
        payment_matches(
            mbrPayment,
            guild.address(),
            global::current_application_address(),
            required_amount,
        ),
        "errGpay"
    );
    puya_sdk::logged_assert!(power > 0, "errGpwr");

    if changing {
        let previous = votes.get(key);
        let previous_type = previous.r#type.as_u64();
        if previous_type == VOTE_APPROVE {
            ballot.votes.approvals -= previous.power;
        } else if previous_type == VOTE_REJECT {
            ballot.votes.rejections -= previous.power;
        } else {
            ballot.votes.abstains -= previous.power;
        }
    }

    let turnout = ballot.votes.approvals + ballot.votes.rejections + ballot.votes.abstains;
    puya_sdk::logged_assert!(
        power <= MAX_UINT64 - turnout,
        "errGwgt"
    );

    let vote_code = vote.as_u64();
    if vote_code == VOTE_APPROVE {
        ballot.votes.approvals += power;
    } else if vote_code == VOTE_REJECT {
        ballot.votes.rejections += power;
    } else if vote_code == VOTE_ABSTAIN {
        ballot.votes.abstains += power;
    } else {
        puya_sdk::logged_err!("errGvot");
    }
    if !changing {
        ballot.voteCount += 1;
    }

    ballots.set(proposalID, ballot);
    votes.set(key, GuildVote::new(vote, power));
}

pub fn open_ballot_impl<P: StorageKey>(
    guild: AppId,
    ballots: BoxMap<u64, GuildConsensusBallot, P>,
    mbrPayment: PaymentTransaction,
    proposalID: u64,
    votingEnd: u64,
    requirements: GuildConsensusRequirements,
    eligiblePower: u64,
    ballotMbr: u64,
) {
    puya_sdk::logged_assert!(
        !ballots.exists(proposalID) && votingEnd > global::latest_timestamp(),
        "errGpst"
    );
    puya_sdk::logged_assert!(
        requirements.participation <= ONE_HUNDRED_PERCENT
            && requirements.approval <= ONE_HUNDRED_PERCENT,
        "errGset"
    );
    puya_sdk::logged_assert!(
        payment_matches(
            mbrPayment,
            guild.address(),
            global::current_application_address(),
            ballotMbr,
        ),
        "errGpay"
    );

    ballots.set(
        proposalID,
        GuildConsensusBallot {
            resolved: false,
            approved: false,
            votingEnd,
            eligiblePower,
            voteCount: 0,
            requirements,
            votes: GuildVoteTotals {
                approvals: 0,
                rejections: 0,
                abstains: 0,
            },
        },
    );
}

pub fn demonstrated_approvals_impl<P: StorageKey>(
    activated: bool,
    ballots: BoxMap<u64, GuildConsensusBallot, P>,
    proposalID: u64,
) -> u64 {
    if !activated {
        return MAX_UINT64;
    }
    puya_sdk::logged_assert!(ballots.exists(proposalID), "errGprp");
    let ballot = ballots.get(proposalID);
    puya_sdk::logged_assert!(
        ballot.resolved && ballot.approved,
        "errGpst"
    );
    ballot.votes.approvals
}

pub fn resolve_ballot_impl<P: StorageKey>(
    ballots: BoxMap<u64, GuildConsensusBallot, P>,
    proposalID: u64,
) -> GuildConsensusResult {
    puya_sdk::logged_assert!(ballots.exists(proposalID), "errGprp");
    let mut ballot = ballots.get(proposalID);
    puya_sdk::logged_assert!(!ballot.resolved, "errGpst");
    puya_sdk::logged_assert!(
        ballot.eligiblePower > 0 || ballot.requirements.participation == 0,
        "errGsnp"
    );

    let approvals = ballot.votes.approvals;
    let rejections = ballot.votes.rejections;
    let abstains = ballot.votes.abstains;
    let turnout = approvals + rejections + abstains;
    let approved = meets_requirements(ballot, approvals, rejections, turnout);
    ballot.approved = approved;
    if global::latest_timestamp() <= ballot.votingEnd {
        puya_sdk::logged_assert!(decided_early(ballot, approved), "errGopn");
    }
    ballot.resolved = true;
    ballots.set(proposalID, ballot);
    GuildConsensusResult {
        approved,
        approvals: ballot.votes.approvals,
        rejections: ballot.votes.rejections,
        abstains: ballot.votes.abstains,
        eligiblePower: ballot.eligiblePower,
    }
}

pub fn cleanup_ballot_impl<P: StorageKey, Q: StorageKey>(
    guild: AppId,
    ballots: BoxMap<u64, GuildConsensusBallot, P>,
    votes: BoxMap<GuildVoteKey, GuildVote, Q>,
    proposalID: u64,
    voters: Array<Address>,
) -> u64 {
    puya_sdk::logged_assert!(ballots.exists(proposalID), "errGprp");
    let mut ballot = ballots.get(proposalID);
    puya_sdk::logged_assert!(ballot.resolved, "errGpst");

    let mut reclaimed = 0u64;
    let count = voters.len();
    let mut i = 0u64;
    while i < count {
        let key = GuildVoteKey {
            proposalID,
            voter: voters.get(i),
        };
        puya_sdk::logged_assert!(votes.exists(key), "errGvmg");
        let _ = votes.delete(key);
        ballot.voteCount -= 1;
        reclaimed += GUILD_VOTE_MBR;
        i += 1;
    }

    if ballot.voteCount == 0 {
        let _ = ballots.delete(proposalID);
        reclaimed += GUILD_CONSENSUS_BALLOT_MBR;
    } else {
        ballots.set(proposalID, ballot);
    }

    if reclaimed > 0 {
        AbiPayment::new(guild.address(), reclaimed).submit();
    }
    ballot.voteCount
}


// ============================================================================
// Shared guild consensus contract traits
// ============================================================================

/// `GuildConsensusBase` storage: shared by the consensus policy contracts through a
/// `#[puya_sdk::contract]` state trait.
#[puya_sdk::contract]
pub trait GuildConsensusState {
    /// Guild permanently paired with this consensus application.
    fn guild(&self) -> GlobalState<AppId>;

    /// number of proposals with an open ballot.
    #[state(name = "activeBallots")]
    fn active_ballots(&self) -> GlobalState<u64>;

    /// whether the paired Guild has left draft.
    fn activated(&self) -> GlobalState<bool>;

    /// ballot state keyed by Guild proposal ID.
    #[state(key_prefix = "b")]
    fn ballots(&self) -> BoxMap<u64, GuildConsensusBallot>;

    /// individual vote receipts keyed by proposal ID and voter.
    #[state(key_prefix = "v")]
    fn votes(&self) -> BoxMap<GuildVoteKey, GuildVote>;

}

/// Shared consensus ABI methods and internal helpers; variant-specific methods stay explicit
/// on each contract (or override these defaults where needed).
#[puya_sdk::contract]
pub trait GuildConsensusBase: GuildConsensusState {
    fn initialize_consensus(&self) {
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0
                && global::caller_application_address() == global::creator_address(),
            "errGfac"
        );
    }

    fn require_guild(&self) {
        let (guild, has_guild) = self.guild().maybe();
        puya_sdk::logged_assert!(
            has_guild && global::caller_application_id() == guild,
            "errGprp"
        );
    }

    fn guild_settings(&self) -> Array<GuildProposalSettings> {
        read_guild_settings(self.guild().value())
    }

    fn demonstrated_approvals(&self, proposalID: u64) -> u64 {
        demonstrated_approvals_impl(self.activated().value(), self.ballots(), proposalID)
    }

    fn vote_with_power(
        &self,
        mbrPayment: PaymentTransaction,
        voter: Address,
        proposalID: u64,
        vote: arc4::UInt8,
        power: u64,
    ) {
        self.require_guild();
        record_vote_impl(
            self.guild().value(),
            self.ballots(),
            self.votes(),
            mbrPayment,
            voter,
            proposalID,
            vote,
            power,
        );
    }

    #[puya_sdk::method(name = "bindGuild")]
    fn bind_guild(&self, guild: AppId) {
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0
                && (global::caller_application_address() == global::creator_address()
                    || guild.creator() == global::caller_application_address()),
            "errGfac"
        );
        puya_sdk::logged_assert!(
            !self.guild().exists() && guild.0 > 0,
            "errGwst"
        );
        let (consensusID, exists) = intrinsics::app_global_get_ex_u64(
            guild.0,
            Bytes::from_slice(GS_KEY_GUILD_CONSENSUS),
        );
        puya_sdk::logged_assert!(
            exists && consensusID == global::current_application_id().0,
            "errGprp"
        );
        self.guild().set(guild);
    }

    #[puya_sdk::method(name = "cleanupBallot")]
    fn cleanup_ballot(&self, proposalID: u64, voters: Array<Address>) -> u64 {
        self.require_guild();
        cleanup_ballot_impl(
            self.guild().value(),
            self.ballots(),
            self.votes(),
            proposalID,
            voters,
        )
    }

    #[puya_sdk::method(name = "getBallot", readonly)]
    fn get_ballot(&self, proposalID: u64) -> GuildConsensusBallot {
        puya_sdk::logged_assert!(self.ballots().exists(proposalID), "errGprp");
        self.ballots().get(proposalID)
    }

    #[puya_sdk::method(name = "voteMbr", readonly)]
    fn vote_mbr(&self) -> u64 {
        GUILD_VOTE_MBR
    }

    #[puya_sdk::method(name = "hasVoted", readonly)]
    fn has_voted(&self, proposalID: u64, voter: Address) -> bool {
        self.votes().exists(GuildVoteKey { proposalID, voter })
    }

    #[puya_sdk::method(name = "ballotMbr", readonly)]
    fn ballot_mbr(&self) -> u64 {
        GUILD_CONSENSUS_BALLOT_MBR
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

// ============================================================================
// Shared factory contract traits (state getters + method defaults)
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INIT_PROGRAM() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaArc58GuildConsensusCommonAbiMarker as AkitaArc58GuildConsensusCommonAbi>::init_program)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LOAD_PROGRAM() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaArc58GuildConsensusCommonAbiMarker as AkitaArc58GuildConsensusCommonAbi>::load_program)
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
        puya_sdk::logged_assert!(
            !name.is_empty() && name.len() <= MAX_GUILD_PROGRAM_NAME_BYTES,
            "errGfty"
        );
    }

    fn require_program(&self, name: String) {
        self.validate_program_name(name);
        puya_sdk::logged_assert!(self.programs().exists(name), "errCnst");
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

    fn initialize_program(
        &self,
        mbrPayment: PaymentTransaction,
        programName: String,
        size: u64,
    ) {
        self.validate_program_name(programName);
        puya_sdk::logged_assert!(
            size > 0 && size <= MAX_GUILD_APPROVAL_PROGRAM_SIZE,
            "errGfcf"
        );
        puya_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == self.program_funding(programName, size),
            "errGfpy"
        );

        let chunks = (size + PROGRAM_UPLOAD_CHUNK_SIZE - 1) / PROGRAM_UPLOAD_CHUNK_SIZE;
        puya_sdk::logged_assert!(
            tx::group_index() + chunks < global::group_size(),
            "errIcor"
        );
        let mut i = 0u64;
        while i < chunks {
            let txn = Transaction::from_group_index(tx::group_index() + i + 1);
            let remaining = size - i * PROGRAM_UPLOAD_CHUNK_SIZE;
            let chunkSize = if remaining > PROGRAM_UPLOAD_CHUNK_SIZE {
                PROGRAM_UPLOAD_CHUNK_SIZE
            } else {
                remaining
            };
            puya_sdk::logged_assert!(
                txn.type_enum() == TxnType::ApplicationCall as u64
                    && txn.application_id() == global::current_application_id()
                    && txn.on_completion() == OnCompletion::NoOp as u64
                    && txn.sender() == tx::sender()
                    && txn.num_app_args() == 3
                    && txn.app_args(0) == SEL_LOAD_PROGRAM()
                    && intrinsics::btoi(txn.app_args(1)) == i * PROGRAM_UPLOAD_CHUNK_SIZE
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
        puya_sdk::logged_assert!(
            offset % PROGRAM_UPLOAD_CHUNK_SIZE == 0,
            "errIcor"
        );
        let previousCalls = offset / PROGRAM_UPLOAD_CHUNK_SIZE + 1;
        puya_sdk::logged_assert!(
            tx::group_index() >= previousCalls,
            "errIcor"
        );
        let txn = Transaction::from_group_index(tx::group_index() - previousCalls);
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.sender() == tx::sender()
                && txn.num_app_args() == 3
                && txn.app_args(0) == SEL_INIT_PROGRAM(),
            "errIcor"
        );
        let name = String::from_bytes_unchecked(txn.app_args(1).extract_from(2));
        self.require_program(name);
        puya_sdk::logged_assert!(
            self.programs().length(name) == intrinsics::btoi(txn.app_args(2)),
            "errGfcf"
        );
        self.programs().box_at(name).replace(offset, data);
    }

    #[puya_sdk::method(name = "programMbr", readonly)]
    fn program_mbr(&self, programName: String, size: u64) -> u64 {
        self.validate_program_name(programName);
        2_500 + 400 * (1 + programName.len() + size)
    }

    #[puya_sdk::method(name = "programFunding", readonly)]
    fn program_funding(&self, programName: String, size: u64) -> u64 {
        let requested = self.program_mbr(programName, size);
        if !self.programs().exists(programName) {
            return requested;
        }
        let current = self.program_mbr(programName, self.programs().length(programName));
        if requested > current { requested - current } else { 0 }
    }
}

/// `AkitaBaseContract` storage: shared by Akita contracts through a state trait.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<AppId>;
}

/// `AkitaBaseContract` / `UpgradeableAkitaBaseContract` methods.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    fn get_akita_dao_wallet(&self) -> AppId {
        let dao = self.akita_dao().value();
        let (wallet_id, _) = intrinsics::app_global_get_ex_u64(
            dao.0,
            Bytes::from_slice(AKITA_DAO_WALLET_KEY),
        );
        AppId(wallet_id)
    }

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let dao = self.akita_dao().value();
        let (plugins, _) = intrinsics::app_global_get_ex_bytes(
            dao.0,
            Bytes::from_slice(AKITA_DAO_PLUGIN_APP_LIST_KEY),
        );
        let update_plugin = plugins.extract_u64(16);
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: AppId) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaArc58GuildConsensusCommonAbi {
    #[puya_sdk::method(name = "initProgram")]
    fn init_program(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: u64);
    #[puya_sdk::method(name = "loadProgram")]
    fn load_program(&self, arg0: u64, arg1: puya_sdk::Bytes);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaArc58GuildConsensusCommonAbiMarker;
impl AkitaArc58GuildConsensusCommonAbi for AkitaArc58GuildConsensusCommonAbiMarker {}

