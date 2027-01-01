# Wave 1 port lane — staking / rewards / raffle / subscriptions plugin groups

## Summary

- Owned contracts measured (16): aggregate approval-byte sum went from **71,690 B
  to 70,669 B (-1,021 B)**; aggregate delta vs Puya-TS reference went from
  **-57 B to -1,078 B**.
- Target contracts with initial delta >= +100 B (`akita_staking_pool`,
  `akita_staking`, `akita_raffle_factory`, `akita_rewards_plugin`,
  `akita_guild_plugin`, `akita_staking_plugin`, `akita_staking_pool_plugin`):
  aggregate delta **+1,786 B -> +1,037 B (-749 B, 42%)**. `akita_subscriptions_plugin`
  also improved from +71 B to -122 B (-193 B).
- No owned contract regressed; three previously-smaller contracts became smaller
  still (`akita_raffle` -73 B, `akita_collectible_variations` -2 B), and
  `akita_raffle_factory` now compiles smaller than the reference (-33 B).
- All 16 contracts compile through LocalNet `algod /v2/teal/compile`.
  `arc56_compare.py` passes 16/16 selected owned contracts (`--emit-root
  target/port-staking-out`), and `arc56_validate.py` passes all 16 artifacts.
  No storage keys, selectors, ABI types, ARC-56 output, or strict ARC-4 decode
  checks were weakened.

Note: other lanes concurrently edited shared files (`crates/puya-sdk/src/arc4.rs`
bool codec and `crates/rustc_codegen_puya/src/puya_backend/diamond_select.rs`).
The "After" figures below were rebuilt from the final working tree, so they
include those shared changes where picked up by contract rebuilds. Port-only
changes are the single-field getters, `principal_referrer_of`, and staking
`#[inline(always)]` audit edits described below.

## Measurements (`algod` approval bytecode bytes)

Baseline was built before this lane's edits with `target/debug/cargo-puya` and
`target/debug/librustc_codegen_puya.so`; reference bytes are compiled from the
manifest's Puya-TS reference TEAL.

| Contract | Baseline | After | Ref | Base delta | After delta | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_collectible_variations` | 6700 | 6698 | 8022 | -1322 | -1324 | -2 |
| `akita_escrow` | 191 | 191 | 185 | +6 | +6 | 0 |
| `akita_escrow_factory` | 1419 | 1419 | 1416 | +3 | +3 | 0 |
| `akita_guild_plugin` | 5714 | 5666 | 5564 | +150 | +102 | -48 |
| `akita_prize_box` | 597 | 597 | 595 | +2 | +2 | 0 |
| `akita_prize_box_factory` | 2246 | 2246 | 2150 | +96 | +96 | 0 |
| `akita_raffle` | 7833 | 7760 | 8151 | -318 | -391 | -73 |
| `akita_raffle_factory` | 3997 | 3718 | 3751 | +246 | -33 | -279 |
| `akita_rewards` | 5099 | 5099 | 5243 | -144 | -144 | 0 |
| `akita_rewards_plugin` | 2805 | 2672 | 2580 | +225 | +92 | -133 |
| `akita_staking` | 7663 | 7540 | 7302 | +361 | +238 | -123 |
| `akita_staking_plugin` | 1982 | 1887 | 1852 | +130 | +35 | -95 |
| `akita_staking_pool` | 14046 | 14041 | 13472 | +574 | +569 | -5 |
| `akita_staking_pool_factory` | 3735 | 3731 | 3972 | -237 | -241 | -4 |
| `akita_staking_pool_plugin` | 2798 | 2732 | 2698 | +100 | +34 | -66 |
| `akita_subscriptions_plugin` | 4865 | 4672 | 4794 | +71 | -122 | -193 |

All clear-state programs remain 4 bytes.

## Changes by group

### `tests/puya_parity/akita_arc58_plugins_staking/`
- `common.rs`: added `get_akita_app_list_field::<OFFSET>` and
  `get_other_app_list_field::<OFFSET>` single-field accessors that preserve the
  strict payload-length assertions (96 B / 56 B respectively) while returning
  only the requested `u64`. Updated `plugin_principal_of` and
  `legacy_wallet_of` to use them.
- `akita_rewards_plugin/src/lib.rs`: replaced every
  `get_akita_app_list(dao).rewards` with `get_akita_app_list_field::<8>(dao)`
  (11 callsites); removes the 12-value `proto ... 12` subroutine and all
  `popn 10` discards.
- `akita_staking_plugin/src/lib.rs`: replaced `.staking` with
  `get_akita_app_list_field::<0>(dao)` (10 callsites).
- `akita_staking_pool_plugin/src/lib.rs`: replaced `.gate` with
  `get_akita_app_list_field::<40>(dao)`.
- `akita_subscriptions_plugin/src/lib.rs`: replaced `.subscriptions`/`.gate`
  with `get_akita_app_list_field::<32>` / `<40>` (23 callsites).

### `tests/puya_parity/akita_raffle_collectible/`
- `common.rs`: added single-field accessors
  `get_akita_app_list_field`, `get_other_app_list_field`,
  `get_plugin_app_list_field`, `get_nft_fees_field`, and
  `get_social_app_list_impact` (all preserving the original strict length
  assertions), and rewired all callers of the multi-field decoders in this
  group.
- `common.rs`: added `principal_referrer_of(dao, hint)` — a single-field variant
  of `principal_of(dao, hint).referrer` with the same `aal` read/order, strict
  wallet/plugin validation, and `errHnwl`/`errHtop`/`errHnbd`/`errIwlt` paths.
- `akita_raffle_factory/src/lib.rs`: used `get_nft_fees_field::<88>` for
  `raffleCreationFee` (2 callsites) and `principal_referrer_of` (2 callsites),
  eliminating 15-value/6-value multi-return `popn` discards.
- `akita_raffle/src/lib.rs`: used `get_nft_fees_field` for the three fields read
  in `create` and `get_other_app_list_field::<0>` for `vrfBeacon`.

### `tests/puya_parity/akita_staking/`
- `common.rs`: removed `#[inline(always)]` from high-level helpers the reference
  keeps outlined: `assert_plain_payment`, `assert_exact_payment`,
  `assert_safe_asset_transfer`, `record_payer`, `release_deposit`, and
  `get_funder`. Tiny selector/field wrappers stayed inline. This accounts for
  the -123 B on `akita_staking` with no regressions on `akita_escrow*` /
  `akita_prize_box*`.

