//! Typed inner-transaction builders (`AbiTxnSpec`) and inner ARC-4 application-call builders
//! (`AbiCall` / `AbiApplicationCall`).
//!
//! All builders are `Copy` values whose forwarding setters are `#[inline(always)]`, so they
//! lower to the same `itxn_begin` / `itxn_next` / `itxn_field` / `itxn_submit` sequence as
//! hand-written [`crate::itxn`] calls with zero runtime overhead.
//!
//! # `AbiTxnSpec` contract and field emission order
//!
//! A standalone inner transaction emits its fields in the following canonical order:
//!
//! 1. `itxn_begin` (or `itxn_next` when emitted inside an [`AbiCall`] group);
//! 2. `TypeEnum` (always; builders never additionally emit the aliasing `Type` field);
//! 3. `Sender` when set;
//! 4. type-specific required fields and optional setters in declaration order documented on
//!    each builder (for example `Receiver`, `Amount`, `CloseRemainderTo` for [`AbiPayment`]);
//! 5. `Note`, `Lease`, then `RekeyTo` when set;
//! 6. `Fee` (always; defaults to `0` / [`InnerTxnFee::Pooled`]).
//!
//! Application-call builders ([`AbiApplicationCall`], [`AbiCall`], and [`crate::Arc4Create`])
//! share [`AbiAppCallFields`] and emit their optional fields in this order:
//!
//! 1. `ApprovalProgram` *or* `ApprovalProgramPages` (mutually exclusive; the most recent
//!    setter wins);
//! 2. `ClearStateProgram` *or* `ClearStateProgramPages` (mutually exclusive; the most recent
//!    setter wins);
//! 3. `ExtraProgramPages` (omitted when unset or `0`);
//! 4. `GlobalNumUint`, `GlobalNumByteSlice`, `LocalNumUint`, `LocalNumByteSlice` (each omitted
//!    when unset or `0`);
//! 5. `OnCompletion` when explicitly set (omitted by default, preserving AVM's `NoOp` default);
//! 6. `Sender`, `Note`, `Lease`, `RekeyTo` when set;
//! 7. `Accounts`, `Assets`, then `Applications` resource references in tuple order;
//! 8. `RejectVersion` when set;
//! 9. `TypeEnum` followed by `Fee`.
//!
//! [`AbiCall`] and [`crate::Arc4Create`] emit `ApplicationID` (when present) and
//! `ApplicationArgs` (selector then ARC-4 encoded args) before the shared application-call
//! fields above, preserving the existing field order and bytecode artifacts. Optional fields
//! that are unset emit no ops. AVM aliasing constraints are enforced structurally: builders
//! choose one of `Type`/`TypeEnum`, one of `ApprovalProgram`/`ApprovalProgramPages`, and one of
//! `ClearStateProgram`/`ClearStateProgramPages`.
//!
//! # `Lease` limitation
//!
//! The bundled Puya `itxn_field` immediate enum does not include `Lease` (the AVM does not
//! expose it as an inner-transaction field), so `.lease()` setters retain the value in the
//! builder for API uniformity without emitting an invalid `itxn_field Lease` opcode. All other
//! optional fields emit no ops when unset.
//!
//! # Composable inner transaction groups
//!
//! [`AbiTxnGroupBuilder`] (aliased as [`AbiGroup`]) composes typed transactions and a terminal
//! ARC-4 application call without runtime arrays or closures:
//!
//! ```ignore
//! use avm_sdk::arc4::{AbiAssetTransfer, AbiGroup, AbiPayment};
//!
//! // Static group: lowers to the exact hand-written `itxn_begin`/`itxn_next` sequence.
//! let receipt = AbiGroup::begin(AbiPayment::new(receiver, amount))
//!     .next(AbiAssetTransfer::new(asset, receiver, 1))
//!     .call(typed_call)
//!     .submit_ret_receipt();
//!
//! // Dynamic group: conditional/loop-staged transactions use runtime `begin_or_next`
//! // decisions only when needed and still emit no runtime arrays.
//! let mut group = AbiGroup::begin(AbiPayment::new(receiver, 1));
//! if should_pay_asset {
//!     group = group.next(AbiAssetTransfer::new(asset, receiver, 1));
//! }
//! for _ in 0..n {
//!     group = group.next(AbiPayment::new(receiver, 1));
//! }
//! let returned = group.call(typed_call).submit_ret();
//! ```
//!
//! Static chains know at compile time whether `itxn_begin` or `itxn_next` is required.
//! Conditional first transactions (or a loop starting from an empty builder) use
//! [`AbiTxnGroupBuilder::push_if`] / [`AbiTxnGroupBuilder::push`] and track a boolean
//! `started` state matching hand-written `itxn::begin_or_next` logic. For conditional middle
//! transactions prefer `if cond { group = group.next(txn); }` so transaction construction is
//! inside the branch.
//!
//! Receipt metadata (`submit_receipt` / `submit_ret_receipt`, terminal group index, group
//! size, and `gitxn <idx>` created IDs) requires exact group-count tracking. Builders are
//! uncounted by default for zero runtime overhead; opt in with
//! [`AbiTxnGroupBuilder::new_counted`] / [`AbiTxnGroupBuilder::begin_counted`] (or
//! [`AbiTxnGroupBuilder::counted`] on an empty builder) and use `.submit` / `.submit_ret`
//! when metadata is not needed. `gitxn` group indices must be compile-time constants
//! (`0..=255`).
//!
//! # Fee semantics
//!
//! All typed transaction builders default to [`InnerTxnFee::Pooled`] (`itxn_field Fee 0`);
//! the outer application call/group fee credit covers the inner transaction. Use
//! `.fee(InnerTxnFee::Exact(n))`, `.exact_fee(n)`, or
//! [`AbiPayment::with_min_fee`] / [`AbiAssetTransfer::with_min_fee`] when
//! the app account must pay `n` / `Global.min_txn_fee` explicitly. Burning explicit fees
//! inside a group does not change the outer fee accounting; `InnerTxnFee::min_fee()` reads
//! `Global.min_txn_fee` at runtime.

use core::marker::PhantomData;

use crate::arc4::{Arc4Codec, abi_return};
use crate::intrinsics;
use crate::types::{Address, AppId, AssetId, Bytes, OnCompletion, TxnType};

/// Fee handling for an inner transaction emitted by [`AbiCall`] / [`AbiTxnSpec`] builders.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum InnerTxnFee {
    /// Fee `0`, pooled from the outer transaction / group fee credit.
    Pooled,
    /// Explicit fee in microAlgos (`itxn_field Fee`).
    Exact(u64),
}

impl InnerTxnFee {
    /// Returns the `u64` passed to `itxn_field Fee`.
    #[inline(always)]
    pub const fn resolve(self) -> u64 {
        match self {
            InnerTxnFee::Pooled => 0,
            InnerTxnFee::Exact(fee) => fee,
        }
    }

    /// Uses `Global.min_txn_fee` as an explicit fee (paid by the app account).
    #[inline(always)]
    pub fn min_fee() -> Self {
        Self::Exact(crate::global::min_txn_fee())
    }
}

impl From<u64> for InnerTxnFee {
    #[inline(always)]
    fn from(fee: u64) -> Self {
        if fee == 0 {
            InnerTxnFee::Pooled
        } else {
            InnerTxnFee::Exact(fee)
        }
    }
}

/// Marker return type for generated typed call clients whose ABI method returns unit (`()`)
/// or never (`!`). Deliberately does **not** implement `Arc4Codec`, so calling
/// `submit_ret`/`submit_ret_receipt` on a void client is a compile-time error.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct AbiVoid;

/// Common optional fields shared by all inner transaction builders.
#[derive(Copy, Clone, Eq, PartialEq)]
struct AbiTxnCommon {
    sender: Option<Address>,
    rekey_to: Option<Address>,
    note: Option<Bytes>,
    lease: Option<Bytes>,
}

impl AbiTxnCommon {
    #[inline(always)]
    const fn new() -> Self {
        Self {
            sender: None,
            rekey_to: None,
            note: None,
            lease: None,
        }
    }

    #[inline(always)]
    fn sender(mut self, sender: Address) -> Self {
        self.sender = Some(sender);
        self
    }

    #[inline(always)]
    fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.rekey_to = Some(rekey_to);
        self
    }

    #[inline(always)]
    fn note(mut self, note: Bytes) -> Self {
        self.note = Some(note);
        self
    }

    #[inline(always)]
    fn lease(mut self, lease: Bytes) -> Self {
        self.lease = Some(lease);
        self
    }

    #[inline(always)]
    fn emit_sender(self) {
        if let Some(sender) = self.sender {
            intrinsics::itxn_field_sender(sender);
        }
    }

    #[inline(always)]
    fn emit_tail(self) {
        if let Some(note) = self.note {
            intrinsics::itxn_field_note(note);
        }
        // NOTE: AVM/Puya `itxn_field` does not expose a `Lease` immediate, so the builder
        // stores `lease` for API compatibility/future AVM versions but cannot emit it today.
        if let Some(rekey_to) = self.rekey_to {
            intrinsics::itxn_field_rekey_to(rekey_to);
        }
    }
}

/// One to four approval/clear program page values for
/// `ApprovalProgramPages` / `ClearStateProgramPages`.
///
/// AVM accepts at most four 4096-byte program pages per program. Builders emit one field op
/// per page in order and never combine these with the single-program (`ApprovalProgram` /
/// `ClearStateProgram`) fields.
#[derive(Copy, Clone, Eq, PartialEq)]
pub enum AbiProgramPages {
    /// One page.
    One(Bytes),
    /// Two pages.
    Two(Bytes, Bytes),
    /// Three pages.
    Three(Bytes, Bytes, Bytes),
    /// Four pages.
    Four(Bytes, Bytes, Bytes, Bytes),
}

impl AbiProgramPages {
    /// Total byte length of all program pages (used to derive `ExtraProgramPages` using
    /// [`extra_program_pages_for_program_lengths`] conventions).
    #[inline(always)]
    pub fn len_bytes(self) -> u64 {
        match self {
            AbiProgramPages::One(p0) => p0.len(),
            AbiProgramPages::Two(p0, p1) => p0.len() + p1.len(),
            AbiProgramPages::Three(p0, p1, p2) => p0.len() + p1.len() + p2.len(),
            AbiProgramPages::Four(p0, p1, p2, p3) => {
                p0.len() + p1.len() + p2.len() + p3.len()
            }
        }
    }

    #[inline(always)]
    fn emit_approval(self) {
        match self {
            AbiProgramPages::One(p0) => intrinsics::itxn_field_approval_program_pages(p0),
            AbiProgramPages::Two(p0, p1) => {
                intrinsics::itxn_field_approval_program_pages(p0);
                intrinsics::itxn_field_approval_program_pages(p1);
            }
            AbiProgramPages::Three(p0, p1, p2) => {
                intrinsics::itxn_field_approval_program_pages(p0);
                intrinsics::itxn_field_approval_program_pages(p1);
                intrinsics::itxn_field_approval_program_pages(p2);
            }
            AbiProgramPages::Four(p0, p1, p2, p3) => {
                intrinsics::itxn_field_approval_program_pages(p0);
                intrinsics::itxn_field_approval_program_pages(p1);
                intrinsics::itxn_field_approval_program_pages(p2);
                intrinsics::itxn_field_approval_program_pages(p3);
            }
        }
    }

    #[inline(always)]
    fn emit_clear(self) {
        match self {
            AbiProgramPages::One(p0) => intrinsics::itxn_field_clear_state_program_pages(p0),
            AbiProgramPages::Two(p0, p1) => {
                intrinsics::itxn_field_clear_state_program_pages(p0);
                intrinsics::itxn_field_clear_state_program_pages(p1);
            }
            AbiProgramPages::Three(p0, p1, p2) => {
                intrinsics::itxn_field_clear_state_program_pages(p0);
                intrinsics::itxn_field_clear_state_program_pages(p1);
                intrinsics::itxn_field_clear_state_program_pages(p2);
            }
            AbiProgramPages::Four(p0, p1, p2, p3) => {
                intrinsics::itxn_field_clear_state_program_pages(p0);
                intrinsics::itxn_field_clear_state_program_pages(p1);
                intrinsics::itxn_field_clear_state_program_pages(p2);
                intrinsics::itxn_field_clear_state_program_pages(p3);
            }
        }
    }
}

