//! Shared constants, ARC-4 structs, selectors and helpers for the Akita Gate parity ports
//! (`gates/base.ts`, `gates/constants.ts`, `gates/errors.ts`, `gates/types.ts`,
//! `utils/principal.ts`, `utils/functions.ts`, `utils/operators.ts`).

#![allow(dead_code, non_upper_case_globals, non_snake_case)]

use puya_sdk::arc4::{self, UInt8};
use puya_sdk::{
    Address, AppId, Array, Bytes, FixedBytes, GlobalState, String, crypto, global, intrinsics,
    ops, tx,
};

// ============================================================================
// Constants
// ============================================================================

pub const GateMustCheckAbiMethod: &str = "mustCheck(address,uint64,byte[][])void";
pub const GateMustCheckForAbiMethod: &str =
    "mustCheckFor((address,uint64,address),uint64,byte[][])void";

pub const GateGlobalStateKeyCursor: &[u8] = b"gate_cursor";
pub const GateGlobalStateKeyRegistryCursor: &[u8] = b"registry_cursor";
pub const GateGlobalStateKeyRegistrationShape: &[u8] = b"registration_shape";
pub const GateGlobalStateKeyCheckShape: &[u8] = b"check_shape";
pub const GateGlobalStateKeyLegacyCutoff: &[u8] = b"legacy_cutoff";
pub const GateGlobalStateKeyImportsSealed: &[u8] = b"imports_sealed";

pub const GateBoxPrefixAppRegistry: &[u8] = b"a";
pub const GateBoxPrefixGateRegistry: &[u8] = b"g";
pub const GateBoxPrefixSubGates: &[u8] = b"s";

pub const OperatorAndValueByteLength: u64 = 9;
pub const AssetGateRegistryInfoByteLength: u64 = 17;

pub const OperatorAndValueRegistryMBR: u64 = 9_300;
pub const UserOperatorValueRegistryMBR: u64 = 22_100;
pub const MinMetaMerkleRegistryMBR: u64 = 18_500;
pub const FirstGateV2ID: u64 = 4_294_967_296;
pub const MaxGateFilters: u64 = 8;
pub const MaxSubGateCost: u64 = 1_000_000;
pub const SubGateAllowlistMBR: u64 = 6_100;
pub const AssetGateRegistryMBR: u64 = 12_500;
pub const AkitaReferrerGateRegistryMBR: u64 = 18_900;
pub const GovernanceParticipationGateRegistryMBR: u64 = 12_100;
pub const GovernanceParticipationRegisterByteLength: u64 = 16;
pub const ModeratorActivityGateRegistryMBR: u64 = 12_100;
pub const ModeratorActivityRegisterByteLength: u64 = 16;
pub const ModeratorActivityMaxEpochsBack: u64 = 1;
pub const MinNFDRootGateRegistryMBR: u64 = 5_700;
pub const MaxRootLength: u64 = 64;
pub const PollGateRegistryMBR: u64 = 8_900;
pub const BoxCostPerBox: u64 = 2_500;
pub const BoxCostPerByte: u64 = 400;
pub const Uint64ByteLength: u64 = 8;
pub const AccountLength: u64 = 32;

pub const AND: u8 = 10;
pub const OR: u8 = 20;
pub const Equal: u64 = 10;
pub const NotEqual: u64 = 20;
pub const LessThan: u64 = 30;
pub const LessThanOrEqualTo: u64 = 40;
pub const GreaterThan: u64 = 50;
pub const GreaterThanOrEqualTo: u64 = 60;

pub const MerkleTreeTypeUnspecified: u64 = 0;
pub const MerkleTreeTypeCollection: u64 = 1;

pub const NFDGlobalStateKeysName: &[u8] = b"i.name";
pub const NFDMetaKeyVerifiedAddresses: &[u8] = b"v.caAlgo.0.as";
pub const PRINCIPAL_KEY_REFERRER: &[u8] = b"referrer";

// DAO global keys
pub const DAO_KEY_WALLET: &[u8] = b"wallet";
pub const DAO_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";

// ARC-65 error codes (`gates/errors.ts`)
pub const errGateFailed: &str = "errFgte";
pub const errInvalidPayment: &str = "errIpay";
pub const errNotAkitaDao: &str = "errNdao";
pub const errInvalidArgCount: &str = "errIarg";
pub const errInvalidRegistryArg: &str = "errIrga";
pub const errAppAlreadyExists: &str = "errEapp";
pub const errBadOperation: &str = "errBopr";
pub const errGateNotFound: &str = "errNgat";
pub const errInvalidLayer: &str = "errIlyr";
pub const errInvalidWalletId: &str = "errIwid";
pub const errInvalidSubGate: &str = "errIsgt";
pub const errSubGateCostTooHigh: &str = "errScst";
pub const errImportsClosed: &str = "errIcls";
pub const errInvalidGateID: &str = "errIgid";

