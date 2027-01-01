# Wave 2 port lane — NFD / social groups (C3/C6/C9/C4 audit)

Scope: same exclusive ownership (`akita_arc58_plugins_nfd`, `akita_arc58_plugins_social`,
`akita_social_core`, `akita_social_other`). No shared files/crates edited.

Measurements use isolated `target/port-nfd-social-w2-target` / `target/port-nfd-social-w2-out`
and a frozen backend dylib copy (`/tmp/port-nfd-social-w2-backend.so`) because
`target/debug/librustc_codegen_puya.so`, `crates/puya-sdk/src/arrays.rs`, and
`crates/puya-macros/src/contract.rs` were changing concurrently from other lanes.
Before/after pairs below for the three edited contracts were measured against the same
shared-crate state and frozen backend.

## Results (algod approval bytecode bytes)

| Contract | Ref | Before | Before delta | After | After delta | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_arc58_nfd_plugin` | 4042 | 4345 | +303 | 4333 | +291 | -12 |
| `akita_revenue_manager_plugin` | 5218 | 5334 | +116 | 4944 | -274 | -390 |
| `akita_social` | 11693 | 11725 | +32 | 11437 | -256 | -288 |
| `akita_inference_plugin` | 2672 | 2712 | +40 | 2712 | +40 | 0 |
| `akita_hyper_swap_plugin` | 1314 | 1354 | +40 | 1354 | +40 | 0 |
| `akita_meta_plugin` | 4075 | 3939 | -136 | 3939 | -136 | 0 |
| `akita_inference_network` | 6894 | 6685 | -209 | 6685 | -209 | 0 |

Other owned contracts (unchanged): `akita_arc58_nfd_instance_mock` 709, `akita_arc58_nfd_registry_mock`
506, `akita_haystack_router_plugin` 908, `akita_social_plugin` 7010, `akita_social_graph` 2601,
`akita_social_impact` 3163, `akita_social_moderation` 1599, `akita_hyper_swap` 4092 (all clear 4 B).

## Changes made (working tree)

### `akita_arc58_plugins_nfd/akita_arc58_nfd_plugin/src/lib.rs`
- Added `#[inline(never)]` to `standard_price_raises` (reference outlines it and calls it twice
  from the inlined `renewalLimit` in `autoRenew`); saves 12 B.

### `akita_arc58_plugins_social/akita_revenue_manager_plugin/src/lib.rs`
- C6 field-level `ReceiveEscrow` box updates using generated `BoxExt`/`BoxView` accessors):
  - `optIn`: update only `field_optinCount().set(info.optinCount + len)` instead of whole
    `BoxMap::set`.
  - `startEscrowDisbursement`: field-set `phase` and `lastDisbursement` only.
  - `processEscrowAllocation` / `skipEscrowAllocation` / `finalizeEscrowDisbursement`:
    field-set `allocationCounter` and conditional `phase` only (using the already-read info
    snapshot rather than re-reading the whole box).
  - `removeManagedAsset`: field-set `optinCount - 1` only.
  - `updateSplits`: read only `phase`/`allocationCounter` via field getters.
  - Bound `let escrow_box = self.escrows.box_at(key)` per method and used `escrow_box.exists()`
    / `escrow_box.get()` to share key construction.
- Removed redundant guarded deletes in `updateSplits`: `split_refs.delete(key)` and
  `splits.delete(key)` are already idempotent `box_del` calls; saves 17 B.
- Net: 5334 -> 4944 (-390 B), 274 B below reference.

### `akita_social_core/akita_social/src/lib.rs`
- C6 field-level box updates matching reference `box_replace` shape:
  - `setPostModeration`: `self.posts.box_at(r#ref)` with `write_bool_at(57, 0, ...)` and
    `write_at::<u64>(67, moderatorFlags)` (PostValue has custom codec, offsets match its
    manual layout) instead of whole decode+`set`.
  - `setMetaWallet`: `meta.box_at(sender).field_wallet().set(p.wallet)` instead of whole
    `meta.get`/`meta.set`.
  - `updateFollowerMeta`: `field_followerIndex().set(...)` / `field_followerCount().set(...)`.
  - `updateStreak`: field-set `lastActive`/`streak` via `BoxExt` instead of whole `meta.set`
    on each path.
- Net: 11725 -> 11437 (-288 B), 256 B below reference.

## Audits performed

### C9 logged vs plain assert
- Audited all owned groups against reference plain `assert(...)` sites in
  `utils/functions.ts`, mocks, and contract `.algo.ts` files.