/// Computes AVM `ExtraProgramPages` from combined approval + clear program byte lengths,
/// matching [`crate::Arc4Create`] / `compile_contract!` conventions
/// (`ceil(total / 2048) - 1`, clamped to zero for empty/small programs).
#[inline(always)]
pub const fn extra_program_pages_for_program_lengths(
    approval_len: usize,
    clear_len: usize,
) -> u64 {
    let total = approval_len.saturating_add(clear_len);
    if total <= crate::compiled::APP_PAGE_BYTES {
        0
    } else {
        ((total - 1) / crate::compiled::APP_PAGE_BYTES) as u64
    }
}

/// Computes AVM `ExtraProgramPages` from runtime combined program byte lengths.
#[inline(always)]
pub const fn extra_program_pages_for_total_bytes(total: u64) -> u64 {
    let page = crate::compiled::APP_PAGE_BYTES as u64;
    if total <= page {
        0
    } else {
        (total - 1) / page
    }
}

/// Converts a single page or a 1..=4 tuple of page values into [`AbiProgramPages`].
pub trait IntoAbiProgramPages {
    #[doc(hidden)]
    fn into_abi_program_pages(self) -> AbiProgramPages;
}

impl IntoAbiProgramPages for Bytes {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        AbiProgramPages::One(self)
    }
}

impl IntoAbiProgramPages for AbiProgramPages {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        self
    }
}

impl IntoAbiProgramPages for (Bytes,) {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        AbiProgramPages::One(self.0)
    }
}

impl IntoAbiProgramPages for (Bytes, Bytes) {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        AbiProgramPages::Two(self.0, self.1)
    }
}

impl IntoAbiProgramPages for (Bytes, Bytes, Bytes) {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        AbiProgramPages::Three(self.0, self.1, self.2)
    }
}

impl IntoAbiProgramPages for (Bytes, Bytes, Bytes, Bytes) {
    #[inline(always)]
    fn into_abi_program_pages(self) -> AbiProgramPages {
        AbiProgramPages::Four(self.0, self.1, self.2, self.3)
    }
}

#[derive(Copy, Clone)]
enum AbiProgramField {
    Unset,
    Program(Bytes),
    Pages(AbiProgramPages),
}

impl AbiProgramField {
    #[inline(always)]
    fn emit_approval(self) {
        match self {
            AbiProgramField::Unset => {}
            AbiProgramField::Program(program) => {
                intrinsics::itxn_field_approval_program(program);
            }
            AbiProgramField::Pages(pages) => pages.emit_approval(),
        }
    }

    #[inline(always)]
    fn emit_clear(self) {
        match self {
            AbiProgramField::Unset => {}
            AbiProgramField::Program(program) => {
                intrinsics::itxn_field_clear_state_program(program);
            }
            AbiProgramField::Pages(pages) => pages.emit_clear(),
        }
    }
}

/// A fixed, allocation-free list of up to eight resource references for an inner
/// application call.
#[derive(Copy, Clone)]
pub enum AbiRefList<T> {
    /// No references.
    Unset,
    /// One reference.
    One(T),
    /// Two references.
    Two(T, T),
    /// Three references.
    Three(T, T, T),
    /// Four references.
    Four(T, T, T, T),
    /// Five references.
    Five(T, T, T, T, T),
    /// Six references.
    Six(T, T, T, T, T, T),
    /// Seven references.
    Seven(T, T, T, T, T, T, T),
    /// Eight references.
    Eight(T, T, T, T, T, T, T, T),
}

/// Converts a single reference or a 1..=8 tuple of references into [`AbiRefList`].
pub trait IntoAbiRefList<T: Copy> {
    #[doc(hidden)]
    fn into_abi_ref_list(self) -> AbiRefList<T>;
}

impl IntoAbiRefList<Address> for Address {
    #[inline(always)]
    fn into_abi_ref_list(self) -> AbiRefList<Address> {
        AbiRefList::One(self)
    }
}

impl IntoAbiRefList<AssetId> for AssetId {
    #[inline(always)]
    fn into_abi_ref_list(self) -> AbiRefList<AssetId> {
        AbiRefList::One(self)
    }
}

impl IntoAbiRefList<AppId> for AppId {
    #[inline(always)]
    fn into_abi_ref_list(self) -> AbiRefList<AppId> {
        AbiRefList::One(self)
    }
}

impl<T: Copy> IntoAbiRefList<T> for AbiRefList<T> {
    #[inline(always)]
    fn into_abi_ref_list(self) -> AbiRefList<T> {
        self
    }
}

macro_rules! impl_into_abi_ref_list {
    ($variant:ident; ($($T:ident),+); ($($idx:tt),+)) => {
        impl<T: Copy> IntoAbiRefList<T> for ($($T,)+) {
            #[inline(always)]
            fn into_abi_ref_list(self) -> AbiRefList<T> {
                AbiRefList::$variant($(self.$idx),+)
            }
        }
    };
}

impl_into_abi_ref_list!(One; (T); (0));
impl_into_abi_ref_list!(Two; (T, T); (0, 1));
impl_into_abi_ref_list!(Three; (T, T, T); (0, 1, 2));
impl_into_abi_ref_list!(Four; (T, T, T, T); (0, 1, 2, 3));
impl_into_abi_ref_list!(Five; (T, T, T, T, T); (0, 1, 2, 3, 4));
impl_into_abi_ref_list!(Six; (T, T, T, T, T, T); (0, 1, 2, 3, 4, 5));
impl_into_abi_ref_list!(Seven; (T, T, T, T, T, T, T); (0, 1, 2, 3, 4, 5, 6));
impl_into_abi_ref_list!(Eight; (T, T, T, T, T, T, T, T); (0, 1, 2, 3, 4, 5, 6, 7));

trait AbiRefValue: Copy {
    fn emit_ref(self);
}

impl AbiRefValue for Address {
    #[inline(always)]
    fn emit_ref(self) {
        intrinsics::itxn_field_accounts(self);
    }
}

impl AbiRefValue for AssetId {
    #[inline(always)]
    fn emit_ref(self) {
        intrinsics::itxn_field_assets(self);
    }
}

impl AbiRefValue for AppId {
    #[inline(always)]
    fn emit_ref(self) {
        intrinsics::itxn_field_applications(self);
    }
}

#[inline(always)]
fn emit_ref_list<T: AbiRefValue>(list: AbiRefList<T>) {
    match list {
        AbiRefList::Unset => {}
        AbiRefList::One(v0) => v0.emit_ref(),
        AbiRefList::Two(v0, v1) => {
            v0.emit_ref();
            v1.emit_ref();
        }
        AbiRefList::Three(v0, v1, v2) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
        }
        AbiRefList::Four(v0, v1, v2, v3) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
            v3.emit_ref();
        }
        AbiRefList::Five(v0, v1, v2, v3, v4) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
            v3.emit_ref();
            v4.emit_ref();
        }
        AbiRefList::Six(v0, v1, v2, v3, v4, v5) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
            v3.emit_ref();
            v4.emit_ref();
            v5.emit_ref();
        }
        AbiRefList::Seven(v0, v1, v2, v3, v4, v5, v6) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
            v3.emit_ref();
            v4.emit_ref();
            v5.emit_ref();
            v6.emit_ref();
        }
        AbiRefList::Eight(v0, v1, v2, v3, v4, v5, v6, v7) => {
            v0.emit_ref();
            v1.emit_ref();
            v2.emit_ref();
            v3.emit_ref();
            v4.emit_ref();
            v5.emit_ref();
            v6.emit_ref();
            v7.emit_ref();
        }
    }
}

/// Emits embedded approval program pages in AVM order (page 0 then conditionally pages 1..=3).
#[inline(always)]
pub(crate) fn emit_embedded_approval_pages(
    page_count: u64,
    page0: &'static [u8],
    page1: &'static [u8],
    page2: &'static [u8],
    page3: &'static [u8],
) {
    intrinsics::itxn_field_approval_program_pages(Bytes::from_slice(page0));
    if page_count > 1 {
        intrinsics::itxn_field_approval_program_pages(Bytes::from_slice(page1));
    }
    if page_count > 2 {
        intrinsics::itxn_field_approval_program_pages(Bytes::from_slice(page2));
    }
    if page_count > 3 {
        intrinsics::itxn_field_approval_program_pages(Bytes::from_slice(page3));
    }
}

/// Emits embedded clear-state program pages in AVM order (only non-empty pages).
#[inline(always)]
pub(crate) fn emit_embedded_clear_state_pages(
    page_count: u64,
    page0: &'static [u8],
    page1: &'static [u8],
    page2: &'static [u8],
    page3: &'static [u8],
) {
    if page_count > 0 {
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(page0));
    }
    if page_count > 1 {
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(page1));
    }
    if page_count > 2 {
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(page2));
    }
    if page_count > 3 {
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(page3));
    }
}

/// Shared application-call field state reused by [`AbiCall`], [`AbiApplicationCall`], and
/// [`crate::Arc4Create`].
#[derive(Copy, Clone)]
pub(crate) struct AbiAppCallFields {
    on_completion: Option<OnCompletion>,
    approval: AbiProgramField,
    clear: AbiProgramField,
    extra_program_pages: Option<u64>,
    global_uints: Option<u64>,
    global_bytes: Option<u64>,
    local_uints: Option<u64>,
    local_bytes: Option<u64>,
    common: AbiTxnCommon,
    accounts: AbiRefList<Address>,
    assets: AbiRefList<AssetId>,
    applications: AbiRefList<AppId>,
    reject_version: Option<u64>,
}

