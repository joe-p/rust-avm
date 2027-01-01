# Wave 4 Port Lane — Consensus deep port-only pass

Scope: `akita_arc58_guild_consensus` (3 consensus contracts), re-checking
`akita_subscriptions` / gates only for regression. Port-source only; shared
crates/other groups/BENCHMARKS/manifest/snapshots untouched.

## Measurement

Snapshot-copied current main binaries (`/tmp/consensus4-bin/{cargo-puya,librustc_codegen_puya.so}`)
and built all 24 owned contracts with isolated
`target/port-consensus4-target` / `target/port-consensus4-out` so backend edits
during the wave could not perturb comparisons. Sizes are exact algod
`/v2/teal/compile` approval bytes (LocalNet). All target approval/clear programs
compile cleanly; ARC-56 semantic comparison passed 7/7 selected contracts and
`arc56_validate.py` passed all 24 emitted artifacts.

## Per-contract sizes

| Contract | Wave-4 baseline | Final | Wave-4 change | Ref | Final delta vs ref |
|---|---:|---:|---:|---:|---:|
| `akita_fixed_signer_guild_consensus` | 5759 | 5730 | **-29** | 5523 | **+207** |
| `akita_locked_token_guild_consensus` | 3402 | 3393 | **-9** | 3282 | **+111** |
| `akita_subscription_guild_consensus` | 5026 | 5012 | **-14** | 4687 | **+325** |
| `akita_subscriptions` | 10412 | 10412 | 0 | 10818 | **-406** |
| `akita_merkle_address_gate` | 778 | 778 | 0 | 696 | **+82** |
| `akita_merkle_asset_gate` | 861 | 861 | 0 | 769 | **+92** |
| `akita_guild_consensus_factory` | 1488 | 1488 | 0 | 1399 | **+89** |

No owned contract regressed. Wave-4 target reduction **-52 B**. Cumulative from
the original pre-Wave-1 baseline: consensus fixed -529, locked -403,
subscription consensus -420, subscriptions -1360, merkle gates -125/-118.
Guard gate sizes below 100 delta (all unchanged by this lane; current sizes
after shared-tree updates: referrer 837, asset 737, gate 2995, governance 812,
moderator 829, nfd 709, nfd_root 886, poll 606, social_activity 795,
social_follower_count 761, social_follower_index 769, social_impact 688,
social_moderator 739, staking_amount 973, staking_power 819, subscription 1623,
subscription_streak 1816).

## Changes in Wave 4

`akita_fixed_signer_guild_consensus/src/lib.rs` (-29 B):
- `requirements_for_proposal` and `validate_configuration` now read
  `threshold` once into a local instead of twice.
- `validate_weight_mode` caches `member_count`, returns early when zero, and
  computes `power` from the already-validated mode instead of calling
  `power_for_mode` (which re-read `member_count` / `eligible_power`); removed
  now-unused `power_for_mode` helper.
- `create_member` reads `member_count.value()` once and reuses it for slot
  selection and the final increment instead of two global-state reads.
- Reverted measured regressions: `snapshot_power` single-get restructure (+8 B
  in combination), `validate_member_batch` member_count cache (+4 B),
  `validate_settings` rewrite (+39 B), manual `AddMembers` validation (+6 B).
  Also confirmed earlier helper/box field-accessor retries remain omitted.

`akita_locked_token_guild_consensus/src/lib.rs` (-9 B):
- `requirements_for_proposal` caches `minimum_approvals.value()`.
- `configure_locked_token` calls `asset.decimals()` once and reuses the result
  for validation and `ops::exp(10, decimals)`.
- `vote` now performs one `require_guild`, asserts ballot existence/reads
  `votingEnd`, computes `locked_power`, and calls `record_vote_impl` directly
  instead of `proposal_voting_end` + `vote_with_power` (which called
  `require_guild` a second time; same validation order before power lookup).
- Removed dead `proposal_voting_end`, plus unused `intrinsics`/`BoxMap`
  imports.

`akita_subscription_guild_consensus/src/lib.rs` (-14 B):
- `requirements_for_proposal` caches `minimum_approvals.value()`.
- `vote` calls `record_vote_impl` directly after its existing `require_guild`
  instead of `vote_with_power` (which ran a duplicate `require_guild` after
  `subscriber_power_at`; same order and validation).
- Tried deferring/caching `offering_epoch`/`offering_count` in `add_offerings`:
  measured +11 B regression and reverted.

## Validation

- Snapshot main binaries used consistently; all 24 owned contracts built cleanly
  with no target warnings after cleanup.
- Target approval/clear programs compile with algod; ARC-56 semantic comparison
  7/7 passed; `arc56_validate.py` 24/24 valid; `git diff --check` clean.

## Exact remaining blockers

- **C7 macro/router/backend**: consensus macro router attribution remains
  ~340–408 B (`OnCompletion`/`ApplicationID`/trait-dispatch split, separate
  selector pools, repeated `ApplicationArgs[0]` handling, extra return/branch
  blocks). Not port-editable without changing contract/trait structure or macro
  (`crates/puya-macros`/backend router lane).
- **C1 stack/frame/slot allocation**: 38–43 prologue slots vs 0, +121/+155 stack
  ops, bz +26/+42, `dig`/`bury`/`frame_dig` wide ops. Fixed is now +32 ops vs
  reference total but +207 B because of wide frame/stack instructions/layout;
  locked has **fewer** instructions than reference (1734 vs 1748) yet +111 B
  entirely from wide ops/prologue slots. Requires backend lowering/slot
  allocation/destructuring changes.
- **C5 strict validation (RC-009/B2)**: consensus still validates external
  action/config payloads strictly (`static_array_validate`,
  `dyn_body_validate_elem` / `dyn_body_validate_byte_seq`, `arc4_decode` of
  action structs) where reference Puya-TS is lazy. Remaining validator functions
  are ~83 B (subscription dynamic offerings) / ~134 B (fixed array/byte-seq) and
  are intentional strictness; removing them would weaken malformed-input
  rejection. Remaining `validate_consensus_action`/`apply` extra ops vs
  reference are the once-only strict action validation we retained.
- **Remaining port-source candidates measured and rejected**: field-level
  box accessors (+2 B), add_offerings state caching (+11 B), snapshot power
  caching (+8 B), validate_member_batch cache (+4 B), validate_settings rewrite
  (+39 B), manual AddMembers validation (+6 B).
