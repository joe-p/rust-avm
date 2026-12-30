//! Shared constants, ARC-4 types, events and helpers for the Akita social / HyperSwap /
//! InferenceNetwork ports.
#![allow(dead_code, non_snake_case, non_camel_case_types)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTxn, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Bytes, FixedBytes, GlobalState, String, arc4,
    assert, crypto, global, intrinsics, itxn, ops, tx,
};

// ============================================================================
// Global state keys / box prefixes
// ============================================================================

pub const GS_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GS_KEY_VERSION: &[u8] = b"version";
pub const GS_KEY_AKITA_ESCROW: &[u8] = b"akita_escrow";

pub const DAO_KEY_WALLET: &[u8] = b"wallet";
pub const DAO_KEY_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";
pub const DAO_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_AKITA_ASSETS: &[u8] = b"akita_assets";
pub const DAO_KEY_INFERENCE_FEES: &[u8] = b"inference_fees";

pub const SOCIAL_BOX_PREFIX_FOLLOWS: &[u8] = b"f";
pub const SOCIAL_BOX_PREFIX_BLOCKS: &[u8] = b"b";
pub const IMPACT_BOX_PREFIX_META: &[u8] = b"m";
pub const IMPACT_BOX_PREFIX_SUB_MODIFIER: &[u8] = b"s";
pub const MOD_BOX_PREFIX_MODERATORS: &[u8] = b"d";
pub const MOD_BOX_PREFIX_BANNED: &[u8] = b"n";
pub const MOD_BOX_PREFIX_ACTIONS: &[u8] = b"a";
pub const MOD_BOX_PREFIX_ACTIVITY: &[u8] = b"k";

pub const HYPER_BOX_PREFIX_OFFERS: &[u8] = b"o";
pub const HYPER_BOX_PREFIX_PARTICIPANTS: &[u8] = b"p";
pub const HYPER_BOX_PREFIX_HASHES: &[u8] = b"h";
pub const HYPER_BOX_PREFIX_OFFER_REFUNDS: &[u8] = b"f";
pub const HYPER_BOX_PREFIX_OFFER_REGISTRY: &[u8] = b"r";

pub const INF_BOX_PREFIX_PROVIDERS: &[u8] = b"p";
pub const INF_BOX_PREFIX_METADATA: &[u8] = b"m";
pub const INF_BOX_PREFIX_ATTESTATIONS: &[u8] = b"a";
pub const INF_BOX_PREFIX_TICKETS: &[u8] = b"t";
pub const INF_BOX_PREFIX_POOLS: &[u8] = b"o";
pub const INF_BOX_PREFIX_POOL_PROVIDERS: &[u8] = b"q";
pub const INF_BOX_PREFIX_USAGE: &[u8] = b"u";
pub const INF_BOX_PREFIX_ASSETS: &[u8] = b"x";

// ============================================================================
// Numeric constants
// ============================================================================

pub const BOX_COST_PER_BYTE: u64 = 400;
pub const PAYER_BOX_PREFIX: u8 = b'$';
pub const PAYER_RECORD_MBR: u64 = 28_500;

// Social MBRs / sizes
pub const FOLLOWS_MBR: u64 = 31_700;
pub const BLOCKS_MBR: u64 = 15_700;
pub const MIN_POSTS_MBR: u64 = 47_300;
pub const MIN_PAY_WALL_MBR: u64 = 9_300;
pub const VOTES_MBR: u64 = 19_300;
pub const VOTELIST_MBR: u64 = 19_300;
pub const REACTIONS_MBR: u64 = 22_100;
pub const REACTION_RECORD_MBR: u64 = 15_700;
pub const META_MBR: u64 = 45_300;
pub const MODERATORS_MBR: u64 = 18_900;
pub const BANNED_MBR: u64 = 18_900;
pub const ACTIONS_MBR: u64 = 29_700;
pub const REF_TYPES_BASE_MBR: u64 = 9_300;
pub const PAY_WALL_PAY_OPTION_SIZE: u64 = 17;

pub const MODERATOR_ACTIVITY_EPOCH: u64 = 604_800;
pub const MODERATION_EFFECT_NONE: u64 = 0;
pub const MODERATION_EFFECT_FORWARD: u64 = 1;
pub const MODERATION_EFFECT_REVERSAL: u64 = 2;

pub const IMPACT_META_MBR: u64 = 31_700;
pub const SUBSCRIPTION_STATE_MODIFIER_MBR: u64 = 9_300;
pub const TWO_YEARS: u64 = 63_072_000;
pub const THIRTY_DAYS: u64 = 2_592_000;
pub const ONE_YEAR: u64 = 31_536_000;
pub const ONE_MILLION_AKITA: u64 = 1_000_000_000_000;
pub const TWO_HUNDRED_THOUSAND_AKITA: u64 = 200_000_000_000;
pub const TEN_THOUSAND_AKITA: u64 = 10_000_000_000;

