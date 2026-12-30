//! Shared constants, ARC-4 types, selectors and helpers for the Akita ARC-58 `social`,
//! `meta` and `revenue-manager` plugin parity ports.

#![allow(dead_code, non_snake_case, non_camel_case_types)]

use puya_sdk::arc4::{self, AbiCall, Arc4Codec};
use puya_sdk::crypto;
use puya_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState, String, TxnType,
    assert, global, intrinsics, itxn, selector, tx,
};

// ============================================================================
// Global-state / box keys
// ============================================================================

pub const KEY_VERSION: &[u8] = b"version";
pub const KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const KEY_WALLET: &[u8] = b"wallet";
pub const KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const KEY_SOCIAL_APP_LIST: &[u8] = b"sal";
pub const KEY_AKITA_ASSETS: &[u8] = b"akita_assets";
pub const KEY_SOCIAL_FEES: &[u8] = b"social_fees";
pub const KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";
pub const KEY_CURRENT_PLUGIN: &[u8] = b"current_plugin";
pub const KEY_REKEY_INDEX: &[u8] = b"rekey_index";
pub const KEY_REFERRER: &[u8] = b"referrer";
pub const KEY_FACTORY_APP: &[u8] = b"factory_app";

// ============================================================================
// Numeric constants
// ============================================================================

pub const BOX_COST_PER_BYTE: u64 = 400;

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
pub const IMPACT_META_MBR: u64 = 31_700;
pub const SUBSCRIPTION_STATE_MODIFIER_MBR: u64 = 9_300;
pub const PAY_WALL_PAY_OPTION_SIZE: u64 = 17;

pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;
pub const THIRTY_DAYS: u64 = 2_592_000;

pub const AMENDMENT_MBR: u64 = 13_200;
pub const EDIT_BACK_REF_MBR: u64 = 13_200;
pub const REPLY_PARENT_REF_MBR: u64 = 12_800;

pub const REF_TYPE_POST: u64 = 1;
pub const REF_TYPE_ASSET: u64 = 2;
pub const REF_TYPE_ADDRESS: u64 = 3;
pub const REF_TYPE_APP: u64 = 4;

pub const TIP_SEND_TYPE_DIRECT: u8 = 10;
pub const TIP_SEND_TYPE_ARC58: u8 = 20;

pub const CALLER_TYPE_OTHER: u64 = 0;
pub const CALLER_TYPE_GLOBAL: u64 = 1;
pub const CALLER_TYPE_ADMIN: u64 = 2;

pub const DIVISOR: u64 = 100_000;
pub const ONE_DAY: u64 = 86_400;

// Meta record config
pub const MAX_RECORD_KEY_BYTES: u64 = 31;
pub const RECORD_HEADER_BYTES: u64 = 12;
pub const MAX_INLINE_RECORD_BYTES: u64 = 1024;
pub const GRANT_POLICY_HEADER_BYTES: u64 = 8;
pub const MAX_APP_CALL_ARGUMENT_BYTES: u64 = 16_384;
pub const PLUGIN_RECORD_ARGUMENT_BYTES: u64 = 33;
pub const META_FEE: u64 = 100_000_000;

// Revenue manager constants
pub const REVENUE_PREFIX_ESCROWS: &[u8] = b"e";
pub const REVENUE_PREFIX_RECEIVE_ASSETS: &[u8] = b"a";
pub const REVENUE_PREFIX_MANAGED_ASSETS: &[u8] = b"m";
pub const REVENUE_PREFIX_SPLITS: &[u8] = b"s";
pub const REVENUE_PREFIX_SPLIT_REFS: &[u8] = b"r";
pub const REVENUE_ESCROW_NAME_MAX_BYTES: u64 = 43;

pub const ESCROW_PHASE_IDLE: u8 = 0;
pub const ESCROW_PHASE_ALLOCATION: u8 = 20;
pub const ESCROW_PHASE_FINALIZATION: u8 = 30;

pub const SPLIT_TYPE_FLAT: u8 = 10;
pub const SPLIT_TYPE_PERCENTAGE: u8 = 20;
pub const SPLIT_TYPE_REMAINDER: u8 = 30;

// ============================================================================
// Cross-contract selectors
// ============================================================================

pub const SEL_REKEY_TO_PLUGIN: &[u8; 4] =
    selector!("arc58_rekeyToPlugin(uint64,uint64,string,uint64[],(uint64,uint64)[])void");
