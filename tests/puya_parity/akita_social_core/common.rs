//! Shared constants, ARC-4 structs, and helpers for the `AkitaSocial` parity port.
//!
//! Ported from `tests/references/akita-sc/projects/akita-sc/smart_contracts/social/{constants,types,errors}.ts`,
//! `utils/functions.ts`, `utils/principal.ts`, `utils/base-contracts/{base,upgradeable}.ts`,
//! and `arc58/dao/{types,constants}.ts`.

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AssetTransferTxn, ApplicationCallTransaction, PaymentTxn};
use puya_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState, String, TxnType,
    arc4_struct, assert, global, intrinsics, ops, selector, tx,
};

// ============================================================================
// Global state keys / box prefixes
// ============================================================================

pub const AKITA_DAO_KEY_VERSION: &[u8] = b"version";
pub const AKITA_DAO_KEY_DAO: &[u8] = b"akita_dao";
pub const AKITA_DAO_KEY_ESCROW: &[u8] = b"akita_escrow";
pub const AKITA_SOCIAL_KEY_PAYWALL_ID: &[u8] = b"paywall_id";
pub const AKITA_SOCIAL_KEY_REF_TYPE_COUNTER: &[u8] = b"ref_type_counter";
pub const AKITA_SOCIAL_KEY_LEGACY_CUTOFF: &[u8] = b"legacy_list_cutoff";

pub const BOX_PREFIX_POSTS: &[u8] = b"p";
pub const BOX_PREFIX_PAYWALL: &[u8] = b"w";
pub const BOX_PREFIX_VOTES: &[u8] = b"v";
pub const BOX_PREFIX_VOTELIST: &[u8] = b"o";
pub const BOX_PREFIX_VOTE_RECORDS: &[u8] = b"x";
pub const BOX_PREFIX_REACTIONS: &[u8] = b"r";
pub const BOX_PREFIX_REACTIONLIST: &[u8] = b"e";
pub const BOX_PREFIX_REACTION_RECORDS: &[u8] = b"y";
pub const BOX_PREFIX_META: &[u8] = b"m";
pub const BOX_PREFIX_REF_TYPES: &[u8] = b"t";

// DAO global keys
pub const DAO_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";
pub const DAO_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_WALLET_FEES: &[u8] = b"wallet_fees";
pub const DAO_KEY_SOCIAL_FEES: &[u8] = b"social_fees";
pub const DAO_KEY_AKITA_ASSETS: &[u8] = b"akita_assets";
pub const DAO_KEY_WALLET: &[u8] = b"wallet";

// ARC-58 wallet global keys
pub const PRINCIPAL_KEY_CONTROLLED: &[u8] = b"controlled_address";
pub const PRINCIPAL_KEY_SPENDING: &[u8] = b"spending_address";
pub const PRINCIPAL_KEY_REFERRER: &[u8] = b"referrer";

// ============================================================================
// Constants
// ============================================================================

pub const BOX_COST_PER_BYTE: u64 = 400;
pub const PAYER_RECORD_MBR: u64 = 28_500;

pub const FOLLOWS_MBR: u64 = 31_700;
pub const BLOCKS_MBR: u64 = 15_700;
pub const MIN_POSTS_MBR: u64 = 47_300;
pub const LEGACY_MIN_POSTS_MBR: u64 = 46_500;
pub const MIN_PAY_WALL_MBR: u64 = 9_300;
pub const VOTES_MBR: u64 = 19_300;
pub const VOTELIST_MBR: u64 = 19_300;
pub const REACTIONS_MBR: u64 = 22_100;
pub const REACTIONLIST_MBR: u64 = 18_900;
pub const REACTION_RECORD_MBR: u64 = 15_700;
pub const META_MBR: u64 = 45_300;
pub const MODERATORS_MBR: u64 = 18_900;
pub const BANNED_MBR: u64 = 18_900;
pub const ACTIONS_MBR: u64 = 29_700;
pub const REF_TYPES_BASE_MBR: u64 = 9_300;
pub const IMPACT_META_MBR: u64 = 31_700;
pub const SUBSCRIPTION_STATE_MODIFIER_MBR: u64 = 9_300;
pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;

pub const ONE_DAY: u64 = 86_400;
pub const THIRTY_DAYS: u64 = 2_592_000;
pub const MAX_TIMESTAMP_DRIFT: u64 = 60;

pub const AMENDMENT_MBR: u64 = 13_200;
pub const EDIT_BACK_REF_MBR: u64 = 13_200;
pub const REPLY_PARENT_REF_MBR: u64 = 12_800;

pub const REF_TYPE_POST: u64 = 1;
pub const REF_TYPE_ASSET: u64 = 2;
pub const REF_TYPE_ADDRESS: u64 = 3;
pub const REF_TYPE_APP: u64 = 4;
pub const BUILT_IN_REF_TYPE_COUNT: u64 = 4;

pub const POST_TYPE_POST: u8 = 0;
pub const POST_TYPE_REPLY: u8 = 1;
pub const POST_TYPE_EDIT_POST: u8 = 2;
pub const POST_TYPE_EDIT_REPLY: u8 = 3;

