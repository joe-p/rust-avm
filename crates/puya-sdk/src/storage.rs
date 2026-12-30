//! AVM storage primitives (`GlobalState`, `GlobalMap`, `LocalState`, `LocalMap`,
//! `Box`/`StateBox`, `BoxRef`, `BoxMap`, `BoxVec`, `BoxView`, `AvmVec`) and serialization
//! traits (`Packable`, `StateValue`, `LocalAccount`).
//!
//! # Single-box API and field-level mutation
//!
//! [`Box<T>`] provides the puyapy-style single-box surface (`value`, `get`, `exists`,
//! `length`, `create(size)`, `resize`, `replace`, `splice`, `delete`, plus raw bytes
//! helpers) while [`StateBox<T>`] remains as the compatibility handle used by existing
//! fixtures. Both are zero-cost handles over the same box opcodes. Whole-value reads and
//! writes (`value`/`get`/`set`) encode/decode the entire value and are limited by AVM's
//! 4 KB stack; for large boxes or partial struct updates use the in-place [`BoxView`]
//! accessors (`as_view()` and the `#[arc4_struct]` generated `field_*` helpers), which
//! emit `box_extract`/`box_replace`/`box_resize`/`box_splice` directly.
//!
//! [`BoxMap::modify`] / [`BoxMap::update`] avoid rebuilding the map prefix and key twice
//! for read-modify-write updates while preserving dynamic-overwrite semantics
//! (`box_del` before `box_put` when the value is dynamic-sized). For struct values where
//! only one field changes, `box_at(key).field_*()` avoids loading the whole value; the
//! closure helpers are preferable when several fields change together or when the value
//! is authored as a whole.
//!
//! # Const evaluation of layout builders
//!
//! `const fn` helpers in [`crate::arc4`] (such as `compute_arc4_head_layout`) perform
//! compile-time array indexing and must be evaluated in a const context. `#[arc4_struct]`
//! already stores the layout in associated `const` items; hand-written `Arc4Codec`
//! implementations should wrap such calls in `const { ... }` blocks so `rustc` does not
//! lower them to runtime AVM byte indexing.

use core::marker::PhantomData;

use crate::arc4::Arc4Codec;
use crate::arrays::{Array, FixedArray, ReferenceArray};
use crate::intrinsics;
use crate::types::{Address, AppId, AssetId, BigUInt, Bytes, FixedBytes, String};

/// Fixed-size or byte-serializable AVM value used in `BoxMap`, `BoxVec`, `GlobalMap`,
/// `LocalMap`, and `AvmVec`.
pub trait Packable: Sized {
    /// Fixed byte length for static types (0 for dynamically sized types).
    const ENCODED_LEN: u64;

    fn to_bytes(self) -> Bytes;
    fn from_bytes(bytes: Bytes) -> Self;

    /// Decodes from trusted contract-owned storage without redundant length/header checks.
    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }
}

impl Packable for u64 {
    const ENCODED_LEN: u64 = 8;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes.as_u64()
    }
}

impl Packable for u32 {
    const ENCODED_LEN: u64 = 4;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(4, 4)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes.as_u64() as u32
    }
}

impl Packable for u16 {
    const ENCODED_LEN: u64 = 2;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(6, 2)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes.as_u64() as u16
    }
}

impl Packable for u8 {
    const ENCODED_LEN: u64 = 1;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self as u64).extract(7, 1)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes.get_byte(0)
    }
}

impl Packable for bool {
    const ENCODED_LEN: u64 = 1;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        if self {
            Bytes::from_slice(&[1])
        } else {
            Bytes::from_slice(&[0])
        }
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes.get_byte(0) != 0
    }
}

impl Packable for AppId {
    const ENCODED_LEN: u64 = 8;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self.0)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        AppId(bytes.as_u64())
    }
}

impl Packable for AssetId {
    const ENCODED_LEN: u64 = 8;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        Bytes::from_u64(self.0)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        AssetId(bytes.as_u64())
    }
}

impl Packable for Address {
    const ENCODED_LEN: u64 = 32;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Address::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_address(bytes)
    }
}

impl Packable for Bytes {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        bytes
    }
}

impl Packable for String {
    const ENCODED_LEN: u64 = 0;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        intrinsics::bytes_as_string(bytes)
    }
}

impl Packable for BigUInt {
    const ENCODED_LEN: u64 = 64;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        let raw = self.as_bytes();
        let len = raw.len();
        if len < 64 {
            Bytes::bzero(64 - len).concat(raw)
        } else {
            raw
        }
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        BigUInt::from_bytes(bytes)
    }
}

impl<const N: usize> Packable for [u8; N] {
    const ENCODED_LEN: u64 = N as u64;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        intrinsics::pack_to_bytes(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        intrinsics::assert(bytes.len() == N as u64);
        intrinsics::unpack_from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        intrinsics::unpack_from_bytes(bytes)
    }
}

impl<const N: usize> Packable for FixedBytes<N> {
    const ENCODED_LEN: u64 = N as u64;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        FixedBytes::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_fixed(bytes)
    }
}

/// Account selector accepted by AVM local-state opcodes: either a 32-byte [`Address`]
/// or a `u64` foreign-account offset (`0` = `Txn.sender`, `1..` = `Txn.accounts[i]`).
pub trait LocalAccount: Copy {
    fn local_get_u64(self, key: Bytes) -> u64;
    fn local_get_bytes(self, key: Bytes) -> Bytes;
    fn local_get_ex_u64(self, app_id: u64, key: Bytes) -> (u64, bool);
    fn local_get_ex_bytes(self, app_id: u64, key: Bytes) -> (Bytes, bool);
    fn local_put_u64(self, key: Bytes, val: u64);
    fn local_put_bytes(self, key: Bytes, val: Bytes);
    fn local_del(self, key: Bytes);
}

impl LocalAccount for Address {
    #[inline(always)]
    fn local_get_u64(self, key: Bytes) -> u64 {
        intrinsics::app_local_get_u64(self, key)
    }

    #[inline(always)]
    fn local_get_bytes(self, key: Bytes) -> Bytes {
        intrinsics::app_local_get_bytes(self, key)
    }

    #[inline(always)]
    fn local_get_ex_u64(self, app_id: u64, key: Bytes) -> (u64, bool) {
        intrinsics::app_local_get_ex_u64(self, app_id, key)
    }

    #[inline(always)]
    fn local_get_ex_bytes(self, app_id: u64, key: Bytes) -> (Bytes, bool) {
        intrinsics::app_local_get_ex_bytes(self, app_id, key)
    }

    #[inline(always)]
    fn local_put_u64(self, key: Bytes, val: u64) {
        intrinsics::app_local_put_u64(self, key, val);
    }

    #[inline(always)]
    fn local_put_bytes(self, key: Bytes, val: Bytes) {
        intrinsics::app_local_put_bytes(self, key, val);
    }

    #[inline(always)]
    fn local_del(self, key: Bytes) {
        intrinsics::app_local_del(self, key);
    }
}

impl LocalAccount for u64 {
    #[inline(always)]
    fn local_get_u64(self, key: Bytes) -> u64 {
        intrinsics::app_local_get_offset_u64(self, key)
    }

    #[inline(always)]
    fn local_get_bytes(self, key: Bytes) -> Bytes {
        intrinsics::app_local_get_offset_bytes(self, key)
    }

    #[inline(always)]
    fn local_get_ex_u64(self, app_id: u64, key: Bytes) -> (u64, bool) {
        intrinsics::app_local_get_ex_offset_u64(self, app_id, key)
    }

    #[inline(always)]
    fn local_get_ex_bytes(self, app_id: u64, key: Bytes) -> (Bytes, bool) {
        intrinsics::app_local_get_ex_offset_bytes(self, app_id, key)
    }

    #[inline(always)]
    fn local_put_u64(self, key: Bytes, val: u64) {
        intrinsics::app_local_put_offset_u64(self, key, val);
    }

    #[inline(always)]
    fn local_put_bytes(self, key: Bytes, val: Bytes) {
        intrinsics::app_local_put_offset_bytes(self, key, val);
    }

    #[inline(always)]
    fn local_del(self, key: Bytes) {
        intrinsics::app_local_del_offset(self, key);
    }
}

/// Values that can be stored natively in Algorand Global or Local state (either as a
/// native AVM `uint64` or as AVM `bytes`).
pub trait StateValue: Sized {
    fn global_get(key: Bytes) -> Self;
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool);
    fn global_put(key: Bytes, val: Self);
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self;
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool);
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self);

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (val, ok) = Self::global_get_ex(0, key);
        if ok { val } else { default }
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (val, ok) = Self::local_get_ex(account, 0, key);
        if ok { val } else { default }
    }

    /// Traps if the key is unset; implementations may decode raw bytes after the existence
    /// assertion so encode/decode round trips can be folded without a branch-created phi.
    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (val, ok) = Self::global_get_ex(0, key);
        intrinsics::assert(ok);
        val
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (val, ok) = Self::local_get_ex(account, 0, key);
        intrinsics::assert(ok);
        val
    }
}

