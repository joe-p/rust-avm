# Wave 2 Macro Lane — 2B Codec Inline Policy + 3A Router Cleanup

## Scope

Owned/edited files:

- `crates/puya-macros/src/contract.rs` (only source edit)
- this report: `planning/todo/akita_size_parity/notes/macro-codecs-router.md`

No SDK, backend, port, manifest, `BENCHMARKS.md`, or `puya/` files were edited.
All contract builds used isolated `CARGO_TARGET_DIR` / `--out-dir`. Because other
agents were editing ports/SDK concurrently, the clean per-contract A/B table below
was measured on a frozen snapshot of `crates/puya-macros`, `crates/puya-sdk`,
`targets`, and the selected `tests/puya_parity` contracts, built with copies of the
existing `target/debug/cargo-puya` binary and `target/debug/librustc_codegen_puya.so`
from the task start (snapshot captured after the early concurrent port/SDK edits
already present at that time). The final edited tree was also compiled directly
against the current working tree for validation (see Verification).

## 2B — Codec inline/outline policy

### Change

Replaced the blanket `outline_codec = n == 6` (`#[inline(never)]` for encode /
decode_unchecked / validate) with a shape-based 6-field heuristic:

- `n != 6`: unchanged (`#[inline(always)]` on all codec methods).
- `n == 6` with a syntactically dynamic field (`String`, `NativeString`, `Bytes`,
  `DynamicBytes`, `BigUInt`, or generic `Array` / `DynamicArray` /
  `ImmutableArray`): no inline attribute (leave to Rust MIR/Puya auto-inlining).
- `n == 6` static/unknown shape: `#[inline(never)]` on `arc4_encode` and
  `arc4_decode_unchecked`; `arc4_validate` uses auto-inlining (`""`).

Rationale (measured, not assumed):

- Allowing auto-inlining for dynamic 6-field structs lets single-call
  decode→encode paths fold to raw-byte pass-through while preserving every strict
  validation check. `akita_arc58_dao_types` (`ProposalExecutePlugin`) drops
  **-125 B** (1114 → 989): the TEAL still contains the length/tail-pointer/static
  array validation, but the `arc4_decode_unchecked` + `arc4_encode` round trip
  collapses to logging the original argument bytes.
- Static 6-field codecs kept auto-inlining caused a **+79 B** regression on
  `akita_arc58_guild` (static `GuildProposalSettings::arc4_decode_unchecked` was
  cloned into 5 call sites) and +9 B on `akita_guild_plugin`. Keeping static
  encode/decode outlined preserves wins on consensus/guild/plugin/staking-pool
  contracts (mainly from auto-inlining the cheap `arc4_validate` length assert)
  without cloning fixed decode extraction.
- Removing attributes from **all** struct sizes (`n != 6` too) was rejected:
  it outlined small field codecs and regressed large contract TEAL by hundreds of
  bytes (e.g. `akita_guild_plugin`, `akita_inference_network`,
  `akita_abstracted_account`).
- Keeping decode outlined for all `n == 6` was rejected: it loses the
  `akita_arc58_dao_types` -125 B decode→encode fold (only -14 B remains).