### `tests/puya_parity/akita_staking_pool/`
- No source changes kept. Its remaining +569 B delta is dominated by C1 stack /
  frame ops (`dig +262`, `bury +145`, `frame_dig +112`), C6 box/storage
  whole-value updates (`box_extract -87`, `box_replace -31`), and C5/C9/C7
  codegen differences, not Wave 1 helper/inlining issues. `get_akita_app_list`
  and other app-list getters already inline with dead-field elimination in the
  main router; adding `#[inline(never)]` to `payer_of` regressed +2 B and was
  reverted. The -5 B final shift comes from concurrent shared-file changes.

## Verification

- Built each owned contract individually:
  `CARGO_TARGET_DIR=$PWD/target/port-staking-target target/debug/cargo-puya build --offline --manifest-path <manifest> --backend $PWD/target/debug/librustc_codegen_puya.so --out-dir $PWD/target/port-staking-out/<id>`
- Measured all approval/clear TEAL through `tests/puya_parity/compare.py`'
  `algod_compile` against LocalNet `http://localhost:4001`; all compiled.
- `python3 tests/puya_parity/arc56_compare.py --emit-root target/port-staking-out --filter <owned ids> --summary`
  => 16 compared / 16 passed / 0 failed (the non-zero exit was only from three
  other manifest IDs matching the substring filter that were not emitted).
- `python3 tests/puya_parity/arc56_validate.py target/port-staking-out`
  => 16 artifacts valid.
- Strict ARC-4 policy preserved: field accessors retain the original
  `len == 96/56/24/120/32` assertions; no ABI decode/validation semantics were
  relaxed.

## Risks / blockers

- No blockers. Remaining deltas on `akita_staking_pool` (+569), `akita_staking`
  (+238), `akita_guild_plugin` (+102), `akita_rewards_plugin` (+92), etc. are
  mostly C1 stack scheduling, C4 eager arg decode/re-encode (`itob`/`btoi`),
  C5/C7 macro/codec codegen, and C6 box field access — outside this Wave 1
  port-only lane. `akita_staking_pool` in particular needs Wave 2 C6 / Wave 3
  stack work rather than source helper changes.
- `akita_rewards`, `akita_escrow*`, `akita_prize_box*`, and
  `akita_staking_pool_factory` remain at or below their starting sizes.
- Measurements include concurrent shared-file edits by other lanes (SDK bool
  codec, `diamond_select`); a final Wave 4 full rebuild will give clean
  attribution.