impl StateValue for u64 {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::app_global_get_u64(key)
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        intrinsics::app_global_get_ex_u64(app_id, key)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_u64(key, val);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        account.local_get_u64(key)
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        account.local_get_ex_u64(app_id, key)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_u64(key, val);
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (val, ok) = intrinsics::app_global_get_ex_u64(0, key);
        intrinsics::select_u64(default, val, ok)
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (val, ok) = account.local_get_ex_u64(0, key);
        intrinsics::select_u64(default, val, ok)
    }
}

impl StateValue for bool {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::app_global_get_u64(key) != 0
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_global_get_ex_u64(app_id, key);
        (v != 0, ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_u64(key, val as u64);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        account.local_get_u64(key) != 0
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = account.local_get_ex_u64(app_id, key);
        (v != 0, ok)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_u64(key, val as u64);
    }
}

macro_rules! impl_sub_u64_state_value {
    ($($t:ty),+) => {
        $(
            impl StateValue for $t {
                #[inline(always)]
                fn global_get(key: Bytes) -> Self {
                    intrinsics::app_global_get_u64(key) as $t
                }

                #[inline(always)]
                fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
                    let (v, ok) = intrinsics::app_global_get_ex_u64(app_id, key);
                    (v as $t, ok)
                }

                #[inline(always)]
                fn global_put(key: Bytes, val: Self) {
                    intrinsics::app_global_put_u64(key, val as u64);
                }

                #[inline(always)]
                fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
                    account.local_get_u64(key) as $t
                }

                #[inline(always)]
                fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
                    let (v, ok) = account.local_get_ex_u64(app_id, key);
                    (v as $t, ok)
                }

                #[inline(always)]
                fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
                    account.local_put_u64(key, val as u64);
                }
            }
        )+
    };
}

impl_sub_u64_state_value!(u8, u16, u32);