pub const TIP_SEND_TYPE_DIRECT: u8 = 10;
pub const TIP_SEND_TYPE_ARC58: u8 = 20;
pub const TIP_ACTION_POST: u8 = 10;
pub const TIP_ACTION_REACT: u8 = 20;

pub const PAY_WALL_PAY_OPTION_SIZE: u64 = 17;

pub const IMPACT_DIVISOR: u64 = 1_000;
pub const DIVISOR: u64 = 100_000;

pub const CALLER_TYPE_GLOBAL: u64 = 1;

pub const MAINNET_GENESIS_HASH: [u8; 32] = [
    0xc0, 0x61, 0xc4, 0xd8, 0xfc, 0x1d, 0xbd, 0xde, 0xd2, 0xd7, 0x60, 0x4b, 0xe4, 0x56, 0x8e, 0x3f,
    0x6d, 0x04, 0x19, 0x87, 0xac, 0x37, 0xbd, 0xe4, 0xb6, 0x20, 0xb5, 0xab, 0x39, 0x24, 0x8a, 0xdf,
];
pub const LEGACY_SOCIAL_PLUGIN_DECEMBER: u64 = 3_368_400_007;
pub const LEGACY_SOCIAL_PLUGIN_MAY: u64 = 3_569_562_087;
pub const LEGACY_SOCIAL_PLUGIN_V002: u64 = 3_633_295_088;
pub const LEGACY_SOCIAL_PLUGIN_V003: u64 = 3_643_581_007;

// ============================================================================
// Inner-call selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_FACTORY_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowFactoryAbiMarker as EscrowFactoryAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GRAPH_IS_BLOCKED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GraphAbiMarker as GraphAbi>::is_blocked)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_IMPACT_GET_USER_IMPACT_WITH_INPUTS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ImpactAbiMarker as ImpactAbi>::get_user_impact_with_inputs)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_IMPACT_CACHE_META() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ImpactAbiMarker as ImpactAbi>::cache_meta)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MODERATION_IS_BANNED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ModerationAbiMarker as ModerationAbi>::is_banned)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_INSTANT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_INSTANT_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_asa_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::opt_in)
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
pub fn SEL_OPTIN_PLUGIN_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<OptinPluginAbiMarker as OptinPluginAbi>::opt_in)
}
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

// ============================================================================
// ARC-4 structs / ABI aliases
// ============================================================================

pub type Bytes32 = FixedBytes<32>;
pub type Bytes16 = FixedBytes<16>;
pub type Empty = FixedBytes<0>;
pub type CID = FixedBytes<36>;
pub type PayWallPayOption = (u8, u64, u64);
pub type UserAllocation = (Address, u64);
pub type GateCtx = (Address, u64, Address);

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
}

#[arc4_struct]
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

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VotesValue {
    pub voteCount: u64,
    pub isNegative: bool,
}

/// Reference `VoteListKey` struct (`user`, `ref`).
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VoteListKey {
    pub user: Bytes16,
    pub r#ref: Bytes16,
}

impl arc4::Arc4Codec for VoteListKey {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 32;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.user.as_bytes().concat(self.r#ref.as_bytes())
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        puya_sdk::assert(bytes.len() == 32);
        Self {
            user: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(16, 16)),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self {
            user: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(16, 16)),
        }
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            user: FixedBytes::zero(),
            r#ref: FixedBytes::zero(),
        }
    }
}

impl puya_sdk::Packable for VoteListKey {
    const ENCODED_LEN: u64 = 32;
    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        arc4::Arc4Codec::arc4_encode(self)
    }
    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode(bytes)
    }
    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode_unchecked(bytes)
    }
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VoteListValue {
    pub impact: u64,
    pub isUp: bool,
}

/// Reference `ReactionsKey` struct (`ref`, `NFT`).
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ReactionsKey {
    pub r#ref: Bytes32,
    pub NFT: u64,
}

impl arc4::Arc4Codec for ReactionsKey {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 40;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.r#ref.as_bytes().concat(Bytes::from_u64(self.NFT))
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        puya_sdk::assert(bytes.len() == 40);
        Self {
            r#ref: FixedBytes::<32>::from_bytes_unchecked(bytes.extract(0, 32)),
            NFT: bytes.extract_u64(32),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self {
            r#ref: FixedBytes::<32>::from_bytes_unchecked(bytes.extract(0, 32)),
            NFT: bytes.extract_u64(32),
        }
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            r#ref: FixedBytes::zero(),
            NFT: 0,
        }
    }
}

impl puya_sdk::Packable for ReactionsKey {
    const ENCODED_LEN: u64 = 40;
    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        arc4::Arc4Codec::arc4_encode(self)
    }
    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode(bytes)
    }
    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode_unchecked(bytes)
    }
}

/// Reference `ReactionListKey` struct (`user`, `ref`, `NFT`).
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ReactionListKey {
    pub user: Bytes16,
    pub r#ref: Bytes16,
    pub NFT: u64,
}

