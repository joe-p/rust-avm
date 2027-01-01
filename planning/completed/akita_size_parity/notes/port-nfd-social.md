# Wave 1 port lane — NFD / social groups (1A/1B + C10)

Scope: `tests/puya_parity/akita_arc58_plugins_nfd/**`,
`tests/puya_parity/akita_arc58_plugins_social/**`,
`tests/puya_parity/akita_social_core/**`, and
`tests/puya_parity/akita_social_other/**` only. All measurements use
`target/debug/librustc_codegen_puya.so` with an isolated
`target/port-nfd-social-target` / `target/port-nfd-social-out` and algod
`/v2/teal/compile` at `http://localhost:4001`.

## Target contracts (algod approval bytecode bytes)

| Contract | Reference | Before | Before delta | After | After delta | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_arc58_nfd_plugin` | 4042 | 4717 | +675 | 4345 | +303 | -372 |
| `akita_inference_plugin` | 2672 | 3274 | +602 | 2712 | +40 | -562 |
| `akita_hyper_swap_plugin` | 1314 | 1497 | +183 | 1354 | +40 | -143 |
| `akita_meta_plugin` | 4075 | 4309 | +234 | 3939 | -136 | -370 |
| `akita_revenue_manager_plugin` | 5218 | 5522 | +304 | 5334 | +116 | -188 |
| `akita_social` | 11693 | 15145 | +3452 | 11725 | +32 | -3420 |
| `akita_inference_network` | 6894 | 6995 | +101 | 6685 | -209 | -310 |
| **Total** | **35908** | **41459** | **+5551** | **36094** | **+186** | **-5365** |

## Other owned contracts (regression guard)

| Contract | Reference | Before | Before delta | After | After delta | Status |
|---|---:|---:|---:|---:|---:|---|
| `akita_arc58_nfd_instance_mock` | 722 | 713 | -9 | 709 | -13 | improved |
| `akita_arc58_nfd_registry_mock` | 513 | 508 | -5 | 506 | -7 | improved |
| `akita_haystack_router_plugin` | 932 | 908 | -24 | 908 | -24 | unchanged |
| `akita_social_plugin` | 7915 | 7944 | +29 | 7010 | -905 | improved |
| `akita_social_graph` | 2609 | 2603 | -6 | 2601 | -8 | improved |
| `akita_social_impact` | 3146 | 3167 | +21 | 3163 | +17 | improved |
| `akita_social_moderation` | 1525 | 1599 | +74 | 1599 | +74 | unchanged |
| `akita_hyper_swap` | 4056 | 4094 | +38 | 4092 | +36 | improved |

All clear (`clear` programs remain 4 B for every contract).

## Changes made

### 1A — inline policy cleanup (C2)
- Removed blanket `#[inline(always)]` from high-level helpers in:
  - `akita_arc58_plugins_nfd/common.rs` (wallet/spending/rekey/grant/policy/DAO/helper functions)
  - `akita_arc58_plugins_social/common.rs` (spending/rekey/wallet/escrow/meta/inner-txn helpers)
  - `akita_social_core/common.rs` (DAO getters, principal resolution, social helpers)
  - `akita_social_core/akita_social/src/lib.rs` (internal key/cutoff/ref helpers)
  - `akita_social_other/common.rs` (shared principal/DAO/helper functions)
- Kept/reinstated `#[inline(always)]` on genuinely tiny accessors in social plugin common
  (`app_global_*`, address/ID/list extractors) after measuring that this was neutral for
  meta/revenue and beneficial for social-plugin. Did not reinstate it on `emit_*`/
  `submit_inner`/`abi_return`/`push_arg`, since inlining those grew `akita_meta_plugin`.

### 1B — multi-return / aggregate helper refactors (C3/C10)
- Added `RawPluginInfo` view (strict `PluginInfo::arc4_validate` delegation; extracts
  `start`/`useExecutionKey` from raw element bytes using generated layout offsets) in both
  NFD and social plugin `common.rs`; `grant_info`/`arc58_get_plugins` now return one raw
  element instead of a 12-field struct. Removes `popn 11` at `grant_context`/`is_admin_approved`
  callers while preserving full strict validation of the returned ARC-4 array.
