# Wave 2 Backend Lane (2A/2B/3C) — Backend Core Report

Scope: `crates/rustc_codegen_puya/src/puya_backend/{gap.rs,pipeline.rs}` only. No changes to macros, SDK, port files, `diamond_select.rs`, manifests, `BENCHMARKS.md`, or `puya/` submodule. All builds used isolated `CARGO_TARGET_DIR=$PWD/target/backend-core-target` and `target/backend-core-contracts-target` / `target/backend-core-out/`.

## What changed

### 1) Post-inline ICF ordering (2B)

- Added repeated `gap::fold_identical_subroutines` calls in `pipeline.rs` after `ssa.opt`, after aggregate lowering + `ssa.array.opt`, and after `slot_elimination` (all before `destructure_ssa`, where IR is flat SSA and slot elimination itself revalidates SSA).
- Gap-prepass ICF remains in `run_gap_passes`; post-inline runs catch monomorphized helpers that become structurally identical only after Puya inlining/folding.
- Folds exact duplicate `dyn_body_validate_elem` copies (e.g. poll/meta earlier) and other post-inline duplicates; preserves `inline`/`pure`/`is_routing_wrapper` distinctions.

### 2) Shared outer loops for monomorphized validators (2B)

- Added `gap::share_validator_outer_loops`, called at the end of `run_gap_passes` after ICF.
- Finds reachable `dyn_body_validate_elem*` subroutines whose CFG/ops are alpha-equivalent when external call targets are ignored and that differ only in their single void-returning per-element validator invocation.
- Keeps one canonical outer loop, appends a `uint64` variant-tag parameter (last parameter) to the canonical subroutine, and rewrites all callers to pass a constant tag appended to args.
- Generates a small dispatcher subroutine (`__puya_shared_validator_dispatch_<n>`) that branches on the tag and calls the corresponding per-element validator with the forwarded arguments.
- Safety restrictions: only reachable subroutines, no self-recursion, exactly one external invoke site per member, same parameter/return signature, no implicit returns, no nested non-top-level invokes; canonical sets `inline = Some(false)` so the shared loop is not re-duplicated by inlining. Unreachable/dead members are left to Puya DCE and all invokes to removed members are rewritten.
- Measured wins on affected targets (e.g. earlier isolated slice: dao -160, guild_plugin -80, meta -16; final combined deltas below).

### 3) Redundant `box_len` existence check + `box_read` fold (2A IR shape / raw pass-through)

- Added `gap::fold_redundant_box_len_and_read`, called in `pipeline.rs` after `ssa.opt` and **after** `struct_box_fusion::fuse_box_struct_updates` (before aggregate cleanup/lowering).
- Detects `let (len, exists) = box_len(key); branch exists ? then : fail` where `len` is unused, the branch block has no later box mutation, and the dominated true region reads `box_read(key)` before any box mutation.
- Rewrites `box_len` to `box_get`, carries its bytes value register into the dominated safe reads, and replaces those `BoxRead` nodes with the register. This preserves the exact `exists` branch/error path while eliminating the second box lookup and the exists assertion from `BoxRead` lowering.
- Soundness guards: dominator check (`then` must be dominated by branch block and traversed blocks dominated by branch), taint fixed point so any path passing through a box mutation (including `BoxWrite`, `InvokeSubroutine`, `box_put/del/create/replace/splice/resize` and app-box variants) is excluded, per-op ordering within blocks, and skip the branch block itself.
- **Ordering finding:** running this before `struct_box_fusion` broke high-level read-modify-write fusion and regressed non-target `akita_hyper_swap` by +35 B; moving it after `fuse_box_struct_updates` turned `akita_hyper_swap` into -41 B and removed the non-target regression.
- Recorded A/B deltas show broad wins (social -87, subscriptions -88, staking_pool -128, staking -155, dao -191, guild_plugin -80, update_akita_dao_plugin -82, abstracted_account -60, etc.).

### 4) 2A raw pass-through / encode(decode) evaluation

