# Wave 3 Follow-up — Contract Router Fast Path & Guardless Trait Dispatch

## Scope / edited files

Owned edits only:

- `crates/puya-macros/src/contract.rs`
- `crates/puya-sdk/src/intrinsics.rs` (new hidden intrinsic declarations)
- `crates/rustc_codegen_puya/src/contract_traits.rs`
- `crates/rustc_codegen_puya/src/puya_backend/intrinsics.rs`
- `crates/rustc_codegen_puya/src/puya_backend/lower.rs`
- this report

No `gap.rs`, `pipeline.rs`, `builder.rs`, `aggregate_cleanup.rs`, `diamond_select.rs`,
SDK `arc4/arrays/storage`, port files, snapshots, manifest, `BENCHMARKS.md`, or
`puya/` files were edited. Because port changes were still landing during startup,
controlled A/B measurements below were taken from a frozen source snapshot (same
port files for baseline and final) built in isolated target dirs; the final working
tree was rebuilt separately and matched the frozen final sizes.

## Changes

### Backend-folded trait metadata

Added hidden SDK intrinsic declarations:

- `__puya_contract_traits_have_non_default_oc::<Contract>() -> bool` — true iff any
  discovered trait ABI method (including supertraits) has `on_completions != ["NoOp"]`.
- `__puya_contract_traits_all_default_disallow::<Contract>() -> bool` — true iff
  this contract has at least one trait ABI method and every one is default-`NoOp` +
  default-`Disallow`.
- `__puya_contract_traits_dispatch_checked::<Contract>(&mut Contract, selector) -> bool`
  — dispatch fallback that uses the guardless trait dispatch companion when the
  contract qualifies, otherwise falls back to normal dispatch targets.

`ContractTraits` now also tracks a hidden
`__puya_contract_trait_dispatch_unchecked` companion generated on traits whose ABI
methods are all default-`NoOp`/`Disallow`. The macro generates that companion with
direct selector matching (no OC/create guards). `lower.rs` constant-folds the two
metadata queries to bool constants and enqueues/resolves checked dispatch instances
only when the contract-level `all_methods_default_disallow` guard is true (fallback
to normal dispatch if absent).

### Macro router specialization

- In `emit_grouped_abi_dispatch`, implicit non-default inherent OC groups still route
  first by selector (unchanged). The default-`NoOp` remainder branches on backend
  metadata constants:
  - When no trait has a non-default completion (`!have_non_default_oc`), emit the
    reference-style single `assert(OnCompletion == NoOp)` up front instead of the
    generic `if oc == NoOp { ... } trait_dispatch; abort` wrapper.
  - When all trait methods are default-`NoOp`/`Disallow`
    (`all_default_disallow`), structure default dispatch so the guardless checked
    trait dispatcher is only reachable where `ApplicationID != 0`: mixed
    create-require/disallow buckets split on `app_id == 0`, require-only keeps the
    create assertion, disallow-only asserts `app_id != 0`, and allow-only checks
    `app_id != 0` before falling back. Create-bucket misses abort directly (trait
    methods are all disallow).
  - Otherwise keep the existing guarded trait dispatcher (for traits with custom
    create modes).
- Generic wrapper (including trait non-default `UpdateApplication`/
  `DeleteApplication` routes before the final trap) is left intact for contracts
  with `have_non_default_oc == true` (RC-002 preserved).
- Custom bool-approval router (`emit_bool_abi_router_dispatch`) is unchanged.
- The metadata branches constant-fold away in Puya optimization; verified final TEAL
  contains no runtime metadata condition.

Rejected experiments (not kept):

- Reusing the already-loaded `ApplicationArgs[0]` selector register across the
  inherent match and checked trait fallback regressed trait-bearing contracts by
  +4–5 B (match consumes the selector; preserving it adds spill/`dup` overhead).
- Letting `all_default_disallow` be vacuously true when there are no trait methods
  regressed `akita_sunset_contract` +3 B and `akita_arc58_guild` +1 B; requiring at
  least one trait method keeps the no-trait fast OC-only path.