- Replaced single-element `DynamicArray::new(); push(...)` with
  `DynamicArray::from((...))` in `grant_info` (NFD + social common) and
  `get_escrow_info` (social common). This removes generic dynamic-array push loops and
  shrinks `require_scoped_grant` / escrow lookup code. `get_escrow_info` now returns only
  the needed `Address` (strict array decode retained).
- `read_meta_record` (both common files) still strictly decodes `(u64, Bytes)` but returns
  only `data: Bytes`; `policy_body` treats empty data as missing (`len >= 8` check),
  eliminating `MetaRecordRead` `popn` discards with identical failure conditions.
- `akita_inference_network`: added internal raw-bytes views (`ProviderView`, `PoolView`,
  `TicketView`) over box-encoded structs; `must_get_provider/pool/ticket` and
  `require_sponsor` now return/accept a single `Bytes`-backed view and use one
  `intrinsics::box_get` (instead of `exists` + `get`), eliminating 7/8/12-value helper
  returns and `popn`/wide-proto overhead (`pool_ticket` proto 17 -> 9 args). Public
  readonly getters still decode to the original `Provider`/`Pool`/`Ticket` structs.
- `akita_social_core`: removed unused `origin`/`via_plugin` fields from internal
  `Principal` (unused by callers of `principal_of`), shrinking multi-return shuffling.
  Replaced single-element array `new(); push()` in social payment helpers with tuple
  `from((...))`.

## Validation performed
- Built all 15 owned contracts individually via `cargo-puya build --offline` with the
  isolated target/out dirs; all approval/clear TEAL compiled cleanly through algod.
- `python3 tests/puya_parity/arc56_validate.py target/port-nfd-social-out` — 15/15 valid.
- `python3 tests/puya_parity/arc56_compare.py --emit-root target/port-nfd-social-out
  --filter <owned target ids>` — all selected emitted contracts matched reference ARC-56
  semantically (12 compared, 0 failed; 5 missing are unrelated `akita_social_*_gate`
  contracts owned by other lanes not built here).
- Did not run the full `puya_parity` test or touch shared `target/test-out` per lane rules.

## Files changed
- `tests/puya_parity/akita_arc58_plugins_nfd/common.rs`
- `tests/puya_parity/akita_arc58_plugins_nfd/akita_arc58_nfd_plugin/src/lib.rs`
- `tests/puya_parity/akita_arc58_plugins_social/common.rs`
- `tests/puya_parity/akita_arc58_plugins_social/akita_revenue_manager_plugin/src/lib.rs`
- `tests/puya_parity/akita_social_core/common.rs`
- `tests/puya_parity/akita_social_core/akita_social/src/lib.rs`
- `tests/puya_parity/akita_social_other/common.rs`
- `tests/puya_parity/akita_social_other/akita_inference_network/src/lib.rs`

## Risks / blockers / remaining deltas
- Strict ARC-4 validation preserved everywhere: `RawPluginInfo::arc4_validate` delegates to
  `PluginInfo::arc4_validate`; `read_meta_record` still strict-decodes `(u64, Bytes)`;
  `read_meta_record` only changes how missing records are represented (`empty` data =>
  same `errGpms` failure); `get_escrow_info` still strict-decodes `EscrowInfo[]`.
  `InferenceNetwork` internal box reads use the same unchecked semantics as `BoxMap::get`
  (`from_bytes_unchecked`), now via raw views; public struct returns unchanged.
- `Principal` field removal is internal to `akita_social`; no ABI/ARC-56/storage impact.
- Remaining positive deltas are dominated by C1 stack/frame scheduling, C4 bool/u8 ARC-4
  codec patterns (`getbyte`/`!=` vs `getbit`, `itob`/`btoi`), and C9 shared fail/constant
  handling in shared SDK/backend files outside this lane's ownership. `akita_arc58_nfd_plugin`
  (+303), `akita_revenue_manager_plugin` (+116), `akita_inference_plugin` (+40),
  `akita_hyper_swap_plugin` (+40), and `akita_social` (+32) remain; no blockers.