- No mismatches remain in owned sources:
  - Reference plain asserts in `mocks/*` match plain `assert!` in
    `akita_arc58_nfd_instance_mock` / `akita_arc58_nfd_registry_mock`.
  - `calcPercent` plain assert maps to `assert_msg` in both `akita_social_core/common.rs`
    and `akita_arc58_plugins_social/common.rs` (already plain).
  - `softGateCheck` plain assert is not used by AkitaSocial (`gateCheck`/`gateCheckCtx`
    helpers return bool and are wrapped in `logged_assert!` by callers, matching reference);
    `mustGetEscrowInfo`/`getPrizeBoxOwner`/`arc58OptInAndSend` plain asserts are not used by
    owned contracts; revenue reference has zero plain asserts and all port asserts are logged.

### C4 decode→re-encode cycles
- Explicit strict `arc4::decode` sites in owned sources remain strict per RC-009:
  `PluginKey` app-global reads (`grant_context`, `get_escrow_name`, `running_grant`),
  `(u64, Bytes)` meta record reads, `Split[]` cross-app `splitRef` decode, meta/inference
  policy canonical checks, and inference policy decode.
- Attempted raw pass-through helper `grant_info_raw` in NFD/social plugin common to forward
  canonical `current_plugin` bytes directly as the single-element `DynamicArray<PluginKey>`
  argument. It worsened sizes under current codegen (inference +40, meta +15, NFD +8,
  social_plugin 0) because it bypassed typed helper inlining/layout optimization; reverted.
- NFD `require_scoped_grant` already lowers the `grant_info` argument from raw
  `current_plugin` bytes (`pushbytes 0x00010002; concat raw`) via optimizer fusion, so no
  port change is needed there. No decode→encode round-trip remains in owned helpers beyond
  strict validation and canonical policy checks.

### Other experiments reverted
- NFD `disableAutoRenew` using `field_account().get()` instead of `BoxMap::get`: +8 B, reverted.
- NFD `#[inline(never)] renewal_limit`: +31 B, reverted (reference inlines `renewalLimit`).
- Revenue `validateWallet` single DAO read: +4 B; `optIn` calling `rekey_address` helper:
  +18 B; `resolveSplits` using `BoxMap::maybe` instead of `exists`+`get`: +37 B; all reverted.
- NFD/social common `grant_info_raw` raw pass-through helper: reverted (see C4 audit).

## Validation
- All 15 owned contracts compiled cleanly (approval + clear) via algod `/v2/teal/compile`
  with isolated target/out dirs and frozen backend.
- `arc56_validate.py target/port-nfd-social-w2-out`: 15/15 valid.
- `arc56_compare.py --emit-root target/port-nfd-social-w2-out` on all owned ids: all emitted
  owned artifacts semantically matched reference (no diffs; missing only unrelated
  `akita_social_*_gate` contracts not built in this lane).
- Public signatures/selectors/storage keys untouched; strict ARC-4 validation preserved
  (box field updates are on contract-owned `ReceiveEscrow`/`MetaValue`/`PostValue` storage
  using the same generated/declared ARC-4 layout, with values previously written by the same
  contract).

## Files changed in Wave 2
- `tests/puya_parity/akita_arc58_plugins_nfd/akita_arc58_nfd_plugin/src/lib.rs`
- `tests/puya_parity/akita_arc58_plugins_social/akita_revenue_manager_plugin/src/lib.rs`
- `tests/puya_parity/akita_social_core/akita_social/src/lib.rs`

## Blockers / remaining risk
- Remaining positive target delta is `akita_arc58_nfd_plugin` (+291 B), dominated by C1
  stack/frame scheduling (`dig`/`bury`/`bz`/`b`/`bnz` deltas), SDK/macro-generated ABI
  validators (`dyn_body_validate_elem` for `DynamicArray<Bytes>` and `RawPluginInfo`),
  and C4 bool/u8 codec differences in shared SDK/backend files outside this lane's ownership.
- `akita_inference_plugin` (+40) and `akita_hyper_swap_plugin` (+40) residuals are likewise
  shared-codegen/C4 codec and C1 stack scheduling, not port helper factoring.
- Concurrent edits in shared `crates/puya-sdk/src/arrays.rs`,
  `crates/puya-macros/src/contract.rs`, and `diamond_select.rs` were observed during the
  session; final numbers are frozen-backend/isolated and may shift slightly when shared lanes
  land.