impl StateValue for AppId {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        AppId(intrinsics::app_global_get_u64(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_global_get_ex_u64(app_id, key);
        (AppId(v), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_u64(key, val.0);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        AppId(account.local_get_u64(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = account.local_get_ex_u64(app_id, key);
        (AppId(v), ok)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_u64(key, val.0);
    }
}

impl StateValue for AssetId {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        AssetId(intrinsics::app_global_get_u64(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_global_get_ex_u64(app_id, key);
        (AssetId(v), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_u64(key, val.0);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        AssetId(account.local_get_u64(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = account.local_get_ex_u64(app_id, key);
        (AssetId(v), ok)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_u64(key, val.0);
    }
}

impl StateValue for Bytes {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::app_global_get_bytes(key)
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok { (raw, true) } else { (Bytes::empty(), false) }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val);
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        account.local_get_bytes(key)
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok { (raw, true) } else { (Bytes::empty(), false) }
    }

    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        raw
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        raw
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val);
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::select_bytes(default, raw, ok)
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (raw, ok) = account.local_get_ex_bytes(0, key);
        intrinsics::select_bytes(default, raw, ok)
    }
}

impl StateValue for Address {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_address(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_address(raw), true)
        } else {
            (Address::zero(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        intrinsics::bytes_as_address(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_address(raw), true)
        } else {
            (Address::zero(), false)
        }
    }

    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_address(raw)
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_address(raw)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::bytes_as_address(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (raw, ok) = account.local_get_ex_bytes(0, key);
        intrinsics::bytes_as_address(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }
}

impl StateValue for String {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_string(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_string(raw), true)
        } else {
            (String::empty(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        intrinsics::bytes_as_string(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_string(raw), true)
        } else {
            (String::empty(), false)
        }
    }

    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_string(raw)
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_string(raw)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::bytes_as_string(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (raw, ok) = account.local_get_ex_bytes(0, key);
        intrinsics::bytes_as_string(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }
}

impl StateValue for BigUInt {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_biguint(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_biguint(raw), true)
        } else {
            (BigUInt::zero(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        intrinsics::bytes_as_biguint(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_biguint(raw), true)
        } else {
            (BigUInt::zero(), false)
        }
    }

    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_biguint(raw)
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_biguint(raw)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::bytes_as_biguint(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (raw, ok) = account.local_get_ex_bytes(0, key);
        intrinsics::bytes_as_biguint(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }
}

impl<const N: usize> StateValue for FixedBytes<N> {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_fixed(raw), true)
        } else {
            (FixedBytes::zero(), false)
        }
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get<A: LocalAccount>(account: A, key: Bytes) -> Self {
        intrinsics::bytes_as_fixed(account.local_get_bytes(key))
    }

    #[inline(always)]
    fn local_get_ex<A: LocalAccount>(account: A, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = account.local_get_ex_bytes(app_id, key);
        if ok {
            (intrinsics::bytes_as_fixed(raw), true)
        } else {
            (FixedBytes::zero(), false)
        }
    }

    #[inline(always)]
    fn global_get_checked(key: Bytes) -> Self {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_fixed(raw)
    }

    #[inline(always)]
    fn local_get_checked<A: LocalAccount>(account: A, key: Bytes) -> Self {
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        intrinsics::assert(exists);
        intrinsics::bytes_as_fixed(raw)
    }

    #[inline(always)]
    fn local_put<A: LocalAccount>(account: A, key: Bytes, val: Self) {
        account.local_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn global_get_or(key: Bytes, default: Self) -> Self {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(0, key);
        intrinsics::bytes_as_fixed(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }

    #[inline(always)]
    fn local_get_or<A: LocalAccount>(account: A, key: Bytes, default: Self) -> Self {
        let (raw, ok) = account.local_get_ex_bytes(0, key);
        intrinsics::bytes_as_fixed(intrinsics::select_bytes(default.as_bytes(), raw, ok))
    }
}

/// Key provider for storage handles (`GlobalState`, `GlobalMap`, `LocalState`, `LocalMap`,
/// `StateBox`, `BoxRef`, `BoxMap`, `BoxVec`).
///
/// Defaults to [`RuntimeKey`] (carrying a runtime `Bytes` slice), while `#[puya_sdk::contract]`
/// generates zero-sized (`ZST`) marker types implementing `StorageKey` so contract fields occupy
/// 0 AVM stack slots and materialize their byte key only at the exact storage op site.
pub trait StorageKey: Copy {
    fn key_bytes(self) -> Bytes;
}

/// Default runtime key provider storing an AVM `Bytes` slice.
#[derive(Copy, Clone)]
pub struct RuntimeKey(Bytes);

impl RuntimeKey {
    #[inline(always)]
    pub fn from_slice(key: &[u8]) -> Self {
        Self(Bytes::from_slice(key))
    }

    #[inline(always)]
    pub fn from_bytes(key: Bytes) -> Self {
        Self(key)
    }
}

impl StorageKey for RuntimeKey {
    #[inline(always)]
    fn key_bytes(self) -> Bytes {
        self.0
    }
}

/// Typed handle to an application global state key (`app_global_get` / `app_global_put`).
pub struct GlobalState<T, K = RuntimeKey> {
    key: K,
    _marker: PhantomData<T>,
}

impl<T, K: Copy> Copy for GlobalState<T, K> {}
impl<T, K: Copy> Clone for GlobalState<T, K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> GlobalState<T, RuntimeKey> {
    #[inline(always)]
    pub fn new(key: &[u8]) -> Self {
        Self {
            key: RuntimeKey::from_slice(key),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_key(key: Bytes) -> Self {
        Self {
            key: RuntimeKey::from_bytes(key),
            _marker: PhantomData,
        }
    }
}

impl<T, K: StorageKey> GlobalState<T, K> {
    #[inline(always)]
    pub const fn from_key(key: K) -> Self {
        Self {
            key,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key(&self) -> Bytes {
        self.key.key_bytes()
    }

    /// Converts a ZST-keyed handle into a runtime-keyed handle passable to non-generic helpers.
    #[inline(always)]
    pub fn as_proxy(&self) -> GlobalState<T, RuntimeKey> {
        GlobalState::from_bytes_key(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn delete(&self) {
        intrinsics::app_global_del(self.key.key_bytes());
    }
}

impl<T: StateValue, K: StorageKey> GlobalState<T, K> {
    #[inline(always)]
    pub fn get(&self) -> T {
        T::global_get(self.key.key_bytes())
    }

    /// Reads the value and traps (`assert`) if the key does not exist in global state.
    #[inline(always)]
    pub fn value(&self) -> T {
        T::global_get_checked(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn try_get(&self) -> (T, bool) {
        T::global_get_ex(0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn maybe(&self) -> (T, bool) {
        T::global_get_ex(0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn get_or(&self, default: T) -> T {
        T::global_get_or(self.key.key_bytes(), default)
    }

    #[inline(always)]
    pub fn exists(&self) -> bool {
        let (_, ok) = intrinsics::app_global_get_ex_u64(0, self.key.key_bytes());
        ok
    }

    #[inline(always)]
    pub fn set(&self, val: T) {
        T::global_put(self.key.key_bytes(), val);
    }
}

/// Typed prefix-keyed Global State map (`key_prefix || encode(K)` -> `V`).
pub struct GlobalMap<K, V, P = RuntimeKey> {
    prefix: P,
    _marker: PhantomData<(K, V)>,
}

impl<K, V, P: Copy> Copy for GlobalMap<K, V, P> {}
impl<K, V, P: Copy> Clone for GlobalMap<K, V, P> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> GlobalMap<K, V, RuntimeKey> {
    #[inline(always)]
    pub fn new(prefix: &[u8]) -> Self {
        Self {
            prefix: RuntimeKey::from_slice(prefix),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_prefix(prefix: Bytes) -> Self {
        Self {
            prefix: RuntimeKey::from_bytes(prefix),
            _marker: PhantomData,
        }
    }
}

impl<K, V, P: StorageKey> GlobalMap<K, V, P> {
    #[inline(always)]
    pub const fn from_key(prefix: P) -> Self {
        Self {
            prefix,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key_prefix(&self) -> Bytes {
        self.prefix.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> GlobalMap<K, V, RuntimeKey> {
        GlobalMap::from_bytes_prefix(self.prefix.key_bytes())
    }
}

impl<K: Packable, V: StateValue, P: StorageKey> GlobalMap<K, V, P> {
    #[inline(always)]
    pub fn full_key(&self, key: K) -> Bytes {
        self.prefix.key_bytes().concat(key.to_bytes())
    }

    #[inline(always)]
    pub fn state(&self, key: K) -> GlobalState<V, RuntimeKey> {
        GlobalState::from_bytes_key(self.full_key(key))
    }

    #[inline(always)]
    pub fn get(&self, key: K) -> V {
        V::global_get_checked(self.full_key(key))
    }

    #[inline(always)]
    pub fn try_get(&self, key: K) -> (V, bool) {
        V::global_get_ex(0, self.full_key(key))
    }

    #[inline(always)]
    pub fn maybe(&self, key: K) -> (V, bool) {
        V::global_get_ex(0, self.full_key(key))
    }

    #[inline(always)]
    pub fn get_or(&self, key: K, default: V) -> V {
        V::global_get_or(self.full_key(key), default)
    }

    #[inline(always)]
    pub fn set(&self, key: K, val: V) {
        V::global_put(self.full_key(key), val);
    }

    #[inline(always)]
    pub fn delete(&self, key: K) {
        intrinsics::app_global_del(self.full_key(key));
    }

    #[inline(always)]
    pub fn exists(&self, key: K) -> bool {
        let (_, ok) = intrinsics::app_global_get_ex_u64(0, self.full_key(key));
        ok
    }

    #[inline(always)]
    pub fn contains(&self, key: K) -> bool {
        self.exists(key)
    }
}

/// Typed handle to an application local state key (`app_local_get` / `app_local_put`).
pub struct LocalState<T, K = RuntimeKey> {
    key: K,
    _marker: PhantomData<T>,
}

impl<T, K: Copy> Copy for LocalState<T, K> {}
impl<T, K: Copy> Clone for LocalState<T, K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> LocalState<T, RuntimeKey> {
    #[inline(always)]
    pub fn new(key: &[u8]) -> Self {
        Self {
            key: RuntimeKey::from_slice(key),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_key(key: Bytes) -> Self {
        Self {
            key: RuntimeKey::from_bytes(key),
            _marker: PhantomData,
        }
    }
}

impl<T, K: StorageKey> LocalState<T, K> {
    #[inline(always)]
    pub const fn from_key(key: K) -> Self {
        Self {
            key,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key(&self) -> Bytes {
        self.key.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> LocalState<T, RuntimeKey> {
        LocalState::from_bytes_key(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn delete<A: LocalAccount>(&self, account: A) {
        account.local_del(self.key.key_bytes());
    }

    #[inline(always)]
    pub fn exists<A: LocalAccount>(&self, account: A) -> bool {
        let (_, ok) = account.local_get_ex_u64(0, self.key.key_bytes());
        ok
    }
}

impl<T: StateValue, K: StorageKey> LocalState<T, K> {
    #[inline(always)]
    pub fn get<A: LocalAccount>(&self, account: A) -> T {
        T::local_get(account, self.key.key_bytes())
    }

    /// Reads the account's local state value and traps (`assert`) if unset.
    #[inline(always)]
    pub fn value<A: LocalAccount>(&self, account: A) -> T {
        T::local_get_checked(account, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn try_get<A: LocalAccount>(&self, account: A) -> (T, bool) {
        T::local_get_ex(account, 0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn maybe<A: LocalAccount>(&self, account: A) -> (T, bool) {
        T::local_get_ex(account, 0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn get_or<A: LocalAccount>(&self, account: A, default: T) -> T {
        T::local_get_or(account, self.key.key_bytes(), default)
    }

    #[inline(always)]
    pub fn set<A: LocalAccount>(&self, account: A, val: T) {
        T::local_put(account, self.key.key_bytes(), val);
    }
}

/// Typed prefix-keyed Local State map (`(account, key_prefix || encode(K))` -> `V`).
pub struct LocalMap<K, V, P = RuntimeKey> {
    prefix: P,
    _marker: PhantomData<(K, V)>,
}

impl<K, V, P: Copy> Copy for LocalMap<K, V, P> {}
impl<K, V, P: Copy> Clone for LocalMap<K, V, P> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> LocalMap<K, V, RuntimeKey> {
    #[inline(always)]
    pub fn new(prefix: &[u8]) -> Self {
        Self {
            prefix: RuntimeKey::from_slice(prefix),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_prefix(prefix: Bytes) -> Self {
        Self {
            prefix: RuntimeKey::from_bytes(prefix),
            _marker: PhantomData,
        }
    }
}

impl<K, V, P: StorageKey> LocalMap<K, V, P> {
    #[inline(always)]
    pub const fn from_key(prefix: P) -> Self {
        Self {
            prefix,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key_prefix(&self) -> Bytes {
        self.prefix.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> LocalMap<K, V, RuntimeKey> {
        LocalMap::from_bytes_prefix(self.prefix.key_bytes())
    }
}

impl<K: Packable, V: StateValue, P: StorageKey> LocalMap<K, V, P> {
    #[inline(always)]
    pub fn full_key(&self, key: K) -> Bytes {
        self.prefix.key_bytes().concat(key.to_bytes())
    }

    #[inline(always)]
    pub fn state(&self, key: K) -> LocalState<V, RuntimeKey> {
        LocalState::from_bytes_key(self.full_key(key))
    }

    #[inline(always)]
    pub fn get<A: LocalAccount>(&self, account: A, key: K) -> V {
        V::local_get_checked(account, self.full_key(key))
    }

    #[inline(always)]
    pub fn try_get<A: LocalAccount>(&self, account: A, key: K) -> (V, bool) {
        V::local_get_ex(account, 0, self.full_key(key))
    }

    #[inline(always)]
    pub fn maybe<A: LocalAccount>(&self, account: A, key: K) -> (V, bool) {
        V::local_get_ex(account, 0, self.full_key(key))
    }

    #[inline(always)]
    pub fn get_or<A: LocalAccount>(&self, account: A, key: K, default: V) -> V {
        V::local_get_or(account, self.full_key(key), default)
    }

    #[inline(always)]
    pub fn set<A: LocalAccount>(&self, account: A, key: K, val: V) {
        V::local_put(account, self.full_key(key), val);
    }

    #[inline(always)]
    pub fn delete<A: LocalAccount>(&self, account: A, key: K) {
        account.local_del(self.full_key(key));
    }

    #[inline(always)]
    pub fn exists<A: LocalAccount>(&self, account: A, key: K) -> bool {
        let (_, ok) = account.local_get_ex_u64(0, self.full_key(key));
        ok
    }

    #[inline(always)]
    pub fn contains<A: LocalAccount>(&self, account: A, key: K) -> bool {
        self.exists(account, key)
    }
}

/// Low-level untyped byte handle to an AVM Box (`box_create`, `box_resize`, `box_splice`,
/// `box_extract`, `box_replace`, `box_get`, `box_put`, `box_del`, `box_len`).
pub struct BoxRef<K = RuntimeKey> {
    key: K,
}

impl<K: Copy> Copy for BoxRef<K> {}
impl<K: Copy> Clone for BoxRef<K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl BoxRef<RuntimeKey> {
    #[inline(always)]
    pub fn new(key: &[u8]) -> Self {
        Self {
            key: RuntimeKey::from_slice(key),
        }
    }

    #[inline(always)]
    pub fn from_bytes_key(key: Bytes) -> Self {
        Self {
            key: RuntimeKey::from_bytes(key),
        }
    }
}

impl<K: StorageKey> BoxRef<K> {
    #[inline(always)]
    pub const fn from_key(key: K) -> Self {
        Self { key }
    }

    #[inline(always)]
    pub fn key(&self) -> Bytes {
        self.key.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> BoxRef<RuntimeKey> {
        BoxRef::from_bytes_key(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn create(&self, size: u64) -> bool {
        intrinsics::box_create(self.key.key_bytes(), size)
    }

    #[inline(always)]
    pub fn resize(&self, new_size: u64) {
        intrinsics::box_resize(self.key.key_bytes(), new_size);
    }

    #[inline(always)]
    pub fn splice(&self, start: u64, del_len: u64, val: Bytes) {
        intrinsics::box_splice(self.key.key_bytes(), start, del_len, val);
    }

    #[inline(always)]
    pub fn extract(&self, start: u64, len: u64) -> Bytes {
        intrinsics::box_extract(self.key.key_bytes(), start, len)
    }

    #[inline(always)]
    pub fn replace(&self, start: u64, val: Bytes) {
        intrinsics::box_replace(self.key.key_bytes(), start, val);
    }

    pub fn slice(&self, start: u64, end: u64) -> Bytes {
        box_extract_clamped(self.key.key_bytes(), start, end)
    }

    #[inline(always)]
    pub fn get(&self) -> Bytes {
        intrinsics::box_read_bridge::<Bytes>(self.key.key_bytes())
    }

    pub fn maybe(&self) -> (Bytes, bool) {
        intrinsics::box_get(self.key.key_bytes())
    }

    pub fn get_or(&self, default: Bytes) -> Bytes {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        intrinsics::select_bytes(default, raw, exists)
    }

    #[inline(always)]
    pub fn put(&self, val: Bytes) {
        intrinsics::box_write_dynamic_bridge(self.key.key_bytes(), val);
    }

    #[inline(always)]
    pub fn set(&self, val: Bytes) {
        self.put(val);
    }

    #[inline(always)]
    pub fn delete(&self) -> bool {
        intrinsics::box_del(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn exists(&self) -> bool {
        let (_, ok) = intrinsics::box_len(self.key.key_bytes());
        ok
    }

    /// Returns the byte length of the box, trapping (`assert`) if it does not exist.
    pub fn length(&self) -> u64 {
        let (len, ok) = intrinsics::box_len(self.key.key_bytes());
        intrinsics::assert(ok);
        len
    }

    #[inline(always)]
    pub fn length_maybe(&self) -> (u64, bool) {
        intrinsics::box_len(self.key.key_bytes())
    }
}

/// Typed handle to a single AVM Box (`box_create` / `box_get` / `box_put` / `box_del` /
/// `box_extract` / `box_replace` / `box_resize` / `box_splice`), supporting both ≤4 KB
/// whole-value access and >4 KB direct field/array access via [`BoxView`].
pub struct StateBox<T, K = RuntimeKey> {
    key: K,
    _marker: PhantomData<T>,
}

impl<T, K: Copy> Copy for StateBox<T, K> {}
impl<T, K: Copy> Clone for StateBox<T, K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> StateBox<T, RuntimeKey> {
    #[inline(always)]
    pub fn new(key: &[u8]) -> Self {
        Self {
            key: RuntimeKey::from_slice(key),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_key(key: Bytes) -> Self {
        Self {
            key: RuntimeKey::from_bytes(key),
            _marker: PhantomData,
        }
    }
}

impl<T, K: StorageKey> StateBox<T, K> {
    #[inline(always)]
    pub const fn from_key(key: K) -> Self {
        Self {
            key,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key(&self) -> Bytes {
        self.key.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> StateBox<T, RuntimeKey> {
        StateBox::from_bytes_key(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn as_ref_box(&self) -> BoxRef<K> {
        BoxRef::from_key(self.key)
    }

    /// Returns a composable zero-overhead [`BoxView`] at offset 0 for in-place >4 KB
    /// struct field and array mutations.
    #[inline(always)]
    pub fn as_view(&self) -> BoxView<T, K, RootHook> {
        BoxView::new_with_bit(self.key, 0, 0, RootHook)
    }

    #[inline(always)]
    pub fn create_with_size(&self, size: u64) -> bool {
        intrinsics::box_create(self.key.key_bytes(), size)
    }

    #[inline(always)]
    pub fn resize(&self, new_size: u64) {
        intrinsics::box_resize(self.key.key_bytes(), new_size);
    }

    #[inline(always)]
    pub fn splice(&self, start: u64, del_len: u64, val: Bytes) {
        intrinsics::box_splice(self.key.key_bytes(), start, del_len, val);
    }

    #[inline(always)]
    pub fn extract(&self, start: u64, len: u64) -> Bytes {
        intrinsics::box_extract(self.key.key_bytes(), start, len)
    }

    #[inline(always)]
    pub fn replace(&self, start: u64, val: Bytes) {
        intrinsics::box_replace(self.key.key_bytes(), start, val);
    }

    #[inline(always)]
    pub fn delete(&self) -> bool {
        intrinsics::box_del(self.key.key_bytes())
    }

    #[inline(always)]
    pub fn exists(&self) -> bool {
        let (_, ok) = intrinsics::box_len(self.key.key_bytes());
        ok
    }

    #[inline(always)]
    pub fn length(&self) -> (u64, bool) {
        intrinsics::box_len(self.key.key_bytes())
    }

    /// Returns the byte length of the box, trapping (`assert`) if the box does not exist.
    #[inline(always)]
    pub fn length_checked(&self) -> u64 {
        let (len, ok) = intrinsics::box_len(self.key.key_bytes());
        intrinsics::assert(ok);
        len
    }

    /// Directly reads a fixed-size field at `byte_offset` inside the box (`box_extract`),
    /// avoiding loading the entire box onto the 4 KB stack.
    #[inline(always)]
    pub fn read_at<F: Arc4Codec>(&self, byte_offset: u64) -> F {
        F::arc4_decode_unchecked(intrinsics::box_extract(
            self.key.key_bytes(),
            byte_offset,
            F::FIXED_LEN,
        ))
    }

    /// Directly overwrites a fixed-size field at `byte_offset` inside the box (`box_replace`).
    #[inline(always)]
    pub fn write_at<F: Arc4Codec>(&self, byte_offset: u64, val: F) {
        intrinsics::box_replace(self.key.key_bytes(), byte_offset, val.arc4_encode());
    }

    /// Directly reads a bit-packed boolean at `(byte_offset, bit_offset)` inside the box.
    #[inline(always)]
    pub fn read_bool_at(&self, byte_offset: u64, bit_offset: u64) -> bool {
        intrinsics::box_extract(self.key.key_bytes(), byte_offset, 1).get_bit(bit_offset)
    }

    /// Directly writes a bit-packed boolean at `(byte_offset, bit_offset)` inside the box.
    #[inline(always)]
    pub fn write_bool_at(&self, byte_offset: u64, bit_offset: u64, val: bool) {
        let byte = intrinsics::box_extract(self.key.key_bytes(), byte_offset, 1)
            .set_bit(bit_offset, val);
        intrinsics::box_replace(self.key.key_bytes(), byte_offset, byte);
    }
}

impl<K: StorageKey> StateBox<Bytes, K> {
    /// Reads raw bytes from a `StateBox<Bytes>` (without ARC-4 2-byte length prefix).
    #[inline(always)]
    pub fn get_raw(&self) -> Bytes {
        intrinsics::box_read_bridge::<Bytes>(self.key.key_bytes())
    }

    /// Reads `(raw_bytes, exists)` from a `StateBox<Bytes>` without ARC-4 framing.
    pub fn maybe_raw(&self) -> (Bytes, bool) {
        intrinsics::box_get(self.key.key_bytes())
    }

    /// Reads raw bytes or returns `default` if the box does not exist.
    pub fn get_raw_or(&self, default: Bytes) -> Bytes {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        intrinsics::select_bytes(default, raw, exists)
    }

    /// Writes raw bytes into a `StateBox<Bytes>` (`box_del` + `box_put`).
    #[inline(always)]
    pub fn set_raw(&self, val: Bytes) {
        intrinsics::box_write_dynamic_bridge(self.key.key_bytes(), val);
    }

    /// Extracts a clamped `[start..end]` slice directly from the box without loading >4 KB.
    pub fn slice(&self, start: u64, end: u64) -> Bytes {
        box_extract_clamped(self.key.key_bytes(), start, end)
    }
}

impl<T: Arc4Codec, K: StorageKey> StateBox<T, K> {
    #[inline(always)]
    pub fn create(&self) -> bool {
        intrinsics::box_create(self.key.key_bytes(), T::FIXED_LEN)
    }

    #[inline(always)]
    pub fn get(&self) -> T {
        let raw = intrinsics::box_read_bridge::<T>(self.key.key_bytes());
        T::arc4_decode_unchecked(raw)
    }

    pub fn try_get(&self) -> (T, bool) {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        if exists {
            (T::arc4_decode_unchecked(raw), true)
        } else {
            (T::arc4_default(), false)
        }
    }

    pub fn maybe(&self) -> (T, bool) {
        self.try_get()
    }

    pub fn get_or(&self, default: T) -> T {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        if exists {
            T::arc4_decode_unchecked(raw)
        } else {
            default
        }
    }

    #[inline(always)]
    pub fn set(&self, val: T) {
        let encoded = val.arc4_encode();
        if T::IS_DYNAMIC {
            intrinsics::box_write_dynamic_bridge(self.key.key_bytes(), encoded);
        } else {
            intrinsics::box_write_bridge(self.key.key_bytes(), encoded);
        }
    }
}

/// Backwards-compatible alias for [`StateBox`] (accepted by `#[puya_sdk::contract]`).
pub type AvmBox<T, K = RuntimeKey> = StateBox<T, K>;

/// Puyapy-style single-box handle over [`StateBox<T>`] with [`Packable`] value encoding.
///
/// `Box<Bytes>`/`Box<String>` store raw bytes (no ARC-4 length prefix), matching puyapy's
/// `bytes_only` box storage codec; ARC-4 structs/arrays use their ARC-4 encoding. Use
/// [`Box::create`] with an explicit byte size (for example `size_of::<T>()` or
/// `T::ENCODED_LEN`) and [`Box::value`]/[`Box::get`] to read the whole value.
///
/// For boxes larger than 4 KB or partial struct updates, prefer [`Box::as_view`] /
/// `#[arc4_struct]` `field_*` accessors, which operate in place without loading the full box.
pub struct Box<T, K = RuntimeKey> {
    inner: StateBox<T, K>,
}

impl<T, K: Copy> Copy for Box<T, K> {}
impl<T, K: Copy> Clone for Box<T, K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Box<T, RuntimeKey> {
    #[inline(always)]
    pub fn new(key: &[u8]) -> Self {
        Self {
            inner: StateBox::new(key),
        }
    }

    #[inline(always)]
    pub fn from_bytes_key(key: Bytes) -> Self {
        Self {
            inner: StateBox::from_bytes_key(key),
        }
    }
}

impl<T, K: StorageKey> Box<T, K> {
    #[inline(always)]
    pub const fn from_key(key: K) -> Self {
        Self {
            inner: StateBox::from_key(key),
        }
    }

    /// Wraps an existing [`StateBox`] handle (migration bridge between the two APIs).
    #[inline(always)]
    pub fn from_state_box(inner: StateBox<T, K>) -> Self {
        Self { inner }
    }

    /// Returns the underlying [`StateBox`] handle.
    #[inline(always)]
    pub fn as_state_box(&self) -> StateBox<T, K> {
        self.inner
    }

    #[inline(always)]
    pub fn key(&self) -> Bytes {
        self.inner.key()
    }

    /// Converts a ZST-keyed handle into a runtime-keyed handle passable to helpers.
    #[inline(always)]
    pub fn as_proxy(&self) -> Box<T, RuntimeKey> {
        Box::from_bytes_key(self.inner.key())
    }

    #[inline(always)]
    pub fn as_ref_box(&self) -> BoxRef<K> {
        self.inner.as_ref_box()
    }

    /// Creates the box with an explicit byte size (`box_create`), returning whether it was created.
    #[inline(always)]
    pub fn create(&self, size: u64) -> bool {
        self.inner.create_with_size(size)
    }

    /// Compatibility alias for [`Box::create`] matching [`StateBox::create_with_size`].
    #[inline(always)]
    pub fn create_with_size(&self, size: u64) -> bool {
        self.inner.create_with_size(size)
    }

    #[inline(always)]
    pub fn resize(&self, new_size: u64) {
        self.inner.resize(new_size);
    }

    #[inline(always)]
    pub fn splice(&self, start: u64, del_len: u64, val: Bytes) {
        self.inner.splice(start, del_len, val);
    }

    #[inline(always)]
    pub fn extract(&self, start: u64, len: u64) -> Bytes {
        self.inner.extract(start, len)
    }

    #[inline(always)]
    pub fn replace(&self, start: u64, val: Bytes) {
        self.inner.replace(start, val);
    }

    #[inline(always)]
    pub fn delete(&self) -> bool {
        self.inner.delete()
    }

    #[inline(always)]
    pub fn exists(&self) -> bool {
        self.inner.exists()
    }

    /// Returns the byte length of the box, trapping (`assert`) if it does not exist.
    #[inline(always)]
    pub fn length(&self) -> u64 {
        self.inner.length_checked()
    }

    #[inline(always)]
    pub fn length_checked(&self) -> u64 {
        self.inner.length_checked()
    }

    #[inline(always)]
    pub fn length_maybe(&self) -> (u64, bool) {
        self.inner.length()
    }
}

impl<T: Arc4Codec, K: StorageKey> Box<T, K> {
    /// Returns a composable zero-overhead [`BoxView`] at offset 0 for in-place >4 KB
    /// struct field and array mutations.
    #[inline(always)]
    pub fn as_view(&self) -> BoxView<T, K, RootHook> {
        self.inner.as_view()
    }

    #[inline(always)]
    pub fn read_at<F: Arc4Codec>(&self, byte_offset: u64) -> F {
        self.inner.read_at(byte_offset)
    }

    #[inline(always)]
    pub fn write_at<F: Arc4Codec>(&self, byte_offset: u64, val: F) {
        self.inner.write_at(byte_offset, val);
    }

    #[inline(always)]
    pub fn read_bool_at(&self, byte_offset: u64, bit_offset: u64) -> bool {
        self.inner.read_bool_at(byte_offset, bit_offset)
    }

    #[inline(always)]
    pub fn write_bool_at(&self, byte_offset: u64, bit_offset: u64, val: bool) {
        self.inner.write_bool_at(byte_offset, bit_offset, val);
    }
}

impl<T: Packable, K: StorageKey> Box<T, K> {
    /// Reads the whole box value and decodes it with [`Packable`], trapping if missing.
    #[inline(always)]
    pub fn value(&self) -> T {
        let raw = intrinsics::box_read_bridge::<T>(self.inner.key());
        T::from_bytes_unchecked(raw)
    }

    /// Alias for [`Box::value`] (puyapy-style `.get()` without a default traps if missing).
    #[inline(always)]
    pub fn get(&self) -> T {
        self.value()
    }

    /// Reads the box value or returns `default` if the box does not exist.
    #[inline(always)]
    pub fn get_or(&self, default: T) -> T {
        let (raw, exists) = intrinsics::box_get(self.inner.key());
        if exists {
            T::from_bytes_unchecked(raw)
        } else {
            default
        }
    }

    /// Writes the whole box value. Dynamic-sized values (`ENCODED_LEN == 0`) delete any
    /// existing box first so `box_put` never traps on a length change.
    #[inline(always)]
    pub fn set(&self, val: T) {
        let encoded = val.to_bytes();
        if T::ENCODED_LEN == 0 {
            intrinsics::box_write_dynamic_bridge(self.inner.key(), encoded);
        } else {
            intrinsics::box_write_bridge(self.inner.key(), encoded);
        }
    }
}

impl<T: Packable + Arc4Codec, K: StorageKey> Box<T, K> {
    /// Reads `(value, exists)` without trapping, returning `T::arc4_default()` on a miss.
    #[inline(always)]
    pub fn maybe(&self) -> (T, bool) {
        let (raw, exists) = intrinsics::box_get(self.inner.key());
        if exists {
            (T::from_bytes_unchecked(raw), true)
        } else {
            (T::arc4_default(), false)
        }
    }

    #[inline(always)]
    pub fn try_get(&self) -> (T, bool) {
        self.maybe()
    }
}

impl<K: StorageKey> Box<Bytes, K> {
    /// Reads raw bytes from a `Box<Bytes>` (without ARC-4 framing).
    #[inline(always)]
    pub fn get_raw(&self) -> Bytes {
        self.inner.get_raw()
    }

    /// Writes raw bytes into a `Box<Bytes>` (`box_del` + `box_put`).
    #[inline(always)]
    pub fn set_raw(&self, val: Bytes) {
        self.inner.set_raw(val);
    }

    #[inline(always)]
    pub fn maybe_raw(&self) -> (Bytes, bool) {
        self.inner.maybe_raw()
    }

    #[inline(always)]
    pub fn get_raw_or(&self, default: Bytes) -> Bytes {
        self.inner.get_raw_or(default)
    }

    /// Extracts a clamped `[start..end]` slice directly from the box without loading >4 KB.
    pub fn slice(&self, start: u64, end: u64) -> Bytes {
        self.inner.slice(start, end)
    }
}

/// Typed prefix-keyed AVM Box map (`box_get` / `box_put` / `box_del` / `box_len`).
pub struct BoxMap<K, V, P = RuntimeKey> {
    prefix: P,
    _marker: PhantomData<(K, V)>,
}

impl<K, V, P: Copy> Copy for BoxMap<K, V, P> {}
impl<K, V, P: Copy> Clone for BoxMap<K, V, P> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> BoxMap<K, V, RuntimeKey> {
    #[inline(always)]
    pub fn new(prefix: &[u8]) -> Self {
        Self {
            prefix: RuntimeKey::from_slice(prefix),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes_prefix(prefix: Bytes) -> Self {
        Self {
            prefix: RuntimeKey::from_bytes(prefix),
            _marker: PhantomData,
        }
    }
}

impl<K, V, P: StorageKey> BoxMap<K, V, P> {
    #[inline(always)]
    pub const fn from_key(prefix: P) -> Self {
        Self {
            prefix,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn prefix(&self) -> Bytes {
        self.prefix.key_bytes()
    }

    #[inline(always)]
    pub fn key_prefix(&self) -> Bytes {
        self.prefix.key_bytes()
    }

    #[inline(always)]
    pub fn as_proxy(&self) -> BoxMap<K, V, RuntimeKey> {
        BoxMap::from_bytes_prefix(self.prefix.key_bytes())
    }
}

impl<K: Packable, V: Packable, P: StorageKey> BoxMap<K, V, P> {
    #[inline(always)]
    pub fn box_key(&self, key: K) -> Bytes {
        self.prefix.key_bytes().concat(key.to_bytes())
    }

    /// Returns a first-class [`StateBox`] handle for the entry at `key`.
    #[inline(always)]
    pub fn box_at(&self, key: K) -> StateBox<V, RuntimeKey> {
        StateBox::from_bytes_key(self.box_key(key))
    }

    #[inline(always)]
    pub fn get(&self, key: K) -> V {
        let raw = intrinsics::box_read_bridge::<V>(self.box_key(key));
        V::from_bytes_unchecked(raw)
    }

    #[inline(always)]
    pub fn try_get(&self, key: K) -> (V, bool)
    where
        V: Arc4Codec,
    {
        let (raw, exists) = intrinsics::box_get(self.box_key(key));
        if exists {
            (V::from_bytes_unchecked(raw), true)
        } else {
            (V::arc4_default(), false)
        }
    }

    #[inline(always)]
    pub fn maybe(&self, key: K) -> (V, bool)
    where
        V: Arc4Codec,
    {
        self.try_get(key)
    }

    #[inline(always)]
    pub fn get_or(&self, key: K, default: V) -> V {
        let (raw, exists) = intrinsics::box_get(self.box_key(key));
        if exists {
            V::from_bytes_unchecked(raw)
        } else {
            default
        }
    }

    #[inline(always)]
    pub fn read_at<F: Arc4Codec>(&self, key: K, byte_offset: u64) -> F {
        F::arc4_decode_unchecked(intrinsics::box_extract(
            self.box_key(key),
            byte_offset,
            F::FIXED_LEN,
        ))
    }

    #[inline(always)]
    pub fn write_at<F: Arc4Codec>(&self, key: K, byte_offset: u64, val: F) {
        intrinsics::box_replace(self.box_key(key), byte_offset, val.arc4_encode());
    }

    #[inline(always)]
    fn write_key(&self, key: Bytes, val: V) {
        let encoded = val.to_bytes();
        if V::ENCODED_LEN == 0 {
            intrinsics::box_write_dynamic_bridge(key, encoded);
        } else {
            intrinsics::box_write_bridge(key, encoded);
        }
    }

    #[inline(always)]
    pub fn set(&self, key: K, val: V) {
        self.write_key(self.box_key(key), val);
    }

    /// Reads the entry at `key`, applies `f`, and writes the updated value back.
    ///
    /// The prefixed key is constructed once. The write uses the same dynamic-overwrite
    /// rule as [`BoxMap::set`]: values with `V::ENCODED_LEN == 0` emit `box_del` before
    /// `box_put`, so resizing dynamic entries never traps. Reads use the whole-value box
    /// read path; for large boxes or single-field updates, prefer
    /// `box_at(key).field_*()` generated by `#[arc4_struct]` to avoid loading the entire
    /// value.
    ///
    /// AVM stores closure captures inline in the closure value and rejects references
    /// inside aggregate types, so use a `move` closure whenever `f` captures outer values
    /// (for example `map.modify(key, move |v| ...)`).
    #[inline(always)]
    pub fn modify(&self, key: K, f: impl FnOnce(V) -> V) {
        let k = self.box_key(key);
        let raw = intrinsics::box_read_bridge::<V>(k);
        let updated = f(V::from_bytes_unchecked(raw));
        self.write_key(k, updated);
    }

    /// Alias for [`BoxMap::modify`] for callers that prefer update terminology.
    ///
    /// Like [`BoxMap::modify`], use a `move` closure when capturing outer values.
    #[inline(always)]
    pub fn update(&self, key: K, f: impl FnOnce(V) -> V) {
        self.modify(key, f);
    }

    #[inline(always)]
    pub fn delete(&self, key: K) -> bool {
        intrinsics::box_del(self.box_key(key))
    }

    #[inline(always)]
    pub fn exists(&self, key: K) -> bool {
        let (_, exists) = intrinsics::box_len(self.box_key(key));
        exists
    }

    #[inline(always)]
    pub fn contains(&self, key: K) -> bool {
        self.exists(key)
    }

    #[inline(always)]
    pub fn length(&self, key: K) -> u64 {
        let (len, ok) = intrinsics::box_len(self.box_key(key));
        intrinsics::assert(ok);
        len
    }

    #[inline(always)]
    pub fn length_maybe(&self, key: K) -> (u64, bool) {
        intrinsics::box_len(self.box_key(key))
    }
}

/// Fixed-element-size growable vector stored inside a single AVM Box (`box_extract` / `box_replace`).
pub struct BoxVec<T, K = RuntimeKey> {
    name: K,
    _marker: PhantomData<T>,
}

impl<T, K: Copy> Copy for BoxVec<T, K> {}
impl<T, K: Copy> Clone for BoxVec<T, K> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> BoxVec<T, RuntimeKey> {
    #[inline(always)]
    pub fn new(name: &[u8]) -> Self {
        Self {
            name: RuntimeKey::from_slice(name),
            _marker: PhantomData,
        }
    }
}

impl<T, K: StorageKey> BoxVec<T, K> {
    #[inline(always)]
    pub const fn from_key(name: K) -> Self {
        Self {
            name,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn name(&self) -> Bytes {
        self.name.key_bytes()
    }

    pub fn delete(&self) -> bool {
        intrinsics::box_del(self.name.key_bytes())
    }
}

impl<T: Packable, K: StorageKey> BoxVec<T, K> {
    #[inline(always)]
    pub fn len(&self) -> u64 {
        let (byte_len, exists) = intrinsics::box_len(self.name.key_bytes());
        if exists {
            byte_len / T::ENCODED_LEN
        } else {
            0
        }
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: u64) -> T {
        let offset = index * T::ENCODED_LEN;
        let raw = intrinsics::box_extract(self.name.key_bytes(), offset, T::ENCODED_LEN);
        T::from_bytes_unchecked(raw)
    }

    pub fn set(&self, index: u64, val: T) {
        let offset = index * T::ENCODED_LEN;
        intrinsics::box_replace(self.name.key_bytes(), offset, val.to_bytes());
    }

    pub fn push(&self, val: T) {
        let (cur_len, exists) = intrinsics::box_len(self.name.key_bytes());
        if exists {
            intrinsics::box_resize(self.name.key_bytes(), cur_len + T::ENCODED_LEN);
            intrinsics::box_replace(self.name.key_bytes(), cur_len, val.to_bytes());
        } else {
            intrinsics::box_put(self.name.key_bytes(), val.to_bytes());
        }
    }
}

// ============================================================================
// Large (>4 KB) In-Place Box Views & Shared Runtime Helpers
// ============================================================================

/// Compile-time composable hook invoked when a dynamic field inside a box grows or shrinks
/// by `delta` bytes, updating all enclosing structs' trailing ARC-4 dynamic head pointers.
pub trait BoxResizeHook: Copy {
    const IS_ROOT: bool;
    fn on_grow(self, key: Bytes, delta: u64);
    fn on_shrink(self, key: Bytes, delta: u64);
}

/// Top-level root box resize hook (zero-sized no-op).
#[derive(Copy, Clone)]
pub struct RootHook;

impl BoxResizeHook for RootHook {
    const IS_ROOT: bool = true;

    #[inline(always)]
    fn on_grow(self, _key: Bytes, _delta: u64) {}

    #[inline(always)]
    fn on_shrink(self, _key: Bytes, _delta: u64) {}
}

/// Zero-overhead typed view into a field or nested value inside an AVM Box, enabling
/// in-place reads, writes, appends, extends, and pops on boxes exceeding AVM's 4 KB stack limit.
pub struct BoxView<T, K = RuntimeKey, H = RootHook> {
    pub key: K,
    pub offset: u64,
    pub bit_offset: u64,
    pub hook: H,
    _marker: PhantomData<T>,
}

impl<T, K: Copy, H: Copy> Copy for BoxView<T, K, H> {}
impl<T, K: Copy, H: Copy> Clone for BoxView<T, K, H> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K: StorageKey, H: BoxResizeHook> BoxView<T, K, H> {
    #[inline(always)]
    pub const fn new_with_bit(key: K, offset: u64, bit_offset: u64, hook: H) -> Self {
        Self {
            key,
            offset,
            bit_offset,
            hook,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn key_bytes(&self) -> Bytes {
        self.key.key_bytes()
    }
}

/// Non-generic shared helper: resolves the byte offset of a non-first dynamic ARC-4
/// struct field stored in a box from its struct base and layout head-pointer offset.
pub fn box_dynamic_field_offset(key: Bytes, struct_base: u64, head_offset: u64) -> u64 {
    let ptr = struct_base + head_offset;
    struct_base + intrinsics::box_extract(key, ptr, 2).as_u64()
}

/// Non-generic shared helper: increments a 2-byte big-endian ARC-4 head offset pointer in a box.
pub fn box_update_offset_inc(key: Bytes, head_ptr_offset: u64, delta: u64) {
    let cur = intrinsics::box_extract(key, head_ptr_offset, 2).as_u64();
    let updated = Bytes::from_u64(cur + delta).extract(6, 2);
    intrinsics::box_replace(key, head_ptr_offset, updated);
}

/// Non-generic shared helper: decrements a 2-byte big-endian ARC-4 head offset pointer in a box.
pub fn box_update_offset_dec(key: Bytes, head_ptr_offset: u64, delta: u64) {
    let cur = intrinsics::box_extract(key, head_ptr_offset, 2).as_u64();
    let updated = Bytes::from_u64(cur - delta).extract(6, 2);
    intrinsics::box_replace(key, head_ptr_offset, updated);
}

/// Non-generic shared helper: appends/extends fixed-size elements to an ARC-4 dynamic array
/// located at `arr_off` inside a box (`box_resize` before `box_splice`).
pub fn box_dynamic_array_concat_fixed(
    key: Bytes,
    arr_off: u64,
    new_items_bytes: Bytes,
    new_items_count: u64,
    elem_size: u64,
) {
    let old_len = intrinsics::box_extract(key, arr_off, 2).as_u64();
    let (cur_box_len, _) = intrinsics::box_len(key);
    let delta = new_items_count * elem_size;
    intrinsics::box_resize(key, cur_box_len + delta);
    let new_len = old_len + new_items_count;
    intrinsics::box_replace(key, arr_off, Bytes::from_u64(new_len).extract(6, 2));
    intrinsics::box_splice(
        key,
        arr_off + 2 + old_len * elem_size,
        0,
        new_items_bytes,
    );
}

/// Non-generic shared helper: pops the last fixed-size element from an ARC-4 dynamic array
/// located at `arr_off` inside a box (`box_splice` before `box_resize`).
pub fn box_dynamic_array_pop_fixed(key: Bytes, arr_off: u64, elem_size: u64) -> Bytes {
    let old_len = intrinsics::box_extract(key, arr_off, 2).as_u64();
    let new_len = old_len - 1;
    let elem_off = arr_off + 2 + new_len * elem_size;
    let item = intrinsics::box_extract(key, elem_off, elem_size);
    intrinsics::box_replace(key, arr_off, Bytes::from_u64(new_len).extract(6, 2));
    intrinsics::box_splice(key, elem_off, elem_size, Bytes::empty());
    let (cur_box_len, _) = intrinsics::box_len(key);
    intrinsics::box_resize(key, cur_box_len - elem_size);
    item
}

/// Non-generic shared helper: appends/extends bit-packed booleans to an ARC-4 dynamic bool array
/// at `arr_off` inside a box. `read_step = 1` for bit-packed `Array<bool>`, `8` for
/// byte-per-bool `ReferenceArray<arc4::Bool>`. Returns the number of newly added bytes.
#[allow(clippy::manual_div_ceil)]
#[inline(never)]
pub fn box_dynamic_array_concat_bits(
    key: Bytes,
    arr_off: u64,
    new_items_bytes: Bytes,
    new_items_count: u64,
    read_step: u64,
) -> u64 {
    let old_len = intrinsics::box_extract(key, arr_off, 2).as_u64();
    let new_len = old_len + new_items_count;
    intrinsics::assert(new_len <= 65535);
    let old_bytes = (old_len + 7) / 8;
    let new_bytes = (new_len + 7) / 8;
    let byte_delta = new_bytes - old_bytes;
    if byte_delta != 0 {
        let (cur_box_len, _) = intrinsics::box_len(key);
        intrinsics::box_resize(key, cur_box_len + byte_delta);
        intrinsics::box_splice(key, arr_off + 2 + old_bytes, 0, Bytes::bzero(byte_delta));
    }
    intrinsics::box_replace(key, arr_off, Bytes::from_u64(new_len).extract(6, 2));

    let mut write_idx = old_len;
    let mut read_bit_idx = 0u64;
    while write_idx < new_len {
        let target_byte_off = arr_off + 2 + write_idx / 8;
        let mut byte_val = intrinsics::box_extract(key, target_byte_off, 1);
        let mut bit_pos = write_idx % 8;
        while bit_pos < 8 && write_idx < new_len {
            let bit = new_items_bytes.get_bit(read_bit_idx);
            byte_val = byte_val.set_bit(bit_pos, bit);
            read_bit_idx += read_step;
            write_idx += 1;
            bit_pos += 1;
        }
        intrinsics::box_replace(key, target_byte_off, byte_val);
    }
    byte_delta
}

/// Non-generic shared helper: pops the last bit from an ARC-4 dynamic bool array at `arr_off`.
/// Returns `(popped_bit, removed_bytes)` where `removed_bytes` is `0` or `1`.
pub fn box_dynamic_array_pop_bit(key: Bytes, arr_off: u64) -> (bool, u64) {
    let old_len = intrinsics::box_extract(key, arr_off, 2).as_u64();
    let last_idx = old_len - 1;
    let byte_off = arr_off + 2 + last_idx / 8;
    let bit_pos = last_idx % 8;
    let cur_byte = intrinsics::box_extract(key, byte_off, 1);
    let bit = cur_byte.get_bit(bit_pos);
    intrinsics::box_replace(key, arr_off, Bytes::from_u64(last_idx).extract(6, 2));
    if bit_pos == 0 {
        intrinsics::box_splice(key, byte_off, 1, Bytes::empty());
        let (cur_box_len, _) = intrinsics::box_len(key);
        intrinsics::box_resize(key, cur_box_len - 1);
        (bit, 1)
    } else {
        intrinsics::box_replace(key, byte_off, cur_byte.set_bit(bit_pos, false));
        (bit, 0)
    }
}

/// Non-generic shared helper: clamped `[start..end]` slice extraction directly from a box.
#[inline(never)]
pub fn box_extract_clamped(key: Bytes, start: u64, end: u64) -> Bytes {
    let (box_len, exists) = intrinsics::box_len(key);
    intrinsics::assert(exists);
    let s = intrinsics::select_u64(start, box_len, start >= box_len);
    let e0 = intrinsics::select_u64(end, box_len, end >= box_len);
    let e = intrinsics::select_u64(e0, s, e0 < s);
    intrinsics::box_extract(key, s, e - s)
}

impl<T: Arc4Codec, K: StorageKey, H: BoxResizeHook> BoxView<T, K, H> {
    /// Reads a fixed-size scalar or struct field directly via `box_extract` (supports bit-packed bools).
    pub fn get(&self) -> T {
        if T::IS_BOOL {
            let bit = intrinsics::box_extract(self.key.key_bytes(), self.offset, 1)
                .get_bit(self.bit_offset);
            T::arc4_from_bool(bit)
        } else {
            T::arc4_decode_unchecked(intrinsics::box_extract(
                self.key.key_bytes(),
                self.offset,
                T::FIXED_LEN,
            ))
        }
    }

    /// Overwrites a fixed-size scalar or struct field directly via `box_replace` (supports bit-packed bools).
    pub fn set(&self, val: T) {
        if T::IS_BOOL {
            let cur = intrinsics::box_extract(self.key.key_bytes(), self.offset, 1);
            let updated = cur.set_bit(self.bit_offset, T::arc4_to_bool(val));
            intrinsics::box_replace(self.key.key_bytes(), self.offset, updated);
        } else {
            intrinsics::box_replace(self.key.key_bytes(), self.offset, val.arc4_encode());
        }
    }
}

impl<T: Arc4Codec, K: StorageKey, H: BoxResizeHook> BoxView<Array<T>, K, H> {
    /// Reads the 2-byte ARC-4 element count directly from the box without loading elements.
    #[inline(always)]
    pub fn len(&self) -> u64 {
        intrinsics::box_extract(self.key.key_bytes(), self.offset, 2).as_u64()
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads element `idx` directly from a box-resident `Array<T>` (static or bool elements).
    #[inline(always)]
    pub fn get_item(&self, idx: u64) -> T {
        if T::IS_BOOL {
            intrinsics::assert(idx < self.len());
            let bit = intrinsics::box_extract(
                self.key.key_bytes(),
                self.offset + 2 + idx / 8,
                1,
            )
            .get_bit(idx % 8);
            T::arc4_from_bool(bit)
        } else {
            if !H::IS_ROOT {
                intrinsics::assert(idx < self.len());
            }
            let raw = intrinsics::box_extract(
                self.key.key_bytes(),
                self.offset + 2 + idx * T::FIXED_LEN,
                T::FIXED_LEN,
            );
            T::arc4_decode_unchecked(raw)
        }
    }

    /// Overwrites element `idx` directly inside a box-resident `Array<T>` (static or bool elements).
    #[inline(always)]
    pub fn set_item(&self, idx: u64, val: T) {
        if T::IS_BOOL {
            intrinsics::assert(idx < self.len());
            let byte_off = self.offset + 2 + idx / 8;
            let updated = intrinsics::box_extract(self.key.key_bytes(), byte_off, 1)
                .set_bit(idx % 8, T::arc4_to_bool(val));
            intrinsics::box_replace(self.key.key_bytes(), byte_off, updated);
        } else {
            if !H::IS_ROOT {
                intrinsics::assert(idx < self.len());
            }
            intrinsics::box_replace(
                self.key.key_bytes(),
                self.offset + 2 + idx * T::FIXED_LEN,
                val.arc4_encode(),
            );
        }
    }

    /// Returns a [`BoxView`] to static-size element `idx` for chained sub-field reads/writes
    /// (e.g. `grand.arr[idx].child.uint`).
    pub fn at(&self, idx: u64) -> BoxView<T, K, RootHook> {
        if !H::IS_ROOT {
            intrinsics::assert(idx < self.len());
        }
        BoxView::new_with_bit(
            self.key,
            self.offset + 2 + idx * T::FIXED_LEN,
            0,
            RootHook,
        )
    }

    /// Returns a [`BoxView`] to dynamic-size element `idx` inside a box-resident `Array<T>`
    /// (follows the 2-byte ARC-4 element offset relative to `self.offset + 2`).
    #[inline(always)]
    pub fn at_dyn(&self, idx: u64) -> BoxView<T, K, RootHook> {
        intrinsics::assert(idx < self.len());
        let rel = intrinsics::box_extract(self.key.key_bytes(), self.offset + 2 + idx * 2, 2).as_u64();
        BoxView::new_with_bit(self.key, self.offset + 2 + rel, 0, RootHook)
    }

    /// Appends one element in-place inside a box (>4 KB safe) and updates enclosing struct head offsets.
    pub fn append(&self, val: T) {
        if T::IS_BOOL {
            let single = Bytes::from_slice(&[0u8]).set_bit(0, T::arc4_to_bool(val));
            let delta = box_dynamic_array_concat_bits(self.key.key_bytes(), self.offset, single, 1, 1);
            if delta != 0 {
                self.hook.on_grow(self.key.key_bytes(), delta);
            }
        } else {
            box_dynamic_array_concat_fixed(
                self.key.key_bytes(),
                self.offset,
                val.arc4_encode(),
                1,
                T::FIXED_LEN,
            );
            self.hook.on_grow(self.key.key_bytes(), T::FIXED_LEN);
        }
    }

    /// Extends the box-resident array in-place with all elements of `items` (>4 KB safe).
    pub fn extend(&self, items: Array<T>) {
        let count = items.len();
        let body = items.as_bytes().extract_from(2);
        if T::IS_BOOL {
            let delta =
                box_dynamic_array_concat_bits(self.key.key_bytes(), self.offset, body, count, 1);
            if delta != 0 {
                self.hook.on_grow(self.key.key_bytes(), delta);
            }
        } else {
            box_dynamic_array_concat_fixed(
                self.key.key_bytes(),
                self.offset,
                body,
                count,
                T::FIXED_LEN,
            );
            self.hook.on_grow(self.key.key_bytes(), count * T::FIXED_LEN);
        }
    }

    /// Extends a box-resident bit-packed bool array from a byte-per-bool [`ReferenceArray`].
    pub fn extend_ref_bools(&self, items: ReferenceArray<T>) {
        let count = items.len();
        let delta = box_dynamic_array_concat_bits(
            self.key.key_bytes(),
            self.offset,
            items.as_bytes(),
            count,
            8,
        );
        if delta != 0 {
            self.hook.on_grow(self.key.key_bytes(), delta);
        }
    }

    /// Pops the last element in-place from a box-resident array (>4 KB safe) and updates enclosing offsets.
    pub fn pop(&self) -> T {
        if T::IS_BOOL {
            let (bit, delta) = box_dynamic_array_pop_bit(self.key.key_bytes(), self.offset);
            if delta != 0 {
                self.hook.on_shrink(self.key.key_bytes(), delta);
            }
            T::arc4_from_bool(bit)
        } else {
            let raw = box_dynamic_array_pop_fixed(self.key.key_bytes(), self.offset, T::FIXED_LEN);
            self.hook.on_shrink(self.key.key_bytes(), T::FIXED_LEN);
            T::arc4_decode_unchecked(raw)
        }
    }

    /// Reads the entire sub-array from the box via `box_extract` (when this sub-array fits in ≤4 KB,
    /// even if the enclosing box exceeds 4 KB).
    #[allow(clippy::manual_div_ceil)]
    pub fn read_all(&self) -> Array<T> {
        let count = self.len();
        let total = if T::IS_BOOL {
            2 + (count + 7) / 8
        } else {
            2 + count * T::FIXED_LEN
        };
        Array::from_bytes_unchecked(intrinsics::box_extract(
            self.key.key_bytes(),
            self.offset,
            total,
        ))
    }
}

impl<T: Arc4Codec, const N: usize, K: StorageKey, H: BoxResizeHook> BoxView<FixedArray<T, N>, K, H> {
    #[inline(always)]
    pub const fn len(&self) -> u64 {
        N as u64
    }

    #[inline(always)]
    pub fn get_item(&self, idx: u64) -> T {
        intrinsics::assert(idx < N as u64);
        if T::IS_BOOL {
            let bit = intrinsics::box_extract(
                self.key.key_bytes(),
                self.offset + idx / 8,
                1,
            )
            .get_bit(idx % 8);
            T::arc4_from_bool(bit)
        } else {
            T::arc4_decode_unchecked(intrinsics::box_extract(
                self.key.key_bytes(),
                self.offset + idx * T::FIXED_LEN,
                T::FIXED_LEN,
            ))
        }
    }

    #[inline(always)]
    pub fn set_item(&self, idx: u64, val: T) {
        intrinsics::assert(idx < N as u64);
        if T::IS_BOOL {
            let byte_off = self.offset + idx / 8;
            let updated = intrinsics::box_extract(self.key.key_bytes(), byte_off, 1)
                .set_bit(idx % 8, T::arc4_to_bool(val));
            intrinsics::box_replace(self.key.key_bytes(), byte_off, updated);
        } else {
            intrinsics::box_replace(
                self.key.key_bytes(),
                self.offset + idx * T::FIXED_LEN,
                val.arc4_encode(),
            );
        }
    }

    pub fn at(&self, idx: u64) -> BoxView<T, K, RootHook> {
        intrinsics::assert(idx < N as u64);
        BoxView::new_with_bit(self.key, self.offset + idx * T::FIXED_LEN, 0, RootHook)
    }
}

impl<const N: usize, K: StorageKey, H: BoxResizeHook> BoxView<FixedBytes<N>, K, H> {
    #[inline(always)]
    pub const fn len(&self) -> u64 {
        N as u64
    }

    pub fn extract(&self, start: u64, len: u64) -> Bytes {
        intrinsics::assert(start + len <= N as u64);
        intrinsics::box_extract(self.key.key_bytes(), self.offset + start, len)
    }

    pub fn replace(&self, start: u64, val: Bytes) {
        intrinsics::assert(start + val.len() <= N as u64);
        intrinsics::box_replace(self.key.key_bytes(), self.offset + start, val);
    }
}

/// Packed in-stack byte-slice vector (≤ 4 KB) backed by `extract3` / `replace3` / `concat`.
#[derive(Copy, Clone)]
pub struct AvmVec<T> {
    data: Bytes,
    _marker: PhantomData<T>,
}

/// Alias for [`AvmVec`].
pub type Arc4Vec<T> = AvmVec<T>;

impl<T: Packable> AvmVec<T> {
    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            data: Bytes::empty(),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn from_bytes(data: Bytes) -> Self {
        Self {
            data,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> Bytes {
        self.data
    }

    #[inline(always)]
    pub fn len(&self) -> u64 {
        self.data.len() / T::ENCODED_LEN
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.data.len() == 0
    }

    pub fn get(&self, index: u64) -> T {
        let offset = index * T::ENCODED_LEN;
        T::from_bytes(self.data.extract(offset, T::ENCODED_LEN))
    }

    pub fn set(&mut self, index: u64, val: T) {
        let offset = index * T::ENCODED_LEN;
        self.data = self.data.replace(offset, val.to_bytes());
    }

    pub fn push(&mut self, val: T) {
        self.data = self.data.concat(val.to_bytes());
    }
}
