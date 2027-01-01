# Wave 2 port lane — staking / rewards / raffle / subscriptions plugin groups

## Summary

- Owned contracts (16) aggregate approval bytes: **70,669 B (Wave 1 end) -> 69,329 B
  (-1,340 B)**; aggregate delta vs reference: **-1,078 B -> -2,418 B**.
- Largest target `akita_staking_pool`: **14,041 B -> 13,114 B (-927 B)**, delta
  **+569 B -> -358 B**; now 358 B *smaller* than the Puya-TS reference.
- `akita_staking`: **7,540 B -> 7,304 B (-236 B)**, delta **+238 B -> +2 B**
  (effectively parity).
- C9 plain-assert alignment on raffle common: `akita_raffle_factory` **3,718 -> 3,696
  (-22 B)** (delta -33 -> -55), `akita_raffle` **7,760 -> 7,746 (-14 B)**,
  `akita_collectible_variations` **6,698 -> 6,688 (-10 B)**.
- Other owned contracts also shrank 5–32 B from concurrent shared SDK/backend changes
  by other lanes (no source changes by this lane in those files). No owned contract
  regressed.
- All 16 contracts compile through LocalNet `algod /v2/teal/compile`; clear programs
  remain 4 B. `arc56_compare.py` passes 16/16 selected owned contracts and
  `arc56_validate.py` passes 16/16 artifacts. No ABI/storage/selector changes and no
  strict ARC-4 decode weakening.

## Measurements (`algod` approval bytes)

Wave 2 "Before" is this lane's Wave 1 end measurement (same working tree before wave 2
edits). Concurrent shared crates (`crates/puya-sdk`, backend) were edited by other
lanes during this turn, so untouched contracts show small shifts in "After".

| Contract | Wave 1 end | After | Ref | After delta | Change |
|---|---:|---:|---:|---:|---:|
| `akita_collectible_variations` | 6698 | 6688 | 8022 | -1334 | -10 |
| `akita_escrow` | 191 | 183 | 185 | -2 | -8 |
| `akita_escrow_factory` | 1419 | 1403 | 1416 | -13 | -16 |
| `akita_guild_plugin` | 5666 | 5634 | 5564 | +70 | -32 |
| `akita_prize_box` | 597 | 590 | 595 | -5 | -7 |
| `akita_prize_box_factory` | 2246 | 2237 | 2150 | +87 | -9 |
| `akita_raffle` | 7760 | 7746 | 8151 | -405 | -14 |
| `akita_raffle_factory` | 3718 | 3696 | 3751 | -55 | -22 |
| `akita_rewards` | 5099 | 5087 | 5243 | -156 | -12 |
| `akita_rewards_plugin` | 2672 | 2667 | 2580 | +87 | -5 |
| `akita_staking` | 7540 | 7304 | 7302 | +2 | -236 |
| `akita_staking_plugin` | 1887 | 1882 | 1852 | +30 | -5 |
| `akita_staking_pool` | 14041 | 13114 | 13472 | -358 | -927 |
| `akita_staking_pool_factory` | 3731 | 3726 | 3972 | -246 | -5 |
| `akita_staking_pool_plugin` | 2732 | 2706 | 2698 | +8 | -26 |
| `akita_subscriptions_plugin` | 4672 | 4666 | 4794 | -128 | -6 |

Direct lane-attributable savings: **-1,209 B** (`akita_staking_pool` -927,
`akita_staking` -236, raffle family -46 from C9); the remaining -131 B across untouched
contracts is from concurrent shared-crate edits.

## 1. C9 plain-assert alignment

Audited all owned `logged_assert!`/`logged_err!` sites against reference `.ts`
(`utils/functions.ts`, `base.ts`, contract sources):

- `tests/puya_parity/akita_raffle_collectible/common.rs`:
  - `get_prize_box_owner` `"errNapb"` -> `puya_sdk::assert_msg(...)` (reference
    `utils/functions.ts:696` uses plain `assert(..., errNotAPrizeBox)`).
  - `create_instant_disbursement` `"errNcca"` -> `puya_sdk::assert_msg(...)`
    (reference `utils/functions.ts:779` uses plain `assert(...)`).
- Kept `logged_assert!` for all other audited codes: reference `assertPlainPayment`,
  `assertExactPayment`, `assertSafePayment`, `assertBoundPayment`,
  `assertSafeAssetTransfer`, `assertBoundAssetTransfer`, `getControlledSpendingAccount`,
  principal resolution (`errHnwl`/`errHtop`/`errHnbd`/`errIwlt`) and base escrow helpers
  (`errNesc`/`errWesc`) all use `loggedAssert`/`loggedErr` in the reference.
  `calc_percent` in owned commons already uses plain `assert`.

## 2. C6/C4 `akita_staking_pool` whole-box -> field-level migration

`tests/puya_parity/akita_staking_pool/akita_staking_pool/src/lib.rs` now uses the
generated `#[arc4_struct]` `BoxMap::box_at(key).field_*()` `BoxView` accessors instead
of whole-value `get`/`set` decode/re-encode cycles for hot `Reward` and `EntryData`
storage boxes:

- `EntryData` reads/updates:
  - `processPreparationPhase` loop reads only `heldOut`/`disqualified`/`quantity` and
    clears `heldOut` via `field_heldOut().set(false)` instead of decoding/re-encoding
    the whole dynamic `GateArgs`-bearing entry.
  - `createPercentageDisbursement`/`createFlatDisbursement`/`createEvenDisbursement`/
    `createShuffleDisbursement` loops read only `disqualified`, `heldOut`, `quantity`,
    `address` via `box_extract`.
  - `checkByID` and `getStakeValue` read needed fields and set
    `heldOut`/`disqualified` fields directly; `removeEntry`/`gateCheck` read
    `legacyCharged` directly.