impl arc4::Arc4Codec for ReactionListKey {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 40;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.user
            .as_bytes()
            .concat(self.r#ref.as_bytes())
            .concat(Bytes::from_u64(self.NFT))
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        puya_sdk::assert(bytes.len() == 40);
        Self {
            user: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(16, 16)),
            NFT: bytes.extract_u64(32),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self {
            user: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(bytes.extract(16, 16)),
            NFT: bytes.extract_u64(32),
        }
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            user: FixedBytes::zero(),
            r#ref: FixedBytes::zero(),
            NFT: 0,
        }
    }
}

impl puya_sdk::Packable for ReactionListKey {
    const ENCODED_LEN: u64 = 40;
    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        arc4::Arc4Codec::arc4_encode(self)
    }
    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode(bytes)
    }
    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode_unchecked(bytes)
    }
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RefTypeValue {
    pub name: String,
    pub schema: Bytes,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ViewPayWallValue {
    pub userPayInfo: DynamicArray<PayWallPayOption>,
    pub agentPayInfo: DynamicArray<PayWallPayOption>,
}

#[arc4_struct]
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

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SocialImpactInputs {
    pub hasMeta: bool,
    pub streak: u64,
    pub startDate: u64,
    pub voteCount: u64,
    pub isNegative: bool,
}

/// Reference `tipMBRInfo` struct. Has a field named `type`, so its codec is implemented manually.
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct tipMBRInfo {
    pub r#type: u8,
    pub arc58: u64,
}

impl arc4::Arc4Codec for tipMBRInfo {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 9;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        Bytes::from_slice(&[self.r#type]).concat(Bytes::from_u64(self.arc58))
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        puya_sdk::assert(bytes.len() == 9);
        Self {
            r#type: bytes.get_byte(0),
            arc58: bytes.extract_u64(1),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self {
            r#type: bytes.get_byte(0),
            arc58: bytes.extract_u64(1),
        }
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            r#type: 0,
            arc58: 0,
        }
    }
}

impl puya_sdk::Packable for tipMBRInfo {
    const ENCODED_LEN: u64 = 9;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        arc4::Arc4Codec::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode_unchecked(bytes)
    }
}

/// Reference `PostValue` struct. Has a field named `ref`, so its codec is implemented manually.
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PostValue {
    pub creator: Address,
    pub timestamp: u64,
    pub gateID: u64,
    pub usePayWall: bool,
    pub payWallID: u64,
    pub againstContentPolicy: bool,
    pub postType: u8,
    pub creatorFlags: u64,
    pub moderatorFlags: u64,
    pub r#ref: Bytes,
}

impl PostValue {
    pub const HEAD_LEN: u64 = 77;
}

#[inline(always)]
fn bool_byte(b: bool) -> Bytes {
    Bytes::from_slice(&[0x00]).set_bit(0, b)
}

#[inline(always)]
fn u16_be(v: u64) -> Bytes {
    Bytes::from_u64(v).extract(6, 2)
}

impl arc4::Arc4Codec for PostValue {
    const IS_DYNAMIC: bool = true;
    const FIXED_LEN: u64 = 0;
    const IS_BOOL: bool = false;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        let mut head = self.creator.as_bytes();
        head = head.concat(Bytes::from_u64(self.timestamp));
        head = head.concat(Bytes::from_u64(self.gateID));
        head = head.concat(bool_byte(self.usePayWall));
        head = head.concat(Bytes::from_u64(self.payWallID));
        head = head.concat(bool_byte(self.againstContentPolicy));
        head = head.concat(Bytes::from_slice(&[self.postType]));
        head = head.concat(Bytes::from_u64(self.creatorFlags));
        head = head.concat(Bytes::from_u64(self.moderatorFlags));
        head = head.concat(u16_be(Self::HEAD_LEN));
        head.concat(arc4::Arc4Codec::arc4_encode(self.r#ref))
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        let len = bytes.len();
        puya_sdk::assert(len >= Self::HEAD_LEN);
        let off = bytes.extract_u16(75) as u64;
        puya_sdk::assert(off == Self::HEAD_LEN);
        let tail = bytes.extract_from(Self::HEAD_LEN);
        Self {
            creator: Address::from_bytes(bytes.extract(0, 32)),
            timestamp: bytes.extract_u64(32),
            gateID: bytes.extract_u64(40),
            usePayWall: bytes.get_byte(48) != 0,
            payWallID: bytes.extract_u64(49),
            againstContentPolicy: bytes.get_byte(57) != 0,
            postType: bytes.get_byte(58),
            creatorFlags: bytes.extract_u64(59),
            moderatorFlags: bytes.extract_u64(67),
            r#ref: arc4::Arc4Codec::arc4_decode(tail),
        }
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        let tail = bytes.extract_from(Self::HEAD_LEN);
        Self {
            creator: Address::from_bytes_unchecked(bytes.extract(0, 32)),
            timestamp: bytes.extract_u64(32),
            gateID: bytes.extract_u64(40),
            usePayWall: bytes.get_byte(48) != 0,
            payWallID: bytes.extract_u64(49),
            againstContentPolicy: bytes.get_byte(57) != 0,
            postType: bytes.get_byte(58),
            creatorFlags: bytes.extract_u64(59),
            moderatorFlags: bytes.extract_u64(67),
            r#ref: arc4::Arc4Codec::arc4_decode_unchecked(tail),
        }
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            creator: Address::zero(),
            timestamp: 0,
            gateID: 0,
            usePayWall: false,
            payWallID: 0,
            againstContentPolicy: false,
            postType: 0,
            creatorFlags: 0,
            moderatorFlags: 0,
            r#ref: Bytes::empty(),
        }
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        let _ = <Self as arc4::Arc4Codec>::arc4_decode(bytes);
    }
}

impl puya_sdk::Packable for PostValue {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        arc4::Arc4Codec::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        arc4::Arc4Codec::arc4_decode_unchecked(bytes)
    }
}