- Keeping encode/validate `#[inline(never)]` for static 6-field codecs was
  neutral vs the chosen policy; encode is never profitably cloned at high call
  counts (e.g. guild's 24-call encode remains outlined under auto).

### Generated-body evaluation (strictness preserved)

- `validate(self)` (generated inherent method) still re-encodes + validates. There
  are zero call sites in Akita parity ports (only `Arc4Codec::arc4_validate` is used
  by arrays/SDK/test fixtures), so changing it gives 0 immediate bytes and risks
  strictness/snapshot churn; left unchanged.
- `arc4_validate` for static structs already lowers to a single
  `len == HEAD_LEN` assert. Dynamic validation's duplicate dynamic-head offset
  reads are already CSE-folded by the backend (verified in dao_types TEAL); no
  redundant validation check was found to remove.
- Strict `arc4_decode` remains `arc4_validate(bytes); arc4_decode_unchecked(bytes)`.
  No strictness was weakened (RC-009 preserved); malformed fixed/dynamic payloads
  still trap on the same checks.

## 3A — Router / trait-dispatch specialization (macro-only)

### Change

In `emit_grouped_abi_dispatch`, removed the trailing
`assert(default_oc_cond)` after trait dispatch and stopped binding a reusable
`let __puya_default_oc`:

Before:
```rust
let __puya_default_oc = on_completion();
if __puya_default_oc == NoOp { dispatch_inherent_default }
trait_dispatch_check();
assert(__puya_default_oc == NoOp);
abort();
```

After:
```rust
if on_completion() == NoOp { dispatch_inherent_default }
trait_dispatch_check();
abort();
```

Semantics/guardrails:

- Explicit inherent default-OC dispatch still runs ahead of trait dispatch, so
  explicit overrides win.
- Trait-provided non-default `OnCompletion` routes (`UpdateApplication` /
  `DeleteApplication`) are still dispatched before the final trap (RC-002).
- On any miss both old paths trapped (`assert(false)` or `assert(true); abort`);
  replacing with unconditional `abort` preserves accept/reject behavior while
  letting codegen branch directly on `on_completion()`, drop the `dup; !; bury`
  spill, and remove the trailing `dig; assert`.
- Tested with a temporary contract trait exposing `update` (`UpdateApplication`),
  `delete` (`DeleteApplication`), `updateAkitaDAO` default method plus an explicit
  inherent `update` override: both non-default trait routes and the inherent
  override were present and reachable in TEAL (173 B approved fixture).

Rejected router experiments:

- Combining OC + create assertions into one bitwise `&` assert increased bytes
  (+2 B on sunset/guild/staking_pool/dao) because it defeated the direct
  `txn ApplicationID; assert` optimization; reverted.
- Hoisting uniform trait create checks before OC guard had 0 B effect (compiler
  already reordered); reverted.
- Merging inherent + trait selector lists / single upfront OC assert requires
  backend trait metadata (see Blockers) and was not implemented.

## Measurements

Approval bytecode bytes (assembled `.approval.bin`; matches algod compile size)
from the frozen isolated A/B snapshot.

### 34 target contracts

| Contract | Before | After | Delta |
|---|---:|---:|---:|
| `akita_social` | 11725 | 11718 | -7 |
| `akita_arc58_dao` | 11982 | 11982 | 0 |
| `akita_arc58_guild` | 13414 | 13405 | -9 |
| `akita_subscriptions` | 10514 | 10509 | -5 |
| `akita_subscription_guild_consensus` | 5162 | 5147 | -15 |
| `akita_fixed_signer_guild_consensus` | 5987 | 5972 | -15 |
| `akita_arc58_nfd_plugin` | 4333 | 4328 | -5 |
| `akita_inference_plugin` | 2712 | 2706 | -6 |
| `akita_staking_pool` | 14037 | 14023 | -14 |
| `akita_locked_token_guild_consensus` | 3487 | 3477 | -10 |
| `akita_staking` | 7540 | 7533 | -7 |
| `akita_revenue_manager_plugin` | 5313 | 5314 | +1 |
| `akita_marketplace` | 5594 | 5589 | -5 |
| `akita_marketplace_plugin` | 2629 | 2623 | -6 |
| `akita_auction_plugin` | 3744 | 3740 | -4 |
| `akita_abstracted_account` | 8906 | 8903 | -3 |
| `akita_poll_plugin_contract` | 1192 | 1187 | -5 |
| `akita_raffle_factory` | 3718 | 3713 | -5 |
| `akita_meta_plugin` | 3939 | 3939 | 0 |
| `akita_rewards_plugin` | 2672 | 2667 | -5 |
| `akita_arc58_dao_plugin` | 1485 | 1480 | -5 |
| `akita_hyper_swap_plugin` | 1354 | 1349 | -5 |
| `akita_arc58_guild_factory` | 2590 | 2590 | 0 |
| `akita_sunset_contract` | 863 | 856 | -7 |
| `akita_arc58_dao_types` | 1114 | 989 | -125 |
| `akita_update_akita_dao_plugin` | 2932 | 2926 | -6 |
| `akita_guild_plugin` | 5666 | 5652 | -14 |
| `akita_raffle_plugin` | 4158 | 4152 | -6 |
| `akita_merkle_asset_gate` | 889 | 882 | -7 |
| `akita_sunset_plugin` | 580 | 572 | -8 |
| `akita_staking_plugin` | 1887 | 1882 | -5 |
| `akita_merkle_address_gate` | 806 | 799 | -7 |
| `akita_inference_network` | 6685 | 6678 | -7 |
| `akita_staking_pool_plugin` | 2732 | 2718 | -14 |
| **Total (34)** | **162341** | **162000** | **-341** |

### Additional guards measured (22 contracts)

| Contract | Before | After | Delta |
|---|---:|---:|---:|
| `akita_abstracted_account_factory` | 3595 | 3595 | 0 |
| `akita_asset_gate` | 765 | 758 | -7 |
| `akita_auction` | 8499 | 8493 | -6 |
| `akita_escrow` | 191 | 183 | -8 |
| `akita_escrow_factory` | 1419 | 1403 | -16 |
| `akita_gate` | 3046 | 3039 | -7 |
| `akita_governance_participation_gate` | 845 | 838 | -7 |
| `akita_guild_consensus_factory` | 1495 | 1488 | -7 |
| `akita_listing` | 3210 | 3203 | -7 |
| `akita_moderator_activity_gate` | 862 | 855 | -7 |
| `akita_nfd_gate` | 734 | 727 | -7 |
| `akita_poll` | 2283 | 2275 | -8 |
| `akita_poll_gate` | 630 | 624 | -6 |
| `akita_prize_box` | 597 | 590 | -7 |
| `akita_prize_box_factory` | 2246 | 2237 | -9 |
| `akita_raffle` | 7760 | 7763 | +3 |
| `akita_social_follower_count_gate` | 782 | 776 | -6 |
| `akita_social_impact_gate` | 713 | 707 | -6 |
| `akita_staking_amount_gate` | 998 | 991 | -7 |
| `akita_staking_pool_factory` | 3731 | 3726 | -5 |
| `akita_subscription_gate` | 1653 | 1646 | -7 |
| `akita_wallet_factory_sunset_contract` | 1161 | 1153 | -8 |
| **Total (22 guards)** | **47215** | **47070** | **-145** |

**All 56 measured: 209556 → 209070 (-486 B).**

The two small regressions (`akita_revenue_manager_plugin` +1 B, `akita_raffle` +3 B)
are stack-scheduling side effects of the router's reduced slot liveness, not added
source ops: both contracts have fewer total ops after the change
(`raffle`: -5 ops / 3922→3917 but +5 dig / +7 bury replacing -9 swap / -3 uncover;
`revenue`: -2 ops / 2880→2878 but +1 dig / +2 bury). They should disappear when
Phase 4 slot scheduling is addressed; no contract-name/port-specific gating was
added.

## Verification

- `CARGO_TARGET_DIR=$PWD/target/macro-lane-target cargo +nightly-2026-12-27 test --offline -p puya-macros` — pass (7 tests + 0 doctests).
- `CARGO_TARGET_DIR=$PWD/target/macro-lane-clippy cargo +nightly-2026-12-27 clippy --offline -p puya-macros --all-targets -- -D warnings` — pass.
- Isolated snapshot builds: 56 contracts compiled successfully via existing
  `cargo-puya` + frozen backend (`target/macro-lane-out` equivalents under snapshot).
- Current working-tree after edits: 44 contracts rebuilt successfully with
  `CARGO_TARGET_DIR=$PWD/target/macro-lane-target ... --out-dir target/macro-lane-out/after`
  (concurrent port/SDK WIP made absolute bytes lower on many contracts than the
  frozen A/B snapshot; all builds succeeded).
- `tests/puya_parity/arc56_validate.py`: 56 snapshot artifacts valid; 45 current-tree artifacts valid.
- `tests/puya_parity/arc56_compare.py` against references:
  56/56 selected snapshot cases passed, 45/45 current-tree cases passed, 0 diffs.
- Snapshot base vs final `.arc56.json` semantic equality: 0 diffs across 56 contracts.
- Ad-hoc RC-002 compiled fixture verified trait-provided `UpdateApplication` /
  `DeleteApplication` routes remain reachable and explicit inherent default override wins.
- No backend metadata intrinsic was required for the kept changes.

## Remaining blockers / expected savings

1. **Merging inherent + trait selector dispatch and dropping generic OC fallback (C7)**
   requires backend trait metadata; macro-only changes cannot see sibling
   `impl Trait for Contract` items. Proposed contract (not implemented):
   - Add a const bool intrinsic/query in `puya_sdk::intrinsics`, e.g.
     `__puya_contract_traits_have_non_default_oc::<Contract>() -> bool`, lowered by
     the backend from discovered contract traits' `on_completions` (same pattern as
     `__puya_contract_traits_have_create`), plus optionally
     `__puya_contract_traits_all_methods_default_disallow::<Contract>() -> bool`.
     The macro can then emit reference-style `assert(on_completion() == NoOp)` once
     and skip the OC branch + trait OC/create re-checks when false.
   - For a single selector `match`, prefer a backend `gap.rs` pass (or metadata
     listing trait selectors) that splices a same-selector trait-dispatch fallback
     `Switch` into the contract router's selector `Switch` when the fallback only
     checks that selector and then falls through to the same trap/return. Passing the
     already-loaded selector as `DispatchSelector::Var` to
     `__puya_contract_traits_dispatch` would avoid repeated `app_arg(0)` load/bury.
   Expected ~5–15 B per trait-bearing contract (merkle gates, poll, sunset, etc.),
   ~0.5–1.5 KB aggregate plus fewer live router values/spills.
2. **Static 6-field single-call decode inlining**: auto-inlining static 6-field
   decode is +79 B on guild (5 callsites) but would save ~8 B each on the three
   consensus contracts and ~14 B on `akita_arc58_dao` (~38 B total). Macro cannot
   observe callsite counts or const-evaluate arbitrary field-type aliases; a
   call-count-aware inliner or backend codec outlining heuristic is needed.
3. **Dynamic-field syntax allowlist limitation**: type aliases such as `ArrayU64`
   are conservatively treated as static (outlined) because proc macros cannot
   evaluate `Arc4Codec::IS_DYNAMIC`; no semantic issue, only possible missed
   inlining opportunity on future aliases.
4. Remaining large residuals are in backend C1 stack scheduling, C5/C6/C7
   validation/box/router shape, C4 raw ABI forwarding, and C9 fail-block layout,
   outside this lane's ownership.