pub const AKITA_NFT_CREATOR: &str = "AKCTRDK4OWNWHTPH4XPKLNWNLZ333VE35SKQ4FGQKZ3JA4FIHCLTRG3PFI";
pub const AKITA_COLLECTIONS_PREFIX_AKC: &[u8] = b"AKC";
pub const AKITA_COLLECTIONS_PREFIX_AOG: &[u8] = b"AOG";
pub const NFD_GLOBAL_STATE_KEY_NAME: &[u8] = b"i.name";
pub const NFD_GLOBAL_STATE_KEY_PARENT_APP_ID: &[u8] = b"i.parentAppID";
pub const NFD_GLOBAL_STATE_KEY_VERSION: &[u8] = b"i.ver";
pub const NFD_GLOBAL_STATE_KEY_TIME_CHANGED: &[u8] = b"i.timeChanged";
pub const NFD_META_KEY_VERIFIED_ADDRESSES: &[u8] = b"v.caAlgo.0.as";
pub const NFD_META_KEY_VERIFIED_DOMAIN: &[u8] = b"v.domain";
pub const NFD_META_KEY_VERIFIED_TWITTER: &[u8] = b"v.twitter";
pub const NFD_META_KEY_VERIFIED_DISCORD: &[u8] = b"v.discord";
pub const NFD_META_KEY_VERIFIED_TELEGRAM: &[u8] = b"v.telegram";

// HyperSwap constants
pub const OFFERS_MBR: u64 = 48_100;
pub const OFFER_REFUNDS_MBR: u64 = 22_100;
pub const OFFER_REGISTRY_MBR: u64 = 9_300;
pub const PARTICIPANTS_MBR: u64 = 34_900;
pub const HASHES_MBR: u64 = 34_900;
pub const META_MERKLE_HYPER_SWAP_ROOT_MBR: u64 = 35_300;
pub const META_MERKLE_HYPER_SWAP_DATA_MBR: u64 = 0;
pub const MAX_OFFER_DURATION: u64 = 2_592_000;
pub const MERKLE_TREE_TYPE_TRADE: u64 = 3;

pub const STATE_OFFERED: u8 = 10;
pub const STATE_ESCROWING: u8 = 20;
pub const STATE_DISBURSING: u8 = 30;
pub const STATE_COMPLETED: u8 = 40;
pub const STATE_CANCELLED: u8 = 50;
pub const STATE_CANCEL_COMPLETED: u8 = 60;

// InferenceNetwork constants
pub const INFERENCE_FEE_DIVISOR: u64 = 10_000;
pub const INFERENCE_MAX_FEE_PERCENTAGE: u64 = 2_000;
pub const INFERENCE_MIN_SETTLE_WINDOW: u64 = 300;
pub const INFERENCE_MAX_SETTLE_WINDOW: u64 = 7 * 86_400;
pub const INFERENCE_MIN_UNBOND_DELAY: u64 = 14 * 86_400;
pub const INFERENCE_MAX_UNBOND_DELAY: u64 = 365 * 86_400;
pub const PROVIDER_PENDING: u64 = 0;
pub const PROVIDER_ACTIVE: u64 = 1;
pub const PROVIDER_PAUSED: u64 = 2;
pub const PROVIDER_UNBONDING: u64 = 3;
pub const PROVIDER_EXITED: u64 = 4;
pub const PROVIDER_FROZEN: u64 = 5;
pub const INFERENCE_PROVIDER_MBR: u64 = 57_300;
pub const INFERENCE_ATTESTATION_MBR: u64 = 31_700;
pub const INFERENCE_TICKET_MBR: u64 = 82_900;
pub const INFERENCE_POOL_MBR: u64 = 60_500;
pub const INFERENCE_USAGE_MBR: u64 = 28_500;
pub const INFERENCE_POOL_PROVIDER_MBR: u64 = 12_500;
pub const INFERENCE_ASSET_MBR: u64 = 12_500;
pub const INFERENCE_METADATA_BASE_MBR: u64 = 6_100;
pub const INFERENCE_METADATA_MAX_BYTES: u64 = 512;
pub const SUBSCRIPTION_GRACE_MAX: u64 = 86_400;

pub const CALLER_TYPE_GLOBAL: u64 = 1;