// ============================================================================
// DAO configuration getters
// ============================================================================

#[inline(always)]
pub fn dao_u64(dao: u64, key: &[u8]) -> u64 {
    intrinsics::app_global_get_ex_u64(dao, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn dao_bytes(dao: u64, key: &[u8]) -> Bytes {
    intrinsics::app_global_get_ex_bytes(dao, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn get_akita_assets(dao: u64) -> (u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_AKITA_ASSETS);
    (b.extract_u64(0), b.extract_u64(8))
}

#[inline(always)]
pub fn get_social_fees(dao: u64) -> (u64, u64, u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_SOCIAL_FEES);
    (
        b.extract_u64(0),
        b.extract_u64(8),
        b.extract_u64(16),
        b.extract_u64(24),
    )
}

#[inline(always)]
pub fn get_wallet_fees(dao: u64) -> (u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_WALLET_FEES);
    (b.extract_u64(0), b.extract_u64(8))
}

pub fn get_akita_app_list(dao: u64) -> (u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_AKITA_APP_LIST);
    (
        b.extract_u64(0),
        b.extract_u64(8),
        b.extract_u64(16),
        b.extract_u64(24),
        b.extract_u64(32),
        b.extract_u64(40),
        b.extract_u64(48),
        b.extract_u64(56),
        b.extract_u64(64),
        b.extract_u64(72),
        b.extract_u64(80),
        b.extract_u64(88),
    )
}

#[inline(always)]
pub fn get_social_app_list(dao: u64) -> (u64, u64, u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_SOCIAL_APP_LIST);
    (
        b.extract_u64(0),
        b.extract_u64(8),
        b.extract_u64(16),
        b.extract_u64(24),
    )
}

#[inline(always)]
pub fn get_plugin_app_list(dao: u64) -> (u64, u64, u64) {
    let b = dao_bytes(dao, DAO_KEY_PLUGIN_APP_LIST);
    (b.extract_u64(0), b.extract_u64(8), b.extract_u64(16))
}

#[inline(always)]
pub fn get_other_app_list(dao: u64) -> u64 {
    // only `escrow` (offset 24) is needed by AkitaSocial
    dao_bytes(dao, DAO_KEY_OTHER_APP_LIST).extract_u64(24)
}

#[inline(always)]
pub fn get_dao_wallet(dao: u64) -> u64 {
    dao_u64(dao, DAO_KEY_WALLET)
}

// ============================================================================
// Principal resolution (utils/principal.ts)
// ============================================================================

#[derive(Copy, Clone)]
pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub via_plugin: bool,
}

impl Principal {
    #[inline(always)]
    pub fn gate_ctx(self) -> GateCtx {
        (self.principal, self.wallet, self.spender)
    }
}

#[inline(always)]
pub fn app_address(app_id: u64) -> Address {
    Address::from_bytes_unchecked(intrinsics::sha512_256(
        Bytes::from_slice(b"appID").concat(intrinsics::itob(app_id)),
    ))
}

#[inline(always)]
fn get_origin_account_inner(wallet: u64) -> Address {
    let (b, exists) = intrinsics::app_global_get_ex_bytes(
        wallet,
        Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED),
    );
    puya_sdk::logged_assert!(exists && b.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(b)
}

#[inline(always)]
pub fn get_origin_account(wallet: u64) -> Address {
    let (b, exists) = intrinsics::app_global_get_ex_bytes(
        wallet,
        Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED),
    );
    puya_sdk::logged_assert!(exists && b.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(b)
}

#[inline(always)]
pub fn get_referrer_account(wallet: u64) -> Address {
    let (b, _) = intrinsics::app_global_get_ex_bytes(
        wallet,
        Bytes::from_slice(PRINCIPAL_KEY_REFERRER),
    );
    Address::from_bytes_unchecked(b)
}

#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address(wallet_factory)
}

#[inline(always)]
fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

#[inline(always)]
fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        return auth_addr_of(wallet_address) == global::zero_address();
    }
    auth_addr_of(controlled) == wallet_address
}