impl AbiAppCallFields {
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            on_completion: None,
            approval: AbiProgramField::Unset,
            clear: AbiProgramField::Unset,
            extra_program_pages: None,
            global_uints: None,
            global_bytes: None,
            local_uints: None,
            local_bytes: None,
            common: AbiTxnCommon::new(),
            accounts: AbiRefList::Unset,
            assets: AbiRefList::Unset,
            applications: AbiRefList::Unset,
            reject_version: None,
        }
    }

    #[inline(always)]
    pub(crate) fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    #[inline(always)]
    pub(crate) fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    #[inline(always)]
    pub(crate) fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    #[inline(always)]
    pub(crate) fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    #[inline(always)]
    pub(crate) fn on_completion(mut self, on_completion: OnCompletion) -> Self {
        self.on_completion = Some(on_completion);
        self
    }

    #[inline(always)]
    pub(crate) fn approval_program(mut self, program: Bytes) -> Self {
        self.approval = AbiProgramField::Program(program);
        self
    }

    #[inline(always)]
    pub(crate) fn approval_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.approval = AbiProgramField::Pages(pages.into_abi_program_pages());
        self
    }

    #[inline(always)]
    pub(crate) fn clear_state_program(mut self, program: Bytes) -> Self {
        self.clear = AbiProgramField::Program(program);
        self
    }

    #[inline(always)]
    pub(crate) fn clear_state_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.clear = AbiProgramField::Pages(pages.into_abi_program_pages());
        self
    }

    #[inline(always)]
    pub(crate) fn extra_program_pages(mut self, pages: u64) -> Self {
        self.extra_program_pages = Some(pages);
        self
    }

    #[inline(always)]
    pub(crate) fn global_uints(mut self, value: u64) -> Self {
        self.global_uints = Some(value);
        self
    }

    #[inline(always)]
    pub(crate) fn global_bytes(mut self, value: u64) -> Self {
        self.global_bytes = Some(value);
        self
    }

    #[inline(always)]
    pub(crate) fn local_uints(mut self, value: u64) -> Self {
        self.local_uints = Some(value);
        self
    }

    #[inline(always)]
    pub(crate) fn local_bytes(mut self, value: u64) -> Self {
        self.local_bytes = Some(value);
        self
    }

    #[inline(always)]
    pub(crate) fn schema(
        mut self,
        global_uints: u64,
        global_bytes: u64,
        local_uints: u64,
        local_bytes: u64,
    ) -> Self {
        self.global_uints = Some(global_uints);
        self.global_bytes = Some(global_bytes);
        self.local_uints = Some(local_uints);
        self.local_bytes = Some(local_bytes);
        self
    }

    #[inline(always)]
    pub(crate) fn accounts<R: IntoAbiRefList<Address>>(mut self, accounts: R) -> Self {
        self.accounts = accounts.into_abi_ref_list();
        self
    }

    #[inline(always)]
    pub(crate) fn assets<R: IntoAbiRefList<AssetId>>(mut self, assets: R) -> Self {
        self.assets = assets.into_abi_ref_list();
        self
    }

    #[inline(always)]
    pub(crate) fn applications<R: IntoAbiRefList<AppId>>(mut self, applications: R) -> Self {
        self.applications = applications.into_abi_ref_list();
        self
    }

    #[inline(always)]
    pub(crate) fn reject_version(mut self, version: u64) -> Self {
        self.reject_version = Some(version);
        self
    }

    /// Emits the approval/clear program fields of this application call.
    #[inline(always)]
    fn emit_programs(self) {
        self.approval.emit_approval();
        self.clear.emit_clear();
    }

    /// Emits all shared application-call fields in the documented canonical order (excluding
    /// `ApplicationID`, `ApplicationArgs`, `TypeEnum`, and `Fee`).
    #[inline(always)]
    pub(crate) fn emit_fields(self) {
        self.emit_programs();
        self.emit_fields_without_programs();
    }

    /// Emits all shared application-call fields except approval/clear programs.
    #[inline(always)]
    pub(crate) fn emit_fields_without_programs(self) {
        if let Some(pages) = self.extra_program_pages
            && pages != 0
        {
            intrinsics::itxn_field_extra_program_pages(pages);
        }
        if let Some(value) = self.global_uints
            && value != 0
        {
            intrinsics::itxn_field_global_num_uint(value);
        }
        if let Some(value) = self.global_bytes
            && value != 0
        {
            intrinsics::itxn_field_global_num_byte_slice(value);
        }
        if let Some(value) = self.local_uints
            && value != 0
        {
            intrinsics::itxn_field_local_num_uint(value);
        }
        if let Some(value) = self.local_bytes
            && value != 0
        {
            intrinsics::itxn_field_local_num_byte_slice(value);
        }
        if let Some(on_completion) = self.on_completion {
            intrinsics::itxn_field_on_completion(on_completion as u64);
        }
        self.common.emit_sender();
        self.common.emit_tail();
        emit_ref_list(self.accounts);
        emit_ref_list(self.assets);
        emit_ref_list(self.applications);
        if let Some(version) = self.reject_version {
            intrinsics::itxn_field_reject_version(version);
        }
    }
}

/// A typed inner transaction that can be emitted standalone or precede an ARC-4 application
/// call in an inner group.
///
/// Implementations emit their fields in the canonical order documented in the
/// [module documentation](self), always using `TypeEnum` (never the aliasing `Type` field),
/// and emit no ops for unset optional fields.
pub trait AbiTxnSpec: Sized {
    /// Emits this transaction's fields, starting a new inner group when `first` is true.
    #[doc(hidden)]
    fn emit_inner(self, first: bool);

    /// Submits this single inner transaction (`itxn_begin; fields; itxn_submit`).
    #[inline(always)]
    fn submit(self) {
        self.emit_inner(true);
        intrinsics::itxn_submit();
    }

    /// Starts an uncounted [`AbiTxnGroupBuilder`] with this transaction as its first member.
    #[inline(always)]
    fn begin_group(self) -> AbiTxnGroupBuilder<GROUP_STARTED> {
        AbiTxnGroupBuilder::begin(self)
    }

    /// Starts a counted [`AbiTxnGroupBuilder`] with this transaction (for receipts).
    #[inline(always)]
    fn begin_counted_group(self) -> AbiTxnGroupBuilder<GROUP_STARTED, true> {
        AbiTxnGroupBuilder::begin_counted(self)
    }
}

#[inline(always)]
fn begin_or_next(first: bool) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
}

/// Typed inner payment transaction.
///
/// Field order: `TypeEnum`, `Sender`, `Receiver`, `Amount`, `CloseRemainderTo`, `Note`,
/// `Lease`, `RekeyTo`, `Fee`.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiPayment {
    pub receiver: Address,
    pub amount: u64,
    pub fee: InnerTxnFee,
    common: AbiTxnCommon,
    close_remainder_to: Option<Address>,
}

impl AbiPayment {
    /// Creates a zero-fee (fee-pooled) payment to `receiver` for `amount` microAlgos.
    #[inline(always)]
    pub const fn new(receiver: Address, amount: u64) -> Self {
        Self {
            receiver,
            amount,
            fee: InnerTxnFee::Pooled,
            common: AbiTxnCommon::new(),
            close_remainder_to: None,
        }
    }

    /// Creates a zero-fee (fee-pooled) payment; alias for [`Self::new`].
    ///
    /// The inner transaction fee is `0` and is covered by the outer transaction/group fee
    /// credit. Use [`Self::with_min_fee`] when this inner transaction must pay its own fee.
    #[inline(always)]
    pub const fn pooled(receiver: Address, amount: u64) -> Self {
        Self::new(receiver, amount)
    }

    /// Creates a payment that explicitly pays `Global.min_txn_fee` (not fee-pooled).
    ///
    /// Prefer [`Self::new`] / [`Self::pooled`] inside an inner group where the outer
    /// transaction carries enough fee credit; `min_fee` makes the application account pay
    /// the inner fee directly (equivalent to `.fee(InnerTxnFee::min_fee())`).
    #[inline(always)]
    pub fn with_min_fee(receiver: Address, amount: u64) -> Self {
        Self::new(receiver, amount).fee(InnerTxnFee::min_fee())
    }

    /// Sets the payment fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit payment fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    /// Sets `CloseRemainderTo`.
    #[inline(always)]
    pub fn close_remainder_to(mut self, close_to: Address) -> Self {
        self.close_remainder_to = Some(close_to);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    /// Submits this payment transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }
}

impl AbiTxnSpec for AbiPayment {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
        self.common.emit_sender();
        intrinsics::itxn_field_receiver(self.receiver);
        intrinsics::itxn_field_amount(self.amount);
        if let Some(close_to) = self.close_remainder_to {
            intrinsics::itxn_field_close_remainder_to(close_to);
        }
        self.common.emit_tail();
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed inner asset transfer transaction.
///
/// Field order: `TypeEnum`, `Sender`, `XferAsset`, `AssetReceiver`, `AssetAmount`,
/// `AssetSender`, `AssetCloseTo`, `Note`, `Lease`, `RekeyTo`, `Fee`.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiAssetTransfer {
    asset: AssetId,
    receiver: Address,
    amount: u64,
    fee: InnerTxnFee,
    common: AbiTxnCommon,
    asset_sender: Option<Address>,
    close_to: Option<Address>,
}

impl AbiAssetTransfer {
    /// Creates a zero-fee (fee-pooled) asset transfer of `amount` units of `asset` to
    /// `receiver`.
    #[inline(always)]
    pub const fn new(asset: AssetId, receiver: Address, amount: u64) -> Self {
        Self {
            asset,
            receiver,
            amount,
            fee: InnerTxnFee::Pooled,
            common: AbiTxnCommon::new(),
            asset_sender: None,
            close_to: None,
        }
    }

    /// Creates a zero-fee (fee-pooled) asset transfer; alias for [`Self::new`].
    #[inline(always)]
    pub const fn pooled(asset: AssetId, receiver: Address, amount: u64) -> Self {
        Self::new(asset, receiver, amount)
    }

    /// Creates an asset transfer that explicitly pays `Global.min_txn_fee`.
    #[inline(always)]
    pub fn with_min_fee(asset: AssetId, receiver: Address, amount: u64) -> Self {
        Self::new(asset, receiver, amount).fee(InnerTxnFee::min_fee())
    }

    /// Sets the transaction fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit transaction fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    /// Sets `AssetSender` (used for clawback transfers / revocations).
    #[inline(always)]
    pub fn asset_sender(mut self, asset_sender: Address) -> Self {
        self.asset_sender = Some(asset_sender);
        self
    }

    /// Sets `AssetCloseTo`.
    #[inline(always)]
    pub fn asset_close_to(mut self, close_to: Address) -> Self {
        self.close_to = Some(close_to);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    /// Submits this asset transfer transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }
}

impl AbiTxnSpec for AbiAssetTransfer {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        self.common.emit_sender();
        intrinsics::itxn_field_xfer_asset(self.asset);
        intrinsics::itxn_field_asset_receiver(self.receiver);
        intrinsics::itxn_field_asset_amount(self.amount);
        if let Some(asset_sender) = self.asset_sender {
            intrinsics::itxn_field_asset_sender(asset_sender);
        }
        if let Some(close_to) = self.close_to {
            intrinsics::itxn_field_asset_close_to(close_to);
        }
        self.common.emit_tail();
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed inner asset configuration transaction (create, reconfigure, or destroy an ASA).
///
/// Field order: `TypeEnum`, `Sender`, `ConfigAsset`, `ConfigAssetTotal`,
/// `ConfigAssetDecimals`, `ConfigAssetDefaultFrozen`, `ConfigAssetUnitName`,
/// `ConfigAssetName`, `ConfigAssetURL`, `ConfigAssetMetadataHash`, `ConfigAssetManager`,
/// `ConfigAssetReserve`, `ConfigAssetFreeze`, `ConfigAssetClawback`, `Note`, `Lease`,
/// `RekeyTo`, `Fee`.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiAssetConfig {
    config_asset: Option<AssetId>,
    total: Option<u64>,
    decimals: Option<u64>,
    default_frozen: Option<bool>,
    unit_name: Option<Bytes>,
    name: Option<Bytes>,
    url: Option<Bytes>,
    metadata_hash: Option<Bytes>,
    manager: Option<Address>,
    reserve: Option<Address>,
    freeze: Option<Address>,
    clawback: Option<Address>,
    fee: InnerTxnFee,
    common: AbiTxnCommon,
}

impl AbiAssetConfig {
    /// Creates an empty asset configuration builder (asset creation when `ConfigAsset`,
    /// `Manager`, `Reserve`, `Freeze`, and `Clawback` are left unset).
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            config_asset: None,
            total: None,
            decimals: None,
            default_frozen: None,
            unit_name: None,
            name: None,
            url: None,
            metadata_hash: None,
            manager: None,
            reserve: None,
            freeze: None,
            clawback: None,
            fee: InnerTxnFee::Pooled,
            common: AbiTxnCommon::new(),
        }
    }

    /// Sets `ConfigAsset` (required for reconfigure/delete; omit for creation).
    #[inline(always)]
    pub fn config_asset(mut self, asset: AssetId) -> Self {
        self.config_asset = Some(asset);
        self
    }

    /// Sets `ConfigAssetTotal`.
    #[inline(always)]
    pub fn total(mut self, total: u64) -> Self {
        self.total = Some(total);
        self
    }

    /// Sets `ConfigAssetDecimals`.
    #[inline(always)]
    pub fn decimals(mut self, decimals: u64) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Sets `ConfigAssetDefaultFrozen`.
    #[inline(always)]
    pub fn default_frozen(mut self, default_frozen: bool) -> Self {
        self.default_frozen = Some(default_frozen);
        self
    }

    /// Sets `ConfigAssetUnitName`.
    #[inline(always)]
    pub fn unit_name(mut self, unit_name: Bytes) -> Self {
        self.unit_name = Some(unit_name);
        self
    }

    /// Sets `ConfigAssetName`.
    #[inline(always)]
    pub fn name(mut self, name: Bytes) -> Self {
        self.name = Some(name);
        self
    }

    /// Sets `ConfigAssetURL`.
    #[inline(always)]
    pub fn url(mut self, url: Bytes) -> Self {
        self.url = Some(url);
        self
    }

    /// Sets `ConfigAssetMetadataHash` (32 bytes).
    #[inline(always)]
    pub fn metadata_hash(mut self, hash: Bytes) -> Self {
        self.metadata_hash = Some(hash);
        self
    }

