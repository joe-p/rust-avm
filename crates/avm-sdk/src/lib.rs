//! `no_std` Algorand AVM SDK.
//!
//! Phase 1 placeholder — AVM-native opaque types (`Bytes`, `Address`, `GlobalState`,
//! `BoxMap`) and `#[avm::intrinsic]` stubs will be expanded in Phase 3.
#![no_std]

/// Algorand Application ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AppId(pub u64);

/// Algorand Standard Asset ID (newtype over `u64`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct AssetId(pub u64);