fn resolve_principal_ctx(
    wallet_factory: u64,
    hint: u64,
    sender: Address,
    caller_app: u64,
    caller_addr: Address,
    strict: bool,
) -> Principal {
    if hint == 0 {
        return Principal {
            wallet: 0,
            principal: sender,
            origin: global::zero_address(),
            spender: sender,
            referrer: global::zero_address(),
            via_plugin: false,
        };
    }
    if !is_genuine_wallet(hint, wallet_factory) {
        if strict {
            puya_sdk::logged_err!("errHnwl");
        }
        return Principal {
            wallet: 0,
            principal: sender,
            origin: global::zero_address(),
            spender: sender,
            referrer: global::zero_address(),
            via_plugin: false,
        };
    }
    if caller_app == 0 {
        if strict {
            puya_sdk::logged_err!("errHtop");
        }
        return Principal {
            wallet: 0,
            principal: sender,
            origin: global::zero_address(),
            spender: sender,
            referrer: global::zero_address(),
            via_plugin: false,
        };
    }

    let mut via_plugin = false;
    if caller_app != hint {
        let (spending, spending_exists) = intrinsics::app_global_get_ex_bytes(
            hint,
            Bytes::from_slice(PRINCIPAL_KEY_SPENDING),
        );
        if !(spending_exists && spending.len() == 32 && spending == sender.as_bytes() && sender != caller_addr) {
            if strict {
                puya_sdk::logged_err!("errHnbd");
            }
            return Principal {
                wallet: 0,
                principal: sender,
                origin: global::zero_address(),
                spender: sender,
                referrer: global::zero_address(),
                via_plugin: false,
            };
        }
        via_plugin = true;
    }

    let (controlled_bytes, controlled_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED),
    );
    if !(controlled_exists && controlled_bytes.len() == 32) {
        if strict {
            puya_sdk::logged_err!("errIwlt");
        }
        return Principal {
            wallet: 0,
            principal: sender,
            origin: global::zero_address(),
            spender: sender,
            referrer: global::zero_address(),
            via_plugin: false,
        };
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);

    let (referrer_bytes, referrer_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(PRINCIPAL_KEY_REFERRER),
    );
    let referrer = if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        global::zero_address()
    };

    Principal {
        wallet: hint,
        principal: if live { controlled } else { sender },
        origin: if live { controlled } else { global::zero_address() },
        spender: sender,
        referrer,
        via_plugin,
    }
}

#[inline(always)]
pub fn principal_of(dao: u64, hint: u64) -> Principal {
    let wallet_factory = get_akita_app_list(dao).11;
    resolve_principal_ctx(
        wallet_factory,
        hint,
        tx::sender(),
        global::caller_application_id().0,
        global::caller_application_address(),
        true,
    )
}

#[inline(always)]
pub fn owns_at_rest(wallet_factory: u64, wallet: u64, account: Address) -> bool {
    if !is_genuine_wallet(wallet, wallet_factory) {
        return false;
    }
    let (wallet_address, _) = intrinsics::app_params_address(AppId(wallet));
    if account == wallet_address {
        return auth_addr_of(wallet_address) == global::zero_address();
    }
    auth_addr_of(account) == wallet_address
}

#[inline(always)]
pub fn tip_wallet_for(wallet_factory: u64, creator: Address, stored: u64) -> u64 {
    if stored == 0 || !owns_at_rest(wallet_factory, stored, creator) {
        return 0;
    }
    let (controlled_bytes, controlled_exists) = intrinsics::app_global_get_ex_bytes(
        stored,
        Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED),
    );
    if !(controlled_exists && controlled_bytes.len() == 32) {
        return 0;
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    if wallet_controls_live(stored, controlled, creator) {
        stored
    } else {
        0
    }
}

#[inline(always)]
pub fn tip_wallet(dao: u64, creator: Address, stored: u64) -> u64 {
    tip_wallet_for(get_akita_app_list(dao).11, creator, stored)
}

// ============================================================================
// Misc utils/functions.ts helpers
// ============================================================================

#[inline(always)]
pub fn calc_percent(a: u64, p: u64) -> u64 {
    puya_sdk::assert_msg(p <= DIVISOR, "errIpct");
    let (hi, lo) = intrinsics::mulw(a, p);
    let (q_hi, q_lo, _, _) = intrinsics::divmodw(hi, lo, 0, DIVISOR);
    puya_sdk::assert(q_hi == 0);
    q_lo
}

#[inline(always)]
pub fn impact_range(impact: u64, min: u64, max: u64) -> u64 {
    let min_impact = if impact > 1 { impact - 1 } else { 1 };
    max - (((max - min) * min_impact) / IMPACT_DIVISOR)
}

#[inline(always)]
pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(b"$").concat(intrinsics::sha256(record))
}

#[inline(always)]
pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

#[inline(always)]
pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

#[inline(always)]
pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer_bytes, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    let _ = intrinsics::box_del(key);
    let total = amount + PAYER_RECORD_MBR;
    let payer = Address::from_bytes_unchecked(payer_bytes);
    let (_, funded) = intrinsics::acct_params_balance(payer);
    let receiver = if funded || total >= global::min_balance() {
        payer
    } else {
        owner
    };
    (receiver, total)
}

