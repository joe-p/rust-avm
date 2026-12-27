//! AVM storage primitives (`GlobalState`, `LocalState`, `BoxMap`, `BoxVec`, `AvmVec`)
//! and serialization traits (`Packable`, `StateValue`).

use core::marker::PhantomData;

use crate::arc4::Arc4Codec;
use crate::intrinsics;
use crate::types::{Address, AppId, Arc4UInt128, AssetId, Bytes, FixedBytes, String, UInt512};

/// Fixed-size or byte-serializable AVM value used in `BoxMap`, `BoxVec`, and `AvmVec`.
pub trait Packable: Sized {
    /// Fixed byte length for static types (0 for dynamically sized `Bytes`/`String`).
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

impl Packable for UInt512 {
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
        UInt512::from_bytes(bytes)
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

impl Packable for Arc4UInt128 {
    const ENCODED_LEN: u64 = 16;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        self.as_bytes()
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        Arc4UInt128::from_bytes(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        intrinsics::bytes_as_arc4_u128(bytes)
    }
}

/// Values that can be stored natively in Algorand Global or Local state (either as a
/// native AVM `uint64` or as AVM `bytes`).
pub trait StateValue: Sized {
    fn global_get(key: Bytes) -> Self;
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool);
    fn global_put(key: Bytes, val: Self);
    fn local_get(account: Address, key: Bytes) -> Self;
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool);
    fn local_put(account: Address, key: Bytes, val: Self);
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
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::app_local_get_u64(account, key)
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        intrinsics::app_local_get_ex_u64(account, app_id, key)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_u64(account, key, val);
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
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::app_local_get_u64(account, key) != 0
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_local_get_ex_u64(account, app_id, key);
        (v != 0, ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_u64(account, key, val as u64);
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
                fn local_get(account: Address, key: Bytes) -> Self {
                    intrinsics::app_local_get_u64(account, key) as $t
                }

                #[inline(always)]
                fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
                    let (v, ok) = intrinsics::app_local_get_ex_u64(account, app_id, key);
                    (v as $t, ok)
                }