// Cross-contract selectors.
#[inline(always)]
#[allow(non_snake_case)]
pub fn CHECK_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesACommonAbiMarker as AkitaGatesACommonAbi>::check)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn CHECK_FOR_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesACommonAbiMarker as AkitaGatesACommonAbi>::check_for)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn COST_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesACommonAbiMarker as AkitaGatesACommonAbi>::cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn REGISTER_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesACommonAbiMarker as AkitaGatesACommonAbi>::register)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn GET_ENTRY_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesACommonAbiMarker as AkitaGatesACommonAbi>::get_entry)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn ESCROW_GET_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn DAO_GET_GOVERNANCE_PARTICIPATION_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::get_governance_participation)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SOCIAL_GET_META_EXISTS_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_meta_exists)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SOCIAL_GET_META_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_meta)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn MODERATION_ACTIVITY_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ModeratorModerationAbiMarker as ModeratorModerationAbi>::moderator_activity)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn META_VERIFY_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::verify)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn NFD_REGISTRY_IS_VALID_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<NfdRegistryAbiMarker as NfdRegistryAbi>::is_valid_nfd_app_id)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn NFD_READ_FIELD_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<NfdAbiMarker as NfdAbi>::read_field)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn POLL_HAS_VOTED_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::has_voted)
}

// ============================================================================
// ARC-4 types
// ============================================================================

pub type GateArgs = Array<Bytes>;
pub type GateFilter = (u64, u64, arc4::UInt8);
pub type GateFilterEntry = (u64, u64, u64, arc4::UInt8);
pub type Proof = Array<FixedBytes<32>>;

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GateCtx {
    pub principal: Address,
    pub wallet: u64,
    pub spender: Address,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GateFilterEntryWithArgs {
    pub layer: u64,
    pub app: u64,
    pub registryEntry: u64,
    pub logicalOperator: UInt8,
    pub args: Bytes,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaReferrerGateRegistryInfo {
    pub referrer: Address,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AssetGateRegistryInfo {
    pub asset: u64,
    pub op: UInt8,
    pub value: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GovernanceParticipationGateRegistryInfo {
    pub withinSeconds: u64,
    pub minVotes: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ModeratorActivityGateRegistryInfo {
    pub minActions: u64,
    pub epochsBack: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MerkleAddressGateRegistryInfo {
    pub creator: Address,
    pub name: arc4::String,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MerkleAssetGateRegistryInfo {
    pub creator: Address,
    pub name: arc4::String,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MerkleAssetGateCheckParams {
    pub asset: u64,
    pub proof: Proof,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PollGateRegistryInfo {
    pub poll: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct OperatorAndValue {
    pub op: UInt8,
    pub value: u64,
}

// ============================================================================
// Helpers
// ============================================================================

/// Address of application `appId`, computed without needing the app as a resource
/// (`utils/principal.ts::appAddressOf`).
#[inline(always)]
pub fn app_address_of(app_id: u64) -> Address {
    Address::from_bytes_unchecked(crypto::sha512_256(
        Bytes::from_slice(b"appID").concat(Bytes::from_u64(app_id)),
    ))
}

/// Reads a u64 field from a DAO app-list global (`getExBytes` + `decodeArc4` field read).
#[inline(always)]
fn app_list_u64(dao: u64, key: &[u8], offset: u64) -> u64 {
    let (data, _exists) = intrinsics::app_global_get_ex_bytes(dao, Bytes::from_slice(key));
    data.extract_u64(offset)
}

/// `AkitaAppList.wallet` (offset 88).
#[inline(always)]
pub fn akita_app_list_wallet_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_AKITA_APP_LIST, 88)
}

/// `AkitaAppList.metaMerkles` (offset 72).
#[inline(always)]
pub fn akita_app_list_meta_merkles_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_AKITA_APP_LIST, 72)
}

/// `OtherAppList.nfdRegistry` (offset 8).
#[inline(always)]
pub fn other_app_list_nfd_registry_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_OTHER_APP_LIST, 8)
}

/// `OtherAppList.escrow` (offset 24).
#[inline(always)]
pub fn other_app_list_escrow_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_OTHER_APP_LIST, 24)
}

/// `OtherAppList.poll` (offset 32).
#[inline(always)]
pub fn other_app_list_poll_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_OTHER_APP_LIST, 32)
}

/// `AkitaSocialAppList.social` (offset 0).
#[inline(always)]
pub fn social_app_list_social_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 0)
}

/// `AkitaSocialAppList.moderation` (offset 24).
#[inline(always)]
pub fn social_app_list_moderation_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 24)
}

