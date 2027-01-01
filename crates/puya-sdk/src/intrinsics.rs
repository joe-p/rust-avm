//! Low-level AVM intrinsic stubs intercepted by `rustc_codegen_puya` during MIR lowering.
//!
//! Each function is annotated with `#[puya_macros::intrinsic("<name>")]` (expanding to
//! `#[inline(never)] #[doc(alias = "__puya_intrinsic:<name>")]`). Its body is never
//! lowered; calls emit the corresponding TEAL v11 opcode sequence directly.

use crate::types::{Address, AppId, AssetId, BigUInt, Bytes, FixedBytes, String};

// --- Control flow & logging ---

#[puya_macros::intrinsic("abort")]
pub fn abort() -> ! {
    unreachable!()
}

#[puya_macros::intrinsic("assert")]
pub fn assert(_cond: bool) {
    unreachable!()
}

/// Assertion with a compile-time message emitted as a TEAL comment (matches puyapy
/// `assert cond, "message"`); does not log or change runtime failure semantics.
#[puya_macros::intrinsic("assert_msg")]
pub fn assert_msg(_cond: bool, _msg: &'static str) {
    unreachable!()
}

#[puya_macros::intrinsic("log")]
pub fn log(_msg: Bytes) {
    unreachable!()
}

// --- Zero-cost type identity / packed struct conversions ---