                #[inline(always)]
                fn local_put(account: Address, key: Bytes, val: Self) {
                    intrinsics::app_local_put_u64(account, key, val as u64);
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
    fn local_get(account: Address, key: Bytes) -> Self {
        AppId(intrinsics::app_local_get_u64(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_local_get_ex_u64(account, app_id, key);
        (AppId(v), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_u64(account, key, val.0);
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
    fn local_get(account: Address, key: Bytes) -> Self {
        AssetId(intrinsics::app_local_get_u64(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (v, ok) = intrinsics::app_local_get_ex_u64(account, app_id, key);
        (AssetId(v), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_u64(account, key, val.0);
    }
}

impl StateValue for Bytes {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::app_global_get_bytes(key)
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        intrinsics::app_global_get_ex_bytes(app_id, key)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val);
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::app_local_get_bytes(account, key)
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        intrinsics::app_local_get_ex_bytes(account, app_id, key)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val);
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
        (intrinsics::bytes_as_address(raw), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::bytes_as_address(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        (intrinsics::bytes_as_address(raw), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.as_bytes());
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
        (intrinsics::bytes_as_string(raw), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::bytes_as_string(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        (intrinsics::bytes_as_string(raw), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.as_bytes());
    }
}

impl StateValue for UInt512 {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        (intrinsics::bytes_as_uint512(raw), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::bytes_as_uint512(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        (intrinsics::bytes_as_uint512(raw), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.as_bytes());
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
        (intrinsics::bytes_as_fixed(raw), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::bytes_as_fixed(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        (intrinsics::bytes_as_fixed(raw), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.as_bytes());
    }
}

impl StateValue for Arc4UInt128 {
    #[inline(always)]
    fn global_get(key: Bytes) -> Self {
        intrinsics::bytes_as_arc4_u128(intrinsics::app_global_get_bytes(key))
    }

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_global_get_ex_bytes(app_id, key);
        (intrinsics::bytes_as_arc4_u128(raw), ok)
    }

    #[inline(always)]
    fn global_put(key: Bytes, val: Self) {
        intrinsics::app_global_put_bytes(key, val.as_bytes());
    }

    #[inline(always)]
    fn local_get(account: Address, key: Bytes) -> Self {
        intrinsics::bytes_as_arc4_u128(intrinsics::app_local_get_bytes(account, key))
    }

    #[inline(always)]
    fn local_get_ex(account: Address, app_id: u64, key: Bytes) -> (Self, bool) {
        let (raw, ok) = intrinsics::app_local_get_ex_bytes(account, app_id, key);
        (intrinsics::bytes_as_arc4_u128(raw), ok)
    }

    #[inline(always)]
    fn local_put(account: Address, key: Bytes, val: Self) {
        intrinsics::app_local_put_bytes(account, key, val.as_bytes());
    }
}

/// Key provider for storage handles (`GlobalState`, `LocalState`, `StateBox`, `BoxMap`, `BoxVec`).
///
/// Defaults to [`RuntimeKey`] (carrying a runtime `Bytes` slice), while `#[avm_sdk::contract]`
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

    #[inline(always)]
    pub fn try_get(&self) -> (T, bool) {
        T::global_get_ex(0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn get_or(&self, default: T) -> T {
        let (val, ok) = T::global_get_ex(0, self.key.key_bytes());
        if ok { val } else { default }
    }

    #[inline(always)]
    pub fn exists(&self) -> bool {
        let (_, ok) = T::global_get_ex(0, self.key.key_bytes());
        ok
    }

    #[inline(always)]
    pub fn set(&self, val: T) {
        T::global_put(self.key.key_bytes(), val);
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
    pub fn delete(&self, account: Address) {
        intrinsics::app_local_del(account, self.key.key_bytes());
    }
}

impl<T: StateValue, K: StorageKey> LocalState<T, K> {
    #[inline(always)]
    pub fn get(&self, account: Address) -> T {
        T::local_get(account, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn try_get(&self, account: Address) -> (T, bool) {
        T::local_get_ex(account, 0, self.key.key_bytes())
    }

    #[inline(always)]
    pub fn get_or(&self, account: Address, default: T) -> T {
        let (val, ok) = T::local_get_ex(account, 0, self.key.key_bytes());
        if ok { val } else { default }
    }

    #[inline(always)]
    pub fn set(&self, account: Address, val: T) {
        T::local_put(account, self.key.key_bytes(), val);
    }
}

/// Typed handle to a single AVM Box (`box_create` / `box_get` / `box_put` / `box_del` /
/// `box_extract` / `box_replace`), supporting both ≤4 KB whole-value access and >4 KB
/// direct field reads/writes via byte offsets.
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
    pub fn create_with_size(&self, size: u64) -> bool {
        intrinsics::box_create(self.key.key_bytes(), size)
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

impl<T: Arc4Codec, K: StorageKey> StateBox<T, K> {
    #[inline(always)]
    pub fn create(&self) -> bool {
        intrinsics::box_create(self.key.key_bytes(), T::FIXED_LEN)
    }

    #[inline(always)]
    pub fn get(&self) -> T {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        intrinsics::assert(exists);
        T::arc4_decode_unchecked(raw)
    }

    #[inline(always)]
    pub fn try_get(&self) -> (T, bool) {
        let (raw, exists) = intrinsics::box_get(self.key.key_bytes());
        if exists {
            (T::arc4_decode_unchecked(raw), true)
        } else {
            (T::arc4_default(), false)
        }
    }

    #[inline(always)]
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
            let _ = intrinsics::box_del(self.key.key_bytes());
        }
        intrinsics::box_put(self.key.key_bytes(), encoded);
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
}

impl<K: Packable, V: Packable, P: StorageKey> BoxMap<K, V, P> {
    #[inline(always)]
    pub fn box_key(&self, key: K) -> Bytes {
        self.prefix.key_bytes().concat(key.to_bytes())
    }

    #[inline(always)]
    pub fn get(&self, key: K) -> V {
        let (raw, exists) = intrinsics::box_get(self.box_key(key));
        intrinsics::assert(exists);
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
    pub fn set(&self, key: K, val: V) {
        intrinsics::box_put(self.box_key(key), val.to_bytes());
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

    #[inline(always)]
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

    #[inline(always)]
    pub fn get(&self, index: u64) -> T {
        let offset = index * T::ENCODED_LEN;
        let raw = intrinsics::box_extract(self.name.key_bytes(), offset, T::ENCODED_LEN);
        T::from_bytes_unchecked(raw)
    }

    #[inline(always)]
    pub fn set(&self, index: u64, val: T) {
        let offset = index * T::ENCODED_LEN;
        intrinsics::box_replace(self.name.key_bytes(), offset, val.to_bytes());
    }

    #[inline(always)]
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

    #[inline(always)]
    pub fn get(&self, index: u64) -> T {
        let offset = index * T::ENCODED_LEN;
        T::from_bytes(self.data.extract(offset, T::ENCODED_LEN))
    }

    #[inline(always)]
    pub fn set(&mut self, index: u64, val: T) {
        let offset = index * T::ENCODED_LEN;
        self.data = self.data.replace(offset, val.to_bytes());
    }

    #[inline(always)]
    pub fn push(&mut self, val: T) {
        self.data = self.data.concat(val.to_bytes());
    }
}