- Inspected post-`ssa.opt` IR on subscriptions/dao/staking_pool/consensus/nfd/merkle/poll: Puya `EncodeDecodePairElimination` + MIR inlining already eliminate same-subroutine decode→encode round trips and raw ABI arg forwarding (validated by IR scans: 0 remaining exact round trips per subroutine). No additional generic encode(decode) rewrite was added; remaining strict-validation overhead is protocol/RC-009 checks rather than redundant re-encoding.
- The concrete remaining IR-shape win was the redundant `box_len`/`box_read` pattern above.

### 5) 3C fail-block/constant shape evaluation

- Evaluated fail-block placement/polarity and shared-fail spills on merkle gates/dao/subscriptions/poll. Puya already merges identical `Log(const) + Fail` blocks (verified merkle `errIpay` has a single shared block) and emits `bz <fail>` with shared return blocks; no static byte win found from a backend-side fail-block rewrite, and changing `Fail`/log semantics is barred by RC-006.
- Confirmed 1D audit: pooling single-use error literals increases size; intra-contract duplicate `ERR:` literals are already zero. No error-pooling code was added.
- Residual fail-block spills live in C1/Phase 4 stack scheduling (out of this lane).

## Controlled A/B results — 34 target contracts

Measured exact approval bytecode sizes (`<id>.approval.bin`, matching `/v2/teal/compile` assembled size) with baseline backend binary built before edits (`/tmp/backend-core-baseline/librustc_codegen_puya.so`) vs final candidate backend on the same current worktree source; per-pair source hash retry used to reject concurrent-edit pairs. Because other agents concurrently changed SDK/macro/port files, absolute sizes differ from the task-start snapshot; differences below are the backend-lane effect.

| Contract | Before | After | Δ |
|---|---:|---:|---:|
| `akita_social` | 11430 | 11343 | -87 |
| `akita_arc58_dao` | 11941 | 11750 | -191 |
| `akita_arc58_guild` | 12909 | 12859 | -50 |
| `akita_subscriptions` | 10503 | 10415 | -88 |
| `akita_subscription_guild_consensus` | 5144 | 5107 | -37 |
| `akita_fixed_signer_guild_consensus` | 5966 | 5912 | -54 |
| `akita_arc58_nfd_plugin` | 4316 | 4311 | -5 |
| `akita_inference_plugin` | 2703 | 2703 | +0 |
| `akita_staking_pool` | 14013 | 13885 | -128 |
| `akita_locked_token_guild_consensus` | 3477 | 3465 | -12 |
| `akita_staking` | 7533 | 7378 | -155 |
| `akita_revenue_manager_plugin` | 4940 | 4922 | -18 |
| `akita_marketplace` | 5589 | 5589 | +0 |
| `akita_marketplace_plugin` | 2617 | 2617 | +0 |
| `akita_auction_plugin` | 3734 | 3734 | +0 |
| `akita_abstracted_account` | 8897 | 8837 | -60 |
| `akita_poll_plugin_contract` | 1056 | 1056 | +0 |
| `akita_raffle_factory` | 3713 | 3713 | +0 |
| `akita_meta_plugin` | 3932 | 3916 | -16 |
| `akita_rewards_plugin` | 2667 | 2667 | +0 |
| `akita_arc58_dao_plugin` | 1474 | 1474 | +0 |
| `akita_hyper_swap_plugin` | 1349 | 1349 | +0 |
| `akita_arc58_guild_factory` | 2590 | 2590 | +0 |
| `akita_sunset_contract` | 850 | 850 | +0 |
| `akita_arc58_dao_types` | 989 | 989 | +0 |
| `akita_update_akita_dao_plugin` | 2911 | 2829 | -82 |
| `akita_guild_plugin` | 5634 | 5554 | -80 |
| `akita_raffle_plugin` | 4146 | 4146 | +0 |
| `akita_merkle_asset_gate` | 880 | 880 | +0 |
| `akita_sunset_plugin` | 567 | 567 | +0 |
| `akita_staking_plugin` | 1882 | 1882 | +0 |
| `akita_merkle_address_gate` | 797 | 797 | +0 |
| `akita_inference_network` | 6678 | 6651 | -27 |
| `akita_staking_pool_plugin` | 2706 | 2706 | +0 |
| **Total** | **160533** | **159443** | **-1090** |

Aggregate target reduction: **1090 B** (`160533` → `159443`). Reference aggregate is 158,115 B, so residual target delta is now `+1328 B` on the current worktree baseline.