pub const SEL_GET_PLUGINS: &[u8; 4] = selector!(
    "arc58_getPlugins((uint64,address,string)[])(uint64,uint8,uint64,uint64,(byte[4],uint64,uint64)[],bool,bool,bool,bool,bool,uint64,uint64)[]"
);
pub const SEL_GET_ESCROWS: &[u8; 4] =
    selector!("arc58_getEscrows(string[])(uint64,address,bool)[]");
pub const SEL_CAN_CALL: &[u8; 4] =
    selector!("arc58_canCall(uint64,uint64,address,string,byte[4])bool");
pub const SEL_OPTIN_PLUGIN_OPT_IN: &[u8; 4] = selector!("optIn(uint64,bool,uint64[],pay)void");
pub const SEL_GATE_MUST_CHECK_FOR: &[u8; 4] =
    selector!("mustCheckFor((address,uint64,address),uint64,byte[][])void");

// AkitaSocial
pub const SEL_SOCIAL_POST: &[u8; 4] =
    selector!("post(pay,axfer,uint64,byte[24],byte[36],uint64,bool,uint64,uint64,uint64)void");
pub const SEL_SOCIAL_EDIT_POST: &[u8; 4] =
    selector!("editPost(pay,axfer,byte[36],byte[32],uint64,uint64)void");
pub const SEL_SOCIAL_GATED_REPLY: &[u8; 4] = selector!(
    "gatedReply(pay,axfer,appl,uint64,byte[24],byte[36],byte[],uint64,uint64,bool,uint64,uint64,uint64)void"
);
pub const SEL_SOCIAL_REPLY: &[u8; 4] = selector!(
    "reply(pay,axfer,uint64,byte[24],byte[36],byte[],uint64,uint64,bool,uint64,uint64,uint64)void"
);
pub const SEL_SOCIAL_GATED_EDIT_REPLY: &[u8; 4] =
    selector!("gatedEditReply(pay,axfer,appl,byte[36],byte[32],uint64,uint64)void");
pub const SEL_SOCIAL_EDIT_REPLY: &[u8; 4] =
    selector!("editReply(pay,axfer,byte[36],byte[32],uint64,uint64)void");
pub const SEL_SOCIAL_VOTE: &[u8; 4] =
    selector!("vote(pay,axfer,byte[],uint64,bool,uint64)void");
pub const SEL_SOCIAL_EDIT_VOTE: &[u8; 4] =
    selector!("editVote(pay,axfer,byte[32],bool,uint64)void");
pub const SEL_SOCIAL_GATED_REACT: &[u8; 4] =
    selector!("gatedReact(pay,axfer,appl,byte[],uint64,uint64,uint64)void");
pub const SEL_SOCIAL_REACT: &[u8; 4] =
    selector!("react(pay,axfer,byte[],uint64,uint64,uint64)void");
pub const SEL_SOCIAL_DELETE_REACTION: &[u8; 4] =
    selector!("deleteReaction(byte[32],uint64)void");
pub const SEL_SOCIAL_GET_POST_EXISTS: &[u8; 4] = selector!("getPostExists(byte[32])bool");
pub const SEL_SOCIAL_GET_VOTES_EXIST: &[u8; 4] = selector!("getVotesExist(byte[32])bool");
pub const SEL_SOCIAL_GET_POST: &[u8; 4] = selector!(
    "getPost(byte[32])(address,uint64,uint64,bool,uint64,bool,uint8,uint64,uint64,byte[])"
);
pub const SEL_SOCIAL_GET_META_EXISTS: &[u8; 4] = selector!("getMetaExists(address)bool");
pub const SEL_SOCIAL_GET_META: &[u8; 4] = selector!(
    "getMeta(address)(bool,uint64,uint64,uint64,uint64,uint64,uint64,bool,uint64,uint64,uint64)"
);
pub const SEL_SOCIAL_GET_VOTE: &[u8; 4] = selector!("getVote(address,byte[32])(uint64,bool)");
pub const SEL_SOCIAL_GET_REACTION_EXISTS: &[u8; 4] =
    selector!("getReactionExists(byte[32],uint64)bool");
pub const SEL_SOCIAL_INIT_META: &[u8; 4] =
    selector!("initMeta(pay,address,bool,uint64,uint64,uint64,uint64)uint64");
