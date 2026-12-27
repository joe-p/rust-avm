//! AVM-native opaque types (`Bytes`, `String`, `Address`, `UInt512`, `AppId`, `AssetId`)
//! and `OnCompletion` / `TxnType` enums.

use core::ops::{Add, Div, Mul, Rem, Sub};

use crate::intrinsics;

/// Algorand Application ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AppId(pub u64);

/// Algorand Standard Asset ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AssetId(pub u64);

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
    pub fn concat(self, other: Bytes) -> Self {
        intrinsics::bytes_concat(self, other)
    }

    #[inline(always)]
    pub fn extract(self, start: u64, len: u64) -> Self {
        intrinsics::bytes_extract3(self, start, len)
    }

    #[inline(always)]
    pub fn replace(self, start: u64, replacement: Bytes) -> Self {
        intrinsics::bytes_replace3(self, start, replacement)
    }

    #[inline(always)]
    pub fn substring(self, start: u64, end: u64) -> Self {
        intrinsics::bytes_substring3(self, start, end)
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
    pub fn bzero(len: u64) -> Self {
        intrinsics::bytes_bzero(len)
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
    pub fn concat(self, other: Self) -> Self {
        intrinsics::bytes_as_string(self.as_bytes().concat(other.as_bytes()))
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
    pub fn from_u64(v: u64) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::itob(v))
    }

    #[inline(always)]
    pub fn from_bytes(b: Bytes) -> Self {
        intrinsics::assert(b.len() <= 64);
        intrinsics::bytes_as_uint512(b)
    }

    #[inline(always)]
    pub fn as_bytes(self) -> Bytes {
        intrinsics::uint512_as_bytes(self)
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
