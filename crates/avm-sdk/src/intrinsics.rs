//! Low-level AVM intrinsic stubs intercepted by `rustc_codegen_avm` during MIR lowering.
//!
//! Each function is annotated with `#[avm_macros::intrinsic("<name>")]` (expanding to
//! `#[inline(never)] #[doc(alias = "__avm_intrinsic:<name>")]`). Its body is never
//! lowered; calls emit the corresponding TEAL v11 opcode sequence directly.

use crate::types::{Address, AppId, Arc4UInt128, AssetId, Bytes, FixedBytes, String, UInt512};

// --- Control flow & logging ---

#[avm_macros::intrinsic("abort")]
pub fn abort() -> ! {
    unreachable!()
}

#[avm_macros::intrinsic("assert")]
pub fn assert(_cond: bool) {
    unreachable!()
}

#[avm_macros::intrinsic("log")]
pub fn log(_msg: Bytes) {
    unreachable!()
}

// --- Zero-cost type identity / packed struct conversions ---

#[avm_macros::intrinsic("identity")]
pub fn pack_to_bytes<T>(_val: T) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn unpack_from_bytes<T>(_bytes: Bytes) -> T {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn bytes_as_address(_b: Bytes) -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn address_as_bytes(_a: Address) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn bytes_as_string(_b: Bytes) -> String {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn string_as_bytes(_s: String) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn bytes_as_uint512(_b: Bytes) -> UInt512 {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn uint512_as_bytes(_u: UInt512) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn bytes_as_fixed<const N: usize>(_b: Bytes) -> FixedBytes<N> {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn fixed_as_bytes<const N: usize>(_f: FixedBytes<N>) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn bytes_as_arc4_u128(_b: Bytes) -> Arc4UInt128 {
    unreachable!()
}

#[avm_macros::intrinsic("identity")]
pub fn arc4_u128_as_bytes(_u: Arc4UInt128) -> Bytes {
    unreachable!()
}

// --- Byte operations ---

#[avm_macros::intrinsic("bytes_from_slice")]
pub fn bytes_from_slice(_s: &[u8]) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_from_str")]
pub fn bytes_from_str(_s: &str) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_empty")]
pub fn bytes_empty() -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_len")]
pub fn bytes_len(_b: Bytes) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_concat")]
pub fn bytes_concat(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_extract3")]
pub fn bytes_extract3(_b: Bytes, _start: u64, _len: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_extract_from")]
pub fn bytes_extract_from(_b: Bytes, _start: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_replace3")]
pub fn bytes_replace3(_b: Bytes, _start: u64, _replacement: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_substring3")]
pub fn bytes_substring3(_b: Bytes, _start: u64, _end: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_getbyte")]
pub fn bytes_getbyte(_b: Bytes, _idx: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_setbyte")]
pub fn bytes_setbyte(_b: Bytes, _idx: u64, _val: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("getbit")]
pub fn getbit_bytes(_b: Bytes, _idx: u64) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("setbit")]
pub fn setbit_bytes(_b: Bytes, _idx: u64, _val: bool) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("getbit")]
pub fn getbit_u64(_v: u64, _idx: u64) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("setbit")]
pub fn setbit_u64(_v: u64, _idx: u64, _val: bool) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bitlen")]
pub fn bitlen_u64(_v: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bitlen")]
pub fn bitlen_bytes(_b: Bytes) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("base64_decode_std")]
pub fn base64_decode_std(_b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("base64_decode_url")]
pub fn base64_decode_url(_b: Bytes) -> Bytes {
    unreachable!()
}

// --- Uint64 math & shift ops ---

#[avm_macros::intrinsic("exp")]
pub fn exp(_base: u64, _pow: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("sqrt")]
pub fn sqrt(_v: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("addw")]
pub fn addw(_a: u64, _b: u64) -> (u64, u64) {
    unreachable!()
}

#[avm_macros::intrinsic("shl")]
pub fn shl(_a: u64, _b: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("shr")]
pub fn shr(_a: u64, _b: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("select")]
pub fn select_u64(_when_false: u64, _when_true: u64, _cond: bool) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("select")]
pub fn select_bytes(_when_false: Bytes, _when_true: Bytes, _cond: bool) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_bzero")]
pub fn bytes_bzero(_len: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_extract_u64")]
pub fn bytes_extract_u64(_b: Bytes, _offset: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_extract_u32")]
pub fn bytes_extract_u32(_b: Bytes, _offset: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_extract_u16")]
pub fn bytes_extract_u16(_b: Bytes, _offset: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_eq")]
pub fn bytes_eq(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("bytes_ne")]
pub fn bytes_ne(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("itob")]
pub fn itob(_v: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("btoi")]
pub fn btoi(_b: Bytes) -> u64 {
    unreachable!()
}

// --- Big-int byte arithmetic (UInt512) ---

#[avm_macros::intrinsic("b_add")]
pub fn b_add(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_sub")]
pub fn b_sub(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_mul")]
pub fn b_mul(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_div")]
pub fn b_div(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_mod")]
pub fn b_mod(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_sqrt")]
pub fn b_sqrt(_a: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_and")]
pub fn b_and(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_or")]
pub fn b_or(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_xor")]
pub fn b_xor(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_not")]
pub fn b_not(_a: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("b_lt")]
pub fn b_lt(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("b_le")]
pub fn b_le(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("b_gt")]
pub fn b_gt(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("b_ge")]
pub fn b_ge(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("b_eq")]
pub fn b_eq(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("b_ne")]
pub fn b_ne(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

// --- Global & Local state ---

#[avm_macros::intrinsic("app_global_get")]
pub fn app_global_get_u64(_key: Bytes) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_get")]
pub fn app_global_get_bytes(_key: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_get_ex")]
pub fn app_global_get_ex_u64(_app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_get_ex")]
pub fn app_global_get_ex_bytes(_app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_put")]
pub fn app_global_put_u64(_key: Bytes, _val: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_put")]
pub fn app_global_put_bytes(_key: Bytes, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_global_del")]
pub fn app_global_del(_key: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get")]
pub fn app_local_get_u64(_account: Address, _key: Bytes) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get")]
pub fn app_local_get_bytes(_account: Address, _key: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_u64(_account: Address, _app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_bytes(_account: Address, _app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_put")]
pub fn app_local_put_u64(_account: Address, _key: Bytes, _val: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_put")]
pub fn app_local_put_bytes(_account: Address, _key: Bytes, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_del")]
pub fn app_local_del(_account: Address, _key: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get")]
pub fn app_local_get_offset_u64(_account: u64, _key: Bytes) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get")]
pub fn app_local_get_offset_bytes(_account: u64, _key: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_offset_u64(_account: u64, _app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_offset_bytes(_account: u64, _app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_put")]
pub fn app_local_put_offset_u64(_account: u64, _key: Bytes, _val: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_put")]
pub fn app_local_put_offset_bytes(_account: u64, _key: Bytes, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_local_del")]
pub fn app_local_del_offset(_account: u64, _key: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_opted_in")]
pub fn app_opted_in(_account: Address, _app_id: u64) -> bool {
    unreachable!()
}

// --- Box storage ---

#[avm_macros::intrinsic("box_create")]
pub fn box_create(_name: Bytes, _size: u64) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("box_extract")]
pub fn box_extract(_name: Bytes, _start: u64, _len: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("box_replace")]
pub fn box_replace(_name: Bytes, _start: u64, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("box_del")]
pub fn box_del(_name: Bytes) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("box_len")]
pub fn box_len(_name: Bytes) -> (u64, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("box_get")]
pub fn box_get(_name: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("box_put")]
pub fn box_put(_name: Bytes, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("box_resize")]
pub fn box_resize(_name: Bytes, _new_size: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("box_splice")]
pub fn box_splice(_name: Bytes, _start: u64, _del_len: u64, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("app_box_put")]
pub fn app_box_put(_app_id: u64, _name: Bytes, _val: Bytes) {
    unreachable!()
}

// --- Transaction fields ---

#[avm_macros::intrinsic("txn_sender")]
pub fn txn_sender() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("txn_fee")]
pub fn txn_fee() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_amount")]
pub fn txn_amount() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_receiver")]
pub fn txn_receiver() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("txn_application_id")]
pub fn txn_application_id() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_on_completion")]
pub fn txn_on_completion() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_num_app_args")]
pub fn txn_num_app_args() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_num_accounts")]
pub fn txn_num_accounts() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_app_arg")]
pub fn txn_app_arg(_index: u64) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("txn_accounts")]
pub fn txn_accounts(_index: u64) -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("txn_assets")]
pub fn txn_assets(_index: u64) -> AssetId {
    unreachable!()
}

#[avm_macros::intrinsic("txn_applications")]
pub fn txn_applications(_index: u64) -> AppId {
    unreachable!()
}

#[avm_macros::intrinsic("txn_reject_version")]
pub fn txn_reject_version() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_first_valid")]
pub fn txn_first_valid() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_last_valid")]
pub fn txn_last_valid() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_note")]
pub fn txn_note() -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("txn_group_index")]
pub fn txn_group_index() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_type_enum")]
pub fn txn_type_enum() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_xfer_asset")]
pub fn txn_xfer_asset() -> AssetId {
    unreachable!()
}

#[avm_macros::intrinsic("txn_asset_amount")]
pub fn txn_asset_amount() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("txn_asset_receiver")]
pub fn txn_asset_receiver() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("txn_rekey_to")]
pub fn txn_rekey_to() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("txn_tx_id")]
pub fn txn_tx_id() -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("gtxn_sender")]
pub fn gtxn_sender(_group_idx: u64) -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("gtxn_amount")]
pub fn gtxn_amount(_group_idx: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("gtxn_receiver")]
pub fn gtxn_receiver(_group_idx: u64) -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("gtxn_type_enum")]
pub fn gtxn_type_enum(_group_idx: u64) -> u64 {
    unreachable!()
}

// --- Global fields ---

#[avm_macros::intrinsic("global_round")]
pub fn global_round() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("global_latest_timestamp")]
pub fn global_latest_timestamp() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("global_current_application_id")]
pub fn global_current_application_id() -> AppId {
    unreachable!()
}

#[avm_macros::intrinsic("global_current_application_address")]
pub fn global_current_application_address() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("global_creator_address")]
pub fn global_creator_address() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("global_zero_address")]
pub fn global_zero_address() -> Address {
    unreachable!()
}

#[avm_macros::intrinsic("global_group_size")]
pub fn global_group_size() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("global_min_txn_fee")]
pub fn global_min_txn_fee() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("global_min_balance")]
pub fn global_min_balance() -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("global_opcode_budget")]
pub fn global_opcode_budget() -> u64 {
    unreachable!()
}

// --- Inner transactions ---

#[avm_macros::intrinsic("itxn_begin")]
pub fn itxn_begin() {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_next")]
pub fn itxn_next() {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_submit")]
pub fn itxn_submit() {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_type_enum")]
pub fn itxn_field_type_enum(_v: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_receiver")]
pub fn itxn_field_receiver(_v: Address) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_amount")]
pub fn itxn_field_amount(_v: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_fee")]
pub fn itxn_field_fee(_v: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_note")]
pub fn itxn_field_note(_v: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_on_completion")]
pub fn itxn_field_on_completion(_v: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_approval_program")]
pub fn itxn_field_approval_program(_v: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_clear_state_program")]
pub fn itxn_field_clear_state_program(_v: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_xfer_asset")]
pub fn itxn_field_xfer_asset(_v: AssetId) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_asset_receiver")]
pub fn itxn_field_asset_receiver(_v: Address) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_asset_amount")]
pub fn itxn_field_asset_amount(_v: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_application_id")]
pub fn itxn_field_application_id(_v: AppId) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_application_args")]
pub fn itxn_field_application_args(_v: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_config_asset_default_frozen")]
pub fn itxn_field_config_asset_default_frozen(_v: bool) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_field_nonparticipation")]
pub fn itxn_field_nonparticipation(_v: bool) {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_created_application_id")]
pub fn itxn_created_application_id() -> AppId {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_created_asset_id")]
pub fn itxn_created_asset_id() -> AssetId {
    unreachable!()
}

#[avm_macros::intrinsic("itxn_last_log")]
pub fn itxn_last_log() -> Bytes {
    unreachable!()
}

// --- Scratch slots ---

#[avm_macros::intrinsic("scratch_store")]
pub fn scratch_store_u64(_slot: u64, _val: u64) {
    unreachable!()
}

#[avm_macros::intrinsic("scratch_store")]
pub fn scratch_store_bytes(_slot: u64, _val: Bytes) {
    unreachable!()
}

#[avm_macros::intrinsic("scratch_load")]
pub fn scratch_load_u64(_slot: u64) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("scratch_load")]
pub fn scratch_load_bytes(_slot: u64) -> Bytes {
    unreachable!()
}

// --- Crypto & account/asset queries ---

#[avm_macros::intrinsic("sha256")]
pub fn sha256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("sha512_256")]
pub fn sha512_256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("sha3_256")]
pub fn sha3_256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("keccak256")]
pub fn keccak256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("ed25519verify_bare")]
pub fn ed25519_verify_bare(_data: Bytes, _sig: Bytes, _pk: Address) -> bool {
    unreachable!()
}

#[avm_macros::intrinsic("balance")]
pub fn account_balance(_account: Address) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("min_balance")]
pub fn account_min_balance(_account: Address) -> u64 {
    unreachable!()
}

#[avm_macros::intrinsic("asset_holding_balance")]
pub fn asset_holding_balance(_account: Address, _asset: AssetId) -> (u64, bool) {
    unreachable!()
}

#[avm_macros::intrinsic("asset_holding_frozen")]
pub fn asset_holding_frozen(_account: Address, _asset: AssetId) -> (bool, bool) {
    unreachable!()
}

// --- Compile-time ARC-4 / ARC-28 selector resolution ---

#[avm_macros::intrinsic("arc4_method_selector")]
pub fn arc4_method_selector<F>(_method: F) -> Bytes {
    unreachable!()
}

#[avm_macros::intrinsic("arc28_event_selector")]
pub fn arc28_event_selector<E>() -> Bytes {
    unreachable!()
}
