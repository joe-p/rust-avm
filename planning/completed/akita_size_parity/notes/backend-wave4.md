# Wave 4 Backend Follow-up Report (selector merge + C1 stack/slot reduction)

Scope: edited only `crates/rustc_codegen_puya/src/puya_backend/{gap.rs,pipeline.rs}`. No `diamond_select.rs`, `intrinsics.rs`, `contract_traits.rs`, macros/SDK/port files, snapshots, `BENCHMARKS.md`, manifest, or `puya/` changes. Router-fastpath work in `lower.rs`/`intrinsics.rs`/`contract_traits.rs` was left untouched. Isolated builds used `CARGO_TARGET_DIR=$PWD/target/backend-wave4-target`, `target/backend-wave4-contracts-target`, and `target/backend-wave4-out/`. Baseline backend binary was built before edits at `/tmp/backend-wave4-baseline/librustc_codegen_puya.so`.

## Task 1 — Full selector-list / trait-dispatch match merge (2B follow-up)

- Added `gap::merge_chained_selector_switches`, called in `pipeline.rs` after post-`ssa.opt` ICF and again after post-`ssa.array.opt` ICF (before slot elimination/destructure).
- Detects a `Switch` terminator whose default target is (possibly through empty single-predecessor `Goto` blocks) another `Switch` on the same selector value. Selector equivalence is proven for the same SSA value or two unique definitions of `(txna ApplicationArgs 0)` with no intervening side effects; intermediate blocks must have no phis and a single predecessor.
- Merges the second switch cases (in order) into the first, appends the second default as the combined default, and keeps the first target for duplicate case keys (matching runtime first-match / explicit inherent override precedence).
- Updates target predecessor lists and phi `through` edges from the removed intermediate/final switch block to the first switch block, rewrites the intermediate selector load away, removes empty Goto intermediates, and prunes now-unreachable duplicate fallback route blocks (also updating successors/phi args of removed unreachable blocks).
- This removes the second `pushbytess`/`txna ApplicationArgs 0`/`match` sequence and also eliminates dead duplicate fallback route bodies that the separate trait match previously emitted.
- Unit test: `gap::tests::merges_chained_selector_switches_and_drops_duplicate_trait_cases` covers duplicate case precedence, default rewrite, removed blocks, predecessor updates, and SSA validation.

## Task 2 — C1 stack/frame/prologue-slot investigation and reduction

### Findings

- `builder.rs`/`lower.rs` set `SlotAllocationStrategy::None`; `slot_elimination` keeps `None` because no non-eliminable `NewSlot` locals are emitted. Prologue `intcn; dupn N; pushbytes ""; dupn M` comes from Puya MIR memory stack allocation (`f_stack::f_stack_allocation` pre_alloc), not from the IR slot strategy flag.
- Inspected memory IR fstack declarations for DAO/guild/consensus/Nfd/social/abstracted. DAO main had 184 fixed frame variables, ~100 of them `aggregate%extract%*` produced by lowering large fixed ARC-4 tuple `DecodeBytes` in one block and consumed much later; x_stack excludes these cross-block single-use transit locals via `expensive_transits`/`schedule_edge_sets` in vendored `puya/crates/puya-mir/src/stack_allocation/x_stack.rs` (e.g. `transit_cost >= MAX_TRANSIT_BLOCKS`, non-stable/single-use exclusion), so `f_stack` preallocates them in `get_pre_alloc`. NFD/social/consensus residuals are mostly `btoi`/`getbit`/call results and `l*` locals with similar cross-block transit exclusions.
- Tried `LocalsCoalescingStrategy::Aggressive` and `RootOperandExcludingArgs` via `build_puya_options`: Aggressive was much worse (+1224 B on a 13-contract slice); RootOperandExcludingArgs was mixed (regressed poll/fixed/nfd/sunset/guild by +6..+12 B while helping others). Kept the default `RootOperand` strategy.
- **Upstreamable `puya/` fix (not edited, kept submodule clean):** In `x_stack.rs`, relaxing `expensive_transits`/`schedule_edge_sets` for single-use non-stable locals (or tracking per-variable liveness/transit cost instead of excluding them to f_stack prealloc), and/or in `f_stack.rs` making `pre_alloc` lazy per dominated lifetime, would directly eliminate the remaining cross-block frame slots across NFD/social/consensus. This is the primary residual blocker and belongs in the vendored compiler, not this lane.