    /// Sets `ConfigAssetManager`.
    #[inline(always)]
    pub fn manager(mut self, manager: Address) -> Self {
        self.manager = Some(manager);
        self
    }

    /// Sets `ConfigAssetReserve`.
    #[inline(always)]
    pub fn reserve(mut self, reserve: Address) -> Self {
        self.reserve = Some(reserve);
        self
    }

    /// Sets `ConfigAssetFreeze`.
    #[inline(always)]
    pub fn freeze(mut self, freeze: Address) -> Self {
        self.freeze = Some(freeze);
        self
    }

    /// Sets `ConfigAssetClawback`.
    #[inline(always)]
    pub fn clawback(mut self, clawback: Address) -> Self {
        self.clawback = Some(clawback);
        self
    }

    /// Sets the transaction fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit transaction fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    /// Submits this asset configuration transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }

    /// Submits this asset configuration transaction and returns `itxn CreatedAssetID`
    /// (valid for asset creation; for a group-indexed lookup use
    /// [`AbiCallReceipt::created_asset_id_at`]).
    #[inline(always)]
    pub fn submit_created_asset(self) -> AssetId {
        <Self as AbiTxnSpec>::submit(self);
        intrinsics::itxn_created_asset_id()
    }
}

impl Default for AbiAssetConfig {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl AbiTxnSpec for AbiAssetConfig {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        intrinsics::itxn_field_type_enum(TxnType::AssetConfig as u64);
        self.common.emit_sender();
        if let Some(asset) = self.config_asset {
            intrinsics::itxn_field_config_asset(asset);
        }
        if let Some(total) = self.total {
            intrinsics::itxn_field_config_asset_total(total);
        }
        if let Some(decimals) = self.decimals {
            intrinsics::itxn_field_config_asset_decimals(decimals);
        }
        if let Some(default_frozen) = self.default_frozen {
            intrinsics::itxn_field_config_asset_default_frozen(default_frozen);
        }
        if let Some(unit_name) = self.unit_name {
            intrinsics::itxn_field_config_asset_unit_name(unit_name);
        }
        if let Some(name) = self.name {
            intrinsics::itxn_field_config_asset_name(name);
        }
        if let Some(url) = self.url {
            intrinsics::itxn_field_config_asset_url(url);
        }
        if let Some(hash) = self.metadata_hash {
            intrinsics::itxn_field_config_asset_metadata_hash(hash);
        }
        if let Some(manager) = self.manager {
            intrinsics::itxn_field_config_asset_manager(manager);
        }
        if let Some(reserve) = self.reserve {
            intrinsics::itxn_field_config_asset_reserve(reserve);
        }
        if let Some(freeze) = self.freeze {
            intrinsics::itxn_field_config_asset_freeze(freeze);
        }
        if let Some(clawback) = self.clawback {
            intrinsics::itxn_field_config_asset_clawback(clawback);
        }
        self.common.emit_tail();
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed inner asset freeze transaction.
///
/// Field order: `TypeEnum`, `Sender`, `FreezeAsset`, `FreezeAssetAccount`,
/// `FreezeAssetFrozen`, `Note`, `Lease`, `RekeyTo`, `Fee`.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiAssetFreeze {
    asset: AssetId,
    account: Address,
    frozen: bool,
    fee: InnerTxnFee,
    common: AbiTxnCommon,
}

impl AbiAssetFreeze {
    /// Creates a zero-fee (fee-pooled) freeze transaction for `account` on `asset`.
    #[inline(always)]
    pub const fn new(asset: AssetId, account: Address, frozen: bool) -> Self {
        Self {
            asset,
            account,
            frozen,
            fee: InnerTxnFee::Pooled,
            common: AbiTxnCommon::new(),
        }
    }

    /// Sets the asset whose holding is being frozen/unfrozen.
    #[inline(always)]
    pub fn asset(mut self, asset: AssetId) -> Self {
        self.asset = asset;
        self
    }

    /// Sets the account whose holding is being frozen/unfrozen.
    #[inline(always)]
    pub fn account(mut self, account: Address) -> Self {
        self.account = account;
        self
    }

    /// Sets whether the account's holding is frozen.
    #[inline(always)]
    pub fn frozen(mut self, frozen: bool) -> Self {
        self.frozen = frozen;
        self
    }

    /// Sets the transaction fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit transaction fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    /// Submits this asset freeze transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }
}

impl AbiTxnSpec for AbiAssetFreeze {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        intrinsics::itxn_field_type_enum(TxnType::AssetFreeze as u64);
        self.common.emit_sender();
        intrinsics::itxn_field_freeze_asset(self.asset);
        intrinsics::itxn_field_freeze_asset_account(self.account);
        intrinsics::itxn_field_freeze_asset_frozen(self.frozen);
        self.common.emit_tail();
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed inner key-registration transaction (online registration or offline/non-participation).
///
/// Field order: `TypeEnum`, `Sender`, `VotePK`, `SelectionPK`, `VoteFirst`, `VoteLast`,
/// `VoteKeyDilution`, `Nonparticipation`, `StateProofPK`, `Note`, `Lease`, `RekeyTo`, `Fee`.
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct AbiKeyRegistration {
    vote_pk: Option<Bytes>,
    selection_pk: Option<Bytes>,
    vote_first: Option<u64>,
    vote_last: Option<u64>,
    vote_key_dilution: Option<u64>,
    nonparticipation: Option<bool>,
    state_proof_pk: Option<Bytes>,
    fee: InnerTxnFee,
    common: AbiTxnCommon,
}

impl AbiKeyRegistration {
    /// Creates an empty key-registration builder whose fields are emitted only when set.
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            vote_pk: None,
            selection_pk: None,
            vote_first: None,
            vote_last: None,
            vote_key_dilution: None,
            nonparticipation: None,
            state_proof_pk: None,
            fee: InnerTxnFee::Pooled,
            common: AbiTxnCommon::new(),
        }
    }

    /// Sets `VotePK`.
    #[inline(always)]
    pub fn vote_pk(mut self, vote_pk: Bytes) -> Self {
        self.vote_pk = Some(vote_pk);
        self
    }

    /// Sets `SelectionPK`.
    #[inline(always)]
    pub fn selection_pk(mut self, selection_pk: Bytes) -> Self {
        self.selection_pk = Some(selection_pk);
        self
    }

    /// Sets `VoteFirst`.
    #[inline(always)]
    pub fn vote_first(mut self, first: u64) -> Self {
        self.vote_first = Some(first);
        self
    }

    /// Sets `VoteLast`.
    #[inline(always)]
    pub fn vote_last(mut self, last: u64) -> Self {
        self.vote_last = Some(last);
        self
    }

    /// Sets `VoteKeyDilution`.
    #[inline(always)]
    pub fn vote_key_dilution(mut self, dilution: u64) -> Self {
        self.vote_key_dilution = Some(dilution);
        self
    }

    /// Sets `Nonparticipation`.
    #[inline(always)]
    pub fn nonparticipation(mut self, nonparticipation: bool) -> Self {
        self.nonparticipation = Some(nonparticipation);
        self
    }

    /// Sets `StateProofPK`.
    #[inline(always)]
    pub fn state_proof_pk(mut self, state_proof_pk: Bytes) -> Self {
        self.state_proof_pk = Some(state_proof_pk);
        self
    }

    /// Sets the transaction fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit transaction fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.common = self.common.sender(sender);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.common = self.common.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.common = self.common.lease(lease);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.common = self.common.rekey_to(rekey_to);
        self
    }

    /// Submits this key-registration transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }
}

impl Default for AbiKeyRegistration {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl AbiTxnSpec for AbiKeyRegistration {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        intrinsics::itxn_field_type_enum(TxnType::KeyRegistration as u64);
        self.common.emit_sender();
        if let Some(vote_pk) = self.vote_pk {
            intrinsics::itxn_field_vote_pk(vote_pk);
        }
        if let Some(selection_pk) = self.selection_pk {
            intrinsics::itxn_field_selection_pk(selection_pk);
        }
        if let Some(first) = self.vote_first {
            intrinsics::itxn_field_vote_first(first);
        }
        if let Some(last) = self.vote_last {
            intrinsics::itxn_field_vote_last(last);
        }
        if let Some(dilution) = self.vote_key_dilution {
            intrinsics::itxn_field_vote_key_dilution(dilution);
        }
        if let Some(nonparticipation) = self.nonparticipation {
            intrinsics::itxn_field_nonparticipation(nonparticipation);
        }
        if let Some(state_proof_pk) = self.state_proof_pk {
            intrinsics::itxn_field_state_proof_pk(state_proof_pk);
        }
        self.common.emit_tail();
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed inner application-call transaction for raw application calls and app creation
/// (`on_completion`, program/pages, schema totals, extra pages, resources, reject version).
///
/// Field order: `ApplicationID` (when present), shared application-call fields (see the
/// [module documentation](self)), `TypeEnum`, `Fee`.
#[derive(Copy, Clone)]
pub struct AbiApplicationCall {
    app_id: Option<AppId>,
    fields: AbiAppCallFields,
    fee: InnerTxnFee,
}

impl AbiApplicationCall {
    /// Creates an application-call builder targeting an existing `app_id`.
    #[inline(always)]
    pub const fn new(app_id: AppId) -> Self {
        Self {
            app_id: Some(app_id),
            fields: AbiAppCallFields::new(),
            fee: InnerTxnFee::Pooled,
        }
    }

    /// Creates an application-creation builder with no `ApplicationID` field.
    #[inline(always)]
    pub const fn create() -> Self {
        Self {
            app_id: None,
            fields: AbiAppCallFields::new(),
            fee: InnerTxnFee::Pooled,
        }
    }

    /// Creates an application-creation builder from approval/clear program pages, deriving
    /// `ExtraProgramPages` from the combined page byte lengths with the same 2048-byte
    /// accounting convention used by [`crate::Arc4Create`] (`(approval_len + clear_len - 1)
    /// / 2048`). Call [`Self::extra_program_pages`] afterwards to override.
    #[inline(always)]
    pub fn create_with_pages<P: IntoAbiProgramPages, Q: IntoAbiProgramPages>(
        approval_pages: P,
        clear_pages: Q,
    ) -> Self {
        let approval = approval_pages.into_abi_program_pages();
        let clear = clear_pages.into_abi_program_pages();
        let total = approval.len_bytes() + clear.len_bytes();
        let extra = extra_program_pages_for_total_bytes(total);
        let mut call = Self::create();
        call.fields.approval = AbiProgramField::Pages(approval);
        call.fields.clear = AbiProgramField::Pages(clear);
        if extra != 0 {
            call.fields.extra_program_pages = Some(extra);
        }
        call
    }

    /// Creates an application call with `OnCompletion::UpdateApplication`.
    #[inline(always)]
    pub fn update(app_id: AppId) -> Self {
        Self::new(app_id).on_completion(OnCompletion::UpdateApplication)
    }

    /// Creates an application call with `OnCompletion::DeleteApplication`.
    #[inline(always)]
    pub fn delete(app_id: AppId) -> Self {
        Self::new(app_id).on_completion(OnCompletion::DeleteApplication)
    }

    /// Creates an application call with `OnCompletion::OptIn`.
    #[inline(always)]
    pub fn opt_in(app_id: AppId) -> Self {
        Self::new(app_id).on_completion(OnCompletion::OptIn)
    }

    /// Creates an application call with `OnCompletion::CloseOut`.
    #[inline(always)]
    pub fn close_out(app_id: AppId) -> Self {
        Self::new(app_id).on_completion(OnCompletion::CloseOut)
    }

    /// Creates an application call with `OnCompletion::ClearState`.
    #[inline(always)]
    pub fn clear_state(app_id: AppId) -> Self {
        Self::new(app_id).on_completion(OnCompletion::ClearState)
    }

    /// Sets `ApplicationID`.
    #[inline(always)]
    pub fn application_id(mut self, app_id: AppId) -> Self {
        self.app_id = Some(app_id);
        self
    }

    /// Sets `OnCompletion`.
    #[inline(always)]
    pub fn on_completion(mut self, on_completion: OnCompletion) -> Self {
        self.fields = self.fields.on_completion(on_completion);
        self
    }