#[inline(always)]
pub fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = __puya_client_EscrowFactoryAbi::get(AppId(escrow_factory), address)
        .submit_ret();
    if data.len() != 8 {
        return 0;
    }
    let wallet = intrinsics::btoi(data);
    if is_genuine_wallet(wallet, wallet_factory) {
        wallet
    } else {
        0
    }
}

#[inline(always)]
pub fn legacy_wallet_of(dao: u64, address: Address) -> u64 {
    legacy_wallet_id(
        get_other_app_list(dao),
        get_akita_app_list(dao).11,
        address,
    )
}

#[inline(always)]
pub fn referrer_or_zero_address(wallet: u64) -> Address {
    if wallet == 0 {
        return global::zero_address();
    }
    get_referrer_account(wallet)
}

#[inline(always)]
pub fn gate_check(gate_txn: ApplicationCallTransaction, dao: u64, caller: Address, id: u64) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(dao).5)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK()
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == intrinsics::itob(id)
}

#[inline(always)]
pub fn gate_check_ctx(gate_txn: ApplicationCallTransaction, dao: u64, ctx: GateCtx, id: u64) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(dao).5)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK_FOR()
        && gate_txn.app_args(1) == arc4::Arc4Codec::arc4_encode(ctx)
        && gate_txn.app_args(2) == intrinsics::itob(id)
}

#[inline(always)]
pub fn create_instant_disbursement(
    dao: u64,
    asset: u64,
    time_to_unlock: u64,
    expiration: u64,
    allocations: DynamicArray<UserAllocation>,
    sum: u64,
    reclaim_to: Address,
) -> u64 {
    let rewards_app = get_akita_app_list(dao).1;
    let rewards_addr = AppId(rewards_app).address();
    let mbr = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations.len();
    let mut cost = mbr;
    if asset == 0 {
        let _id: u64 = AbiCall::new(AppId(rewards_app), SEL_REWARDS_CREATE_INSTANT())
            .txns((AbiPayment::new(rewards_addr, mbr + sum),))
            .args((time_to_unlock, expiration, allocations, reclaim_to))
            .submit_ret();
    } else {
        if !rewards_addr.is_opted_in_asset(AssetId(asset)) {
            cost += global::asset_opt_in_min_balance();
            AbiCall::new(AppId(rewards_app), SEL_REWARDS_OPT_IN())
                .txns((AbiPayment::new(
                    rewards_addr,
                    global::asset_opt_in_min_balance(),
                ),))
                .args((asset,))
                .submit();
        }
        let _id: u64 = AbiCall::new(AppId(rewards_app), SEL_REWARDS_CREATE_INSTANT_ASA())
            .txns((
                AbiPayment::new(rewards_addr, mbr),
                AbiAssetTransfer::new(AssetId(asset), rewards_addr, sum),
            ))
            .args((time_to_unlock, expiration, allocations, reclaim_to))
            .submit_ret();
    }
    cost
}

#[inline(always)]
pub fn send_referral_payment_to(
    dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    if amount > 0 && referrer != global::zero_address() {
        let referrer_percentage = get_wallet_fees(dao).1;
        let mut referral_fee = calc_percent(amount, referrer_percentage);
        if referral_fee == 0 && amount > 0 {
            referral_fee = 1;
        }
        let mut allocations = DynamicArray::<UserAllocation>::new();
        allocations.push((referrer, referral_fee));
        let now = global::latest_timestamp();
        let referral_mbr = create_instant_disbursement(
            dao,
            asset,
            now,
            now + THIRTY_DAYS,
            allocations,
            referral_fee,
            reclaim_to,
        );
        (amount - referral_fee, referral_mbr)
    } else {
        (amount, 0)
    }
}

#[inline(always)]
pub fn abi_asset_transfer(
    asset: u64,
    receiver: Address,
    amount: u64,
) {
    AbiAssetTransfer::new(AssetId(asset), receiver, amount).submit();
}

#[inline(always)]
pub fn send_direct_reaction_payments(
    creator: Address,
    asset: u64,
    tax: u64,
    remainder: u64,
    escrow: Address,
) {
    if remainder > 0 && creator.is_opted_in_asset(AssetId(asset)) {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        intrinsics::itxn_field_xfer_asset(AssetId(asset));
        intrinsics::itxn_field_asset_receiver(escrow);
        intrinsics::itxn_field_asset_amount(tax);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_next();
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        intrinsics::itxn_field_xfer_asset(AssetId(asset));
        intrinsics::itxn_field_asset_receiver(creator);
        intrinsics::itxn_field_asset_amount(remainder);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
    } else {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        intrinsics::itxn_field_xfer_asset(AssetId(asset));
        intrinsics::itxn_field_asset_receiver(escrow);
        intrinsics::itxn_field_asset_amount(tax + remainder);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
    }
}