### Implemented safe IR pass

- Added `gap::sink_guarded_byte_extracts`, called after `ssa.array.opt` (and after selector merge/ICF). It finds pure constant-offset byte slice ops (`Extract`/`Extract3`, plus bounded `ExtractUint16/32/64`/`Getbyte` extension) whose result is used in exactly one other block and no phis, whose base bytes have a dominating same-block `len(base) ==/>= const` guard proving the slice (and every flattened parent slice) is in bounds, and moves the op to the start of the single use block under a fresh local register.
- Nested extract chains (`extract` of an `extract` slice) are flattened to the ancestor base with accumulated offset/length; max parent end is included in the guard proof. Left-behind flattened parent extracts are removed only when zero-use and only when they were parents of a sunk chain.
- Guarded non-flattened extension moves are skipped when the use block contains a subroutine call; this avoided a +1 B slot-pressure regression on `akita_inference_network` while preserving guild/consensus/subscriptions wins.
- Effect: target prologue slots **1197 → 1073 (-124)**, `akita_arc58_dao` 184 → 87, `akita_arc58_guild` 122 → 76. `akita_subscription_guild_consensus`/`fixed_signer` slots rise slightly (+12/+10) because dead duplicate trait route blocks were removed from the match (bytes still -98/-91). No `puya/` edits.

## Controlled A/B results — 34 target contracts

Exact assembled approval bytecode sizes (`<id>.approval.bin`, matching algod `/v2/teal/compile`). Baseline = backend binary built before this lane's edits; candidate = final backend. Same-current-worktree source paired per contract with source-hash retry (concurrent port/SDK edits are present on both sides; absolute baseline shifted from refreshed `BENCHMARKS.md` due to concurrent port changes, so the controlled backend delta is shown).

| Contract | Before | After | Δ |
|---|---:|---:|---:|
| `akita_social` | 11343 | 11343 | +0 |
| `akita_arc58_dao` | 11097 | 10914 | -183 |
| `akita_arc58_guild` | 12852 | 12651 | -201 |
| `akita_subscriptions` | 10412 | 10404 | -8 |
| `akita_subscription_guild_consensus` | 5012 | 4914 | -98 |
| `akita_fixed_signer_guild_consensus` | 5730 | 5639 | -91 |
| `akita_arc58_nfd_plugin` | 4161 | 4156 | -5 |
| `akita_inference_plugin` | 2694 | 2692 | -2 |
| `akita_staking_pool` | 13088 | 13088 | +0 |
| `akita_locked_token_guild_consensus` | 3393 | 3386 | -7 |
| `akita_staking` | 7219 | 7219 | +0 |
| `akita_revenue_manager_plugin` | 4898 | 4882 | -16 |
| `akita_marketplace` | 5589 | 5589 | +0 |
| `akita_marketplace_plugin` | 2602 | 2595 | -7 |
| `akita_auction_plugin` | 3708 | 3708 | +0 |
| `akita_abstracted_account` | 8832 | 8832 | +0 |
| `akita_poll_plugin_contract` | 1014 | 1007 | -7 |
| `akita_raffle_factory` | 3696 | 3687 | -9 |
| `akita_meta_plugin` | 3916 | 3916 | +0 |
| `akita_rewards_plugin` | 2641 | 2641 | +0 |
| `akita_arc58_dao_plugin` | 1473 | 1473 | +0 |
| `akita_hyper_swap_plugin` | 1337 | 1337 | +0 |
| `akita_arc58_guild_factory` | 2444 | 2438 | -6 |
| `akita_sunset_contract` | 811 | 811 | +0 |
| `akita_arc58_dao_types` | 988 | 988 | +0 |
| `akita_update_akita_dao_plugin` | 2829 | 2829 | +0 |
| `akita_guild_plugin` | 5554 | 5554 | +0 |
| `akita_raffle_plugin` | 4123 | 4123 | +0 |
| `akita_merkle_asset_gate` | 861 | 854 | -7 |
| `akita_sunset_plugin` | 497 | 497 | +0 |
| `akita_staking_plugin` | 1863 | 1856 | -7 |
| `akita_merkle_address_gate` | 778 | 771 | -7 |
| `akita_inference_network` | 6651 | 6651 | +0 |
| `akita_staking_pool_plugin` | 2705 | 2705 | +0 |
| **Total** | **156811** | **156150** | **-661** |