    /// Sets `ApprovalProgram` (mutually exclusive with [`Self::approval_program_pages`]).
    #[inline(always)]
    pub fn approval_program(mut self, program: Bytes) -> Self {
        self.fields = self.fields.approval_program(program);
        self
    }

    /// Sets `ApprovalProgramPages` (one page or a 1..=4 tuple; mutually exclusive with
    /// [`Self::approval_program`]).
    #[inline(always)]
    pub fn approval_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.fields = self.fields.approval_program_pages(pages);
        self
    }

    /// Sets `ClearStateProgram` (mutually exclusive with [`Self::clear_state_program_pages`]).
    #[inline(always)]
    pub fn clear_state_program(mut self, program: Bytes) -> Self {
        self.fields = self.fields.clear_state_program(program);
        self
    }

    /// Sets `ClearStateProgramPages` (one page or a 1..=4 tuple; mutually exclusive with
    /// [`Self::clear_state_program`]).
    #[inline(always)]
    pub fn clear_state_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.fields = self.fields.clear_state_program_pages(pages);
        self
    }

    /// Sets `ExtraProgramPages` (zero is omitted).
    #[inline(always)]
    pub fn extra_program_pages(mut self, pages: u64) -> Self {
        self.fields = self.fields.extra_program_pages(pages);
        self
    }

    /// Sets the global uint schema total.
    #[inline(always)]
    pub fn global_uints(mut self, value: u64) -> Self {
        self.fields = self.fields.global_uints(value);
        self
    }

    /// Sets the global byte-slice schema total.
    #[inline(always)]
    pub fn global_bytes(mut self, value: u64) -> Self {
        self.fields = self.fields.global_bytes(value);
        self
    }

    /// Sets the local uint schema total.
    #[inline(always)]
    pub fn local_uints(mut self, value: u64) -> Self {
        self.fields = self.fields.local_uints(value);
        self
    }

    /// Sets the local byte-slice schema total.
    #[inline(always)]
    pub fn local_bytes(mut self, value: u64) -> Self {
        self.fields = self.fields.local_bytes(value);
        self
    }

    /// Sets all four schema totals.
    #[inline(always)]
    pub fn schema(
        mut self,
        global_uints: u64,
        global_bytes: u64,
        local_uints: u64,
        local_bytes: u64,
    ) -> Self {
        self.fields = self
            .fields
            .schema(global_uints, global_bytes, local_uints, local_bytes);
        self
    }

    /// Sets the foreign account references (`Accounts`); accepts one `Address` or a 1..=8
    /// tuple of addresses.
    #[inline(always)]
    pub fn accounts<R: IntoAbiRefList<Address>>(mut self, accounts: R) -> Self {
        self.fields = self.fields.accounts(accounts);
        self
    }

    /// Sets the foreign asset references (`Assets`); accepts one `AssetId` or a 1..=8 tuple.
    #[inline(always)]
    pub fn assets<R: IntoAbiRefList<AssetId>>(mut self, assets: R) -> Self {
        self.fields = self.fields.assets(assets);
        self
    }

    /// Sets the foreign application references (`Applications`); accepts one `AppId` or a
    /// 1..=8 tuple.
    #[inline(always)]
    pub fn applications<R: IntoAbiRefList<AppId>>(mut self, applications: R) -> Self {
        self.fields = self.fields.applications(applications);
        self
    }

    /// Sets `RejectVersion`.
    #[inline(always)]
    pub fn reject_version(mut self, version: u64) -> Self {
        self.fields = self.fields.reject_version(version);
        self
    }

    /// Sets the inner transaction sender (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.fields = self.fields.sender(sender);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.fields = self.fields.rekey_to(rekey_to);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.fields = self.fields.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.fields = self.fields.lease(lease);
        self
    }

    /// Sets the application call fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit application call fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Submits this application call transaction standalone.
    #[inline(always)]
    pub fn submit(self) {
        <Self as AbiTxnSpec>::submit(self);
    }

    /// Submits this application call standalone and returns its single-transaction receipt.
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt {
        <Self as AbiTxnSpec>::submit(self);
        AbiCallReceipt {
            app_call_group_index: 0,
            group_size: 1,
        }
    }

    /// Submits this application-creation call standalone and returns
    /// `itxn CreatedApplicationID`.
    #[inline(always)]
    pub fn submit_created(self) -> AppId {
        <Self as AbiTxnSpec>::submit(self);
        intrinsics::itxn_created_application_id()
    }
}

impl AbiTxnSpec for AbiApplicationCall {
    #[inline(always)]
    fn emit_inner(self, first: bool) {
        begin_or_next(first);
        if let Some(app_id) = self.app_id {
            intrinsics::itxn_field_application_id(app_id);
        }
        self.fields.emit_fields();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_fee(self.fee.resolve());
    }
}

/// Typed tuple of inner transactions emitted before an [`AbiCall`] application call.
pub trait AbiTxnGroup {
    /// Number of transactions in this prefix group (`0` for `()`).
    const LEN: u64;

    #[doc(hidden)]
    fn emit_all(self);

    /// Emits every transaction in order, starting with `itxn_begin` when `started` is false
    /// and with `itxn_next` otherwise.
    #[doc(hidden)]
    fn emit_all_with_started(self, started: bool);
}

impl AbiTxnGroup for () {
    const LEN: u64 = 0;

    #[inline(always)]
    fn emit_all(self) {}

    #[inline(always)]
    fn emit_all_with_started(self, _started: bool) {}
}

macro_rules! impl_abi_txn_group {
    ($n:expr; $(($idx:tt, $T:ident)),+) => {
        impl<$($T: AbiTxnSpec),+> AbiTxnGroup for ($($T,)+) {
            const LEN: u64 = $n;

            #[inline(always)]
            fn emit_all(self) {
                $(
                    self.$idx.emit_inner($idx == 0);
                )+
            }

            #[inline(always)]
            fn emit_all_with_started(self, started: bool) {
                $(
                    self.$idx.emit_inner(!started && $idx == 0);
                )+
            }
        }
    };
}

impl_abi_txn_group!(1; (0, T0));
impl_abi_txn_group!(2; (0, T0), (1, T1));
impl_abi_txn_group!(3; (0, T0), (1, T1), (2, T2));
impl_abi_txn_group!(4; (0, T0), (1, T1), (2, T2), (3, T3));
impl_abi_txn_group!(5; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4));
impl_abi_txn_group!(6; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5));
impl_abi_txn_group!(7; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6));
impl_abi_txn_group!(8; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7));
impl_abi_txn_group!(9; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8));
impl_abi_txn_group!(10; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9));
impl_abi_txn_group!(11; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10));
impl_abi_txn_group!(12; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11));
impl_abi_txn_group!(13; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12));
impl_abi_txn_group!(14; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13));
impl_abi_txn_group!(15; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14));
impl_abi_txn_group!(16; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14), (15, T15));

/// Internal group-builder state: empty (no transaction begun yet).
const GROUP_EMPTY: u8 = 0;
/// Internal group-builder state: at least one transaction already emitted.
const GROUP_STARTED: u8 = 1;
/// Internal group-builder state: whether any transaction was emitted is only known at runtime.
const GROUP_MAYBE_STARTED: u8 = 2;

/// Composable inner-transaction group builder (aliased as [`AbiGroup`]).
///
/// A builder emits typed transactions immediately into the current inner group and later
/// appends a terminal ARC-4 application call (or [`crate::Arc4Create`] creation call) and
/// submits the group. The `STATE` const parameter tracks at compile time whether the group is
/// definitely empty (`0`), definitely non-empty (`1`), or conditionally non-empty (`2`), so
/// static chains emit the exact `itxn_begin` / `itxn_next` sequence of hand-written code.
/// Dynamic operations ([`Self::push`] / [`Self::push_if`] / loop staging) carry only a
/// counter/state value (no runtime arrays or closures).
///
/// See the [module documentation](self) for examples and ordering rules.
#[derive(Copy, Clone)]
pub struct AbiTxnGroupBuilder<const STATE: u8 = GROUP_EMPTY, const COUNTED: bool = false> {
    count: u64,
}

/// Short alias for [`AbiTxnGroupBuilder`].
pub type AbiGroup<const STATE: u8 = GROUP_EMPTY, const COUNTED: bool = false> =
    AbiTxnGroupBuilder<STATE, COUNTED>;

impl<const STATE: u8, const COUNTED: bool> AbiTxnGroupBuilder<STATE, COUNTED> {
    /// Number of inner transactions staged so far. For uncounted builders this tracks only
    /// the dynamic started state (0 or 1); use [`Self::counted`] / [`AbiTxnGroupBuilder::new_counted`]
    /// to maintain the exact group count for receipts.
    #[inline(always)]
    pub const fn txn_count(self) -> u64 {
        self.count
    }

    /// Whether any inner transaction has been staged (compile-time for static states).
    #[inline(always)]
    pub fn is_started(self) -> bool {
        if STATE == GROUP_EMPTY {
            false
        } else if STATE == GROUP_STARTED {
            true
        } else {
            self.count != 0
        }
    }

    #[inline(always)]
    pub(crate) fn started_and_count(self) -> (bool, u64) {
        (self.is_started(), self.count)
    }

    /// Appends a terminal ARC-4 call (`AbiCall`, `TypedAbiCall`, or `Arc4Create`) to this
    /// group, returning a submit wrapper that preserves typed return inference.
    #[inline(always)]
    pub fn call<C: IntoAbiGroupCall<STATE, COUNTED>>(self, call: C) -> C::Grouped {
        call.into_abi_group_call(self)
    }
}

impl AbiTxnGroupBuilder<GROUP_EMPTY, false> {
    /// Creates an empty uncounted group builder (zero runtime count bookkeeping).
    #[inline(always)]
    pub const fn new() -> Self {
        Self { count: 0 }
    }

    /// Enables exact group-count tracking from the start for receipt metadata
    /// (`submit_receipt` / `submit_ret_receipt`). Equivalent to starting with
    /// [`AbiTxnGroupBuilder::new_counted`] / [`AbiTxnGroupBuilder::begin_counted`].
    #[inline(always)]
    pub fn counted(self) -> AbiTxnGroupBuilder<GROUP_EMPTY, true> {
        AbiTxnGroupBuilder { count: 0 }
    }