#[inline(always)]
pub fn arc58_send_reaction_payments(
    dao: u64,
    wallet: u64,
    asset: u64,
    tax: u64,
    remainder: u64,
    escrow: Address,
) {
    let origin = get_origin_account(wallet);
    let optin = get_plugin_app_list(dao).0;

    // 0: AbstractedAccount.arc58_rekeyToPlugin(optin, CallerTypeGlobal, '', [], [])
    intrinsics::itxn_begin();
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_application_id(AppId(wallet));
    intrinsics::itxn_field_application_args(SEL_ARC58_REKEY_TO_PLUGIN());
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(optin));
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(CALLER_TYPE_GLOBAL));
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(String::empty()));
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(
        DynamicArray::<u64>::new(),
    ));
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(
        DynamicArray::<(u64, u64)>::new(),
    ));
    intrinsics::itxn_field_fee(0);

    // 1: payment to origin covering OptInPlugin opt-in MBR
    intrinsics::itxn_next();
    intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
    intrinsics::itxn_field_receiver(origin);
    intrinsics::itxn_field_amount(global::asset_opt_in_min_balance());
    intrinsics::itxn_field_fee(0);

    // 2: OptInPlugin.optIn(wallet, true, [asset], pay)
    intrinsics::itxn_next();
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_application_id(AppId(optin));
    intrinsics::itxn_field_application_args(SEL_OPTIN_PLUGIN_OPT_IN());
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(wallet));
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(true));
    let mut assets = DynamicArray::<u64>::new();
    assets.push(asset);
    intrinsics::itxn_field_application_args(arc4::Arc4Codec::arc4_encode(assets));
    intrinsics::itxn_field_fee(0);

    // 3: AbstractedAccount.arc58_verifyAuthAddress()
    intrinsics::itxn_next();
    intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
    intrinsics::itxn_field_application_id(AppId(wallet));
    intrinsics::itxn_field_application_args(SEL_ARC58_VERIFY_AUTH_ADDRESS());
    intrinsics::itxn_field_fee(0);

    // 4: asset transfer tax to DAO escrow
    intrinsics::itxn_next();
    intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
    intrinsics::itxn_field_xfer_asset(AssetId(asset));
    intrinsics::itxn_field_asset_receiver(escrow);
    intrinsics::itxn_field_asset_amount(tax);
    intrinsics::itxn_field_fee(0);

    // 5: asset transfer remainder to origin
    intrinsics::itxn_next();
    intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
    intrinsics::itxn_field_xfer_asset(AssetId(asset));
    intrinsics::itxn_field_asset_receiver(origin);
    intrinsics::itxn_field_asset_amount(remainder);
    intrinsics::itxn_field_fee(0);

    intrinsics::itxn_submit();
}

#[inline(always)]
pub fn can_call_arc58_opt_in(dao: u64, wallet: u64) -> bool {
    let optin = get_plugin_app_list(dao).0;
    let optin_sel = FixedBytes::<4>::from_bytes_unchecked(SEL_OPTIN_PLUGIN_OPT_IN());
    AbiCall::new(AppId(wallet), SEL_ARC58_CAN_CALL())
        .args((
            optin,
            CALLER_TYPE_GLOBAL,
            global::zero_address(),
            String::empty(),
            optin_sel,
        ))
        .submit_ret::<bool>()
}

pub fn check_tip_mbr_requirements(dao: u64, creator: Address, wallet: u64) -> tipMBRInfo {
    let akta = get_akita_assets(dao).0;
    if wallet != 0 && !creator.is_opted_in_asset(AssetId(akta)) {
        if can_call_arc58_opt_in(dao, wallet) {
            return tipMBRInfo {
                r#type: TIP_SEND_TYPE_ARC58,
                arc58: global::asset_opt_in_min_balance(),
            };
        }
    }
    tipMBRInfo {
        r#type: TIP_SEND_TYPE_DIRECT,
        arc58: 0,
    }
}

pub fn tip_route(dao: u64, creator: Address, wallet: u64) -> (u8, u64, Address) {
    let akta = get_akita_assets(dao).0;
    if wallet == 0 || creator.is_opted_in_asset(AssetId(akta)) {
        (TIP_SEND_TYPE_DIRECT, 0, creator)
    } else {
        (TIP_SEND_TYPE_DIRECT, 0, get_origin_account(wallet))
    }
}

pub fn legacy_terms(dao: u64, legacy: bool) -> bool {
    let _ = dao;
    if !legacy {
        return false;
    }
    let caller = global::caller_application_id().0;
    if caller == 0 {
        return false;
    }
    if global::genesis_hash() != Bytes::from_slice(&MAINNET_GENESIS_HASH) {
        return true;
    }
    caller == LEGACY_SOCIAL_PLUGIN_V003
        || caller == LEGACY_SOCIAL_PLUGIN_V002
        || caller == LEGACY_SOCIAL_PLUGIN_MAY
        || caller == LEGACY_SOCIAL_PLUGIN_DECEMBER
}

pub fn social_fees_for(dao: u64) -> (u64, u64, u64, u64) {
    get_social_fees(dao)
}