Controlled backend delta: **-661 B** across the 34 targets (no target regression). Candidate total is `156150 B` vs reference aggregate `158,115 B` (`-1965 B`) on this worktree snapshot. Biggest wins: `akita_arc58_guild` -201, `akita_arc58_dao` -183, `akita_subscription_guild_consensus` -98, `akita_fixed_signer_guild_consensus` -91, `akita_revenue_manager_plugin` -16, `akita_raffle_factory` -9, `akita_subscriptions` -8, `akita_locked_token_guild_consensus` -7, merkle gates/poll/marketplace plugin/staking plugin -7 each.

## Non-target guard sample

| Contract | Before | After | Δ |
|---|---:|---:|---:|
| `akita_arc58_social_claim` | 2669 | 2669 | +0 |
| `akita_guild_consensus_factory` | 1488 | 1488 | +0 |
| `akita_haystack_router_plugin` | 902 | 902 | +0 |
| `akita_dual_stake_plugin` | 601 | 601 | +0 |
| `akita_auction` | 8474 | 8472 | -2 |
| `akita_poll` | 2251 | 2244 | -7 |
| `akita_meta` | 5202 | 5202 | +0 |
| `akita_rewards` | 5021 | 5021 | +0 |
| `akita_hyper_swap` | 4041 | 4041 | +0 |
| `akita_escrow` | 182 | 182 | +0 |
| `akita_escrow_factory` | 1401 | 1401 | +0 |
| `akita_auction_factory` | 4764 | 4764 | +0 |
| **Total** | **36996** | **36987** | **-9** |

No non-target regressions in the 12-contract sample (`akita_poll` -7, `akita_auction` -2, rest flat).

## Verification

- `CARGO_TARGET_DIR=$PWD/target/backend-wave4-target cargo +nightly-2026-12-27 test --offline -p rustc_codegen_puya`: **95 passed, 0 failed** (includes new selector-merge and guarded-extract-sink unit tests).
- `CARGO_TARGET_DIR=$PWD/target/backend-wave4-target cargo +nightly-2026-12-27 clippy --offline -p rustc_codegen_puya --all-targets -- -D warnings`: clean.
- `CARGO_TARGET_DIR=$PWD/target/backend-wave4-target cargo +nightly-2026-12-27 test --offline -p cargo-puya --test teal_snapshots`: **18 passed, 0 failed**; no snapshot edits.
- Real algod `/v2/teal/compile` via `tests/localnet/verify_teal.sh` on candidate artifacts: **45/45 non-TMPL artifacts compiled OK**, 1 TMPL-bearing artifact skipped.
- Selector merge preserves first-match/inherent-override precedence (duplicate trait cases dropped from the later match) and leaves ARC-56/storage/selector metadata untouched; existing router-fastpath/RC-002 code in `lower.rs`/`intrinsics.rs`/`contract_traits.rs` was not modified.

## Files changed

- `crates/rustc_codegen_puya/src/puya_backend/gap.rs`: `merge_chained_selector_switches`, `sink_guarded_byte_extracts` (+ flattening/guard helpers, pruning/unreachable cleanup), two unit tests.
- `crates/rustc_codegen_puya/src/puya_backend/pipeline.rs`: invoke selector merge post-`ssa.opt` and post-`ssa.array.opt`; invoke guarded extract sink post-`ssa.array.opt`.
- `planning/todo/akita_size_parity/notes/backend-wave4.md` (this report).

## Risks / blockers / residual

- Selector merge depends on proving the second selector equals the first via same SSA register or `(txna ApplicationArgs 0)` definitions; other selector expressions are left alone. It deletes unreachable duplicate trait route blocks, changing only dead code emitted by the separate matches.
- Guarded extract sinking is deliberately conservative (same-block length guard, single use block, no phis, call-block heuristic for non-flattened extension); remaining slots are from NFD/social/consensus/abstracted cross-block locals that need the documented `puya/` x_stack/f_stack improvement and cannot be removed safely in backend-owned files.
- No `puya/` patch was made; submodule remains clean. Snapshot tests pass unchanged.