pub const SEL_SOCIAL_SET_META_WALLET: &[u8; 4] = selector!("setMetaWallet(uint64)void");
pub const SEL_SOCIAL_UPDATE_META: &[u8; 4] =
    selector!("updateMeta(pay,uint64,uint64,uint64,uint64,uint64,uint64)void");
pub const SEL_SOCIAL_REGISTER_REF_TYPE: &[u8; 4] =
    selector!("registerRefType(pay,string,byte[])uint64");

// AkitaSocialImpact
pub const SEL_IMPACT_UPDATE_SUBSCRIPTION_MODIFIER: &[u8; 4] =
    selector!("updateSubscriptionStateModifier(pay,uint64,uint64)void");
pub const SEL_IMPACT_COMMIT_STAKING_IMPACT: &[u8; 4] =
    selector!("commitStakingImpact(pay,uint64,bool)void");
pub const SEL_IMPACT_STAKING_IMPACT_COST: &[u8; 4] =
    selector!("stakingImpactCost(address)uint64");

// AkitaSocialGraph
pub const SEL_GRAPH_GATED_FOLLOW: &[u8; 4] =
    selector!("gatedFollow(pay,appl,address,uint64)void");
pub const SEL_GRAPH_FOLLOW: &[u8; 4] = selector!("follow(pay,address)void");
pub const SEL_GRAPH_UNFOLLOW: &[u8; 4] = selector!("unfollow(address)void");
pub const SEL_GRAPH_BLOCK: &[u8; 4] = selector!("block(pay,address)void");
pub const SEL_GRAPH_UNBLOCK: &[u8; 4] = selector!("unblock(address)void");

// AkitaSocialModeration
pub const SEL_MOD_ADD_MODERATOR: &[u8; 4] = selector!("addModerator(address)void");
pub const SEL_MOD_REMOVE_MODERATOR: &[u8; 4] = selector!("removeModerator(address)void");
pub const SEL_MOD_BAN: &[u8; 4] = selector!("ban(address,uint64)void");
pub const SEL_MOD_UNBAN: &[u8; 4] = selector!("unban(address)void");
pub const SEL_MOD_FLAG_POST: &[u8; 4] = selector!("flagPost(byte[32])void");
pub const SEL_MOD_UNFLAG_POST: &[u8; 4] = selector!("unflagPost(byte[32])void");
pub const SEL_MOD_SET_CONTENT_FLAGS: &[u8; 4] =
    selector!("setModeratorContentFlags(byte[32],uint64)void");
pub const SEL_MOD_ADD_ACTION: &[u8; 4] = selector!("addAction(uint64,byte[36])void");
pub const SEL_MOD_REMOVE_ACTION: &[u8; 4] = selector!("removeAction(uint64)void");

// Meta
pub const SEL_META_VALIDATE_POLICY: &[u8; 4] = selector!("validatePolicy(byte[])void");
pub const SEL_META_RECORD_COST: &[u8; 4] = selector!("recordCost(address,byte[],uint64)uint64");
pub const SEL_META_SET_POLICY: &[u8; 4] =
    selector!("setPolicy(pay,uint64,byte[],byte[],uint64)uint64");
pub const SEL_META_CONFIGURE_POLICY: &[u8; 4] =
    selector!("configurePolicy(uint64,bool,uint64,address,string,byte[],uint64)uint64");
pub const SEL_META_REMOVE_POLICY: &[u8; 4] =
    selector!("removePolicy(uint64,byte[],uint64)uint64");
pub const SEL_META_SET_POLICY_WRITER: &[u8; 4] = selector!("setPolicyWriter(uint64)void");
pub const SEL_META_SET_RECORD: &[u8; 4] =
    selector!("setRecord(pay,byte[],byte[],byte[],byte[],byte[],uint64)uint64");
pub const SEL_META_REMOVE_RECORD: &[u8; 4] = selector!("removeRecord(byte[],uint64)uint64");
pub const SEL_META_ROOT_COSTS: &[u8; 4] = selector!("rootCosts(string)uint64");
pub const SEL_META_ADD_ROOT: &[u8; 4] = selector!("addRoot(pay,string,byte[32],uint64)void");
pub const SEL_META_UPDATE_ROOT: &[u8; 4] = selector!("updateRoot(string,byte[32])void");
pub const SEL_META_DELETE_ROOT: &[u8; 4] = selector!("deleteRoot(string)void");
pub const SEL_META_DATA_COSTS: &[u8; 4] =
    selector!("dataCosts(string,string,string)uint64");