    /// Starts a group with its first typed transaction (`itxn_begin`).
    #[inline(always)]
    pub fn begin<T: AbiTxnSpec>(txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, false> {
        txn.emit_inner(true);
        AbiTxnGroupBuilder { count: 1 }
    }

    /// Appends an unconditional first transaction to an empty group; equivalent to
    /// [`Self::begin`].
    #[inline(always)]
    pub fn push<T: AbiTxnSpec>(self, txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, false> {
        Self::begin(txn)
    }

    /// Appends a transaction only when `cond` is true, yielding a dynamically-started group.
    #[inline(always)]
    pub fn push_if<T: AbiTxnSpec>(
        self,
        cond: bool,
        txn: T,
    ) -> AbiTxnGroupBuilder<GROUP_MAYBE_STARTED, false> {
        let mut count = 0u64;
        if cond {
            txn.emit_inner(true);
            count = 1;
        }
        AbiTxnGroupBuilder { count }
    }

    /// Appends a transaction when `txn` is `Some`, yielding a dynamically-started group.
    #[inline(always)]
    pub fn push_opt<T: AbiTxnSpec>(
        self,
        txn: Option<T>,
    ) -> AbiTxnGroupBuilder<GROUP_MAYBE_STARTED, false> {
        if let Some(txn) = txn {
            txn.emit_inner(true);
            AbiTxnGroupBuilder { count: 1 }
        } else {
            AbiTxnGroupBuilder { count: 0 }
        }
    }
}

impl AbiTxnGroupBuilder<GROUP_EMPTY, true> {
    /// Creates an empty counted group builder (maintains exact group count for receipts).
    #[inline(always)]
    pub const fn new_counted() -> Self {
        Self { count: 0 }
    }

    /// Starts a counted group with its first typed transaction (`itxn_begin`).
    #[inline(always)]
    pub fn begin_counted<T: AbiTxnSpec>(txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, true> {
        txn.emit_inner(true);
        AbiTxnGroupBuilder { count: 1 }
    }

    /// Appends an unconditional first transaction to an empty counted group.
    #[inline(always)]
    pub fn push<T: AbiTxnSpec>(self, txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, true> {
        Self::begin_counted(txn)
    }

    /// Conditionally appends the first transaction to an empty counted group.
    #[inline(always)]
    pub fn push_if<T: AbiTxnSpec>(
        self,
        cond: bool,
        txn: T,
    ) -> AbiTxnGroupBuilder<GROUP_MAYBE_STARTED, true> {
        let mut count = 0u64;
        if cond {
            txn.emit_inner(true);
            count = 1;
        }
        AbiTxnGroupBuilder { count }
    }
}
impl Default for AbiTxnGroupBuilder<GROUP_EMPTY, false> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<const COUNTED: bool> AbiTxnGroupBuilder<GROUP_STARTED, COUNTED> {
    /// Appends the next transaction in this group (`itxn_next`).
    #[inline(always)]
    pub fn next<T: AbiTxnSpec>(self, txn: T) -> Self {
        txn.emit_inner(false);
        AbiTxnGroupBuilder {
            count: if COUNTED { self.count + 1 } else { self.count },
        }
    }

    /// Alias for [`Self::next`].
    #[inline(always)]
    pub fn push<T: AbiTxnSpec>(self, txn: T) -> Self {
        self.next(txn)
    }

    /// Appends the next transaction only when `cond` is true (the group is already started,
    /// so no runtime `begin_or_next` decision is needed).
    #[inline(always)]
    pub fn push_if<T: AbiTxnSpec>(self, cond: bool, txn: T) -> Self {
        let mut count = self.count;
        if cond {
            txn.emit_inner(false);
            if COUNTED {
                count += 1;
            }
        }
        AbiTxnGroupBuilder { count }
    }

    /// Appends the next transaction when `txn` is `Some`.
    #[inline(always)]
    pub fn push_opt<T: AbiTxnSpec>(self, txn: Option<T>) -> Self {
        match txn {
            Some(txn) => self.next(txn),
            None => self,
        }
    }
}

impl<const COUNTED: bool> AbiTxnGroupBuilder<GROUP_MAYBE_STARTED, COUNTED> {
    /// Appends an unconditional transaction, choosing `itxn_begin` vs `itxn_next` based on
    /// the runtime started state. The result is definitely started.
    #[inline(always)]
    pub fn push<T: AbiTxnSpec>(self, txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, COUNTED> {
        if self.count == 0 {
            txn.emit_inner(true);
        } else {
            txn.emit_inner(false);
        }
        AbiTxnGroupBuilder {
            count: if COUNTED { self.count + 1 } else { 1 },
        }
    }

    /// Alias for [`Self::push`].
    #[inline(always)]
    pub fn next<T: AbiTxnSpec>(self, txn: T) -> AbiTxnGroupBuilder<GROUP_STARTED, COUNTED> {
        self.push(txn)
    }

    /// Conditionally appends a transaction, choosing `itxn_begin` vs `itxn_next` based on
    /// the runtime started state when `cond` is true.
    #[inline(always)]
    pub fn push_if<T: AbiTxnSpec>(self, cond: bool, txn: T) -> Self {
        let mut count = self.count;
        if cond {
            if count == 0 {
                txn.emit_inner(true);
            } else {
                txn.emit_inner(false);
            }
            count = if COUNTED { count + 1 } else { 1 };
        }
        AbiTxnGroupBuilder { count }
    }

    /// Conditionally appends a transaction when `txn` is `Some`.
    #[inline(always)]
    pub fn push_opt<T: AbiTxnSpec>(self, txn: Option<T>) -> Self {
        match txn {
            Some(txn) => self.push_if(true, txn),
            None => self,
        }
    }
}

macro_rules! impl_txn_group_staging_methods {
    ($($ty:ty),* $(,)?) => {
        $(
            impl $ty {
                /// Starts an uncounted [`AbiTxnGroupBuilder`] with this transaction.
                #[inline(always)]
                pub fn begin_group(self) -> AbiTxnGroupBuilder<GROUP_STARTED> {
                    AbiTxnGroupBuilder::begin(self)
                }

                /// Starts a counted [`AbiTxnGroupBuilder`] with this transaction (for receipts).
                #[inline(always)]
                pub fn begin_counted_group(self) -> AbiTxnGroupBuilder<GROUP_STARTED, true> {
                    AbiTxnGroupBuilder::begin_counted(self)
                }
            }
        )*
    };
}

impl_txn_group_staging_methods!(
    AbiPayment,
    AbiAssetTransfer,
    AbiAssetConfig,
    AbiAssetFreeze,
    AbiKeyRegistration,
    AbiApplicationCall,
);

/// Converts a terminal call builder into a grouped submit wrapper for a staged group.
///
/// Implemented for [`AbiCall`], [`TypedAbiCall`], and [`crate::Arc4Create`].
pub trait IntoAbiGroupCall<const STATE: u8, const COUNTED: bool>: Sized {
    /// Grouped call wrapper type.
    type Grouped;

    #[doc(hidden)]
    fn into_abi_group_call(
        self,
        group: AbiTxnGroupBuilder<STATE, COUNTED>,
    ) -> Self::Grouped;
}

/// Tuple of ARC-4 ABI arguments appended to an inner application call's `ApplicationArgs`.
///
/// Implemented for `()` and tuples of 1..=16 [`Arc4Codec`] values, allowing arbitrary-arity
/// ARC-4 calls via [`abi_call`] / [`AbiCall`].
pub trait AbiCallArgs {
    #[doc(hidden)]
    fn append_arc4_args(self);
}

impl AbiCallArgs for () {
    #[inline(always)]
    fn append_arc4_args(self) {}
}

macro_rules! impl_abi_call_args {
    ($n:expr; $(($idx:tt, $T:ident)),+) => {
        impl<$($T: Arc4Codec),+> AbiCallArgs for ($($T,)+) {
            #[inline(always)]
            fn append_arc4_args(self) {
                $(
                    intrinsics::itxn_field_application_args(self.$idx.arc4_encode());
                )+
            }
        }
    };
}

impl_abi_call_args!(1; (0, T0));
impl_abi_call_args!(2; (0, T0), (1, T1));
impl_abi_call_args!(3; (0, T0), (1, T1), (2, T2));
impl_abi_call_args!(4; (0, T0), (1, T1), (2, T2), (3, T3));
impl_abi_call_args!(5; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4));
impl_abi_call_args!(6; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5));
impl_abi_call_args!(7; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6));
impl_abi_call_args!(8; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7));
impl_abi_call_args!(9; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8));
impl_abi_call_args!(10; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9));
impl_abi_call_args!(11; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10));
impl_abi_call_args!(12; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11));
impl_abi_call_args!(13; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12));
impl_abi_call_args!(14; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13));
impl_abi_call_args!(15; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14));
impl_abi_call_args!(16; (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14), (15, T15));

/// Head/tail argument wrapper for ARC-4 methods with more than 15 ABI arguments.
///
/// The generated router encodes arguments `0..14` individually (ApplicationArgs 1..=14) and
/// packs arguments `14..` as a single ARC-4 tuple in ApplicationArgs[15]. `AbiPackedTailArgs`
/// emits `head` arguments in order and then appends `tail.arc4_encode()` as one slot.
#[derive(Copy, Clone)]
pub struct AbiPackedTailArgs<H, T> {
    head: H,
    tail: T,
}

impl<H, T> AbiPackedTailArgs<H, T> {
    /// Creates a packed-tail argument list from the individual head tuple and tail tuple.
    #[inline(always)]
    pub const fn new(head: H, tail: T) -> Self {
        Self { head, tail }
    }
}

impl<H: AbiCallArgs, T: Arc4Codec> AbiCallArgs for AbiPackedTailArgs<H, T> {
    #[inline(always)]
    fn append_arc4_args(self) {
        self.head.append_arc4_args();
        intrinsics::itxn_field_application_args(self.tail.arc4_encode());
    }
}

/// Result metadata for a submitted inner ARC-4 call group.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct AbiCallReceipt {
    /// Group index of the application call within the inner group (accompanying txns come first).
    pub app_call_group_index: u64,
    /// Total number of inner transactions in the submitted group.
    pub group_size: u64,
}

impl AbiCallReceipt {
    /// Reads `itxn CreatedApplicationID` (valid after a contract-creation call as the last
    /// submitted inner transaction).
    #[inline(always)]
    pub fn created_application_id(self) -> AppId {
        crate::itxn::created_application_id()
    }

    /// Reads `itxn CreatedAssetID` (valid after an asset-creation call as the last submitted
    /// inner transaction).
    #[inline(always)]
    pub fn created_asset_id(self) -> AssetId {
        crate::itxn::created_asset_id()
    }

    /// Reads `gitxn <group_index> CreatedApplicationID` for any inner transaction in the
    /// submitted group (e.g. `0` when the app creation preceded a terminal ARC-4 call).
    ///
    /// `group_index` must be a compile-time constant in `0..=255` because AVM `gitxn`
    /// encodes the group index as an immediate. Use [`Self::created_application_id`]
    /// for the terminal call without needing its dynamic index.
    #[inline(always)]
    pub fn created_application_id_at(self, group_index: u64) -> AppId {
        crate::itxn::group_created_application_id(group_index)
    }

    /// Reads `gitxn <group_index> CreatedAssetID` for any inner transaction in the submitted
    /// group (e.g. an asset-config creation staged before a terminal ARC-4 call).
    ///
    /// `group_index` must be a compile-time constant in `0..=255`.
    #[inline(always)]
    pub fn created_asset_id_at(self, group_index: u64) -> AssetId {
        crate::itxn::group_created_asset_id(group_index)
    }

    /// Reads `gitxn <group_index> LastLog` for any inner transaction in the submitted group.
    ///
    /// `group_index` must be a compile-time constant in `0..=255`.
    #[inline(always)]
    pub fn last_log_at(self, group_index: u64) -> Bytes {
        crate::itxn::group_last_log(group_index)
    }

    /// Reads the terminal application call's `LastLog` from `itxn LastLog` (the terminal call
    /// is always the last inner transaction submitted, regardless of dynamic group size).
    #[inline(always)]
    pub fn last_log(self) -> Bytes {
        crate::itxn::last_log()
    }

    /// Decodes the app call's ARC-4 return value from `itxn LastLog` (the app call is always
    /// the last inner transaction submitted by [`AbiCall`]).
    #[inline(always)]
    pub fn return_value<R: Arc4Codec>(self) -> R {
        abi_return::<R>()
    }

    /// Decodes an inner transaction's ARC-4 return value from `gitxn <group_index> LastLog`.
    ///
    /// `group_index` must be a compile-time constant in `0..=255`.
    #[inline(always)]
    pub fn return_value_at<R: Arc4Codec>(self, group_index: u64) -> R {
        crate::arc4::abi_return_at::<R>(group_index)
    }
}

/// Builder for typed inner ARC-4 application calls with arbitrary args, accompanying inner
/// transactions/payments, custom fees, application-call fields, and optional return decoding.
///
/// ```ignore
/// use avm_sdk::arc4::{AbiCall, AbiPayment, InnerTxnFee};
/// use avm_sdk::{Address, AppId, OnCompletion};
///
/// let result = AbiCall::new(app_id, selector!("echo(uint64)uint64"))
///     .args((42u64,))
///     .txns((AbiPayment::new(receiver, amount),))
///     .sender(sender)
///     .rekey_to(rekey_to)
///     .on_completion(OnCompletion::NoOp)
///     .extra_program_pages(1)
///     .schema(1, 0, 0, 0)
///     .note(note)
///     .accounts((account_a, account_b))
///     .assets((asset_a,))
///     .applications((other_app,))
///     .fee(InnerTxnFee::Exact(2_000))
///     .submit_ret::<u64>();
/// ```
#[derive(Copy, Clone)]
pub struct AbiCall<A = (), X = ()> {
    app_id: AppId,
    selector: Bytes,
    args: A,
    txns: X,
    fields: AbiAppCallFields,
    fee: InnerTxnFee,
}