#[puya_macros::intrinsic("identity")]
pub fn pack_to_bytes<T>(_val: T) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn unpack_from_bytes<T>(_bytes: Bytes) -> T {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn bytes_as_address(_b: Bytes) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn address_as_bytes(_a: Address) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn bytes_as_string(_b: Bytes) -> String {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn string_as_bytes(_s: String) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn bytes_as_biguint(_b: Bytes) -> BigUInt {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn biguint_as_bytes(_u: BigUInt) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn bytes_as_fixed<const N: usize>(_b: Bytes) -> FixedBytes<N> {
    unreachable!()
}

#[puya_macros::intrinsic("identity")]
pub fn fixed_as_bytes<const N: usize>(_f: FixedBytes<N>) -> Bytes {
    unreachable!()
}

// --- High-level ARC-4 encode/decode bridge ---
//
// These private stubs are only called from generated `#[arc4_struct]` / tuple
// `Arc4Codec` implementations. `rustc_codegen_puya` lowers them to Puya IR
// `BytesEncode` / `DecodeBytes` nodes using Rust-type-derived encoding metadata,
// enabling round-trip elimination of encode(decode(raw)) pairs. Strict validation
// stays outside the structural bridge (performed before decode by `arc4_decode`).

#[puya_macros::intrinsic("arc4_encode_bridge")]
pub fn arc4_encode_bridge<T>(_val: T) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_decode_bridge")]
pub fn arc4_decode_bridge<T>(_bytes: Bytes) -> T {
    unreachable!()
}

// --- High-level box read/write bridge ---
//
// These private stubs lower to Puya IR `BoxRead` / `BoxWrite` aggregate nodes so
// Puya's box optimization passes (aggregate box op replacement, existence-assert
// minimization, box read/write forwarding) can reason about whole-box values.

#[puya_macros::intrinsic("box_read_bridge")]
pub fn box_read_bridge<T>(_key: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("box_write_bridge")]
pub fn box_write_bridge(_key: Bytes, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("box_write_dynamic_bridge")]
pub fn box_write_dynamic_bridge(_key: Bytes, _val: Bytes) {
    unreachable!()
}

// --- High-level ARC-4 array aggregate bridge ---
//
// These lower to Puya IR `ArrayLength`/`ExtractValue`/`ReplaceValue`/`ArrayConcat`/
// `ArrayPop` nodes using the statically known array encoding derived from the type
// argument, allowing Puya's aggregate and box-fusion passes to operate on array
// mutations. Only used for encodings supported by the bridge; callers keep raw byte
// helper fallbacks for dynamic-element arrays.

#[puya_macros::intrinsic("arc4_array_extract_bridge")]
pub fn arc4_array_extract_bridge<A>(_data: Bytes, _idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_array_body_extract_bridge")]
pub fn arc4_array_body_extract_bridge<A>(_body: Bytes, _idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_bool_array_extract_bridge")]
pub fn arc4_bool_array_extract_bridge<A>(_data: Bytes, _idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_array_replace_bridge")]
pub fn arc4_array_replace_bridge<A>(_data: Bytes, _idx: u64, _val: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_bool_array_replace_bridge")]
pub fn arc4_bool_array_replace_bridge<A>(_data: Bytes, _idx: u64, _val: bool) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_array_concat_bridge")]
pub fn arc4_array_concat_bridge<A>(_base: Bytes, _items: Bytes, _num_items: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc4_array_extend_bridge")]
pub fn arc4_array_extend_bridge<A>(_base: Bytes, _other: Bytes) -> Bytes {
    unreachable!()
}


#[puya_macros::intrinsic("arc4_array_pop_bridge")]
pub fn arc4_array_pop_bridge<A>(_base: Bytes) -> Bytes {
    unreachable!()
}

// --- Byte operations ---

#[puya_macros::intrinsic("bytes_from_slice")]
pub fn bytes_from_slice(_s: &[u8]) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_from_str")]
pub fn bytes_from_str(_s: &str) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_empty")]
pub fn bytes_empty() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_len")]
pub fn bytes_len(_b: Bytes) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_concat")]
pub fn bytes_concat(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_extract3")]
pub fn bytes_extract3(_b: Bytes, _start: u64, _len: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_extract_from")]
pub fn bytes_extract_from(_b: Bytes, _start: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_replace3")]
pub fn bytes_replace3(_b: Bytes, _start: u64, _replacement: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_substring3")]
pub fn bytes_substring3(_b: Bytes, _start: u64, _end: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_getbyte")]
pub fn bytes_getbyte(_b: Bytes, _idx: u64) -> u8 {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_setbyte")]
pub fn bytes_setbyte(_b: Bytes, _idx: u64, _val: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("getbit")]
pub fn getbit_bytes(_b: Bytes, _idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("setbit")]
pub fn setbit_bytes(_b: Bytes, _idx: u64, _val: bool) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("getbit")]
pub fn getbit_u64(_v: u64, _idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("setbit")]
pub fn setbit_u64(_v: u64, _idx: u64, _val: bool) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("bitlen")]
pub fn bitlen_u64(_v: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("bitlen")]
pub fn bitlen_bytes(_b: Bytes) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("base64_decode_std")]
pub fn base64_decode_std(_b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("base64_decode_url")]
pub fn base64_decode_url(_b: Bytes) -> Bytes {
    unreachable!()
}

// --- Uint64 math & shift ops ---

#[puya_macros::intrinsic("exp")]
pub fn exp(_base: u64, _pow: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("sqrt")]
pub fn sqrt(_v: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("addw")]
pub fn addw(_a: u64, _b: u64) -> (u64, u64) {
    unreachable!()
}

#[puya_macros::intrinsic("mulw")]
pub fn mulw(_a: u64, _b: u64) -> (u64, u64) {
    unreachable!()
}

#[puya_macros::intrinsic("expw")]
pub fn expw(_a: u64, _b: u64) -> (u64, u64) {
    unreachable!()
}

#[puya_macros::intrinsic("divmodw")]
pub fn divmodw(_a_hi: u64, _a_lo: u64, _b_hi: u64, _b_lo: u64) -> (u64, u64, u64, u64) {
    unreachable!()
}

#[puya_macros::intrinsic("shl")]
pub fn shl(_a: u64, _b: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("shr")]
pub fn shr(_a: u64, _b: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("select")]
pub fn select_u64(_when_false: u64, _when_true: u64, _cond: bool) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("select")]
pub fn select_bytes(_when_false: Bytes, _when_true: Bytes, _cond: bool) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_bzero")]
pub fn bytes_bzero(_len: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_extract_u64")]
pub fn bytes_extract_u64(_b: Bytes, _offset: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_extract_u32")]
pub fn bytes_extract_u32(_b: Bytes, _offset: u64) -> u32 {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_extract_u16")]
pub fn bytes_extract_u16(_b: Bytes, _offset: u64) -> u16 {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_eq")]
pub fn bytes_eq(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("bytes_ne")]
pub fn bytes_ne(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("itob")]
pub fn itob(_v: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("btoi")]
pub fn btoi(_b: Bytes) -> u64 {
    unreachable!()
}

// --- Big-int byte arithmetic (BigUInt) ---

#[puya_macros::intrinsic("b_add")]
pub fn b_add(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_sub")]
pub fn b_sub(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_mul")]
pub fn b_mul(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_div")]
pub fn b_div(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_mod")]
pub fn b_mod(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_sqrt")]
pub fn b_sqrt(_a: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_and")]
pub fn b_and(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_or")]
pub fn b_or(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_xor")]
pub fn b_xor(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_not")]
pub fn b_not(_a: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("b_lt")]
pub fn b_lt(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("b_le")]
pub fn b_le(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("b_gt")]
pub fn b_gt(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("b_ge")]
pub fn b_ge(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("b_eq")]
pub fn b_eq(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("b_ne")]
pub fn b_ne(_a: Bytes, _b: Bytes) -> bool {
    unreachable!()
}

// --- Global & Local state ---

#[puya_macros::intrinsic("app_global_get")]
pub fn app_global_get_u64(_key: Bytes) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_get")]
pub fn app_global_get_bytes(_key: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_get_ex")]
pub fn app_global_get_ex_u64(_app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_get_ex")]
pub fn app_global_get_ex_bytes(_app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_put")]
pub fn app_global_put_u64(_key: Bytes, _val: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_put")]
pub fn app_global_put_bytes(_key: Bytes, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_global_del")]
pub fn app_global_del(_key: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get")]
pub fn app_local_get_u64(_account: Address, _key: Bytes) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get")]
pub fn app_local_get_bytes(_account: Address, _key: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_u64(_account: Address, _app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_bytes(_account: Address, _app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_put")]
pub fn app_local_put_u64(_account: Address, _key: Bytes, _val: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_put")]
pub fn app_local_put_bytes(_account: Address, _key: Bytes, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_del")]
pub fn app_local_del(_account: Address, _key: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get")]
pub fn app_local_get_offset_u64(_account: u64, _key: Bytes) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get")]
pub fn app_local_get_offset_bytes(_account: u64, _key: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_offset_u64(_account: u64, _app_id: u64, _key: Bytes) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_get_ex")]
pub fn app_local_get_ex_offset_bytes(_account: u64, _app_id: u64, _key: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_put")]
pub fn app_local_put_offset_u64(_account: u64, _key: Bytes, _val: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_put")]
pub fn app_local_put_offset_bytes(_account: u64, _key: Bytes, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_local_del")]
pub fn app_local_del_offset(_account: u64, _key: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_opted_in")]
pub fn app_opted_in(_account: Address, _app_id: u64) -> bool {
    unreachable!()
}

// --- Box storage ---

#[puya_macros::intrinsic("box_create")]
pub fn box_create(_name: Bytes, _size: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("box_extract")]
pub fn box_extract(_name: Bytes, _start: u64, _len: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("box_replace")]
pub fn box_replace(_name: Bytes, _start: u64, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("box_del")]
pub fn box_del(_name: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("box_len")]
pub fn box_len(_name: Bytes) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("box_get")]
pub fn box_get(_name: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("box_put")]
pub fn box_put(_name: Bytes, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("box_resize")]
pub fn box_resize(_name: Bytes, _new_size: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("box_splice")]
pub fn box_splice(_name: Bytes, _start: u64, _del_len: u64, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_put")]
pub fn app_box_put(_app_id: u64, _name: Bytes, _val: Bytes) {
    unreachable!()
}

// --- Transaction fields ---

#[puya_macros::intrinsic("txn_sender")]
pub fn txn_sender() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_fee")]
pub fn txn_fee() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_amount")]
pub fn txn_amount() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_receiver")]
pub fn txn_receiver() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_application_id")]
pub fn txn_application_id() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_on_completion")]
pub fn txn_on_completion() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_app_args")]
pub fn txn_num_app_args() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_accounts")]
pub fn txn_num_accounts() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_app_arg")]
pub fn txn_app_arg(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_accounts")]
pub fn txn_accounts(_index: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_assets")]
pub fn txn_assets(_index: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_applications")]
pub fn txn_applications(_index: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_reject_version")]
pub fn txn_reject_version() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_first_valid")]
pub fn txn_first_valid() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_last_valid")]
pub fn txn_last_valid() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_note")]
pub fn txn_note() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_group_index")]
pub fn txn_group_index() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_type_enum")]
pub fn txn_type_enum() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_xfer_asset")]
pub fn txn_xfer_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_asset_amount")]
pub fn txn_asset_amount() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_asset_receiver")]
pub fn txn_asset_receiver() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_rekey_to")]
pub fn txn_rekey_to() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_tx_id")]
pub fn txn_tx_id() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_sender")]
pub fn gtxn_sender(_group_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_amount")]
pub fn gtxn_amount(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_receiver")]
pub fn gtxn_receiver(_group_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_type_enum")]
pub fn gtxn_type_enum(_group_idx: u64) -> u64 {
    unreachable!()
}

// --- Global fields ---

#[puya_macros::intrinsic("global_round")]
pub fn global_round() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_latest_timestamp")]
pub fn global_latest_timestamp() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_current_application_id")]
pub fn global_current_application_id() -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("global_current_application_address")]
pub fn global_current_application_address() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("global_creator_address")]
pub fn global_creator_address() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("global_zero_address")]
pub fn global_zero_address() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("global_group_size")]
pub fn global_group_size() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_min_txn_fee")]
pub fn global_min_txn_fee() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_min_balance")]
pub fn global_min_balance() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_opcode_budget")]
pub fn global_opcode_budget() -> u64 {
    unreachable!()
}

// --- Inner transactions ---

#[puya_macros::intrinsic("itxn_begin")]
pub fn itxn_begin() {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_next")]
pub fn itxn_next() {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_submit")]
pub fn itxn_submit() {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_type_enum")]
pub fn itxn_field_type_enum(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_receiver")]
pub fn itxn_field_receiver(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_amount")]
pub fn itxn_field_amount(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_fee")]
pub fn itxn_field_fee(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_note")]
pub fn itxn_field_note(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_on_completion")]
pub fn itxn_field_on_completion(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_approval_program")]
pub fn itxn_field_approval_program(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_clear_state_program")]
pub fn itxn_field_clear_state_program(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_xfer_asset")]
pub fn itxn_field_xfer_asset(_v: AssetId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_asset_receiver")]
pub fn itxn_field_asset_receiver(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_asset_amount")]
pub fn itxn_field_asset_amount(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_application_id")]
pub fn itxn_field_application_id(_v: AppId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_application_args")]
pub fn itxn_field_application_args(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_default_frozen")]
pub fn itxn_field_config_asset_default_frozen(_v: bool) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_nonparticipation")]
pub fn itxn_field_nonparticipation(_v: bool) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_created_application_id")]
pub fn itxn_created_application_id() -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_created_asset_id")]
pub fn itxn_created_asset_id() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_last_log")]
pub fn itxn_last_log() -> Bytes {
    unreachable!()
}

// --- Scratch slots ---

#[puya_macros::intrinsic("scratch_store")]
pub fn scratch_store_u64(_slot: u64, _val: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("scratch_store")]
pub fn scratch_store_bytes(_slot: u64, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("scratch_load")]
pub fn scratch_load_u64(_slot: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("scratch_load")]
pub fn scratch_load_bytes(_slot: u64) -> Bytes {
    unreachable!()
}

// --- Crypto & account/asset queries ---

#[puya_macros::intrinsic("sha256")]
pub fn sha256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("sha512_256")]
pub fn sha512_256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("sha3_256")]
pub fn sha3_256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("keccak256")]
pub fn keccak256(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ed25519verify_bare")]
pub fn ed25519_verify_bare(_data: Bytes, _sig: Bytes, _pk: Address) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("balance")]
pub fn account_balance(_account: Address) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("min_balance")]
pub fn account_min_balance(_account: Address) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("asset_holding_balance")]
pub fn asset_holding_balance(_account: Address, _asset: AssetId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_holding_frozen")]
pub fn asset_holding_frozen(_account: Address, _asset: AssetId) -> (bool, bool) {
    unreachable!()
}

// --- Compile-time ARC-4 / ARC-28 selector resolution ---

#[puya_macros::intrinsic("arc4_method_selector")]
pub fn arc4_method_selector<F>(_method: F) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("arc28_event_selector")]
pub fn arc28_event_selector<E>() -> Bytes {
    unreachable!()
}

// --- Template variables ---

#[puya_macros::intrinsic("template_var_u64")]
pub fn template_var_u64(_name: &str) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("template_var_bytes")]
pub fn template_var_bytes(_name: &str) -> Bytes {
    unreachable!()
}

/// Typed variant of [`template_var_u64`]: lowers identically to the raw intrinsic while
/// carrying the declared Rust type argument `T` for ARC-56 template-variable metadata.
#[puya_macros::intrinsic("template_var_u64_typed")]
pub fn template_var_u64_typed<T>(_name: &str) -> u64 {
    unreachable!()
}

/// Typed variant of [`template_var_bytes`]: lowers identically to the raw intrinsic while
/// carrying the declared Rust type argument `T` for ARC-56 template-variable metadata.
#[puya_macros::intrinsic("template_var_bytes_typed")]
pub fn template_var_bytes_typed<T>(_name: &str) -> Bytes {
    unreachable!()
}

// --- Additional Txn fields ---

#[puya_macros::intrinsic("txn_type")]
pub fn txn_type() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_lease")]
pub fn txn_lease() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_first_valid_time")]
pub fn txn_first_valid_time() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_close_remainder_to")]
pub fn txn_close_remainder_to() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_logs")]
pub fn txn_logs(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_approval_program_pages")]
pub fn txn_approval_program_pages(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_clear_state_program_pages")]
pub fn txn_clear_state_program_pages(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_vote_pk")]
pub fn txn_vote_pk() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_selection_pk")]
pub fn txn_selection_pk() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_vote_first")]
pub fn txn_vote_first() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_vote_last")]
pub fn txn_vote_last() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_vote_key_dilution")]
pub fn txn_vote_key_dilution() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_asset_sender")]
pub fn txn_asset_sender() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_asset_close_to")]
pub fn txn_asset_close_to() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_approval_program")]
pub fn txn_approval_program() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_clear_state_program")]
pub fn txn_clear_state_program() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset")]
pub fn txn_config_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_total")]
pub fn txn_config_asset_total() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_decimals")]
pub fn txn_config_asset_decimals() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_default_frozen")]
pub fn txn_config_asset_default_frozen() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_unit_name")]
pub fn txn_config_asset_unit_name() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_name")]
pub fn txn_config_asset_name() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_url")]
pub fn txn_config_asset_url() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_metadata_hash")]
pub fn txn_config_asset_metadata_hash() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_manager")]
pub fn txn_config_asset_manager() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_reserve")]
pub fn txn_config_asset_reserve() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_freeze")]
pub fn txn_config_asset_freeze() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_config_asset_clawback")]
pub fn txn_config_asset_clawback() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_freeze_asset")]
pub fn txn_freeze_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_freeze_asset_account")]
pub fn txn_freeze_asset_account() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("txn_freeze_asset_frozen")]
pub fn txn_freeze_asset_frozen() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_applications")]
pub fn txn_num_applications() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_global_num_uint")]
pub fn txn_global_num_uint() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_global_num_byte_slice")]
pub fn txn_global_num_byte_slice() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_local_num_uint")]
pub fn txn_local_num_uint() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_local_num_byte_slice")]
pub fn txn_local_num_byte_slice() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_extra_program_pages")]
pub fn txn_extra_program_pages() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_nonparticipation")]
pub fn txn_nonparticipation() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_logs")]
pub fn txn_num_logs() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_created_asset_id")]
pub fn txn_created_asset_id() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_created_application_id")]
pub fn txn_created_application_id() -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("txn_last_log")]
pub fn txn_last_log() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_state_proof_pk")]
pub fn txn_state_proof_pk() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_approval_program_pages")]
pub fn txn_num_approval_program_pages() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("txn_num_clear_state_program_pages")]
pub fn txn_num_clear_state_program_pages() -> u64 {
    unreachable!()
}

// --- Complete GTxn scalar & array fields ---

#[puya_macros::intrinsic("gtxn_tx_id")]
pub fn gtxn_tx_id(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_fee")]
pub fn gtxn_fee(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_type")]
pub fn gtxn_type(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_note")]
pub fn gtxn_note(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_group_index")]
pub fn gtxn_group_index(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_first_valid")]
pub fn gtxn_first_valid(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_first_valid_time")]
pub fn gtxn_first_valid_time(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_last_valid")]
pub fn gtxn_last_valid(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_lease")]
pub fn gtxn_lease(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_rekey_to")]
pub fn gtxn_rekey_to(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_close_remainder_to")]
pub fn gtxn_close_remainder_to(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_vote_pk")]
pub fn gtxn_vote_pk(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_selection_pk")]
pub fn gtxn_selection_pk(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_vote_key_dilution")]
pub fn gtxn_vote_key_dilution(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_vote_first")]
pub fn gtxn_vote_first(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_vote_last")]
pub fn gtxn_vote_last(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_nonparticipation")]
pub fn gtxn_nonparticipation(_idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_state_proof_pk")]
pub fn gtxn_state_proof_pk(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset")]
pub fn gtxn_config_asset(_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_total")]
pub fn gtxn_config_asset_total(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_decimals")]
pub fn gtxn_config_asset_decimals(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_default_frozen")]
pub fn gtxn_config_asset_default_frozen(_idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_unit_name")]
pub fn gtxn_config_asset_unit_name(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_name")]
pub fn gtxn_config_asset_name(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_url")]
pub fn gtxn_config_asset_url(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_metadata_hash")]
pub fn gtxn_config_asset_metadata_hash(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_manager")]
pub fn gtxn_config_asset_manager(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_reserve")]
pub fn gtxn_config_asset_reserve(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_freeze")]
pub fn gtxn_config_asset_freeze(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_config_asset_clawback")]
pub fn gtxn_config_asset_clawback(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_xfer_asset")]
pub fn gtxn_xfer_asset(_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_asset_amount")]
pub fn gtxn_asset_amount(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_asset_sender")]
pub fn gtxn_asset_sender(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_asset_receiver")]
pub fn gtxn_asset_receiver(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_asset_close_to")]
pub fn gtxn_asset_close_to(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_freeze_asset")]
pub fn gtxn_freeze_asset(_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_freeze_asset_account")]
pub fn gtxn_freeze_asset_account(_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_freeze_asset_frozen")]
pub fn gtxn_freeze_asset_frozen(_idx: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_application_id")]
pub fn gtxn_application_id(_idx: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_on_completion")]
pub fn gtxn_on_completion(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_app_args")]
pub fn gtxn_num_app_args(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_accounts")]
pub fn gtxn_num_accounts(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_approval_program")]
pub fn gtxn_approval_program(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_clear_state_program")]
pub fn gtxn_clear_state_program(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_assets")]
pub fn gtxn_num_assets(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_applications")]
pub fn gtxn_num_applications(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_global_num_uint")]
pub fn gtxn_global_num_uint(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_global_num_byte_slice")]
pub fn gtxn_global_num_byte_slice(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_local_num_uint")]
pub fn gtxn_local_num_uint(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_local_num_byte_slice")]
pub fn gtxn_local_num_byte_slice(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_extra_program_pages")]
pub fn gtxn_extra_program_pages(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_last_log")]
pub fn gtxn_last_log(_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_logs")]
pub fn gtxn_num_logs(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_approval_program_pages")]
pub fn gtxn_num_approval_program_pages(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_num_clear_state_program_pages")]
pub fn gtxn_num_clear_state_program_pages(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_reject_version")]
pub fn gtxn_reject_version(_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_application_args")]
pub fn gtxna_application_args(_group_idx: u64, _arg_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_accounts")]
pub fn gtxna_accounts(_group_idx: u64, _arg_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_assets")]
pub fn gtxna_assets(_group_idx: u64, _arg_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_applications")]
pub fn gtxna_applications(_group_idx: u64, _arg_idx: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_logs")]
pub fn gtxna_logs(_group_idx: u64, _arg_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_approval_program_pages")]
pub fn gtxna_approval_program_pages(_group_idx: u64, _arg_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gtxna_clear_state_program_pages")]
pub fn gtxna_clear_state_program_pages(_group_idx: u64, _arg_idx: u64) -> Bytes {
    unreachable!()
}

// --- Group created IDs & cross-txn scratch ---

#[puya_macros::intrinsic("gaid")]
pub fn gaid(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gload")]
pub fn gload_u64(_group_idx: u64, _slot: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gload")]
pub fn gload_bytes(_group_idx: u64, _slot: u64) -> Bytes {
    unreachable!()
}

// --- Additional ITxn / GITxn fields ---

#[puya_macros::intrinsic("itxn_field_approval_program_pages")]
pub fn itxn_field_approval_program_pages(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_clear_state_program_pages")]
pub fn itxn_field_clear_state_program_pages(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_reject_version")]
pub fn itxn_field_reject_version(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_close_remainder_to")]
pub fn itxn_field_close_remainder_to(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_asset_sender")]
pub fn itxn_field_asset_sender(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_asset_close_to")]
pub fn itxn_field_asset_close_to(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_accounts")]
pub fn itxn_field_accounts(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_assets")]
pub fn itxn_field_assets(_v: AssetId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_applications")]
pub fn itxn_field_applications(_v: AppId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_num_app_args")]
pub fn itxn_num_app_args() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_application_args")]
pub fn itxna_application_args(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_logs")]
pub fn itxna_logs(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_num_app_args")]
pub fn gitxn_num_app_args(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxna_application_args")]
pub fn gitxna_application_args(_group_idx: u64, _arg_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_created_application_id")]
pub fn gitxn_created_application_id(_group_idx: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_created_asset_id")]
pub fn gitxn_created_asset_id(_group_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_last_log")]
pub fn gitxn_last_log(_group_idx: u64) -> Bytes {
    unreachable!()
}

// --- Additional Global fields (AVM 11+) ---

#[puya_macros::intrinsic("global_caller_application_id")]
pub fn global_caller_application_id() -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("global_caller_application_address")]
pub fn global_caller_application_address() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("global_asset_create_min_balance")]
pub fn global_asset_create_min_balance() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_asset_opt_in_min_balance")]
pub fn global_asset_opt_in_min_balance() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_genesis_hash")]
pub fn global_genesis_hash() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("global_payouts_enabled")]
pub fn global_payouts_enabled() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("global_payouts_go_online_fee")]
pub fn global_payouts_go_online_fee() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_payouts_percent")]
pub fn global_payouts_percent() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_payouts_min_balance")]
pub fn global_payouts_min_balance() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("global_payouts_max_balance")]
pub fn global_payouts_max_balance() -> u64 {
    unreachable!()
}

// --- Block fields (AVM 11 & AVM 13) ---

#[puya_macros::intrinsic("block_seed")]
pub fn block_seed(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_timestamp")]
pub fn block_timestamp(_round: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("block_proposer")]
pub fn block_proposer(_round: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("block_fees_collected")]
pub fn block_fees_collected(_round: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("block_bonus")]
pub fn block_bonus(_round: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("block_branch")]
pub fn block_branch(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_fee_sink")]
pub fn block_fee_sink(_round: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("block_protocol")]
pub fn block_protocol(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_txn_counter")]
pub fn block_txn_counter(_round: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("block_proposer_payout")]
pub fn block_proposer_payout(_round: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("block_branch512")]
pub fn block_branch512(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_sha512_256_txn_commitment")]
pub fn block_sha512_256_txn_commitment(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_sha256_txn_commitment")]
pub fn block_sha256_txn_commitment(_round: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("block_sha512_txn_commitment")]
pub fn block_sha512_txn_commitment(_round: u64) -> Bytes {
    unreachable!()
}

// --- Account params (acct_params_get) ---

#[puya_macros::intrinsic("acct_params_balance")]
pub fn acct_params_balance(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_min_balance")]
pub fn acct_params_min_balance(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_auth_addr")]
pub fn acct_params_auth_addr(_account: Address) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_num_uint")]
pub fn acct_params_total_num_uint(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_num_byte_slice")]
pub fn acct_params_total_num_byte_slice(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_extra_app_pages")]
pub fn acct_params_total_extra_app_pages(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_apps_created")]
pub fn acct_params_total_apps_created(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_apps_opted_in")]
pub fn acct_params_total_apps_opted_in(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_assets_created")]
pub fn acct_params_total_assets_created(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_assets")]
pub fn acct_params_total_assets(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_boxes")]
pub fn acct_params_total_boxes(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_total_box_bytes")]
pub fn acct_params_total_box_bytes(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_incentive_eligible")]
pub fn acct_params_incentive_eligible(_account: Address) -> (bool, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_last_proposed")]
pub fn acct_params_last_proposed(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("acct_params_last_heartbeat")]
pub fn acct_params_last_heartbeat(_account: Address) -> (u64, bool) {
    unreachable!()
}

// --- Voter params (AVM 11) ---

#[puya_macros::intrinsic("voter_params_balance")]
pub fn voter_params_balance(_account: Address) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("voter_params_balance")]
pub fn voter_params_balance_offset(_account: u64) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("voter_params_incentive_eligible")]
pub fn voter_params_incentive_eligible(_account: Address) -> (bool, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("voter_params_incentive_eligible")]
pub fn voter_params_incentive_eligible_offset(_account: u64) -> (bool, bool) {
    unreachable!()
}

// --- Asset params (asset_params_get) ---

#[puya_macros::intrinsic("asset_params_total")]
pub fn asset_params_total(_asset: AssetId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_decimals")]
pub fn asset_params_decimals(_asset: AssetId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_default_frozen")]
pub fn asset_params_default_frozen(_asset: AssetId) -> (bool, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_unit_name")]
pub fn asset_params_unit_name(_asset: AssetId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_name")]
pub fn asset_params_name(_asset: AssetId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_url")]
pub fn asset_params_url(_asset: AssetId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_metadata_hash")]
pub fn asset_params_metadata_hash(_asset: AssetId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_manager")]
pub fn asset_params_manager(_asset: AssetId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_reserve")]
pub fn asset_params_reserve(_asset: AssetId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_freeze")]
pub fn asset_params_freeze(_asset: AssetId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_clawback")]
pub fn asset_params_clawback(_asset: AssetId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("asset_params_creator")]
pub fn asset_params_creator(_asset: AssetId) -> (Address, bool) {
    unreachable!()
}

// --- Application params (app_params_get / app_params_set) ---

#[puya_macros::intrinsic("app_params_get_approval_program")]
pub fn app_params_approval_program(_app: AppId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_clear_state_program")]
pub fn app_params_clear_state_program(_app: AppId) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_global_num_uint")]
pub fn app_params_global_num_uint(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_global_num_byte_slice")]
pub fn app_params_global_num_byte_slice(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_local_num_uint")]
pub fn app_params_local_num_uint(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_local_num_byte_slice")]
pub fn app_params_local_num_byte_slice(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_extra_program_pages")]
pub fn app_params_extra_program_pages(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_creator")]
pub fn app_params_creator(_app: AppId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_address")]
pub fn app_params_address(_app: AppId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_version")]
pub fn app_params_version(_app: AppId) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_size_sponsor")]
pub fn app_params_size_sponsor(_app: AppId) -> (Address, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_foreign_box_reads")]
pub fn app_params_foreign_box_reads(_app: AppId) -> (bool, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_get_family_box_access")]
pub fn app_params_family_box_access(_app: AppId) -> (bool, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_set_foreign_box_reads")]
pub fn app_params_set_foreign_box_reads(_enabled: bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_params_set_family_box_access")]
pub fn app_params_set_family_box_access(_enabled: bool) {
    unreachable!()
}

// --- AVM 13 Cross-App Box Ops ---

#[puya_macros::intrinsic("app_box_create")]
pub fn app_box_create(_app_id: AppId, _name: Bytes, _size: u64) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_del")]
pub fn app_box_del(_app_id: AppId, _name: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_extract")]
pub fn app_box_extract(_app_id: AppId, _name: Bytes, _start: u64, _len: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_get")]
pub fn app_box_get(_app_id: AppId, _name: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_len")]
pub fn app_box_len(_app_id: AppId, _name: Bytes) -> (u64, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_replace")]
pub fn app_box_replace(_app_id: AppId, _name: Bytes, _start: u64, _val: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_resize")]
pub fn app_box_resize(_app_id: AppId, _name: Bytes, _size: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("app_box_splice")]
pub fn app_box_splice(_app_id: AppId, _name: Bytes, _start: u64, _del_len: u64, _val: Bytes) {
    unreachable!()
}

// --- Complete Crypto & AVM 11–13 Opcodes ---

#[puya_macros::intrinsic("sha512")]
pub fn sha512(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ed25519verify")]
pub fn ed25519_verify(_data: Bytes, _sig: Bytes, _pk: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ed25519verify_bare")]
pub fn ed25519_verify_bare_bytes(_data: Bytes, _sig: Bytes, _pk: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ecdsa_verify_secp256k1")]
pub fn ecdsa_verify_secp256k1(
    _data: Bytes,
    _sig_a: Bytes,
    _sig_b: Bytes,
    _pk_x: Bytes,
    _pk_y: Bytes,
) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ecdsa_verify_secp256r1")]
pub fn ecdsa_verify_secp256r1(
    _data: Bytes,
    _sig_a: Bytes,
    _sig_b: Bytes,
    _pk_x: Bytes,
    _pk_y: Bytes,
) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ecdsa_pk_decompress_secp256k1")]
pub fn ecdsa_pk_decompress_secp256k1(_pk: Bytes) -> (Bytes, Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("ecdsa_pk_decompress_secp256r1")]
pub fn ecdsa_pk_decompress_secp256r1(_pk: Bytes) -> (Bytes, Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("ecdsa_pk_recover_secp256k1")]
pub fn ecdsa_pk_recover_secp256k1(
    _data: Bytes,
    _recovery_id: u64,
    _sig_a: Bytes,
    _sig_b: Bytes,
) -> (Bytes, Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("vrf_verify_algorand")]
pub fn vrf_verify_algorand(_msg: Bytes, _proof: Bytes, _pk: Bytes) -> (Bytes, bool) {
    unreachable!()
}

#[puya_macros::intrinsic("ec_add_bn254g1")]
pub fn ec_add_bn254g1(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_add_bn254g2")]
pub fn ec_add_bn254g2(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_add_bls12_381g1")]
pub fn ec_add_bls12_381g1(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_add_bls12_381g2")]
pub fn ec_add_bls12_381g2(_a: Bytes, _b: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_scalar_mul_bn254g1")]
pub fn ec_scalar_mul_bn254g1(_p: Bytes, _s: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_scalar_mul_bn254g2")]
pub fn ec_scalar_mul_bn254g2(_p: Bytes, _s: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_scalar_mul_bls12_381g1")]
pub fn ec_scalar_mul_bls12_381g1(_p: Bytes, _s: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_scalar_mul_bls12_381g2")]
pub fn ec_scalar_mul_bls12_381g2(_p: Bytes, _s: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_pairing_check_bn254g1")]
pub fn ec_pairing_check_bn254g1(_g1s: Bytes, _g2s: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_pairing_check_bls12_381g1")]
pub fn ec_pairing_check_bls12_381g1(_g1s: Bytes, _g2s: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_multi_scalar_mul_bn254g1")]
pub fn ec_multi_scalar_mul_bn254g1(_ps: Bytes, _ss: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_multi_scalar_mul_bn254g2")]
pub fn ec_multi_scalar_mul_bn254g2(_ps: Bytes, _ss: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_multi_scalar_mul_bls12_381g1")]
pub fn ec_multi_scalar_mul_bls12_381g1(_ps: Bytes, _ss: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_multi_scalar_mul_bls12_381g2")]
pub fn ec_multi_scalar_mul_bls12_381g2(_ps: Bytes, _ss: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_subgroup_check_bn254g1")]
pub fn ec_subgroup_check_bn254g1(_p: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_subgroup_check_bn254g2")]
pub fn ec_subgroup_check_bn254g2(_p: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_subgroup_check_bls12_381g1")]
pub fn ec_subgroup_check_bls12_381g1(_p: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_subgroup_check_bls12_381g2")]
pub fn ec_subgroup_check_bls12_381g2(_p: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("ec_map_to_bn254g1")]
pub fn ec_map_to_bn254g1(_x: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_map_to_bn254g2")]
pub fn ec_map_to_bn254g2(_x: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_map_to_bls12_381g1")]
pub fn ec_map_to_bls12_381g1(_x: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("ec_map_to_bls12_381g2")]
pub fn ec_map_to_bls12_381g2(_x: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("online_stake")]
pub fn online_stake() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("mimc_bn254mp110")]
pub fn mimc_bn254mp110(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("mimc_bls12_381mp111")]
pub fn mimc_bls12_381mp111(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("falcon_verify")]
pub fn falcon_verify(_msg: Bytes, _sig: Bytes, _pk: Bytes) -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("poseidon2_bn254t2")]
pub fn poseidon2_bn254t2(_data: Bytes) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("poseidon2_bls12_381t2")]
pub fn poseidon2_bls12_381t2(_data: Bytes) -> Bytes {
    unreachable!()
}

// --- LogicSig args & raw-prefix template variables ---

#[puya_macros::intrinsic("lsig_arg")]
pub fn lsig_arg(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("template_var_raw_u64")]
pub fn template_var_raw_u64(_name: &str) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("template_var_raw_bytes")]
pub fn template_var_raw_bytes(_name: &str) -> Bytes {
    unreachable!()
}

/// Raw-name typed variant of [`template_var_raw_u64`].
#[puya_macros::intrinsic("template_var_raw_u64_typed")]
pub fn template_var_raw_u64_typed<T>(_name: &str) -> u64 {
    unreachable!()
}

/// Raw-name typed variant of [`template_var_raw_bytes`].
#[puya_macros::intrinsic("template_var_raw_bytes_typed")]
pub fn template_var_raw_bytes_typed<T>(_name: &str) -> Bytes {
    unreachable!()
}

// --- Additional GTxn / ITxn / GITxn fields (Phase F) ---

#[puya_macros::intrinsic("txn_num_assets")]
pub fn txn_num_assets() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_created_asset_id")]
pub fn gtxn_created_asset_id(_group_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gtxn_created_application_id")]
pub fn gtxn_created_application_id(_group_idx: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_type")]
pub fn itxn_field_type(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_sender")]
pub fn itxn_field_sender(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_rekey_to")]
pub fn itxn_field_rekey_to(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_lease")]
pub fn itxn_field_lease(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset")]
pub fn itxn_field_config_asset(_v: AssetId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_total")]
pub fn itxn_field_config_asset_total(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_decimals")]
pub fn itxn_field_config_asset_decimals(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_unit_name")]
pub fn itxn_field_config_asset_unit_name(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_name")]
pub fn itxn_field_config_asset_name(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_url")]
pub fn itxn_field_config_asset_url(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_metadata_hash")]
pub fn itxn_field_config_asset_metadata_hash(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_manager")]
pub fn itxn_field_config_asset_manager(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_reserve")]
pub fn itxn_field_config_asset_reserve(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_freeze")]
pub fn itxn_field_config_asset_freeze(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_config_asset_clawback")]
pub fn itxn_field_config_asset_clawback(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_freeze_asset")]
pub fn itxn_field_freeze_asset(_v: AssetId) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_freeze_asset_account")]
pub fn itxn_field_freeze_asset_account(_v: Address) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_freeze_asset_frozen")]
pub fn itxn_field_freeze_asset_frozen(_v: bool) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_global_num_uint")]
pub fn itxn_field_global_num_uint(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_global_num_byte_slice")]
pub fn itxn_field_global_num_byte_slice(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_local_num_uint")]
pub fn itxn_field_local_num_uint(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_local_num_byte_slice")]
pub fn itxn_field_local_num_byte_slice(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_extra_program_pages")]
pub fn itxn_field_extra_program_pages(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_vote_pk")]
pub fn itxn_field_vote_pk(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_selection_pk")]
pub fn itxn_field_selection_pk(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_vote_first")]
pub fn itxn_field_vote_first(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_vote_last")]
pub fn itxn_field_vote_last(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_vote_key_dilution")]
pub fn itxn_field_vote_key_dilution(_v: u64) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_field_state_proof_pk")]
pub fn itxn_field_state_proof_pk(_v: Bytes) {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_tx_id")]
pub fn itxn_tx_id() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_sender")]
pub fn itxn_sender() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_fee")]
pub fn itxn_fee() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_type_enum")]
pub fn itxn_type_enum() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_type")]
pub fn itxn_type() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_note")]
pub fn itxn_note() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_amount")]
pub fn itxn_amount() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_receiver")]
pub fn itxn_receiver() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_close_remainder_to")]
pub fn itxn_close_remainder_to() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_xfer_asset")]
pub fn itxn_xfer_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_asset_amount")]
pub fn itxn_asset_amount() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_asset_sender")]
pub fn itxn_asset_sender() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_asset_receiver")]
pub fn itxn_asset_receiver() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset")]
pub fn itxn_config_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_total")]
pub fn itxn_config_asset_total() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_decimals")]
pub fn itxn_config_asset_decimals() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_default_frozen")]
pub fn itxn_config_asset_default_frozen() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_unit_name")]
pub fn itxn_config_asset_unit_name() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_name")]
pub fn itxn_config_asset_name() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_url")]
pub fn itxn_config_asset_url() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_manager")]
pub fn itxn_config_asset_manager() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_reserve")]
pub fn itxn_config_asset_reserve() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_freeze")]
pub fn itxn_config_asset_freeze() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_config_asset_clawback")]
pub fn itxn_config_asset_clawback() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_freeze_asset")]
pub fn itxn_freeze_asset() -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_freeze_asset_account")]
pub fn itxn_freeze_asset_account() -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_freeze_asset_frozen")]
pub fn itxn_freeze_asset_frozen() -> bool {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_application_id")]
pub fn itxn_application_id() -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_on_completion")]
pub fn itxn_on_completion() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_approval_program")]
pub fn itxn_approval_program() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_clear_state_program")]
pub fn itxn_clear_state_program() -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_extra_program_pages")]
pub fn itxn_extra_program_pages() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_num_logs")]
pub fn itxn_num_logs() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_num_approval_program_pages")]
pub fn itxn_num_approval_program_pages() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxn_num_clear_state_program_pages")]
pub fn itxn_num_clear_state_program_pages() -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_approval_program_pages")]
pub fn itxna_approval_program_pages(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_clear_state_program_pages")]
pub fn itxna_clear_state_program_pages(_index: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_accounts")]
pub fn itxna_accounts(_index: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_assets")]
pub fn itxna_assets(_index: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("itxna_applications")]
pub fn itxna_applications(_index: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_tx_id")]
pub fn gitxn_tx_id(_group_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_sender")]
pub fn gitxn_sender(_group_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_fee")]
pub fn gitxn_fee(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_type_enum")]
pub fn gitxn_type_enum(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_note")]
pub fn gitxn_note(_group_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_amount")]
pub fn gitxn_amount(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_receiver")]
pub fn gitxn_receiver(_group_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_xfer_asset")]
pub fn gitxn_xfer_asset(_group_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_asset_amount")]
pub fn gitxn_asset_amount(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_asset_receiver")]
pub fn gitxn_asset_receiver(_group_idx: u64) -> Address {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_config_asset")]
pub fn gitxn_config_asset(_group_idx: u64) -> AssetId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_config_asset_name")]
pub fn gitxn_config_asset_name(_group_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_application_id")]
pub fn gitxn_application_id(_group_idx: u64) -> AppId {
    unreachable!()
}

#[puya_macros::intrinsic("gitxn_num_logs")]
pub fn gitxn_num_logs(_group_idx: u64) -> u64 {
    unreachable!()
}

#[puya_macros::intrinsic("gitxna_logs")]
pub fn gitxna_logs(_group_idx: u64, _log_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxna_approval_program_pages")]
pub fn gitxna_approval_program_pages(_group_idx: u64, _page_idx: u64) -> Bytes {
    unreachable!()
}

#[puya_macros::intrinsic("gitxna_clear_state_program_pages")]
pub fn gitxna_clear_state_program_pages(_group_idx: u64, _page_idx: u64) -> Bytes {
    unreachable!()
}

#[doc(hidden)]
#[puya_macros::intrinsic("__puya_contract_traits_dispatch")]
pub fn __puya_contract_traits_dispatch<T: ?Sized>(_this: &mut T, _selector: Bytes) -> bool {
    unreachable!()
}

#[doc(hidden)]
#[puya_macros::intrinsic("__puya_contract_traits_have_create")]
pub fn __puya_contract_traits_have_create<T: ?Sized>() -> bool {
    unreachable!()
}

#[doc(hidden)]
#[puya_macros::intrinsic("__puya_contract_traits_dispatch_checked")]
pub fn __puya_contract_traits_dispatch_checked<T: ?Sized>(
    _this: &mut T,
    _selector: Bytes,
) -> bool {
    unreachable!()
}

#[doc(hidden)]
#[puya_macros::intrinsic("__puya_contract_traits_have_non_default_oc")]
pub fn __puya_contract_traits_have_non_default_oc<T: ?Sized>() -> bool {
    unreachable!()
}

#[doc(hidden)]
#[puya_macros::intrinsic("__puya_contract_traits_all_default_disallow")]
pub fn __puya_contract_traits_all_default_disallow<T: ?Sized>() -> bool {
    unreachable!()
}