// ============================================================================
// Selectors for cross-contract calls
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_CAN_CALL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_can_call)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_VERIFY_AUTH_ADDRESS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_ESCROWS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_OPTIN_PLUGIN_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<OptinPluginAbiMarker as OptinPluginAbi>::opt_in)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_GET_META() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_meta)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_UPDATE_FOLLOWER_META() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::update_follower_meta)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_GET_POST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_post)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_SET_POST_MODERATION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::set_post_moderation)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_GET_SOCIAL_IMPACT_INPUTS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_social_impact_inputs)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MODERATION_IS_BANNED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ModerationAbiMarker as ModerationAbi>::is_banned)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUBSCRIPTIONS_GET_SUBSCRIPTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::get_subscription)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_NFD_READ_FIELD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<NfdAbiMarker as NfdAbi>::read_field)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_NFD_REGISTRY_IS_VALID_NFD_APP_ID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<NfdRegistryAbiMarker as NfdRegistryAbi>::is_valid_nfd_app_id)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_META_VERIFY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::verify)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_META_ADD_ROOT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::add_root)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_META_DELETE_ROOT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::delete_root)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_GET_APP_WEIGHTED_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_app_weighted_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_APP_STAKE_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::app_stake_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_COMMIT_APP_SOFT_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::commit_app_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_CHECKPOINT_APP_SOFT_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::checkpoint_app_soft_stake)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUBSCRIPTIONS_IS_SHUTDOWN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::is_shutdown)
}