Top target wins: `akita_arc58_dao` -191, `akita_staking` -155, `akita_staking_pool` -128, `akita_subscriptions` -88, `akita_social` -87, `akita_update_akita_dao_plugin` -82, `akita_guild_plugin` -80, `akita_abstracted_account` -60, `akita_fixed_signer_guild_consensus` -54, `akita_arc58_guild` -50.

## Non-target guard sample

Sampled 12 non-target Akita contracts with the same controlled baseline/candidate pair method:

| Contract | Before | After | Δ |
|---|---:|---:|---:|
| `akita_arc58_social_claim` | 2696 | 2675 | -21 |
| `akita_guild_consensus_factory` | 1488 | 1488 | +0 |
| `akita_haystack_router_plugin` | 903 | 903 | +0 |
| `akita_dual_stake_plugin` | 602 | 602 | +0 |
| `akita_auction` | 8493 | 8478 | -15 |
| `akita_poll` | 2270 | 2270 | +0 |
| `akita_meta` | 5217 | 5203 | -14 |
| `akita_rewards` | 5087 | 5064 | -23 |
| `akita_hyper_swap` | 4082 | 4041 | -41 |
| `akita_escrow` | 183 | 183 | +0 |
| `akita_escrow_factory` | 1403 | 1403 | +0 |
| `akita_auction_factory` | 4764 | 4764 | +0 |
| **Total** | **37188** | **37074** | **-114** |

No non-target regressions in the sample (`akita_hyper_swap` -41 after ordering fix).

## Verification

- `CARGO_TARGET_DIR=$PWD/target/backend-core-target cargo +nightly-2026-12-27 test --offline -p rustc_codegen_puya`: **89 passed, 0 failed** (includes two new unit tests for validator-loop sharing and box_len/box_read folding).
- `CARGO_TARGET_DIR=$PWD/target/backend-core-target cargo +nightly-2026-12-27 clippy --offline -p rustc_codegen_puya --all-targets -- -D warnings`: clean.
- Real algod `/v2/teal/compile` verification (`tests/localnet/verify_teal.sh`) on final candidate output: **45/45 non-TMPL artifacts compiled OK**, 1 TMPL-bearing contract skipped (representative target and non-target artifacts all OK).
- `cargo test -p cargo-puya --test box_array_fusion`: passed.
- Observed unrelated concurrent-worktree failures: `teal_snapshots::snapshot_counter_arc4_and_arc56` differs on router shape (concurrent macro changes removed `dup/! bury/bnz`; no box/validator change in that diff) and `arc4_validation` fails in its emulator with `unsupported opcode select` from concurrent SDK/arrays WIP. Neither failure is caused by the retained backend passes.

## Files changed

- `crates/rustc_codegen_puya/src/puya_backend/gap.rs`: post-inline ICF support adjacent (`share_validator_outer_loops`, `fold_redundant_box_len_and_read`), new unit tests, docs.
- `crates/rustc_codegen_puya/src/puya_backend/pipeline.rs`: extra post-inline ICF calls after ssa.opt / ssa.array.opt / slot elimination; box_len/read fold invocation after struct box fusion; comments.
- No changes to other owned files; no `intrinsics.rs`/`lower.rs` edits needed.

## Risks / blockers / residual

- Validator sharing adds a runtime tag-compare dispatch per element inside shared loops (static size win, small dynamic cost; no static stack/validation issues found; real-aglod compile clean, but execution opcode budgets on huge dynamic arrays were not benchmarked dynamically). Restricted to `dyn_body_validate_elem*` reachable groups with one void external call to bound risk.
- Box_len/read fold extends the box value live range across the existence branch; taint/dominator guards keep semantics exact, and ordering after box-fusion avoids breaking read-modify-write fusion. Remaining non-target delta was only sampled, not all 95 contracts.
- Fail-block branch polarity/live-range spills remain C1/Phase 4 work; no byte-positive 3C rewrite was found beyond keeping Puya fail-block merging/explicit `Log+Fail` semantics.
- Snapshot refresh for concurrent router/macro changes is owned by the macro lane; do not overwrite snapshots from this backend lane.