/// Converts a 4-byte ARC-4 selector into `Bytes` for [`AbiCall::new`].
///
/// Implemented for `&[u8; 4]` (including `selector!`), `[u8; 4]`, and already-encoded
/// selector `Bytes` (such as the value returned by [`crate::arc4::method_selector`]).
pub trait IntoAbiSelector {
    #[doc(hidden)]
    fn into_abi_selector(self) -> Bytes;
}

impl IntoAbiSelector for &[u8; 4] {
    #[inline(always)]
    fn into_abi_selector(self) -> Bytes {
        Bytes::from_slice(self)
    }
}

impl IntoAbiSelector for [u8; 4] {
    #[inline(always)]
    fn into_abi_selector(self) -> Bytes {
        Bytes::from_slice(&self)
    }
}

impl IntoAbiSelector for Bytes {
    #[inline(always)]
    fn into_abi_selector(self) -> Bytes {
        self
    }
}

impl AbiCall<(), ()> {
    /// Creates a zero-argument, fee-pooled ARC-4 call builder for `app_id` / `selector`.
    ///
    /// `selector` may be a `&[u8; 4]` (including [`crate::selector!`]), a `[u8; 4]`, or an
    /// already-encoded selector `Bytes` (such as the value returned by
    /// [`crate::arc4::method_selector`]).
    #[inline(always)]
    pub fn new<S: IntoAbiSelector>(app_id: AppId, selector: S) -> Self {
        Self {
            app_id,
            selector: selector.into_abi_selector(),
            args: (),
            txns: (),
            fields: AbiAppCallFields::new(),
            fee: InnerTxnFee::Pooled,
        }
    }
}

impl<A, X> AbiCall<A, X> {
    /// Sets the ARC-4 arguments (usually a tuple, e.g. `(a, b, c)`; `()` for no arguments).
    #[inline(always)]
    pub fn args<B: AbiCallArgs>(self, args: B) -> AbiCall<B, X> {
        AbiCall {
            app_id: self.app_id,
            selector: self.selector,
            args,
            txns: self.txns,
            fields: self.fields,
            fee: self.fee,
        }
    }

    /// Sets typed inner transactions emitted before the app call in the same group.
    #[inline(always)]
    pub fn txns<Y: AbiTxnGroup>(self, txns: Y) -> AbiCall<A, Y> {
        AbiCall {
            app_id: self.app_id,
            selector: self.selector,
            args: self.args,
            txns,
            fields: self.fields,
            fee: self.fee,
        }
    }

    /// Sets the application call fee source/value.
    #[inline(always)]
    pub fn fee(mut self, fee: InnerTxnFee) -> Self {
        self.fee = fee;
        self
    }

    /// Sets an explicit application call fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(mut self, fee: u64) -> Self {
        self.fee = InnerTxnFee::Exact(fee);
        self
    }

    /// Sets `Sender` (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(mut self, sender: Address) -> Self {
        self.fields = self.fields.sender(sender);
        self
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(mut self, rekey_to: Address) -> Self {
        self.fields = self.fields.rekey_to(rekey_to);
        self
    }

    /// Sets `OnCompletion` (omitted by default, preserving AVM's `NoOp` default).
    #[inline(always)]
    pub fn on_completion(mut self, on_completion: OnCompletion) -> Self {
        self.fields = self.fields.on_completion(on_completion);
        self
    }

    /// Convenience for `.on_completion(OnCompletion::UpdateApplication)`.
    #[inline(always)]
    pub fn on_update(self) -> Self {
        self.on_completion(OnCompletion::UpdateApplication)
    }

    /// Convenience for `.on_completion(OnCompletion::DeleteApplication)`.
    #[inline(always)]
    pub fn on_delete(self) -> Self {
        self.on_completion(OnCompletion::DeleteApplication)
    }

    /// Convenience for `.on_completion(OnCompletion::OptIn)`.
    #[inline(always)]
    pub fn on_opt_in(self) -> Self {
        self.on_completion(OnCompletion::OptIn)
    }

    /// Convenience for `.on_completion(OnCompletion::CloseOut)`.
    #[inline(always)]
    pub fn on_close_out(self) -> Self {
        self.on_completion(OnCompletion::CloseOut)
    }

    /// Convenience for `.on_completion(OnCompletion::ClearState)`.
    #[inline(always)]
    pub fn on_clear_state(self) -> Self {
        self.on_completion(OnCompletion::ClearState)
    }

    /// Sets `ApprovalProgram` (mutually exclusive with [`Self::approval_program_pages`]).
    #[inline(always)]
    pub fn approval_program(mut self, program: Bytes) -> Self {
        self.fields = self.fields.approval_program(program);
        self
    }

    /// Sets `ApprovalProgramPages` (one page or a 1..=4 tuple; mutually exclusive with
    /// [`Self::approval_program`]).
    #[inline(always)]
    pub fn approval_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.fields = self.fields.approval_program_pages(pages);
        self
    }

    /// Sets `ClearStateProgram` (mutually exclusive with [`Self::clear_state_program_pages`]).
    #[inline(always)]
    pub fn clear_state_program(mut self, program: Bytes) -> Self {
        self.fields = self.fields.clear_state_program(program);
        self
    }

    /// Sets `ClearStateProgramPages` (one page or a 1..=4 tuple; mutually exclusive with
    /// [`Self::clear_state_program`]).
    #[inline(always)]
    pub fn clear_state_program_pages<P: IntoAbiProgramPages>(mut self, pages: P) -> Self {
        self.fields = self.fields.clear_state_program_pages(pages);
        self
    }

    /// Sets `ExtraProgramPages` (zero is omitted).
    #[inline(always)]
    pub fn extra_program_pages(mut self, pages: u64) -> Self {
        self.fields = self.fields.extra_program_pages(pages);
        self
    }

    /// Sets the global uint schema total.
    #[inline(always)]
    pub fn global_uints(mut self, value: u64) -> Self {
        self.fields = self.fields.global_uints(value);
        self
    }

    /// Sets the global byte-slice schema total.
    #[inline(always)]
    pub fn global_bytes(mut self, value: u64) -> Self {
        self.fields = self.fields.global_bytes(value);
        self
    }

    /// Sets the local uint schema total.
    #[inline(always)]
    pub fn local_uints(mut self, value: u64) -> Self {
        self.fields = self.fields.local_uints(value);
        self
    }

    /// Sets the local byte-slice schema total.
    #[inline(always)]
    pub fn local_bytes(mut self, value: u64) -> Self {
        self.fields = self.fields.local_bytes(value);
        self
    }

    /// Sets all four schema totals.
    #[inline(always)]
    pub fn schema(
        mut self,
        global_uints: u64,
        global_bytes: u64,
        local_uints: u64,
        local_bytes: u64,
    ) -> Self {
        self.fields = self
            .fields
            .schema(global_uints, global_bytes, local_uints, local_bytes);
        self
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(mut self, note: Bytes) -> Self {
        self.fields = self.fields.note(note);
        self
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(mut self, lease: Bytes) -> Self {
        self.fields = self.fields.lease(lease);
        self
    }

    /// Sets the foreign account references (`Accounts`); accepts one `Address` or a 1..=8
    /// tuple of addresses.
    #[inline(always)]
    pub fn accounts<R: IntoAbiRefList<Address>>(mut self, accounts: R) -> Self {
        self.fields = self.fields.accounts(accounts);
        self
    }

    /// Sets the foreign asset references (`Assets`); accepts one `AssetId` or a 1..=8 tuple.
    #[inline(always)]
    pub fn assets<R: IntoAbiRefList<AssetId>>(mut self, assets: R) -> Self {
        self.fields = self.fields.assets(assets);
        self
    }

    /// Sets the foreign application references (`Applications`); accepts one `AppId` or a
    /// 1..=8 tuple.
    #[inline(always)]
    pub fn applications<R: IntoAbiRefList<AppId>>(mut self, applications: R) -> Self {
        self.fields = self.fields.applications(applications);
        self
    }

    /// Sets `RejectVersion`.
    #[inline(always)]
    pub fn reject_version(mut self, version: u64) -> Self {
        self.fields = self.fields.reject_version(version);
        self
    }

    /// Emits any call prefix txns, the application call, and submits the group without
    /// materializing a receipt (avoids runtime group-count bookkeeping when metadata is not
    /// requested).
    #[inline(always)]
    fn emit_and_submit(self, group_started: bool)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let AbiCall {
            app_id,
            selector,
            args,
            txns,
            fields,
            fee,
        } = self;
        let fee = fee.resolve();
        let started = if X::LEN == 0 {
            group_started
        } else {
            txns.emit_all_with_started(group_started);
            true
        };
        if started {
            intrinsics::itxn_next();
        } else {
            intrinsics::itxn_begin();
        }
        intrinsics::itxn_field_application_id(app_id);
        intrinsics::itxn_field_application_args(selector);
        args.append_arc4_args();
        fields.emit_fields();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_fee(fee);
        intrinsics::itxn_submit();
    }

    #[inline(always)]
    fn submit_with_prefix(self, group_started: bool, prior_count: u64) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.emit_and_submit(group_started);
        let app_call_group_index = prior_count + X::LEN;
        AbiCallReceipt {
            app_call_group_index,
            group_size: app_call_group_index + 1,
        }
    }

    #[inline(always)]
    fn submit_inner(self) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.submit_with_prefix(false, 0)
    }

    /// Attaches this call as the terminal call of an already-staged [`AbiTxnGroupBuilder`].
    #[inline(always)]
    pub fn with_group<const STATE: u8, const COUNTED: bool>(
        self,
        group: AbiTxnGroupBuilder<STATE, COUNTED>,
    ) -> GroupedAbiCall<STATE, COUNTED, A, X> {
        GroupedAbiCall { group, call: self }
    }

    /// Submits the inner group, discarding any return value/metadata.
    #[inline(always)]
    pub fn submit(self)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let _ = self.submit_inner();
    }

    /// Submits the inner group and decodes its `R` return value from `itxn LastLog`.
    #[inline(always)]
    pub fn submit_ret<R: Arc4Codec>(self) -> R
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.submit();
        abi_return::<R>()
    }

    /// Submits the inner group and returns call metadata (app-call group index/group size).
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.submit_inner()
    }

    /// Submits the inner group, returning its `R` return value and call metadata.
    #[inline(always)]
    pub fn submit_ret_receipt<R: Arc4Codec>(self) -> (R, AbiCallReceipt)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        let receipt = self.submit_inner();
        (abi_return::<R>(), receipt)
    }
}

/// Typed wrapper around [`AbiCall`] carrying the ABI method's declared return type `R`.
///
/// Generated clients from `#[avm_sdk::interface]` / `#[contract]` return this type so
/// [`Self::submit_ret`] / [`Self::submit_ret_receipt`] infer the return codec from the
/// method declaration. Every forwarding method is `#[inline(always)]`, so the wrapper
/// lowers to the exact same inner-transaction instructions as the underlying [`AbiCall`].
/// Use [`Self::into_inner`] to escape to the full [`AbiCall`] builder when needed.
#[derive(Copy, Clone)]
pub struct TypedAbiCall<A = (), X = (), R = ()> {
    inner: AbiCall<A, X>,
    _ret: PhantomData<R>,
}

impl<A, X, R> TypedAbiCall<A, X, R> {
    /// Wraps an [`AbiCall`] builder with return type marker `R`.
    #[inline(always)]
    pub fn new(inner: AbiCall<A, X>) -> Self {
        Self {
            inner,
            _ret: PhantomData,
        }
    }

    /// Unwraps the underlying [`AbiCall`] builder.
    #[inline(always)]
    pub fn into_inner(self) -> AbiCall<A, X> {
        self.inner
    }

    /// Replaces the ARC-4 argument tuple.
    #[inline(always)]
    pub fn args<B: AbiCallArgs>(self, args: B) -> TypedAbiCall<B, X, R> {
        TypedAbiCall::new(self.inner.args(args))
    }

    /// Sets typed inner transactions emitted before the app call in the same group.
    #[inline(always)]
    pub fn txns<Y: AbiTxnGroup>(self, txns: Y) -> TypedAbiCall<A, Y, R> {
        TypedAbiCall::new(self.inner.txns(txns))
    }