pub const SEL_META_ADD_DATA: &[u8; 4] = selector!("addData(pay,string,string,string)void");
pub const SEL_META_DELETE_DATA: &[u8; 4] = selector!("deleteData(string,string)void");
pub const SEL_META_ADD_TYPE: &[u8; 4] = selector!("addType(pay,string,uint8[])void");

// ============================================================================
// ARC-4 structs
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct MethodInfo {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
    pub lastCalled: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginInfo {
    pub escrow: u64,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodInfo>,
    pub admin: bool,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub lastCalled: u64,
    pub start: u64,
}

pub type PayWallPayOption = (u8, u64, u64);

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ViewPayWallValue {
    pub userPayInfo: DynamicArray<PayWallPayOption>,
    pub agentPayInfo: DynamicArray<PayWallPayOption>,
}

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

// Revenue manager structs
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WalletEscrowKey {
    pub wallet: u64,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowAssetKey {
    pub escrow: Address,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ManagedAssetKey {
    pub wallet: u64,
    pub escrow: String,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ReceiveEscrow {
    pub source: Address,
    pub allocatable: bool,
    pub optinAllowed: bool,
    pub optinCount: u64,
    pub phase: u8,
    pub allocationCounter: u64,
    pub lastDisbursement: u64,
    pub creationDate: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SplitRef {
    pub app: u64,
    pub key: Bytes,
}

pub type SplitReceiver = (u64, String);
pub type Split = (SplitReceiver, u8, u64);
pub type EscrowInfo = (u64, Address, bool);

// ============================================================================
// Wallet / hook helpers
// ============================================================================

#[inline(always)]
pub fn app_global_u64(app_id: u64, key: &[u8]) -> u64 {
    intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn app_global_bytes(app_id: u64, key: &[u8]) -> Bytes {
    intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn get_spending_account(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes(wallet.0, KEY_SPENDING_ADDRESS))
}

#[inline(always)]
pub fn get_controlled_spending_account(wallet: AppId) -> Address {
    let sender = get_spending_account(wallet);
    puya_sdk::logged_assert!(
        sender.auth_address() == global::current_application_address(),
        "errNath"
    );
    sender
}

#[inline(always)]
pub fn rekey_address(rekey_back: bool, wallet: AppId) -> Address {
    if rekey_back {
        wallet.address()
    } else {
        Address::zero()
    }
}

pub fn rekey_back_if_necessary(rekey_back: bool, wallet: AppId) {
    if rekey_back {
        let sender = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(sender);
        itxn::field_amount(0);
        itxn::field_rekey_to(rekey_address(rekey_back, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }
}

#[inline(always)]
pub fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

#[inline(always)]
pub fn app_address_computed(app_id: u64) -> Address {
    Address::from_bytes_unchecked(crypto::sha512_256(
        Bytes::from_slice(b"appID").concat(intrinsics::itob(app_id)),
    ))
}

#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_computed(wallet_factory)
}

pub fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        return auth_addr_of(wallet_address) == Address::zero();
    }
    auth_addr_of(controlled) == wallet_address
}

pub fn plugin_principal_full(wallet: AppId, wallet_factory: u64) -> (Address, u64, Address) {
    puya_sdk::logged_assert!(is_genuine_wallet(wallet.0, wallet_factory), "errHnwl");
    let (spending, spending_exists) = intrinsics::app_global_get_ex_bytes(
        wallet.0,
        Bytes::from_slice(KEY_SPENDING_ADDRESS),
    );
    puya_sdk::logged_assert!(spending_exists && spending.len() == 32, "errHnbd");
    let spender = Address::from_bytes_unchecked(spending);
    puya_sdk::logged_assert!(
        auth_addr_of(spender) == global::current_application_address(),
        "errNath"
    );
    let hint = wallet.0;
    let caller_app = global::current_application_id().0;
    let caller_addr = global::current_application_address();
    if caller_app != hint {
        let (spending2, spending2_exists) = intrinsics::app_global_get_ex_bytes(
            hint,
            Bytes::from_slice(KEY_SPENDING_ADDRESS),
        );
        puya_sdk::logged_assert!(
            spending2_exists
                && spending2.len() == 32
                && spending2 == spender.as_bytes()
                && spender != caller_addr,
            "errHnbd"
        );
    }
    let (controlled_bytes, controlled_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(KEY_CONTROLLED_ADDRESS),
    );
    puya_sdk::logged_assert!(controlled_exists && controlled_bytes.len() == 32, "errIwlt");
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, spender);
    let principal = if live { controlled } else { spender };
    let (referrer_bytes, referrer_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(KEY_REFERRER),
    );
    let _ = (referrer_bytes, referrer_exists);
    (principal, hint, spender)
}

#[inline(always)]
pub fn gate_ctx_arg(dao: u64, wallet: AppId) -> Bytes {
    let wallet_factory = akita_app_list_u64(dao, 11);
    let (principal, hint, spender) = plugin_principal_full(wallet, wallet_factory);
    (principal, hint, spender).arc4_encode()
}

#[inline(always)]
pub fn akita_app_list_u64(dao: u64, idx: u64) -> u64 {
    app_global_bytes(dao, KEY_AKITA_APP_LIST).extract_u64(idx * 8)
}

#[inline(always)]
pub fn social_app_list_u64(dao: u64, idx: u64) -> u64 {
    app_global_bytes(dao, KEY_SOCIAL_APP_LIST).extract_u64(idx * 8)
}

#[inline(always)]
pub fn akita_assets_u64(dao: u64, idx: u64) -> u64 {
    app_global_bytes(dao, KEY_AKITA_ASSETS).extract_u64(idx * 8)
}

#[inline(always)]
pub fn social_fees_u64(dao: u64, idx: u64) -> u64 {
    app_global_bytes(dao, KEY_SOCIAL_FEES).extract_u64(idx * 8)
}

#[inline(always)]
pub fn get_akita_dao_wallet(dao: AppId) -> AppId {
    AppId(app_global_u64(dao.0, KEY_WALLET))
}

#[inline(always)]
pub fn get_rekey_index(wallet: AppId) -> u64 {
    app_global_u64(wallet.0, KEY_REKEY_INDEX)
}

#[inline(always)]
pub fn get_escrow_name(wallet: AppId) -> String {
    let bytes = app_global_bytes(wallet.0, KEY_CURRENT_PLUGIN);
    let key = arc4::decode::<PluginKey>(bytes);
    key.escrow
}

pub fn get_origin_account(wallet: AppId) -> Address {
    let (b, exists) = intrinsics::app_global_get_ex_bytes(
        wallet.0,
        Bytes::from_slice(KEY_CONTROLLED_ADDRESS),
    );
    puya_sdk::logged_assert!(exists && b.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(b)
}

// ============================================================================
// Meta / grant helpers
// ============================================================================

#[derive(Copy, Clone)]
pub struct MetaRecordRead {
    pub exists: bool,
    pub revision: u64,
    pub data: Bytes,
}

pub fn meta_record_key(account: Address, key: Bytes) -> Bytes {
    puya_sdk::logged_assert!(
        key.len() > 0 && key.len() <= MAX_RECORD_KEY_BYTES,
        "errMkey"
    );
    account.as_bytes().concat(key)
}

pub fn policy_record_key(plugin: u64, caller: Address, escrow: String) -> Bytes {
    let id = crypto::sha256((plugin, caller, escrow).arc4_encode());
    Bytes::from_slice(&[0]).concat(id.extract(0, MAX_RECORD_KEY_BYTES - 1))
}

pub fn read_meta_record(registry: AppId, account: Address, key: Bytes) -> MetaRecordRead {
    let id = meta_record_key(account, key);
    let name = Bytes::from_slice(b"m").concat(id);
    let (length, exists) = intrinsics::app_box_len(registry, name);
    if !exists {
        return MetaRecordRead {
            exists: false,
            revision: 0,
            data: Bytes::empty(),
        };
    }
    let size = length - RECORD_HEADER_BYTES;
    puya_sdk::logged_assert!(size <= MAX_INLINE_RECORD_BYTES, "errMrsl");
    let (value, _) = intrinsics::app_box_get(registry, name);
    let record = arc4::decode::<(u64, Bytes)>(value);
    MetaRecordRead {
        exists: true,
        revision: record.0,
        data: record.1,
    }
}

pub fn policy_owner(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes(wallet.0, KEY_CONTROLLED_ADDRESS))
}

pub fn arc58_get_plugins(wallet: AppId, keys: DynamicArray<PluginKey>) -> DynamicArray<PluginInfo> {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(wallet);
    itxn::field_application_args(Bytes::from_slice(SEL_GET_PLUGINS));
    itxn::field_application_args(keys.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<DynamicArray<PluginInfo>>()
}

pub fn grant_info(wallet: AppId, plugin: u64, caller: Address, escrow: String) -> PluginInfo {
    let mut keys = DynamicArray::<PluginKey>::new();
    keys.push(PluginKey {
        plugin,
        caller,
        escrow,
    });
    arc58_get_plugins(wallet, keys).get(0)
}

pub fn grant_start(wallet: AppId, plugin: u64, caller: Address, escrow: String) -> u64 {
    grant_info(wallet, plugin, caller, escrow).start
}

pub struct GrantContext {
    pub key: PluginKey,
    pub start: u64,
    pub caller_type: u64,
}

pub fn grant_context(wallet: AppId) -> GrantContext {
    let index = get_rekey_index(wallet);
    puya_sdk::logged_assert!(index < tx::group_index(), "errGctx");
    let rekey = puya_sdk::gtxn::AppCallTxn::from_group_index(index);
    puya_sdk::logged_assert!(
        rekey.app_id() == wallet
            && rekey.app_args(0) == Bytes::from_slice(SEL_REKEY_TO_PLUGIN)
            && intrinsics::btoi(rekey.app_args(1)) == global::current_application_id().0,
        "errGctx"
    );
    let (value, exists) =
        intrinsics::app_global_get_ex_bytes(wallet.0, Bytes::from_slice(KEY_CURRENT_PLUGIN));
    puya_sdk::logged_assert!(exists, "errGctx");
    let key = arc4::decode::<PluginKey>(value);
    puya_sdk::logged_assert!(key.plugin == global::current_application_id().0, "errGctx");
    puya_sdk::logged_assert!(
        get_spending_account(wallet).auth_address() == global::current_application_address(),
        "errGctx"
    );
    let start = grant_start(wallet, key.plugin, key.caller, key.escrow);
    puya_sdk::logged_assert!(start != 0, "errGctx");
    GrantContext {
        key,
        start,
        caller_type: intrinsics::btoi(rekey.app_args(2)),
    }
}

pub fn is_admin_approved(wallet: AppId, key: PluginKey) -> bool {
    if key.escrow.len() != 0 {
        return false;
    }
    if key.caller == wallet.address() {
        return true;
    }
    key.caller == Address::zero()
        && grant_info(wallet, key.plugin, key.caller, key.escrow).useExecutionKey
}

pub fn is_admin_grant(wallet: AppId, grant: &GrantContext) -> bool {
    grant.key.caller == wallet.address()
        && grant.key.escrow.len() == 0
        && grant.caller_type == CALLER_TYPE_ADMIN
}

pub fn is_admin_window(wallet: AppId, grant: &GrantContext) -> bool {
    if grant.key.caller == wallet.address() {
        is_admin_grant(wallet, grant)
    } else {
        is_admin_approved(wallet, grant.key)
    }
}

pub fn policy_body(wallet: AppId, grant: &GrantContext, registry: AppId) -> Bytes {
    let owner = policy_owner(wallet);
    let key = policy_record_key(grant.key.plugin, grant.key.caller, grant.key.escrow);
    let record = read_meta_record(registry, owner, key);
    puya_sdk::logged_assert!(
        record.exists && record.data.len() >= GRANT_POLICY_HEADER_BYTES,
        "errGpms"
    );
    puya_sdk::logged_assert!(record.data.extract_u64(0) == grant.start, "errGpst");
    record.data.extract_from(GRANT_POLICY_HEADER_BYTES)
}

// ============================================================================
// Social base / referral helpers
// ============================================================================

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

pub fn quote_referrer(dao: u64, hint: u64) -> Address {
    let factory = akita_app_list_u64(dao, 11);
    if !is_genuine_wallet(hint, factory) {
        return Address::zero();
    }
    let (referrer_bytes, exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(KEY_REFERRER));
    if exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        Address::zero()
    }
}

pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_len: u64) -> u64 {
    let rewards_app = akita_app_list_u64(dao, 1);
    let mut cost = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations_len;
    if asset != 0 && !AppId(rewards_app).address().is_opted_in_asset(AssetId(asset)) {
        cost += global::asset_opt_in_min_balance();
    }
    cost
}

pub fn referral_quote(dao: u64, wallet: AppId) -> u64 {
    let referrer = quote_referrer(dao, wallet.0);
    if referrer == Address::zero() {
        return 0;
    }
    let akta = akita_assets_u64(dao, 0);
    cost_instant_disbursement(dao, akta, 1)
}

pub fn tip_referral_quote(dao: u64, wallet: AppId, creator: Address) -> u64 {
    if creator == Address::zero() {
        0
    } else {
        referral_quote(dao, wallet)
    }
}

pub fn can_call_arc58_opt_in(dao: u64, wallet: u64) -> bool {
    let optin_plugin = app_global_bytes(dao, KEY_PLUGIN_APP_LIST).extract_u64(0);
    let optin_sel = FixedBytes::<4>::from_const_bytes(SEL_OPTIN_PLUGIN_OPT_IN);
    AbiCall::new(AppId(wallet), SEL_CAN_CALL)
        .args((
            optin_plugin,
            CALLER_TYPE_GLOBAL,
            Address::zero(),
            String::empty(),
            optin_sel,
        ))
        .submit_ret::<bool>()
}

pub fn check_tip_mbr_requirements(dao: u64, creator: Address, wallet: u64) -> tipMBRInfo {
    let akta = akita_assets_u64(dao, 0);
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

// ============================================================================
// Inner transaction helpers
// ============================================================================

#[inline(always)]
pub fn emit_payment(
    first: bool,
    with_sender: bool,
    sender: Address,
    receiver: Address,
    amount: u64,
    with_rekey: bool,
    rekey_to: Address,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_asset_transfer(
    first: bool,
    with_sender: bool,
    sender: Address,
    asset: AssetId,
    receiver: Address,
    amount: u64,
    with_rekey: bool,
    rekey_to: Address,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_app_call(
    first: bool,
    app_id: AppId,
    selector: &[u8; 4],
    with_sender: bool,
    sender: Address,
    with_rekey: bool,
    rekey_to: Address,
    fee: u64,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_id);
    itxn::field_application_args(Bytes::from_slice(selector));
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(fee);
}

#[inline(always)]
pub fn emit_gate_must_check_for(
    first: bool,
    sender: Address,
    gate_id: u64,
    ctx_encoded: Bytes,
    id: u64,
    args_encoded: Bytes,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(gate_id));
    itxn::field_sender(sender);
    itxn::field_application_args(Bytes::from_slice(SEL_GATE_MUST_CHECK_FOR));
    itxn::field_application_args(ctx_encoded);
    itxn::field_application_args(intrinsics::itob(id));
    itxn::field_application_args(args_encoded);
    itxn::field_fee(0);
}

#[inline(always)]
pub fn push_arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}

#[inline(always)]
pub fn submit_inner() {
    intrinsics::itxn_submit();
}

#[inline(always)]
pub fn abi_return<T: Arc4Codec>() -> T {
    arc4::abi_return::<T>()
}

#[inline(always)]
pub fn calc_percent(a: u64, p: u64) -> u64 {
    puya_sdk::assert_msg(p <= DIVISOR, "errIpct");
    let (hi, lo) = puya_sdk::ops::mulw(a, p);
    let (q_hi, q_lo, _, _) = puya_sdk::ops::divmodw(hi, lo, 0, DIVISOR);
    assert(q_hi == 0);
    q_lo
}

pub fn get_escrow_info(wallet: AppId, escrow: String) -> EscrowInfo {
    let mut names = DynamicArray::<String>::new();
    names.push(escrow);
    emit_app_call(true, wallet, SEL_GET_ESCROWS, false, Address::zero(), false, Address::zero(), 0);
    push_arg(names);
    submit_inner();
    let infos: DynamicArray<EscrowInfo> = abi_return();
    infos.get(0)
}

// ============================================================================
// Shared Akita base contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`): shared by
/// `RevenueManagerPlugin` and `AkitaSocialPlugin` through the state trait.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<AppId>;
}

/// `AkitaBaseContract` methods; default bodies reach the shared `AkitaBaseState` getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: AppId) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akita_dao().get()).address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    fn opUp(&self) {}
}