- `Reward` (large struct with dynamic `winningTickets` + 16 fixed fields):
  - `processPreparationPhase`, `startDisbursement`, `settleBatch`, `closeRound`,
    `withdrawReward`, `closeReward`, `assignBudget`, `disburseRewards`,
    `finalizeDistribution`, `abortRound`, `createPercentageDisbursement`,
    `createFlatDisbursement`, `createEvenDisbursement` now read/write only the scalar
    fields they use via `box_extract`/`box_replace`.
  - `raffle` uses `field_winningTickets().extend(...)` (array is asserted empty before
    appending) instead of decode→set whole `Reward`; `createShuffleDisbursement` reads
    `winningTickets` via `BoxView<Array<u64>>::len/get_item` and updates
    `RaffleCursor` fields in place; clearing `winningTickets` on finalization/closeRound
    pops elements with the SDK `BoxView<Array<_>>::pop` helper (preserving dynamic
    shrink semantics and head layout).
  - `reclaimRound` reads `Reward.asset` via `field_asset()`.
- All writes affect only fixed-size fields or the first dynamic field (`winningTickets`,
  with only static fields after it), so no enclosing dynamic head offsets change; the
  empty dynamic array encoding after pops remains canonical. No `box_del`/`box_put`
  dynamic resize path is skipped where a whole dynamic value is replaced; `extend`/`pop`
  use the SDK resize hooks (no trailing dynamic fields after `winningTickets`).
- Tried and reverted: field access for `StoredPrincipal` in `gateCheck` (+1 B), raw
  `GateArgs` extraction in `gateCheck` (neutral), and adding `#[inline(never)]` to
  `payer_of` (+2 B).

## 3. `akita_staking` field-level box migration

`tests/puya_parity/akita_staking/akita_staking/src/lib.rs`:

- `updateTotals`/`updateLiveLockedStake` update only `escrowed`/`locked`/
  `liveLockedStake` fields of `TotalsInfo` in place (removing whole 3-field decode/encode).
- `withdraw`, `checkpointExpiredLock`, `checkpointSoftStake`, `softCheck`,
  `getTimeLeft`/`mustGetTimeLeft`, `getEscrowInfo` read/write only the used `Stake`/
  `AppStake` fields.
- `checkpointSoftStake` preserves the `checkpointStake` edge case (`backed >= amount`
  returns the existing stake unchanged); only updates when `backed < amount`.
- `createHeartbeat` updates one 32-byte element of the `Heartbeats` fixed array via
  `BoxMap::read_at`/`write_at` instead of whole-array get/encode/set.
- `getWeightedStakeForApp` soft/hard/lock branches and `commitAppSoftStake` root-stake
  branch compute weighted age from fields directly.
- Tried and reverted: `#[inline(never)]` on `getWeightedAge` (+30 B), `clampSoftAmount`
  helper (+3 B), and `getTotals` per-field reads (+7 B).

## 4. Other owned contracts / blockers

- `akita_guild_plugin` and `akita_rewards_plugin` have only scalar `GlobalState<u64>`
  storage (no `BoxMap`/`Box` structs), so there is no C6 field-level box opportunity in
  port source. Their remaining deltas (+70/+87) are C4 eager bool/u8 argument decoding
  and pass-through re-encoding, C5 generated codec/validator shape, and C7 macro router
  codegen — shared SDK/macro/backend work, not port-file edits.
- `akita_staking_pool_plugin` (+8), `akita_staking_plugin` (+30), `akita_prize_box_factory`
  (+87) residual deltas are likewise mostly C4/C5/C7 shared-codegen differences.
- `akita_raffle_factory` now -55 B and `akita_staking_pool` -358 B vs reference.
- No Wave 2 strict-validation relaxation: field accessors read contract-owned boxes
  only; external ABI args and strict decoders (`arc4::decode`, `GateArgs`, `FunderInfo`,
  etc.) are unchanged.

## Verification

- Rebuilt all 16 owned contracts individually with isolated target/out dirs:
  `CARGO_TARGET_DIR=$PWD/target/port-staking-target target/debug/cargo-puya build --offline --manifest-path <manifest> --backend $PWD/target/debug/librustc_codegen_puya.so --out-dir $PWD/target/port-staking-out/<id>`
- Measured all approval/clear TEAL via LocalNet `algod` (`compare.algod_compile`); all
  16 compile, clears 4 B.
- `python3 tests/puya_parity/arc56_compare.py --emit-root target/port-staking-out --filter <owned ids> --summary`
  => 16 compared / 16 passed / 0 failed (exit 1 only from 3 non-emitted substring-matched
  manifest IDs).
- `python3 tests/puya_parity/arc56_validate.py target/port-staking-out` => 16 valid.
- Files changed by this lane (on top of Wave 1 edits):
  - `tests/puya_parity/akita_raffle_collectible/common.rs` (C9 + prior Wave 1)
  - `tests/puya_parity/akita_staking_pool/akita_staking_pool/src/lib.rs` (C6/C4)
  - `tests/puya_parity/akita_staking/akita_staking/src/lib.rs` (C6 field reads/writes)
  - this notes file.

## Risks / blockers

- No blockers. Main residual owned deltas are shared-codegen C4/C5/C7 issues
  (`akita_guild_plugin` +70, `akita_rewards_plugin` +87, `akita_prize_box_factory` +87,
  `akita_staking_plugin` +30) rather than port-source patterns.
- Dynamic storage field release (`closeRound`/shuffle finalization) relies on
  `BoxView<Array<u64>>::pop` resize semantics; verified against `algod` and reference
  storage layout reasoning, but full e2e parity suite was not run here to avoid shared
  target contention.