    /// Sets the application call fee source/value.
    #[inline(always)]
    pub fn fee(self, fee: InnerTxnFee) -> Self {
        TypedAbiCall::new(self.inner.fee(fee))
    }

    /// Sets an explicit application call fee in microAlgos.
    #[inline(always)]
    pub fn exact_fee(self, fee: u64) -> Self {
        TypedAbiCall::new(self.inner.exact_fee(fee))
    }

    /// Sets `Sender` (defaults to the app account when unset).
    #[inline(always)]
    pub fn sender(self, sender: Address) -> Self {
        TypedAbiCall::new(self.inner.sender(sender))
    }

    /// Sets `RekeyTo`.
    #[inline(always)]
    pub fn rekey_to(self, rekey_to: Address) -> Self {
        TypedAbiCall::new(self.inner.rekey_to(rekey_to))
    }

    /// Sets `OnCompletion`.
    #[inline(always)]
    pub fn on_completion(self, on_completion: OnCompletion) -> Self {
        TypedAbiCall::new(self.inner.on_completion(on_completion))
    }

    /// Convenience for `.on_completion(OnCompletion::UpdateApplication)`.
    #[inline(always)]
    pub fn on_update(self) -> Self {
        TypedAbiCall::new(self.inner.on_update())
    }

    /// Convenience for `.on_completion(OnCompletion::DeleteApplication)`.
    #[inline(always)]
    pub fn on_delete(self) -> Self {
        TypedAbiCall::new(self.inner.on_delete())
    }

    /// Sets `ApprovalProgram`.
    #[inline(always)]
    pub fn approval_program(self, program: Bytes) -> Self {
        TypedAbiCall::new(self.inner.approval_program(program))
    }

    /// Sets `ApprovalProgramPages` (one page or a 1..=4 tuple).
    #[inline(always)]
    pub fn approval_program_pages<P: IntoAbiProgramPages>(self, pages: P) -> Self {
        TypedAbiCall::new(self.inner.approval_program_pages(pages))
    }

    /// Sets `ClearStateProgram`.
    #[inline(always)]
    pub fn clear_state_program(self, program: Bytes) -> Self {
        TypedAbiCall::new(self.inner.clear_state_program(program))
    }

    /// Sets `ClearStateProgramPages` (one page or a 1..=4 tuple).
    #[inline(always)]
    pub fn clear_state_program_pages<P: IntoAbiProgramPages>(self, pages: P) -> Self {
        TypedAbiCall::new(self.inner.clear_state_program_pages(pages))
    }

    /// Sets `ExtraProgramPages`.
    #[inline(always)]
    pub fn extra_program_pages(self, pages: u64) -> Self {
        TypedAbiCall::new(self.inner.extra_program_pages(pages))
    }

    /// Sets the global uint schema total.
    #[inline(always)]
    pub fn global_uints(self, value: u64) -> Self {
        TypedAbiCall::new(self.inner.global_uints(value))
    }

    /// Sets the global byte-slice schema total.
    #[inline(always)]
    pub fn global_bytes(self, value: u64) -> Self {
        TypedAbiCall::new(self.inner.global_bytes(value))
    }

    /// Sets the local uint schema total.
    #[inline(always)]
    pub fn local_uints(self, value: u64) -> Self {
        TypedAbiCall::new(self.inner.local_uints(value))
    }

    /// Sets the local byte-slice schema total.
    #[inline(always)]
    pub fn local_bytes(self, value: u64) -> Self {
        TypedAbiCall::new(self.inner.local_bytes(value))
    }

    /// Sets all four schema totals.
    #[inline(always)]
    pub fn schema(
        self,
        global_uints: u64,
        global_bytes: u64,
        local_uints: u64,
        local_bytes: u64,
    ) -> Self {
        TypedAbiCall::new(
            self.inner
                .schema(global_uints, global_bytes, local_uints, local_bytes),
        )
    }

    /// Sets the transaction note.
    #[inline(always)]
    pub fn note(self, note: Bytes) -> Self {
        TypedAbiCall::new(self.inner.note(note))
    }

    /// Sets the transaction lease.
    #[inline(always)]
    pub fn lease(self, lease: Bytes) -> Self {
        TypedAbiCall::new(self.inner.lease(lease))
    }

    /// Sets foreign account references.
    #[inline(always)]
    pub fn accounts<L: IntoAbiRefList<Address>>(self, accounts: L) -> Self {
        TypedAbiCall::new(self.inner.accounts(accounts))
    }

    /// Sets foreign asset references.
    #[inline(always)]
    pub fn assets<L: IntoAbiRefList<AssetId>>(self, assets: L) -> Self {
        TypedAbiCall::new(self.inner.assets(assets))
    }

    /// Sets foreign application references.
    #[inline(always)]
    pub fn applications<L: IntoAbiRefList<AppId>>(self, applications: L) -> Self {
        TypedAbiCall::new(self.inner.applications(applications))
    }

    /// Sets `RejectVersion`.
    #[inline(always)]
    pub fn reject_version(self, version: u64) -> Self {
        TypedAbiCall::new(self.inner.reject_version(version))
    }

    /// Attaches this typed call as the terminal call of an already-staged
    /// [`AbiTxnGroupBuilder`], preserving the declared return type inference.
    #[inline(always)]
    pub fn with_group<const STATE: u8, const COUNTED: bool>(
        self,
        group: AbiTxnGroupBuilder<STATE, COUNTED>,
    ) -> GroupedTypedAbiCall<STATE, COUNTED, A, X, R> {
        GroupedTypedAbiCall { group, call: self }
    }

    /// Submits the inner group, discarding any return value/metadata.
    #[inline(always)]
    pub fn submit(self)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.inner.submit();
    }

    /// Submits the inner group and decodes its declared `R` return value from `itxn LastLog`.
    #[inline(always)]
    pub fn submit_ret(self) -> R
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
        R: Arc4Codec,
    {
        self.inner.submit_ret::<R>()
    }

    /// Submits the inner group and returns call metadata (app-call group index/group size).
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.inner.submit_receipt()
    }

    /// Submits the inner group, returning its declared `R` return value and call metadata.
    #[inline(always)]
    pub fn submit_ret_receipt(self) -> (R, AbiCallReceipt)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
        R: Arc4Codec,
    {
        self.inner.submit_ret_receipt::<R>()
    }
}

impl<const STATE: u8, const COUNTED: bool, A, X> IntoAbiGroupCall<STATE, COUNTED>
    for AbiCall<A, X>
{
    type Grouped = GroupedAbiCall<STATE, COUNTED, A, X>;

    #[inline(always)]
    fn into_abi_group_call(
        self,
        group: AbiTxnGroupBuilder<STATE, COUNTED>,
    ) -> Self::Grouped {
        GroupedAbiCall { group, call: self }
    }
}

impl<const STATE: u8, const COUNTED: bool, A, X, R> IntoAbiGroupCall<STATE, COUNTED>
    for TypedAbiCall<A, X, R>
{
    type Grouped = GroupedTypedAbiCall<STATE, COUNTED, A, X, R>;

    #[inline(always)]
    fn into_abi_group_call(
        self,
        group: AbiTxnGroupBuilder<STATE, COUNTED>,
    ) -> Self::Grouped {
        GroupedTypedAbiCall { group, call: self }
    }
}

/// A staged [`AbiTxnGroupBuilder`] plus a terminal [`AbiCall`].
#[derive(Copy, Clone)]
pub struct GroupedAbiCall<const STATE: u8, const COUNTED: bool, A, X> {
    group: AbiTxnGroupBuilder<STATE, COUNTED>,
    call: AbiCall<A, X>,
}

impl<const STATE: u8, const COUNTED: bool, A, X> GroupedAbiCall<STATE, COUNTED, A, X> {
    /// Submits the staged group plus terminal call, discarding metadata.
    #[inline(always)]
    pub fn submit(self)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.call.emit_and_submit(self.group.is_started());
    }

    /// Submits the stage group plus terminal call and decodes its `R` return value from
    /// `itxn LastLog`.
    #[inline(always)]
    pub fn submit_ret<R: Arc4Codec>(self) -> R
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.call.emit_and_submit(self.group.is_started());
        abi_return::<R>()
    }
}

impl<const STATE: u8, A: AbiCallArgs, X: AbiTxnGroup>
    GroupedAbiCall<STATE, true, A, X>
{
    #[inline(always)]
    fn submit_inner(self) -> AbiCallReceipt {
        let (started, count) = self.group.started_and_count();
        self.call.submit_with_prefix(started, count)
    }

    /// Submits the staged group plus terminal call and returns call metadata (terminal index
    /// and total group size). Requires a counted builder ([`AbiTxnGroupBuilder::new_counted`] /
    /// [`AbiTxnGroupBuilder::counted`] / [`AbiTxnGroupBuilder::begin_counted`]).
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt {
        self.submit_inner()
    }

    /// Submits the staged group plus terminal call, returning `(R, receipt)`. Requires a
    /// counted builder.
    #[inline(always)]
    pub fn submit_ret_receipt<R: Arc4Codec>(self) -> (R, AbiCallReceipt) {
        let receipt = self.submit_inner();
        (receipt.return_value::<R>(), receipt)
    }
}

/// A staged [`AbiTxnGroupBuilder`] plus a terminal [`TypedAbiCall`].
#[derive(Copy, Clone)]
pub struct GroupedTypedAbiCall<const STATE: u8, const COUNTED: bool, A, X, R> {
    group: AbiTxnGroupBuilder<STATE, COUNTED>,
    call: TypedAbiCall<A, X, R>,
}

impl<const STATE: u8, const COUNTED: bool, A, X, R>
    GroupedTypedAbiCall<STATE, COUNTED, A, X, R>
{
    /// Submits the staged group plus terminal call, discarding metadata/return value.
    #[inline(always)]
    pub fn submit(self)
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
    {
        self.call.inner.emit_and_submit(self.group.is_started());
    }

    /// Submits the staged group plus terminal call and decodes its declared `R` return value.
    #[inline(always)]
    pub fn submit_ret(self) -> R
    where
        A: AbiCallArgs,
        X: AbiTxnGroup,
        R: Arc4Codec,
    {
        self.call.inner.emit_and_submit(self.group.is_started());
        abi_return::<R>()
    }
}

impl<const STATE: u8, A: AbiCallArgs, X: AbiTxnGroup, R>
    GroupedTypedAbiCall<STATE, true, A, X, R>
{
    #[inline(always)]
    fn submit_inner(self) -> AbiCallReceipt {
        let (started, count) = self.group.started_and_count();
        self.call.inner.submit_with_prefix(started, count)
    }

    /// Submits the staged group plus terminal call and returns call metadata. Requires a
    /// counted builder.
    #[inline(always)]
    pub fn submit_receipt(self) -> AbiCallReceipt {
        self.submit_inner()
    }
}

impl<const STATE: u8, A: AbiCallArgs, X: AbiTxnGroup, R: Arc4Codec>
    GroupedTypedAbiCall<STATE, true, A, X, R>
{
    /// Submits the staged group plus terminal call, returning `(R, receipt)`. Requires a
    /// counted builder.
    #[inline(always)]
    pub fn submit_ret_receipt(self) -> (R, AbiCallReceipt) {
        let receipt = self.submit_inner();
        (receipt.return_value::<R>(), receipt)
    }
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and fee pooling.
#[inline(always)]
pub fn abi_call<A: AbiCallArgs>(app_id: AppId, selector: &[u8; 4], args: A) {
    AbiCall::new(app_id, selector).args(args).submit();
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and decodes its `R` return value.
#[inline(always)]
pub fn abi_call_ret<A: AbiCallArgs, R: Arc4Codec>(app_id: AppId, selector: &[u8; 4], args: A) -> R {
    AbiCall::new(app_id, selector).args(args).submit_ret::<R>()
}

/// Issues an inner ARC-4 ABI call with arbitrary tuple arguments and an explicit fee mode.
#[inline(always)]
pub fn abi_call_with_fee<A: AbiCallArgs>(
    app_id: AppId,
    selector: &[u8; 4],
    args: A,
    fee: InnerTxnFee,
) {
    AbiCall::new(app_id, selector).args(args).fee(fee).submit();
}
