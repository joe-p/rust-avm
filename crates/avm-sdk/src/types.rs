//! AVM-native opaque types (`Bytes`, `String`, `Address`, `UInt512`, `AppId`, `AssetId`)
//! and `OnCompletion` / `TxnType` enums.

use core::cmp::Ordering;
use core::ops::{
    Add, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Div, DivAssign,
    Mul, MulAssign, Not, Rem, RemAssign, Sub, SubAssign,
};

use crate::intrinsics;

/// Algorand Application ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AppId(pub u64);

impl AppId {
    #[inline(always)]
    pub const fn id(self) -> u64 {
        self.0
    }

    #[inline(always)]
    pub const fn to_bool(self) -> bool {
        self.0 != 0
    }

    #[inline(always)]
    pub fn approval_program(self) -> Bytes {
        let (v, ok) = intrinsics::app_params_approval_program(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn clear_state_program(self) -> Bytes {
        let (v, ok) = intrinsics::app_params_clear_state_program(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn global_num_uint(self) -> u64 {
        let (v, ok) = intrinsics::app_params_global_num_uint(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn global_num_byte_slice(self) -> u64 {
        let (v, ok) = intrinsics::app_params_global_num_byte_slice(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn local_num_uint(self) -> u64 {
        let (v, ok) = intrinsics::app_params_local_num_uint(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn local_num_byte_slice(self) -> u64 {
        let (v, ok) = intrinsics::app_params_local_num_byte_slice(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn extra_program_pages(self) -> u64 {
        let (v, ok) = intrinsics::app_params_extra_program_pages(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn creator(self) -> Address {
        let (v, ok) = intrinsics::app_params_creator(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn address(self) -> Address {
        let (v, ok) = intrinsics::app_params_address(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn version(self) -> u64 {
        let (v, ok) = intrinsics::app_params_version(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn size_sponsor_maybe(self) -> (Address, bool) {
        intrinsics::app_params_size_sponsor(self)
    }

    #[inline(always)]
    pub fn foreign_box_reads_maybe(self) -> (bool, bool) {
        intrinsics::app_params_foreign_box_reads(self)
    }

    #[inline(always)]
    pub fn family_box_access_maybe(self) -> (bool, bool) {
        intrinsics::app_params_family_box_access(self)
    }
}

/// Algorand Standard Asset ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AssetId(pub u64);

impl AssetId {
    #[inline(always)]
    pub const fn id(self) -> u64 {
        self.0
    }

    #[inline(always)]
    pub const fn to_bool(self) -> bool {
        self.0 != 0
    }

    #[inline(always)]
    pub fn total(self) -> u64 {
        let (v, ok) = intrinsics::asset_params_total(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn decimals(self) -> u64 {
        let (v, ok) = intrinsics::asset_params_decimals(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn default_frozen(self) -> bool {
        let (v, ok) = intrinsics::asset_params_default_frozen(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn unit_name(self) -> Bytes {
        let (v, ok) = intrinsics::asset_params_unit_name(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn name(self) -> Bytes {
        let (v, ok) = intrinsics::asset_params_name(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn url(self) -> Bytes {
        let (v, ok) = intrinsics::asset_params_url(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn metadata_hash(self) -> Bytes {
        let (v, ok) = intrinsics::asset_params_metadata_hash(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn manager(self) -> Address {
        let (v, ok) = intrinsics::asset_params_manager(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn reserve(self) -> Address {
        let (v, ok) = intrinsics::asset_params_reserve(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn freeze(self) -> Address {
        let (v, ok) = intrinsics::asset_params_freeze(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn clawback(self) -> Address {
        let (v, ok) = intrinsics::asset_params_clawback(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn creator(self) -> Address {
        let (v, ok) = intrinsics::asset_params_creator(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn balance(self, account: Address) -> u64 {
        let (bal, exists) = intrinsics::asset_holding_balance(account, self);
        intrinsics::assert(exists);
        bal
    }

    #[inline(always)]
    pub fn balance_maybe(self, account: Address) -> (u64, bool) {
        intrinsics::asset_holding_balance(account, self)
    }

    #[inline(always)]
    pub fn frozen(self, account: Address) -> bool {
        let (f, exists) = intrinsics::asset_holding_frozen(account, self);
        intrinsics::assert(exists);
        f
    }

    #[inline(always)]
    pub fn frozen_maybe(self, account: Address) -> (bool, bool) {
        intrinsics::asset_holding_frozen(account, self)
    }
}

/// Fee source policy for `ensure_budget_with_fee_source` op-up inner transactions.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum OpUpFeeSource {
    /// Inner op-up txns set `Fee = 0` (paid by excess outer group fee).
    GroupCredit,
    /// Inner op-up txns set `Fee = Global.min_txn_fee` (paid by the app account).
    AppAccount,
    /// Inner op-up txns omit `Fee` (use group credit first, falling back to app account).
    Any,
}

/// Trait for AVM types loadable via `template_var::<T>("NAME")` or `template_var_raw::<T>("PRFX_NAME")`.
pub trait TemplateVarType: Sized {
    fn load_template_var(name: &'static str) -> Self;
    fn load_template_var_raw(full_name: &'static str) -> Self;
}

impl TemplateVarType for u64 {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        intrinsics::template_var_u64(name)
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        intrinsics::template_var_raw_u64(full_name)
    }
}

impl TemplateVarType for bool {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        intrinsics::template_var_u64(name) != 0
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        intrinsics::template_var_raw_u64(full_name) != 0
    }
}

impl TemplateVarType for AppId {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        AppId(intrinsics::template_var_u64(name))
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        AppId(intrinsics::template_var_raw_u64(full_name))
    }
}

impl TemplateVarType for AssetId {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        AssetId(intrinsics::template_var_u64(name))
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        AssetId(intrinsics::template_var_raw_u64(full_name))
    }
}

impl TemplateVarType for Bytes {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        intrinsics::template_var_bytes(name)
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        intrinsics::template_var_raw_bytes(full_name)
    }
}

impl TemplateVarType for Address {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        Address::from_bytes_unchecked(intrinsics::template_var_bytes(name))
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        Address::from_bytes_unchecked(intrinsics::template_var_raw_bytes(full_name))
    }
}

impl TemplateVarType for String {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        String::from_bytes_unchecked(intrinsics::template_var_bytes(name))
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        String::from_bytes_unchecked(intrinsics::template_var_raw_bytes(full_name))
    }
}

impl TemplateVarType for UInt512 {
    #[inline(always)]
    fn load_template_var(name: &'static str) -> Self {
        UInt512::from_bytes_unchecked(intrinsics::template_var_bytes(name))
    }

    #[inline(always)]
    fn load_template_var_raw(full_name: &'static str) -> Self {
        UInt512::from_bytes_unchecked(intrinsics::template_var_raw_bytes(full_name))
    }
}

/// Algorand application `OnCompletion` action codes.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum OnCompletion {
    NoOp = 0,
    OptIn = 1,
    CloseOut = 2,
    ClearState = 3,
    UpdateApplication = 4,
    DeleteApplication = 5,
}

/// Algorand `TypeEnum` transaction types.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum TxnType {
    Payment = 1,
    KeyRegistration = 2,
    AssetConfig = 3,
    AssetTransfer = 4,
    AssetFreeze = 5,
    ApplicationCall = 6,
}

/// Native AVM `bytes` stack value (immutable, O(1) copy on the AVM stack, ≤ 4096 bytes).
///
/// The private `u64` field ensures `rustc` treats `Bytes` as non-ZST while
/// `rustc_codegen_avm` recognizes `#[doc(alias = "__avm_opaque_bytes")]` and lowers
/// it to a native AVM `bytes` stack slot.
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct Bytes(#[allow(dead_code)] u64);

impl Bytes {
    #[inline(always)]
    pub fn from_slice(s: &[u8]) -> Self {
        intrinsics::bytes_from_slice(s)
    }

    #[inline(always)]
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        intrinsics::bytes_from_str(s)
    }

    #[inline(always)]
    pub fn empty() -> Self {
        intrinsics::bytes_empty()
    }

    #[inline(always)]
    pub fn from_u64(v: u64) -> Self {
        intrinsics::itob(v)
    }

    #[inline(always)]
    pub fn as_u64(self) -> u64 {
        intrinsics::btoi(self)
    }

    #[inline(always)]
    pub fn len(self) -> u64 {
        intrinsics::bytes_len(self)
    }

    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        !self.is_empty()
    }

    #[inline(always)]
    pub fn concat(self, other: Bytes) -> Self {
        intrinsics::bytes_concat(self, other)
    }

    #[inline(always)]
    pub fn extract(self, start: u64, len: u64) -> Self {
        intrinsics::bytes_extract3(self, start, len)
    }

    /// Extracts from `start` to the end of the byte slice (lowers to immediate `extract S 0`
    /// when `start` is a compile-time constant `<= 255`).
    #[inline(always)]
    pub fn extract_from(self, start: u64) -> Self {
        intrinsics::bytes_extract_from(self, start)
    }

    #[inline(always)]
    pub fn replace(self, start: u64, replacement: Bytes) -> Self {
        intrinsics::bytes_replace3(self, start, replacement)
    }

    #[inline(always)]
    pub fn substring(self, start: u64, end: u64) -> Self {
        intrinsics::bytes_substring3(self, start, end)
    }

    /// Clamped substring `[start..end]` that never traps on out-of-bounds or `end <= start`
    /// (matching Python/Puya `b[start:end]` semantics).
    #[inline(always)]
    pub fn slice_clamped(self, start: u64, end: u64) -> Self {
        let len = self.len();
        let s = intrinsics::select_u64(start, len, start >= len);
        let e1 = intrinsics::select_u64(end, len, end >= len);
        let e = intrinsics::select_u64(e1, s, e1 < s);
        self.substring(s, e)
    }

    /// Clamped substring with a start offset measured backward from the end (`len - neg_start`),
    /// matching Python/Puya `b[-neg_start:end]` semantics.
    #[inline(always)]
    pub fn slice_from_end(self, neg_start: u64, end: u64) -> Self {
        let len = self.len();
        let clamped_neg = intrinsics::select_u64(neg_start, len, neg_start >= len);
        let s = len - clamped_neg;
        let e1 = intrinsics::select_u64(end, len, end >= len);
        let e = intrinsics::select_u64(e1, s, e1 < s);
        self.substring(s, e)
    }

    /// Clamped substring with both offsets measured backward from the end (`b[-neg_start:-neg_end]`).
    #[inline(always)]
    pub fn slice_both_from_end(self, neg_start: u64, neg_end: u64) -> Self {
        let len = self.len();
        let clamped_neg_s = intrinsics::select_u64(neg_start, len, neg_start >= len);
        let s = len - clamped_neg_s;
        let clamped_neg_e = intrinsics::select_u64(neg_end, len, neg_end >= len);
        let e1 = len - clamped_neg_e;
        let e = intrinsics::select_u64(e1, s, e1 < s);
        self.substring(s, e)
    }

    #[inline(always)]
    pub fn get_byte(self, idx: u64) -> u8 {
        intrinsics::bytes_getbyte(self, idx) as u8
    }

    #[inline(always)]
    pub fn set_byte(self, idx: u64, val: u8) -> Self {
        intrinsics::bytes_setbyte(self, idx, val as u64)
    }

    #[inline(always)]
    pub fn get_bit(self, idx: u64) -> bool {
        intrinsics::getbit_bytes(self, idx)
    }

    #[inline(always)]
    pub fn set_bit(self, idx: u64, val: bool) -> Self {
        intrinsics::setbit_bytes(self, idx, val)
    }

    #[inline(always)]
    pub fn bit_len(self) -> u64 {
        intrinsics::bitlen_bytes(self)
    }

    #[inline(always)]
    pub fn bzero(len: u64) -> Self {
        intrinsics::bytes_bzero(len)
    }

    #[inline(always)]
    pub fn base64_decode_std(self) -> Self {
        intrinsics::base64_decode_std(self)
    }

    #[inline(always)]
    pub fn base64_decode_url(self) -> Self {
        intrinsics::base64_decode_url(self)
    }

    #[inline(always)]
    pub fn starts_with(self, prefix: Bytes) -> bool {
        let plen = prefix.len();
        if plen > self.len() {
            return false;
        }
        self.extract(0, plen) == prefix
    }

    #[inline(always)]
    pub fn ends_with(self, suffix: Bytes) -> bool {
        let slen = suffix.len();
        let len = self.len();
        if slen > len {
            return false;
        }
        self.extract(len - slen, slen) == suffix
    }

    /// Returns `true` if `needle` occurs as a contiguous subsequence of `self`.
    pub fn contains(self, needle: Bytes) -> bool {
        let mut idx = 0u64;
        loop {
            let end = idx + needle.len();
            if end > self.len() {
                return false;
            }
            if self.substring(idx, end) == needle {
                return true;
            }
            idx += 1;
        }
    }

    #[inline(always)]
    pub fn extract_u64(self, offset: u64) -> u64 {
        intrinsics::bytes_extract_u64(self, offset)
    }

    #[inline(always)]
    pub fn extract_u32(self, offset: u64) -> u32 {
        intrinsics::bytes_extract_u32(self, offset) as u32
    }

    #[inline(always)]
    pub fn extract_u16(self, offset: u64) -> u16 {
        intrinsics::bytes_extract_u16(self, offset) as u16
    }

    #[inline(always)]
    pub fn log(self) {
        intrinsics::log(self)
    }
}

impl PartialEq for Bytes {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(*self, *other)
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(*self, *other)
    }
}

impl Eq for Bytes {}

impl Add for Bytes {
    type Output = Self;
    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        self.concat(rhs)
    }
}

impl AddAssign for Bytes {
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        *self = self.concat(rhs);
    }
}

impl BitAnd for Bytes {
    type Output = Self;
    #[inline(always)]
    fn bitand(self, rhs: Self) -> Self {
        intrinsics::b_and(self, rhs)
    }
}

impl BitAndAssign for Bytes {
    #[inline(always)]
    fn bitand_assign(&mut self, rhs: Self) {
        *self = intrinsics::b_and(*self, rhs);
    }
}

impl BitOr for Bytes {
    type Output = Self;
    #[inline(always)]
    fn bitor(self, rhs: Self) -> Self {
        intrinsics::b_or(self, rhs)
    }
}

impl BitOrAssign for Bytes {
    #[inline(always)]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = intrinsics::b_or(*self, rhs);
    }
}

impl BitXor for Bytes {
    type Output = Self;
    #[inline(always)]
    fn bitxor(self, rhs: Self) -> Self {
        intrinsics::b_xor(self, rhs)
    }
}

impl BitXorAssign for Bytes {
    #[inline(always)]
    fn bitxor_assign(&mut self, rhs: Self) {
        *self = intrinsics::b_xor(*self, rhs);
    }
}

impl Not for Bytes {
    type Output = Self;
    #[inline(always)]
    fn not(self) -> Self {
        intrinsics::b_not(self)
    }
}

/// Fixed-length byte array (`N` bytes) backed by a single AVM `bytes` stack slot.
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct FixedBytes<const N: usize>(#[allow(dead_code)] u64);

impl<const N: usize> FixedBytes<N> {
    pub const LEN: u64 = N as u64;

    #[inline(always)]
    pub fn zero() -> Self {
        intrinsics::bytes_as_fixed(Bytes::bzero(N as u64))
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == N as u64);
        intrinsics::bytes_as_fixed(b)
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        intrinsics::bytes_as_fixed(b)
    }

    #[inline(always)]
    pub fn from_slice(s: &[u8]) -> Self {
        let b = Bytes::from_slice(s);
        intrinsics::assert(b.len() == N as u64);
        intrinsics::bytes_as_fixed(b)
    }

    #[inline(always)]
    pub fn from_const_bytes(s: &[u8; N]) -> Self {
        intrinsics::bytes_as_fixed(Bytes::from_slice(s))
    }

    #[inline(always)]
    pub fn from_array(a: [u8; N]) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::pack_to_bytes(a))
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::fixed_as_bytes(self)
    }

    #[inline(always)]
    pub fn validate(self) {
        intrinsics::assert(self.as_bytes().len() == N as u64);
    }

    #[inline(always)]
    pub const fn len(self) -> u64 {
        N as u64
    }

    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        N == 0
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        !self.as_bytes().is_empty()
    }

    #[inline(always)]
    pub fn concat_bytes(self, other: Bytes) -> Bytes {
        self.as_bytes().concat(other)
    }

    #[inline(always)]
    pub fn concat<const M: usize>(self, other: FixedBytes<M>) -> Bytes {
        self.as_bytes().concat(other.as_bytes())
    }

    #[inline(always)]
    pub fn get_byte(self, idx: u64) -> u8 {
        self.as_bytes().get_byte(idx)
    }

    #[inline(always)]
    pub fn set_byte(self, idx: u64, val: u8) -> Self {
        intrinsics::bytes_as_fixed(self.as_bytes().set_byte(idx, val))
    }

    #[inline(always)]
    pub fn get_bit(self, idx: u64) -> bool {
        self.as_bytes().get_bit(idx)
    }

    #[inline(always)]
    pub fn set_bit(self, idx: u64, val: bool) -> Self {
        intrinsics::bytes_as_fixed(self.as_bytes().set_bit(idx, val))
    }

    #[inline(always)]
    pub fn extract(self, start: u64, len: u64) -> Bytes {
        self.as_bytes().extract(start, len)
    }

    #[inline(always)]
    pub fn substring(self, start: u64, end: u64) -> Bytes {
        self.as_bytes().substring(start, end)
    }

    #[inline(always)]
    pub fn contains(self, needle: Bytes) -> bool {
        self.as_bytes().contains(needle)
    }
}

impl<const N: usize> PartialEq for FixedBytes<N> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.as_bytes(), other.as_bytes())
    }
}

impl<const N: usize> Eq for FixedBytes<N> {}

impl<const N: usize> Not for FixedBytes<N> {
    type Output = Self;
    #[inline(always)]
    fn not(self) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::b_not(self.as_bytes()))
    }
}

impl<const N: usize> BitAnd for FixedBytes<N> {
    type Output = Self;
    #[inline(always)]
    fn bitand(self, rhs: Self) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::b_and(self.as_bytes(), rhs.as_bytes()))
    }
}

impl<const N: usize> BitAndAssign for FixedBytes<N> {
    #[inline(always)]
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs;
    }
}

impl<const N: usize> BitOr for FixedBytes<N> {
    type Output = Self;
    #[inline(always)]
    fn bitor(self, rhs: Self) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::b_or(self.as_bytes(), rhs.as_bytes()))
    }
}

impl<const N: usize> BitOrAssign for FixedBytes<N> {
    #[inline(always)]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

impl<const N: usize> BitXor for FixedBytes<N> {
    type Output = Self;
    #[inline(always)]
    fn bitxor(self, rhs: Self) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::b_xor(self.as_bytes(), rhs.as_bytes()))
    }
}

impl<const N: usize> BitXorAssign for FixedBytes<N> {
    #[inline(always)]
    fn bitxor_assign(&mut self, rhs: Self) {
        *self = *self ^ rhs;
    }
}

/// 32-byte Algorand account address backed by a native AVM `bytes` stack slot.
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct Address(#[allow(dead_code)] u64);

impl Address {
    pub const LEN: u64 = 32;

    #[inline(always)]
    pub fn zero() -> Self {
        intrinsics::global_zero_address()
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::address_as_bytes(self)
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == Self::LEN);
        intrinsics::bytes_as_address(b)
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        intrinsics::bytes_as_address(b)
    }

    #[inline(always)]
    pub fn from_const_bytes(b: &[u8; 32]) -> Self {
        intrinsics::bytes_as_address(Bytes::from_slice(b))
    }

    #[inline(always)]
    pub const fn len(self) -> u64 {
        Self::LEN
    }

    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        false
    }

    #[inline(always)]
    pub fn validate(self) {
        intrinsics::assert(self.as_bytes().len() == Self::LEN);
    }

    #[inline(always)]
    pub fn native(self) -> Address {
        self
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        self != Self::zero()
    }

    #[inline(always)]
    pub fn balance(self) -> u64 {
        intrinsics::account_balance(self)
    }

    #[inline(always)]
    pub fn min_balance(self) -> u64 {
        intrinsics::account_min_balance(self)
    }

    #[inline(always)]
    pub fn auth_address(self) -> Address {
        let (v, ok) = intrinsics::acct_params_auth_addr(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_num_uint(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_num_uint(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_num_byte_slice(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_num_byte_slice(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_extra_app_pages(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_extra_app_pages(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_apps_created(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_apps_created(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_apps_opted_in(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_apps_opted_in(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_assets_created(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_assets_created(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_assets(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_assets(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_boxes(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_boxes(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn total_box_bytes(self) -> u64 {
        let (v, ok) = intrinsics::acct_params_total_box_bytes(self);
        intrinsics::assert(ok);
        v
    }

    #[inline(always)]
    pub fn incentive_eligible_maybe(self) -> (bool, bool) {
        intrinsics::acct_params_incentive_eligible(self)
    }

    #[inline(always)]
    pub fn last_proposed_maybe(self) -> (u64, bool) {
        intrinsics::acct_params_last_proposed(self)
    }

    #[inline(always)]
    pub fn last_heartbeat_maybe(self) -> (u64, bool) {
        intrinsics::acct_params_last_heartbeat(self)
    }

    #[inline(always)]
    pub fn is_opted_in_app(self, app: AppId) -> bool {
        intrinsics::app_opted_in(self, app.0)
    }

    #[inline(always)]
    pub fn is_opted_in_asset(self, asset: AssetId) -> bool {
        intrinsics::asset_holding_balance(self, asset).1
    }

    #[inline(always)]
    pub fn asset_balance(self, asset: AssetId) -> u64 {
        asset.balance(self)
    }

    #[inline(always)]
    pub fn asset_frozen(self, asset: AssetId) -> bool {
        asset.frozen(self)
    }
}

impl Default for Address {
    #[inline(always)]
    fn default() -> Self {
        Self::zero()
    }
}

impl PartialEq for Address {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.as_bytes(), other.as_bytes())
    }
}

impl Eq for Address {}

/// Native AVM UTF-8 byte string backed by a single AVM `bytes` stack slot.
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct String(#[allow(dead_code)] u64);

/// Alias for [`String`] when avoiding confusion with `alloc::string::String`.
pub type AvmString = String;

impl String {
    #[inline(always)]
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        intrinsics::bytes_as_string(intrinsics::bytes_from_str(s))
    }

    #[inline(always)]
    pub fn empty() -> Self {
        intrinsics::bytes_as_string(Bytes::empty())
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        intrinsics::bytes_as_string(b)
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::string_as_bytes(self)
    }

    #[inline(always)]
    pub fn len(self) -> u64 {
        self.as_bytes().len()
    }

    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        !self.is_empty()
    }

    #[inline(always)]
    pub fn concat(self, other: Self) -> Self {
        intrinsics::bytes_as_string(self.as_bytes().concat(other.as_bytes()))
    }

    #[inline(always)]
    pub fn contains(self, needle: Self) -> bool {
        self.as_bytes().contains(needle.as_bytes())
    }

    #[inline(always)]
    pub fn starts_with(self, prefix: Self) -> bool {
        self.as_bytes().starts_with(prefix.as_bytes())
    }

    #[inline(always)]
    pub fn ends_with(self, suffix: Self) -> bool {
        self.as_bytes().ends_with(suffix.as_bytes())
    }
}

impl Add for String {
    type Output = Self;
    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        self.concat(rhs)
    }
}

impl AddAssign for String {
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        *self = self.concat(rhs);
    }
}

impl PartialEq for String {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.as_bytes(), other.as_bytes())
    }
}

impl Eq for String {}

/// 512-bit unsigned integer backed by AVM big-endian `bytes` math opcodes (`b+`, `b-`, `b*`, ...).
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct UInt512(#[allow(dead_code)] u64);

impl UInt512 {
    #[inline(always)]
    pub fn zero() -> Self {
        intrinsics::bytes_as_uint512(Bytes::empty())
    }

    #[inline(always)]
    pub fn from_u64(v: u64) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::itob(v))
    }

    #[inline(always)]
    pub fn from_bool(v: bool) -> Self {
        Self::from_u64(v as u64)
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() <= 64);
        intrinsics::bytes_as_uint512(b)
    }

    #[inline(always)]
    pub fn from_bytes_unchecked(b: Bytes) -> Self {
        intrinsics::bytes_as_uint512(b)
    }

    #[inline(always)]
    pub fn from_slice(s: &[u8]) -> Self {
        intrinsics::bytes_as_uint512(Bytes::from_slice(s))
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::uint512_as_bytes(self)
    }

    #[inline(always)]
    pub fn to_u64(self) -> u64 {
        let b = self.as_bytes();
        let blen = intrinsics::bitlen_bytes(b);
        intrinsics::assert(blen <= 64);
        let len = b.len();
        if len > 8 {
            b.extract(len - 8, 8).as_u64()
        } else {
            b.as_u64()
        }
    }

    #[inline(always)]
    pub fn bit_len(self) -> u64 {
        intrinsics::bitlen_bytes(self.as_bytes())
    }

    #[inline(always)]
    pub fn is_zero(self) -> bool {
        self.bit_len() == 0
    }

    #[inline(always)]
    pub fn to_bool(self) -> bool {
        self.bit_len() != 0
    }

    #[inline(always)]
    pub fn sqrt(self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_sqrt(self.as_bytes()))
    }

    #[inline(always)]
    pub fn lt(self, other: Self) -> bool {
        intrinsics::b_lt(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    pub fn le(self, other: Self) -> bool {
        intrinsics::b_le(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    pub fn gt(self, other: Self) -> bool {
        intrinsics::b_gt(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    pub fn ge(self, other: Self) -> bool {
        intrinsics::b_ge(self.as_bytes(), other.as_bytes())
    }
}

impl PartialOrd for UInt512 {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }

    #[inline(always)]
    fn lt(&self, other: &Self) -> bool {
        intrinsics::b_lt(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    fn le(&self, other: &Self) -> bool {
        intrinsics::b_le(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    fn gt(&self, other: &Self) -> bool {
        intrinsics::b_gt(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    fn ge(&self, other: &Self) -> bool {
        intrinsics::b_ge(self.as_bytes(), other.as_bytes())
    }
}

impl Ord for UInt512 {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> Ordering {
        if intrinsics::b_lt(self.as_bytes(), other.as_bytes()) {
            Ordering::Less
        } else if intrinsics::b_gt(self.as_bytes(), other.as_bytes()) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

impl PartialEq for UInt512 {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::b_eq(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::b_ne(self.as_bytes(), other.as_bytes())
    }
}

impl Eq for UInt512 {}

impl Add for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_add(self.as_bytes(), rhs.as_bytes()))
    }
}

impl Sub for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn sub(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_sub(self.as_bytes(), rhs.as_bytes()))
    }
}

impl Mul for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn mul(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_mul(self.as_bytes(), rhs.as_bytes()))
    }
}

impl Div for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn div(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_div(self.as_bytes(), rhs.as_bytes()))
    }
}

impl Rem for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn rem(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_mod(self.as_bytes(), rhs.as_bytes()))
    }
}

impl AddAssign for UInt512 {
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for UInt512 {
    #[inline(always)]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl MulAssign for UInt512 {
    #[inline(always)]
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl DivAssign for UInt512 {
    #[inline(always)]
    fn div_assign(&mut self, rhs: Self) {
        *self = *self / rhs;
    }
}

impl RemAssign for UInt512 {
    #[inline(always)]
    fn rem_assign(&mut self, rhs: Self) {
        *self = *self % rhs;
    }
}

impl BitAnd for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn bitand(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_and(self.as_bytes(), rhs.as_bytes()))
    }
}

impl BitAndAssign for UInt512 {
    #[inline(always)]
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs;
    }
}

impl BitOr for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn bitor(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_or(self.as_bytes(), rhs.as_bytes()))
    }
}

impl BitOrAssign for UInt512 {
    #[inline(always)]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

impl BitXor for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn bitxor(self, rhs: Self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_xor(self.as_bytes(), rhs.as_bytes()))
    }
}

impl BitXorAssign for UInt512 {
    #[inline(always)]
    fn bitxor_assign(&mut self, rhs: Self) {
        *self = *self ^ rhs;
    }
}

impl Not for UInt512 {
    type Output = Self;
    #[inline(always)]
    fn not(self) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::b_not(self.as_bytes()))
    }
}

/// Fixed-width 16-byte big-endian ARC-4 `uint128` backed by an AVM `bytes` stack slot.
#[derive(Copy, Clone)]
#[repr(transparent)]
#[doc(alias = "__avm_opaque_bytes")]
pub struct Arc4UInt128(#[allow(dead_code)] u64);

impl Arc4UInt128 {
    pub const LEN: u64 = 16;

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() == Self::LEN);
        intrinsics::bytes_as_arc4_u128(b)
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::arc4_u128_as_bytes(self)
    }

    #[inline(always)]
    pub fn from_u64(v: u64) -> Self {
        let padded = Bytes::bzero(8).concat(Bytes::from_u64(v));
        intrinsics::bytes_as_arc4_u128(padded)
    }

    #[inline(always)]
    pub fn to_u64(self) -> u64 {
        let raw = self.as_bytes();
        intrinsics::assert(intrinsics::bitlen_bytes(raw) <= 64);
        raw.extract_u64(8)
    }

    #[inline(always)]
    pub fn from_uint512(v: UInt512) -> Self {
        let raw = v.as_bytes();
        intrinsics::assert(intrinsics::bitlen_bytes(raw) <= 128);
        let len = raw.len();
        let fixed = if len > 16 {
            raw.extract(len - 16, 16)
        } else {
            intrinsics::b_or(Bytes::bzero(16), raw)
        };
        intrinsics::bytes_as_arc4_u128(fixed)
    }

    #[inline(always)]
    pub fn to_uint512(self) -> UInt512 {
        UInt512::from_bytes_unchecked(self.as_bytes())
    }
}

impl PartialEq for Arc4UInt128 {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        intrinsics::bytes_eq(self.as_bytes(), other.as_bytes())
    }

    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        intrinsics::bytes_ne(self.as_bytes(), other.as_bytes())
    }
}

impl Eq for Arc4UInt128 {}

/// Compile-time AVM / ARC-4 byte size for fixed-size types (matching Puya's `size_of`).
pub trait AvmSize {
    const SIZE: u64;
}

/// Returns the AVM/ARC-4 fixed encoded byte size of `T`.
#[inline(always)]
pub const fn size_of<T: AvmSize>() -> u64 {
    T::SIZE
}

impl AvmSize for u8 {
    const SIZE: u64 = 1;
}
impl AvmSize for u16 {
    const SIZE: u64 = 2;
}
impl AvmSize for u32 {
    const SIZE: u64 = 4;
}
impl AvmSize for u64 {
    const SIZE: u64 = 8;
}
impl AvmSize for bool {
    /// Native AVM `bool` occupies an 8-byte `uint64` stack/storage slot (matching Puya `size_of(bool) == 8`).
    const SIZE: u64 = 8;
}
impl AvmSize for AppId {
    const SIZE: u64 = 8;
}
impl AvmSize for AssetId {
    const SIZE: u64 = 8;
}
impl AvmSize for Address {
    const SIZE: u64 = 32;
}
impl AvmSize for Arc4UInt128 {
    const SIZE: u64 = 16;
}
impl AvmSize for UInt512 {
    const SIZE: u64 = 64;
}
impl<const N: usize> AvmSize for FixedBytes<N> {
    const SIZE: u64 = N as u64;
}
impl<const N: usize> AvmSize for [u8; N] {
    const SIZE: u64 = N as u64;
}

// ARC-4 bit-packed boolean tuples: 1..=8 consecutive bools pack into 1 byte; 9 pack into 2 bytes.
impl AvmSize for (bool,) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool, bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool, bool, bool, bool, bool) {
    const SIZE: u64 = 1;
}
impl AvmSize for (bool, bool, bool, bool, bool, bool, bool, bool, bool) {
    const SIZE: u64 = 2;
}

/// Converts any AVM primitive value to its AVM `log` byte representation (`itob` for ints, raw bytes for bytes).
pub trait ToLogBytes {
    fn to_log_bytes(self) -> Bytes;
}

impl ToLogBytes for Bytes {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self
    }
}

impl ToLogBytes for String {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.as_bytes()
    }
}

impl ToLogBytes for Address {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.as_bytes()
    }
}

impl ToLogBytes for UInt512 {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.as_bytes()
    }
}

impl<const N: usize> ToLogBytes for FixedBytes<N> {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        self.as_bytes()
    }
}

impl ToLogBytes for u64 {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_u64(self)
    }
}

impl ToLogBytes for bool {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_u64(self as u64)
    }
}

impl ToLogBytes for AppId {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_u64(self.0)
    }
}

impl ToLogBytes for AssetId {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_u64(self.0)
    }
}

impl ToLogBytes for &[u8] {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_slice(self)
    }
}

impl<const N: usize> ToLogBytes for &[u8; N] {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_slice(self)
    }
}

impl ToLogBytes for &str {
    #[inline(always)]
    fn to_log_bytes(self) -> Bytes {
        Bytes::from_str(self)
    }
}