### Behavior verification (RC-002 / custom bool)

Temporary compiled fixtures verified:

- Contract trait with default-`NoOp`/`Disallow` methods + explicit create require:
  TEAL emits `txn OnCompletion; !; assert; txn ApplicationID; bz create; ...`
  then guardless trait selector match; create miss traps.
- Contract trait with non-default `UpdateApplication`/`DeleteApplication` plus an
  explicit inherent `update` override: explicit update route still comes first and
  wins; both trait non-default selectors remain reachable with their OC assertions.
- `akita_meta_plugin` custom bool approval TEAL is byte-identical before vs after
  (router untouched).

## Controlled measurement (algod `/v2/teal/compile`, LocalNet live)

All 54 measured contracts compiled via `tests/puya_parity/compare.py::algod_compile`
(approval + clear) with LocalNet at `http://localhost:4001`. Sizes below are algod
approval bytecode sizes from frozen snapshot A/B; all 54 are non-regressing.

**34 target contracts: 157270 -> 156996 (-274 B). All 54 measured: 205330 -> 204900 (-430 B).**

| Contract | Before | After | Delta |
|---|---:|---:|---:|
| `akita_abstracted_account` | 8837 | 8832 | -5 |
| `akita_abstracted_account_balance_reader` | 258 | 257 | -1 |
| `akita_abstracted_account_factory` | 3590 | 3582 | -8 |
| `akita_abstracted_account_update_stub` | 50 | 50 | +0 |
| `akita_arc58_dao` | 11102 | 11097 | -5 |
| `akita_arc58_dao_plugin` | 1474 | 1473 | -1 |
| `akita_arc58_dao_proposal_validator` | 3842 | 3841 | -1 |
| `akita_arc58_dao_types` | 989 | 988 | -1 |
| `akita_arc58_guild` | 12859 | 12852 | -7 |
| `akita_arc58_guild_factory` | 2445 | 2444 | -1 |
| `akita_arc58_nfd_plugin` | 4162 | 4161 | -1 |
| `akita_arc58_social_claim` | 2675 | 2669 | -6 |
| `akita_asset_gate` | 758 | 737 | -21 |
| `akita_auction` | 8478 | 8474 | -4 |
| `akita_auction_plugin` | 3734 | 3708 | -26 |
| `akita_escrow` | 183 | 182 | -1 |
| `akita_escrow_factory` | 1403 | 1401 | -2 |
| `akita_fixed_signer_guild_consensus` | 5777 | 5759 | -18 |
| `akita_gate` | 3013 | 2995 | -18 |
| `akita_guild_consensus_factory` | 1488 | 1488 | +0 |
| `akita_guild_plugin` | 5554 | 5554 | +0 |
| `akita_hyper_swap_plugin` | 1338 | 1337 | -1 |
| `akita_inference_network` | 6651 | 6651 | +0 |
| `akita_inference_plugin` | 2695 | 2694 | -1 |
| `akita_listing` | 3203 | 3177 | -26 |
| `akita_locked_token_guild_consensus` | 3426 | 3402 | -24 |
| `akita_marketplace` | 5589 | 5589 | +0 |
| `akita_marketplace_plugin` | 2617 | 2602 | -15 |
| `akita_merkle_address_gate` | 794 | 778 | -16 |
| `akita_merkle_asset_gate` | 877 | 861 | -16 |
| `akita_meta_plugin` | 3916 | 3916 | +0 |
| `akita_poll` | 2270 | 2251 | -19 |
| `akita_poll_gate` | 624 | 606 | -18 |
| `akita_poll_plugin_contract` | 1056 | 1041 | -15 |
| `akita_prize_box` | 590 | 589 | -1 |
| `akita_prize_box_factory` | 2237 | 2233 | -4 |
| `akita_raffle` | 7746 | 7736 | -10 |
| `akita_raffle_factory` | 3696 | 3696 | +0 |
| `akita_raffle_plugin` | 4146 | 4123 | -23 |
| `akita_revenue_manager_plugin` | 4922 | 4898 | -24 |
| `akita_rewards_plugin` | 2667 | 2641 | -26 |
| `akita_social` | 11343 | 11343 | +0 |
| `akita_social_follower_count_gate` | 776 | 761 | -15 |
| `akita_staking` | 7219 | 7219 | +0 |
| `akita_staking_plugin` | 1882 | 1863 | -19 |
| `akita_staking_pool` | 13092 | 13088 | -4 |
| `akita_staking_pool_factory` | 3726 | 3726 | +0 |
| `akita_staking_pool_plugin` | 2706 | 2705 | -1 |
| `akita_subscription_guild_consensus` | 5043 | 5026 | -17 |
| `akita_subscriptions` | 10415 | 10412 | -3 |
| `akita_sunset_contract` | 851 | 848 | -3 |
| `akita_sunset_plugin` | 567 | 566 | -1 |
| `akita_update_akita_dao_plugin` | 2829 | 2829 | +0 |
| `akita_wallet_factory_sunset_contract` | 1150 | 1149 | -1 |