pub fn get_user_impact(dao: u64, account: Address, inputs: SocialImpactInputs) -> u64 {
    let impact = get_social_app_list(dao).2;
    AbiCall::new(AppId(impact), SEL_IMPACT_GET_USER_IMPACT_WITH_INPUTS())
        .args((account, inputs))
        .submit_ret::<u64>()
}

pub fn is_banned(dao: u64, account: Address) -> bool {
    let moderation = get_social_app_list(dao).3;
    AbiCall::new(AppId(moderation), SEL_MODERATION_IS_BANNED())
        .args((account,))
        .submit_ret::<bool>()
}

pub fn is_blocked(dao: u64, user: Address, blocked: Address) -> bool {
    let graph = get_social_app_list(dao).1;
    AbiCall::new(AppId(graph), SEL_GRAPH_IS_BLOCKED())
        .args((user, blocked))
        .submit_ret::<bool>()
}

pub fn cache_meta(dao: u64, address: Address, subscription_index: u64, nfd: u64, akita_nft: u64) -> u64 {
    let impact = get_social_app_list(dao).2;
    AbiCall::new(AppId(impact), SEL_IMPACT_CACHE_META())
        .args((address, subscription_index, nfd, akita_nft))
        .submit_ret::<u64>()
}

pub fn call_cache_meta_void(dao: u64, address: Address, subscription_index: u64, nfd: u64, akita_nft: u64) {
    let impact = get_social_app_list(dao).2;
    __puya_client_ImpactAbi::cache_meta(AppId(impact), address, subscription_index, nfd, akita_nft)
        .submit();
}

pub fn mbr_data(ref_len: u64, ref_type_name_len: u64, ref_type_schema_len: u64) -> AkitaSocialMBRData {
    AkitaSocialMBRData {
        follows: FOLLOWS_MBR,
        blocks: BLOCKS_MBR,
        posts: MIN_POSTS_MBR + BOX_COST_PER_BYTE * ref_len,
        votes: VOTES_MBR,
        votelist: VOTELIST_MBR,
        reactions: REACTIONS_MBR,
        reactionlist: REACTION_RECORD_MBR,
        meta: META_MBR,
        moderators: MODERATORS_MBR,
        banned: BANNED_MBR,
        actions: ACTIONS_MBR,
        refTypes: REF_TYPES_BASE_MBR
            + BOX_COST_PER_BYTE * (ref_type_name_len + ref_type_schema_len),
    }
}

pub fn pay_wall_mbr_value(paywall: ViewPayWallValue) -> u64 {
    MIN_PAY_WALL_MBR
        + BOX_COST_PER_BYTE
            * (PAY_WALL_PAY_OPTION_SIZE
                * (paywall.agentPayInfo.len() + paywall.userPayInfo.len()))
}

pub fn unused_tx_imports(_: Option<PaymentTxn>, _: Option<AssetTransferTxn>) {}

pub fn _unused_ops(_: u64) -> u64 {
    let _ = intrinsics::itob;
    let _ = ops::select_u64(0, 1, true);
    assert(true);
    _x_noop(0)
}

#[inline(always)]
fn _x_noop(v: u64) -> u64 {
    v
}

// Keep `_get_origin_account_inner` referenced (mirrors the inline helper shape used elsewhere).
pub fn _keep_origin_helper(w: u64) -> Address {
    get_origin_account_inner(w)
}


// ============================================================================
// Shared Akita base contract trait
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`).
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// `AkitaBaseContract` methods; default bodies reach the shared `AkitaBaseState` getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        puya_sdk::logged_assert!(
            tx::sender() == AppId(get_dao_wallet(dao)).address(),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).2;
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == AppId(get_dao_wallet(self.akita_dao().value())).address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn opUp(&self) {}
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
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowFactoryAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowFactoryAbiMarker;
impl EscrowFactoryAbi for EscrowFactoryAbiMarker {}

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
pub trait GraphAbi {
    #[puya_sdk::method(name = "isBlocked")]
    fn is_blocked(&self, arg0: puya_sdk::Address, arg1: puya_sdk::Address) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct GraphAbiMarker;
impl GraphAbi for GraphAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ImpactAbi {
    #[puya_sdk::method(name = "getUserImpactWithInputs")]
    fn get_user_impact_with_inputs(&self, arg0: puya_sdk::Address, arg1: (bool, u64, u64, u64, bool)) -> u64;
    #[puya_sdk::method(name = "cacheMeta")]
    fn cache_meta(&self, arg0: puya_sdk::Address, arg1: u64, arg2: u64, arg3: u64) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct ImpactAbiMarker;
impl ImpactAbi for ImpactAbiMarker {}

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
pub trait OptinPluginAbi {
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct OptinPluginAbiMarker;
impl OptinPluginAbi for OptinPluginAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RewardsAbi {
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg4: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "createInstantAsaDisbursement")]
    fn create_instant_asa_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg5: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct RewardsAbiMarker;
impl RewardsAbi for RewardsAbiMarker {}