/// `AkitaBaseContract.getAkitaDAOWallet().address` (DAO global `wallet`, `AppParams.AppAddress`).
#[inline(always)]
pub fn dao_wallet_address(dao: u64) -> Address {
    let (wallet_id, _exists) = intrinsics::app_global_get_ex_u64(dao, Bytes::from_slice(DAO_KEY_WALLET));
    AppId(wallet_id).address()
}

/// `principal.ts::isGenuineWallet`.
#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

/// `Gates/contract.algo.ts` compare-operator switch shared by AssetGate / SocialActivityGate.
#[inline(always)]
pub fn compare_op(lhs: u64, op: UInt8, rhs: u64) -> bool {
    let op = op.as_u64();
    if op == Equal {
        lhs == rhs
    } else if op == NotEqual {
        lhs != rhs
    } else if op == LessThan {
        lhs < rhs
    } else if op == LessThanOrEqualTo {
        lhs <= rhs
    } else if op == GreaterThan {
        lhs > rhs
    } else if op == GreaterThanOrEqualTo {
        lhs >= rhs
    } else {
        false
    }
}

/// `bitLength(raw)` on a raw global-state value (polymorphic `bitlen`).
#[inline(always)]
pub fn bit_length_raw(raw: Bytes) -> u64 {
    ops::bitlen_bytes(raw)
}

#[inline(always)]
pub fn current_app_id() -> u64 {
    global::current_application_id().0
}

#[inline(always)]
pub fn sender() -> Address {
    tx::sender()
}

// ============================================================================
// Shared gate contract traits (state getters + method defaults)
// ============================================================================

/// Classic `AkitaBaseContract` storage (`version`, `akitaDAO`) shared by the gate contracts.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// Shared storage for the 17 full gate sub-gates.
#[puya_sdk::contract]
pub trait GateBaseState: AkitaBaseState {
    /// the registry id cursor
    #[state(name = "registryCursor")]
    fn registry_cursor(&self) -> GlobalState<u64>;

    /// the registration input shape
    #[state(name = "registrationShape")]
    fn registration_shape(&self) -> GlobalState<String>;

    /// the check input shape
    #[state(name = "checkShape")]
    fn check_shape(&self) -> GlobalState<String>;
}

/// Shared storage for `NFDGate` (no registry cursor).
#[puya_sdk::contract]
pub trait NFDGateState: AkitaBaseState {
    /// the registration input shape
    #[state(name = "registrationShape")]
    fn registration_shape(&self) -> GlobalState<String>;

    /// the check input shape
    #[state(name = "checkShape")]
    fn check_shape(&self) -> GlobalState<String>;
}

/// Classic Akita base methods used by `Gate` and `NFDGate`.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// Shared default methods for the 17 full gate sub-gates.
#[puya_sdk::contract]
pub trait GateBase: GateBaseState {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}

    /// Allocates the next registry id from the shared cursor.
    fn new_registry_id(&self) -> u64 {
        let id = self.registry_cursor().value();
        self.registry_cursor().set(id + 1);
        id
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaGatesACommonAbi {
    #[puya_sdk::method(name = "check")]
    fn check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::Bytes) -> bool;
    #[puya_sdk::method(name = "checkFor")]
    fn check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::Bytes) -> bool;
    #[puya_sdk::method(name = "cost")]
    fn cost(&self, arg0: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "register")]
    fn register(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "getEntry")]
    fn get_entry(&self, arg0: u64) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaGatesACommonAbiMarker;
impl AkitaGatesACommonAbi for AkitaGatesACommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DaoAbi {
    #[puya_sdk::method(name = "getGovernanceParticipation")]
    fn get_governance_participation(&self, arg0: puya_sdk::Address) -> (u64, u64, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct DaoAbiMarker;
impl DaoAbi for DaoAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowAbiMarker;
impl EscrowAbi for EscrowAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait MetaAbi {
    #[puya_sdk::method(name = "verify")]
    fn verify(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct MetaAbiMarker;
impl MetaAbi for MetaAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ModeratorModerationAbi {
    #[puya_sdk::method(name = "moderatorActivity")]
    fn moderator_activity(&self, arg0: puya_sdk::Address) -> (bool, u64, u64, u64, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct ModeratorModerationAbiMarker;
impl ModeratorModerationAbi for ModeratorModerationAbiMarker {}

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
pub trait PollAbi {
    #[puya_sdk::method(name = "hasVoted")]
    fn has_voted(&self, arg0: puya_sdk::Address) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct PollAbiMarker;
impl PollAbi for PollAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SocialAbi {
    #[puya_sdk::method(name = "getMetaExists")]
    fn get_meta_exists(&self, arg0: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "getMeta")]
    fn get_meta(&self, arg0: puya_sdk::Address) -> (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct SocialAbiMarker;
impl SocialAbi for SocialAbiMarker {}