## Verification run

- `CARGO_TARGET_DIR=$PWD/target/router-lane-target cargo +nightly-2026-12-27 build --offline` — pass.
- `CARGO_TARGET_DIR=$PWD/target/router-lane-target cargo +nightly-2026-12-27 test --offline -p rustc_codegen_puya` — 89 passed.
- `CARGO_TARGET_DIR=$PWD/target/router-lane-target cargo +nightly-2026-12-27 test --offline -p puya-macros` — 7 passed.
- `CARGO_TARGET_DIR=$PWD/target/router-lane-target cargo +nightly-2026-12-27 clippy --offline -p rustc_codegen_puya -p puya-macros -p puya-sdk --all-targets -- -D warnings` — pass.
- 54 contracts built in isolated contract target/out (`target/router-lane-out/final`, plus frozen snapshot A/B); all approval/clear compile via LocalNet `compare.algod_compile`.
- `arc56_validate.py`: 54/54 artifacts valid; `arc56_compare.py`: 54/54 passed, 0 semantic diffs.
- RC-002/custom-bool temporary fixture compilation checks passed (above).

## Remaining blockers / expected savings

1. **Merging inherent + trait selector dispatch into one `match` (not implemented; needs
   post-inline backend pass outside owned files).** Fast trait fallback now emits a second
   selector match after the inherent match (no guards, no `bury`/`dig`, but still
   `pushbytess trait selectors; txna ApplicationArgs 0; match`). Since
   `__puya_contract_traits_dispatch*` lowers to `InvokeSubroutine` targets and trait
   dispatch is only inlined by Puya optimization *after* `run_gap_passes`, a
   macro-only change cannot produce one switch. Proposed backend work in `gap.rs` /
   `pipeline.rs` (not owned): after Puya inlining, merge a `Switch` whose default
   successor is a `Switch` on the same selector register with no intervening side
   effects, appending the successor cases to the first switch; or pass the already
   loaded selector register to trait dispatch and merge in the same pass. Expected
   ~10–15 B on merkle/poll/small trait contracts and ~30–40 B on consensus
   contracts (one fewer `pushbytess`/`txna`/`match` sequence).
2. **Overridden trait methods still count toward `have_non_default_oc`.** Contracts
   whose non-default trait method is overridden by an explicit inherent method keep
   the generic wrapper (safe, just misses fast-path savings). Ignoring shadowed
   trait methods needs inherent-method discovery in `contract_traits.rs`.
3. **Trait dispatch bool/result materialization** still emits a shared boolean
   return path (`intc_0; bnz ...; err`); an intrinsic that branches directly to the
   approval return path could save a few more bytes per checked fallback but would
   need new return ABI lowering.
4. Remaining >= +100 B residuals (`dao`, consensus, `nfd_plugin`, `guild_factory`,
   `sunset_contract`) are dominated by C1 stack scheduling, C5 validation/codecs,
   C6 box access, C4 re-encoding, and C9 fail blocks rather than router shape.