// ============================================================================
// ARC-4 structs
// ============================================================================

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
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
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
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaAssets {
    pub akta: u64,
    pub bones: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceFees {
    pub chargePercentage: u64,
    pub providerBond: u64,
}

// ---- Social ----

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaSocialMBRData {
    pub follows: u64,
    pub blocks: u64,
    pub posts: u64,
    pub votes: u64,
    pub votelist: u64,
    pub reactions: u64,
    pub reactionlist: u64,
    pub meta: u64,
    pub moderators: u64,
    pub banned: u64,
    pub actions: u64,
    pub refTypes: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FollowsKey {
    pub user: FixedBytes<16>,
    pub follower: FixedBytes<16>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct BlockListKey {
    pub user: FixedBytes<16>,
    pub blocked: FixedBytes<16>,
}

pub type PayWallPayOption = (arc4::UInt8, u64, u64);

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ViewPayWallValue {
    pub userPayInfo: Array<PayWallPayOption>,
    pub agentPayInfo: Array<PayWallPayOption>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct tipMBRInfo {
    pub r#type: arc4::UInt8,
    pub arc58: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MetaValue {
    pub initialized: bool,
    pub wallet: u64,
    pub streak: u64,
    pub startDate: u64,
    pub lastActive: u64,
    pub followerIndex: u64,
    pub followerCount: u64,
    pub automated: bool,
    pub followGateID: u64,
    pub addressGateID: u64,
    pub defaultPayWallID: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PostValue {
    pub creator: Address,
    pub timestamp: u64,
    pub gateID: u64,
    pub usePayWall: bool,
    pub payWallID: u64,
    pub againstContentPolicy: bool,
    pub postType: arc4::UInt8,
    pub creatorFlags: u64,
    pub moderatorFlags: u64,
    pub r#ref: Bytes,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ImpactMetaValue {
    pub subscriptionIndex: u64,
    pub NFD: u64,
    pub nfdTimeChanged: u64,
    pub nfdImpact: u64,
    pub akitaNFT: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SocialImpactInputs {
    pub hasMeta: bool,
    pub streak: u64,
    pub startDate: u64,
    pub voteCount: u64,
    pub isNegative: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeCheck {
    pub valid: bool,
    pub balance: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Action {
    pub content: FixedBytes<36>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ModeratorActivity {
    pub epoch: u64,
    pub actions: u64,
    pub previousActions: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ModeratorActivityInfo {
    pub exists: bool,
    pub lastActive: u64,
    pub epoch: u64,
    pub actions: u64,
    pub previousActions: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectAED1FA93 {
    pub exists: bool,
    pub lastActive: u64,
}

// ---- HyperSwap ----

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct OfferValue {
    pub state: u8,
    pub root: FixedBytes<32>,
    pub leaves: u64,
    pub escrowed: u64,
    pub participantsRoot: FixedBytes<32>,
    pub participantsLeaves: u64,
    pub acceptances: u64,
    pub expiration: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ParticipantKey {
    pub id: u64,
    pub address: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HashKey {
    pub id: u64,
    pub hash: FixedBytes<32>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RefundValue {
    pub amount: u64,
    pub payor: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Object57CB3C34 {
    pub root: u64,
    pub data: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HyperSwapMBRData {
    pub offers: u64,
    pub participants: u64,
    pub hashes: u64,
    pub mm: Object57CB3C34,
}

// ---- InferenceNetwork ----

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceSettings {
    pub unbondDelay: u64,
    pub settleWindow: u64,
    pub openRegistration: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Provider {
    pub owner: Address,
    pub claimer: Address,
    pub payout: Address,
    pub bond: u64,
    pub bondAsset: u64,
    pub status: u64,
    pub unbondAt: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Attestation {
    pub kind: u64,
    pub measurement: FixedBytes<32>,
    pub encryptionKey: FixedBytes<32>,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub payer: Address,
    pub principal: Address,
    pub depositor: Address,
    pub wallet: u64,
    pub provider: u64,
    pub asset: u64,
    pub amount: u64,
    pub feePercentage: u64,
    pub expiresAt: u64,
    pub pool: u64,
    pub subscription: u64,
    pub lastPayment: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Pool {
    pub sponsor: Address,
    pub allocator: Address,
    pub merchant: Address,
    pub asset: u64,
    pub balance: u64,
    pub serviceID: u64,
    pub perPayment: u64,
    pub credit: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PoolProviderKey {
    pub pool: u64,
    pub provider: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UsageKey {
    pub pool: u64,
    pub subscriber: Address,
    pub subscription: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Usage {
    pub lastPayment: u64,
    pub used: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PaymentAsset {
    pub allowed: u64,
    pub fees: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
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

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowInfo {
    pub id: u64,
    pub address: Address,
    pub locked: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WeightedStake {
    pub amount: u64,
    pub weightedAge: u64,
}

// ============================================================================
// ARC-28 events (InferenceNetwork)
// ============================================================================

#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceProviderStatus {
    pub provider: u64,
    pub status: u64,
}

#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceSlashed {
    pub provider: u64,
    pub asset: u64,
    pub amount: u64,
    pub receiver: Address,
}

#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceProviderRegistered {
    pub provider: u64,
    pub owner: Address,
    pub status: u64,
    pub bond: u64,
}

#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceTicketOpened {
    pub ticket: FixedBytes<32>,
    pub payer: Address,
    pub principal: Address,
    pub wallet: u64,
    pub provider: u64,
    pub asset: u64,
    pub amount: u64,
    pub request: FixedBytes<32>,
    pub expiresAt: u64,
    pub pool: u64,
}

#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceTicketSettled {
    pub ticket: FixedBytes<32>,
    pub principal: Address,
    pub wallet: u64,
    pub provider: u64,
    pub cost: u64,
    pub paid: u64,
    pub fee: u64,
}

// ============================================================================
// Principal resolution
// ============================================================================

#[derive(Copy, Clone)]
pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub viaPlugin: bool,
}

pub type GateCtx = (Address, u64, Address);

pub fn app_address_of(app_id: u64) -> Address {
    Address::from_bytes_unchecked(crypto::sha512_256(
        Bytes::from_slice(b"appID").concat(Bytes::from_u64(app_id)),
    ))
}

pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

fn wallet_address_of(wallet: u64) -> Address {
    intrinsics::app_params_address(AppId(wallet)).0
}

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        auth_addr_of(wallet_address) == Address::zero()
    } else {
        auth_addr_of(controlled) == wallet_address
    }
}

pub fn resolve_principal(wallet_factory: u64, hint: u64) -> Principal {
    let sender = tx::sender();
    let caller_app = global::caller_application_id().0;
    let caller_addr = if caller_app == 0 {
        Address::zero()
    } else {
        global::caller_application_address()
    };

    if hint == 0 {
        return Principal {
            wallet: 0,
            principal: sender,
            origin: Address::zero(),
            spender: sender,
            referrer: Address::zero(),
            viaPlugin: false,
        };
    }

    if !is_genuine_wallet(hint, wallet_factory) {
        puya_sdk::logged_err!("errHnwl");
    }
    if caller_app == 0 {
        puya_sdk::logged_err!("errHtop");
    }

    let mut via_plugin = false;
    if caller_app != hint {
        let (spending, spending_exists) =
            intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(b"spending_address"));
        if !(spending_exists
            && spending.len() == 32
            && spending == sender.as_bytes()
            && sender != caller_addr)
        {
            puya_sdk::logged_err!("errHnbd");
        }
        via_plugin = true;
    }

    let (controlled_bytes, controlled_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(b"controlled_address"));
    if !(controlled_exists && controlled_bytes.len() == 32) {
        puya_sdk::logged_err!("errIwlt");
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);

    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(b"referrer"));
    let referrer = if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        Address::zero()
    };

    Principal {
        wallet: hint,
        principal: if live { controlled } else { sender },
        origin: if live { controlled } else { Address::zero() },
        spender: sender,
        referrer,
        viaPlugin: via_plugin,
    }
}

pub fn principal_of(akita_dao: u64, hint: u64) -> Principal {
    let wallet_factory = get_akita_app_list(akita_dao).wallet;
    resolve_principal(wallet_factory, hint)
}

pub fn owns_at_rest(wallet_factory: u64, wallet: u64, account: Address) -> bool {
    if !is_genuine_wallet(wallet, wallet_factory) {
        return false;
    }
    let wallet_address = wallet_address_of(wallet);
    if account == wallet_address {
        auth_addr_of(wallet_address) == Address::zero()
    } else {
        auth_addr_of(account) == wallet_address
    }
}

pub fn owns_at_rest_of(akita_dao: u64, wallet: u64, account: Address) -> bool {
    owns_at_rest(get_akita_app_list(akita_dao).wallet, wallet, account)
}

pub fn ctx_owns_of(akita_dao: u64, ctx: GateCtx, account: Address) -> bool {
    if account == ctx.0 || account == ctx.2 {
        return true;
    }
    ctx.1 != 0 && owns_at_rest(get_akita_app_list(akita_dao).wallet, ctx.1, account)
}

// ============================================================================
// DAO / global-state helpers
// ============================================================================

pub fn ts_app_global_bytes(app_id: u64, key: &[u8]) -> Bytes {
    intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(key)).0
}

pub fn ts_app_global_u64(app_id: u64, key: &[u8]) -> u64 {
    intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(key)).0
}

pub fn get_akita_app_list(akita_dao: u64) -> AkitaAppList {
    let bytes = ts_app_global_bytes(akita_dao, DAO_KEY_APP_LIST);
    arc4::decode_unchecked::<AkitaAppList>(bytes)
}

pub fn get_akita_social_app_list(akita_dao: u64) -> AkitaSocialAppList {
    let bytes = ts_app_global_bytes(akita_dao, DAO_KEY_SOCIAL_APP_LIST);
    arc4::decode_unchecked::<AkitaSocialAppList>(bytes)
}

pub fn get_plugin_app_list(akita_dao: u64) -> PluginAppList {
    let bytes = ts_app_global_bytes(akita_dao, DAO_KEY_PLUGIN_APP_LIST);
    arc4::decode_unchecked::<PluginAppList>(bytes)
}

pub fn get_other_app_list(akita_dao: u64) -> OtherAppList {
    let bytes = ts_app_global_bytes(akita_dao, DAO_KEY_OTHER_APP_LIST);
    arc4::decode_unchecked::<OtherAppList>(bytes)
}

pub fn get_akita_assets(akita_dao: u64) -> AkitaAssets {
    let bytes = ts_app_global_bytes(akita_dao, DAO_KEY_AKITA_ASSETS);
    arc4::decode_unchecked::<AkitaAssets>(bytes)
}

pub fn get_inference_fees(akita_dao: u64) -> InferenceFees {
    let (bytes, exists) =
        intrinsics::app_global_get_ex_bytes(akita_dao, Bytes::from_slice(DAO_KEY_INFERENCE_FEES));
    if exists {
        arc4::decode_unchecked::<InferenceFees>(bytes)
    } else {
        InferenceFees {
            chargePercentage: 0,
            providerBond: 0,
        }
    }
}

pub fn get_akita_dao_wallet_app(akita_dao: u64) -> AppId {
    AppId(ts_app_global_u64(akita_dao, DAO_KEY_WALLET))
}

pub fn get_akita_dao_wallet_address(akita_dao: u64) -> Address {
    get_akita_dao_wallet_app(akita_dao).address()
}

pub fn get_origin_account(wallet_id: AppId) -> Address {
    let (bytes, exists) = intrinsics::app_global_get_ex_bytes(
        wallet_id.0,
        Bytes::from_slice(b"controlled_address"),
    );
    puya_sdk::logged_assert!(exists && bytes.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(bytes)
}

// ============================================================================
// Payment / storage helpers
// ============================================================================

pub fn assert_plain_payment(txn: PaymentTxn) {
    puya_sdk::logged_assert!(
        txn.close_remainder_to() == Address::zero(),
        "errNcls"
    );
    puya_sdk::logged_assert!(txn.rekey_to() == Address::zero(), "errNrky");
}

pub fn assert_exact_payment(txn: PaymentTxn, receiver: Address, amount: u64) {
    assert_plain_payment(txn);
    puya_sdk::logged_assert!(txn.receiver() == receiver, "errIpmr");
    puya_sdk::logged_assert!(txn.amount() == amount, "errIpma");
}

pub fn assert_safe_asset_transfer(txn: AssetTransferTxn, sender: Address) {
    puya_sdk::logged_assert!(txn.sender() == sender, "errIpms");
    puya_sdk::logged_assert!(txn.asset_sender() == Address::zero(), "errNclw");
    puya_sdk::logged_assert!(txn.asset_close_to() == Address::zero(), "errNcls");
    puya_sdk::logged_assert!(txn.rekey_to() == Address::zero(), "errNrky");
}

pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(&[PAYER_BOX_PREFIX]).concat(crypto::sha256(record))
}

pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer_bytes, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    let _ = intrinsics::box_del(key);
    let total = amount + PAYER_RECORD_MBR;
    let payer = Address::from_bytes_unchecked(payer_bytes);
    let receiver = if can_receive_algo(payer, total) {
        payer
    } else {
        owner
    };
    (receiver, total)
}

// ============================================================================
// Gate / wallet helpers
// ============================================================================

pub fn gate_check(
    gate_txn: puya_sdk::gtxn::AppCallTxn,
    akita_dao: u64,
    caller: Address,
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(akita_dao).gate)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK()
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn gate_check_ctx(
    gate_txn: puya_sdk::gtxn::AppCallTxn,
    akita_dao: u64,
    ctx: GateCtx,
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(akita_dao).gate)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK_FOR()
        && gate_txn.app_args(1) == (ctx.0, ctx.1, ctx.2).arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn can_call_arc58_opt_in(akita_dao: u64, app_id: u64) -> bool {
    let optin = get_plugin_app_list(akita_dao).optin;
    AbiCall::new(AppId(app_id), SEL_ARC58_CAN_CALL())
        .args((
            optin,
            CALLER_TYPE_GLOBAL,
            Address::zero(),
            String::empty(),
            FixedBytes::<4>::from_bytes_unchecked(SEL_OPTIN_PLUGIN_OPT_IN()),
        ))
        .submit_ret::<bool>()
}

pub fn split_opt_in_count(escrow: Address, asset: AssetId) -> u64 {
    if escrow.is_opted_in_asset(asset) { 0 } else { 1 }
}

/// Internal inner-txn helper matching `itxnCompose` begin/next/submit calls.
pub fn push_itxn_arg<T: Arc4Codec>(v: T) {
    itxn::field_application_args(v.arc4_encode());
}

pub fn submit_app_call_with_args(
    app_id: u64,
    selector: puya_sdk::Bytes,
    first: bool,
    arg1: u64,
    arg2: u64,
    arg3: String,
    arg4: Array<u64>,
    arg5: Array<(u64, u64)>,
) {
    if first {
        itxn::begin();
    } else {
        itxn::next();
    }
    itxn::field_application_id(AppId(app_id));
    itxn::field_application_args(selector);
    push_itxn_arg(arg1);
    push_itxn_arg(arg2);
    push_itxn_arg(arg3);
    push_itxn_arg(arg4);
    push_itxn_arg(arg5);
    itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
    itxn::field_fee(0);
}

/// `op.divw(...op.mulw(a, b), c)`: fails if `c == 0` or quotient overflows u64.
pub fn divw(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, c);
    assert(q_hi == 0);
    q_lo
}

pub fn opt_in_chain_send(
    wallet_app: AppId,
    plugin: u64,
    escrow: String,
    assets: Array<u64>,
    amounts: Array<u64>,
    mbr_receiver: Address,
) {
    let optin_plugin = plugin;
    let origin = get_origin_account(wallet_app);

    // 1. arc58_rekeyToPlugin
    submit_app_call_with_args(
        wallet_app.0,
        SEL_ARC58_REKEY_TO_PLUGIN(),
        true,
        optin_plugin,
        CALLER_TYPE_GLOBAL,
        escrow,
        Array::<u64>::new(),
        Array::<(u64, u64)>::new(),
    );

    // 2. payment to origin for opt-in MBR, then OptInPlugin.optIn
    itxn::next();
    itxn::field_receiver(mbr_receiver);
    itxn::field_amount(global::asset_opt_in_min_balance() * assets.len());
    itxn::field_type_enum(puya_sdk::TxnType::Payment);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_application_id(AppId(optin_plugin));
    itxn::field_application_args(SEL_OPTIN_PLUGIN_OPT_IN());
    push_itxn_arg(wallet_app.0);
    push_itxn_arg(true);
    push_itxn_arg(assets);
    itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
    itxn::field_fee(0);

    let mut i = 0u64;
    while i < amounts.len() {
        let amount = amounts.get(i);
        if amount > 0 {
            itxn::next();
            itxn::field_xfer_asset(AssetId(assets.get(i)));
            itxn::field_asset_receiver(origin);
            itxn::field_asset_amount(amount);
            itxn::field_type_enum(puya_sdk::TxnType::AssetTransfer);
            itxn::field_fee(0);
        }
        i += 1;
    }

    // 3. arc58_verifyAuthAddress
    itxn::next();
    itxn::field_application_id(wallet_app);
    itxn::field_application_args(SEL_ARC58_VERIFY_AUTH_ADDRESS());
    itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
    itxn::field_fee(0);
    itxn::submit();
}

pub fn arc58_opt_in_and_send(
    akita_dao: u64,
    recipient_wallet: AppId,
    escrow: String,
    assets: Array<u64>,
    amounts: Array<u64>,
) {
    assert(assets.len() == amounts.len());
    let optin_plugin = get_plugin_app_list(akita_dao).optin;
    let origin = get_origin_account(recipient_wallet);

    // 1. arc58_rekeyToPlugin
    submit_app_call_with_args(
        recipient_wallet.0,
        SEL_ARC58_REKEY_TO_PLUGIN(),
        true,
        optin_plugin,
        CALLER_TYPE_GLOBAL,
        escrow,
        Array::<u64>::new(),
        Array::<(u64, u64)>::new(),
    );

    // 2. payment to origin for opt-in MBR, then OptInPlugin.optIn
    itxn::next();
    itxn::field_receiver(origin);
    itxn::field_amount(global::asset_opt_in_min_balance() * assets.len());
    itxn::field_type_enum(puya_sdk::TxnType::Payment);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_application_id(AppId(optin_plugin));
    itxn::field_application_args(SEL_OPTIN_PLUGIN_OPT_IN());
    push_itxn_arg(recipient_wallet.0);
    push_itxn_arg(true);
    push_itxn_arg(assets);
    itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
    itxn::field_fee(0);

    let mut i = 0u64;
    while i < amounts.len() {
        let amount = amounts.get(i);
        if amount > 0 {
            itxn::next();
            itxn::field_xfer_asset(AssetId(assets.get(i)));
            itxn::field_asset_receiver(origin);
            itxn::field_asset_amount(amount);
            itxn::field_type_enum(puya_sdk::TxnType::AssetTransfer);
            itxn::field_fee(0);
        }
        i += 1;
    }

    // 3. arc58_verifyAuthAddress
    itxn::next();
    itxn::field_application_id(recipient_wallet);
    itxn::field_application_args(SEL_ARC58_VERIFY_AUTH_ADDRESS());
    itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
    itxn::field_fee(0);
    itxn::submit();
}

// ============================================================================
// Subscription helper
// ============================================================================

pub fn subscription_paid_up(start_date: u64, interval: u64, last_payment: u64) -> bool {
    let now = global::latest_timestamp();
    if interval == 0 || start_date > now {
        return false;
    }
    let current_window_start = now - ((now - start_date) % interval);
    if last_payment >= current_window_start {
        return true;
    }
    let previous_window_start = if current_window_start >= interval {
        current_window_start - interval
    } else {
        0
    };
    let quarter = interval / 4;
    let grace = if quarter < SUBSCRIPTION_GRACE_MAX {
        quarter
    } else {
        SUBSCRIPTION_GRACE_MAX
    };
    last_payment >= previous_window_start && now < current_window_start + grace
}


// ============================================================================
// Shared Akita base contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`) shared by the
/// contracts in this group.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// `FeeGeneratorContract` storage: the Akita base state plus the configured DAO escrow.
#[puya_sdk::contract]
pub trait FeeGeneratorState: AkitaBaseState {
    /// the named DAO escrow this contract routes fees to (name + app)
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    fn akita_dao_escrow(&self) -> GlobalState<EscrowConfig>;
}

/// `AkitaBaseContract` methods; default bodies reach the shared `AkitaBaseState` getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(dao),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).update;
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn opUp(&self) {}
}

/// `FeeGeneratorContract` methods; default bodies reach the shared `FeeGeneratorState` getters.
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(dao),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).update;
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn opUp(&self) {}
}

/// `HyperSwap` shared storage-cost query (appended after the Akita base methods).
#[puya_sdk::contract]
pub trait HyperSwapMbr {
    #[puya_sdk::method(readonly)]
    fn mbr(&self) -> HyperSwapMBRData {
        HyperSwapMBRData {
            offers: OFFERS_MBR + OFFER_REFUNDS_MBR + OFFER_REGISTRY_MBR,
            participants: PARTICIPANTS_MBR,
            hashes: HASHES_MBR,
            mm: Object57CB3C34 {
                root: META_MERKLE_HYPER_SWAP_ROOT_MBR,
                data: META_MERKLE_HYPER_SWAP_DATA_MBR,
            },
        }
    }
}

/// `AkitaSocialGraph` helpers appended after the Akita base methods.
#[puya_sdk::contract]
pub trait SocialGraphMbr {
    #[puya_sdk::method]
    fn mbr(&self, r#ref: Bytes, refTypeName: String, refTypeSchema: Bytes) -> AkitaSocialMBRData {
        AkitaSocialMBRData {
            follows: FOLLOWS_MBR,
            blocks: BLOCKS_MBR,
            posts: MIN_POSTS_MBR + (BOX_COST_PER_BYTE * r#ref.len()),
            votes: VOTES_MBR,
            votelist: VOTELIST_MBR,
            reactions: REACTIONS_MBR,
            reactionlist: REACTION_RECORD_MBR,
            meta: META_MBR,
            moderators: MODERATORS_MBR,
            banned: BANNED_MBR,
            actions: ACTIONS_MBR,
            refTypes: REF_TYPES_BASE_MBR
                + (BOX_COST_PER_BYTE * (refTypeName.as_bytes().len() + refTypeSchema.len())),
        }
    }

    #[puya_sdk::method]
    fn payWallMbr(&self, paywall: ViewPayWallValue) -> u64 {
        MIN_PAY_WALL_MBR
            + (BOX_COST_PER_BYTE
                * (PAY_WALL_PAY_OPTION_SIZE
                    * (paywall.agentPayInfo.len() + paywall.userPayInfo.len())))
    }

    #[puya_sdk::method]
    fn checkTipMbrRequirements(
        &self,
        akitaDAO: u64,
        creator: Address,
        wallet: u64,
    ) -> tipMBRInfo {
        let akta = get_akita_assets(akitaDAO).akta;
        if wallet != 0 && !creator.is_opted_in_asset(AssetId(akta)) {
            if can_call_arc58_opt_in(akitaDAO, wallet) {
                return tipMBRInfo {
                    r#type: arc4::UInt8::from_u64(20),
                    arc58: global::asset_opt_in_min_balance(),
                };
            }
        }
        tipMBRInfo {
            r#type: arc4::UInt8::from_u64(10),
            arc58: 0,
        }
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_canCall")]
    fn arc58_can_call(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Address, arg3: puya_sdk::String, arg4: puya_sdk::FixedBytes<4>) -> bool;
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    fn arc58_verify_auth_address(&self);
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "mustCheck")]
    fn must_check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait MetaAbi {
    #[puya_sdk::method(name = "verify")]
    fn verify(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64) -> bool;
    #[puya_sdk::method(name = "addRoot")]
    fn add_root(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: u64);
    #[puya_sdk::method(name = "deleteRoot")]
    fn delete_root(&self, arg0: puya_sdk::String);
}

#[allow(dead_code, non_camel_case_types)]
struct MetaAbiMarker;
impl MetaAbi for MetaAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ModerationAbi {
    #[puya_sdk::method(name = "isBanned")]
    fn is_banned(&self, arg0: puya_sdk::Address) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct ModerationAbiMarker;
impl ModerationAbi for ModerationAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait NfdAbi {
    #[puya_sdk::method(name = "readField")]
    fn read_field(&self, arg0: puya_sdk::Bytes) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct NfdAbiMarker;
impl NfdAbi for NfdAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait NfdRegistryAbi {
    #[puya_sdk::method(name = "isValidNfdAppId")]
    fn is_valid_nfd_app_id(&self, arg0: puya_sdk::String, arg1: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct NfdRegistryAbiMarker;
impl NfdRegistryAbi for NfdRegistryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait OptinPluginAbi {
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct OptinPluginAbiMarker;
impl OptinPluginAbi for OptinPluginAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SocialAbi {
    #[puya_sdk::method(name = "getMeta")]
    fn get_meta(&self, arg0: puya_sdk::Address) -> (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64);
    #[puya_sdk::method(name = "updateFollowerMeta")]
    fn update_follower_meta(&self, arg0: puya_sdk::Address, arg1: u64, arg2: u64);
    #[puya_sdk::method(name = "getPost")]
    fn get_post(&self, arg0: puya_sdk::FixedBytes<32>) -> (puya_sdk::Address, u64, u64, bool, u64, bool, u8, u64, u64, puya_sdk::Bytes);
    #[puya_sdk::method(name = "setPostModeration")]
    fn set_post_moderation(&self, arg0: puya_sdk::FixedBytes<32>, arg1: bool, arg2: u64);
    #[puya_sdk::method(name = "getSocialImpactInputs")]
    fn get_social_impact_inputs(&self, arg0: puya_sdk::Address) -> (bool, u64, u64, u64, bool);
}

#[allow(dead_code, non_camel_case_types)]
struct SocialAbiMarker;
impl SocialAbi for SocialAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingAbi {
    #[puya_sdk::method(name = "getAppWeightedStake")]
    fn get_app_weighted_stake(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64, arg3: bool) -> (u64, u64);
    #[puya_sdk::method(name = "appStakeCost")]
    fn app_stake_cost(&self, arg0: puya_sdk::Address, arg1: u64) -> u64;
    #[puya_sdk::method(name = "commitAppSoftStake")]
    fn commit_app_soft_stake(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address, arg2: u64, arg3: u64, arg4: bool);
    #[puya_sdk::method(name = "checkpointAppSoftStake")]
    fn checkpoint_app_soft_stake(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64) -> (bool, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SubscriptionsAbi {
    #[puya_sdk::method(name = "getSubscription")]
    fn get_subscription(&self, arg0: (puya_sdk::Address, u64)) -> (bool, puya_sdk::Address, u64, u64, u64, u64, u64, u64, u64, u64, u64);
    #[puya_sdk::method(name = "isShutdown")]
    fn is_shutdown(&self, arg0: puya_sdk::Address, arg1: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct SubscriptionsAbiMarker;
impl SubscriptionsAbi for SubscriptionsAbiMarker {}

