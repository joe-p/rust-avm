# Wave 2 Port Lane — Consensus / Subscriptions / Gates (follow-up)

Owned groups: `akita_arc58_guild_consensus`, `akita_subscriptions`,
`akita_gates_a`, `akita_gates_b` (port-source only; no shared files/crates edits).

## Measurement

Built every owned contract with isolated dirs
`target/port-consensus2-target` / `target/port-consensus2-out` using
`target/debug/cargo-puya` + `target/debug/librustc_codegen_puya.so`, and measured
approval bytes via `algod /v2/teal/compile` (LocalNet 4001). All 7 target
approval/clear programs compile cleanly; ARC-56 semantic comparison passed 7/7
selected contracts and `arc56_validate.py` passed all 24 emitted artifacts.

## Per-contract sizes

Wave-2 before = fresh baseline measured at start of this follow-up; cumulative
before also includes Wave-1 edits.

| Contract | Wave1/W2 baseline | Final | Wave2 change | Ref | Final delta vs ref |
|---|---:|---:|---:|---:|---:|
| `akita_fixed_signer_guild_consensus` | 5987 | 5972 | -15* | 5523 | +449 |
| `akita_locked_token_guild_consensus` | 3487 | 3472 | -15* | 3282 | +190 |
| `akita_subscription_guild_consensus` | 5162 | 5147 | -15* | 4687 | +460 |
| `akita_subscriptions` | 11526 | 10514 | **-1012** | 10818 | **-304** |
| `akita_merkle_address_gate` | 806 | 804 | **-2** | 696 | +108 |
| `akita_merkle_asset_gate` | 889 | 887 | **-2** | 769 | +118 |
| `akita_guild_consensus_factory` | 1495 | 1495 | 0 | 1399 | +96 |

Guard contracts: unchanged by this lane's edits; current sizes remain
`akita_akita_referrer_gate` 862, `akita_asset_gate` 765, `akita_gate` 3046,
`akita_governance_participation_gate` 845, `akita_moderator_activity_gate` 862,
`akita_nfd_gate` 734, `akita_nfd_root_gate` 908, `akita_poll_gate` 630,
`akita_social_activity_gate` 817, `akita_social_follower_count_gate` 782,
`akita_social_follower_index_gate` 794, `akita_social_impact_gate` 713,
`akita_social_moderator_gate` 763, `akita_staking_amount_gate` 998,
`akita_staking_power_gate` 844, `akita_subscription_gate` 1653,
`akita_subscription_streak_gate` 1845. No owned contract regressed.

`*` Small consensus reductions during Wave 2 are from concurrent shared
SDK/backend work by other lanes (`crates/puya-sdk/src/arc4.rs`, backend dylib),
not from port-source changes in this wave (the fixed-signer port edit below was
reverted as a regression).

Cumulative Wave 1+2 reductions from the original pre-Wave-1 baseline:
`akita_subscriptions` 11772 -> 10514 (-1258, now 304 B **smaller** than
reference), consensus contracts -287/-324/-285, merkle gates -16/-16.

## Changes in Wave 2

### `akita_subscriptions` (-1012 B)

`tests/puya_parity/akita_subscriptions/akita_subscriptions/src/lib.rs`:
- **C6 field-level box reads/writes** using generated `field_*` `BoxView`
  accessors instead of whole-box decode/encode (`box_get`/`box_put`) for
  single-field/partial updates:
  - `Service.status` get/set in `activateService`, `pauseService`,
    `unpauseService`, `shutdownService`, `setFeaturedService`, `isShutdown`,
    `canTrigger`, and `createSubscription`.
  - `Service.gateID` / `passes` / `asset` / `amount` / `interval` /
    `payoutAddress` reads in `checkSubscribe`, `triggerGateID`, `triggerImpl`,
    `subscriptionMbr`, `createSubscription`, `unsubscribe`, `checkSubscribe`.
  - `SubscriptionInfo` field updates in `deposit`, `depositAsa`, `withdraw`
    (`field_asset`, `field_escrowed` read + `box_replace`), `incrementStreakOnPayment`
    (`field_streak` `box_replace`), `triggerImpl` tail
    (`field_escrowed`/`field_lastPayment`), `streakCheck`
    (`field_startDate`/`field_interval`/`field_lastPayment`/`field_streak`),
    `setPasses` (`field_serviceID`/`field_recipient`).
  - `updateServiceHighlight` writes `field_highlightMessage` and
    `field_highlightColor` via two `box_replace` ops (reference shape).
- Kept whole-box reads where multiple fields are consumed together
  (`triggerImpl` ballot/sub header, `canTrigger`, `unsubscribe`,
  `getSubscriptionWithDetails` incl. dynamic strings, `getSubscription`),
  matching reference's `box_get` pattern and avoiding duplicate extracts.
- **C4 pass-through strings** from Wave 1 retained (`Service` and
  `SubscriptionInfoWithDetails` title/description as `arc4::String`, same
  ARC-56/box encoding, no strip/re-encode).
- No plain-vs-logged assert mismatch left: `calc_percent`/`divw` already use
  plain `assert`; `errNesc`/`errWesc` are logged in reference subscriptions via
  `base.ts`; `create_instant_disbursement`'s reference `functions.ts` plain
  assert is dead in this contract and changing it to `assert_msg!` measured +6 B,
  so it was reverted.

### Consensus contracts

- No Wave-2 port-source change kept. After Wave-1 raw-settings refactor,
  box op counts already closely match reference (fixed signer: 16 get / 9 put /
  3 replace vs ref 17/8/5; locked token: 7/5/2 vs 7/5/2; subscription
  consensus: 14 get / 10 put / 2 replace vs ref 14/10/2). Tried migrating fixed
  signer single-field member reads/writes (`validate_member_removal`,
  `validate_member_weight`, `member_power`, `remove_member`,
  `set_member_weight`) to `members.box_at(...).field_*()`; measured +2 B
  regression and reverted.
- Plain-assert audit: reference consensus TS uses `loggedAssert`/`loggedErr`
  everywhere (no plain `assert(` sites in consensus/base/factory files); our
  logged assertions match.

### Merkle gates (-2 B each)

`tests/puya_parity/akita_gates_a/akita_merkle_{asset,address}_gate/src/lib.rs`:
- **`getEntry` validate/raw forward**: replaced
  `arc4::encode(self.registry.get(registryID))` (whole box read + dynamic
  struct re-encode path, with extra `box_len`/`pop`) with direct raw
  `intrinsics::box_get(self.registry.box_key(registryID))` + existence assert.
  Box values are written canonically after strict `register` validation, so
  output bytes are identical; emitted TEAL now matches reference `getEntry`
  shape.
- `register` already does strict `arc4::decode` validation once and forwards
  raw validated bytes to `box_put` (no re-encode after `arc4::String` field
  change); `check` already validates `CheckParams`/`Proof` strictly and forwards
  raw proof bytes to `Meta.verify` (strictness divergence vs reference retained
  per RC-009/B2). No further port-source round-trip to remove.

## Residual blockers / notes

- **Concurrent drift**: shared `crates/puya-sdk/src/arc4.rs` and backend dylib
  edits by other Wave lanes changed a few bytes on untouched contracts during
  measurement (e.g. consensus -15 each, gates earlier -2..-4); re-measure after
  all Wave-2 branches merge.
- **Subscriptions** is now 304 B smaller than reference; residual gain potential
  is mostly `getSubscriptionWithDetails` service dynamic-string extraction
  (tried manual pointer extraction: +39 B regression, reverted), `Principal` /
  multi-return stack shape, and macro router (C7).
- **Consensus residuals** (+449 fixed signer, +190 locked token, +460
  subscription consensus, +96 factory) remain C1 stack/frame shape, C7 macro
  router/trait dispatch, C9 shared-fail literal/branch layout, and the
  backend struct calling convention (`validate_settings` fields vs reference raw
  48-byte slice). Box/global port patterns are already aligned; further wins need
  macro/backend/SDK lanes.
- **Merkle gates** (+108/+118) are dominated by C7 macro router shape
  (`OnCompletion`/`ApplicationID`/trait dispatch + `dupn` prologue), intentional
  strict full-struct validation of `CheckParams`/`Proof` in `check`/`register`,
  and SDK bool return decode/encode (`getbit` vs `getbyte !=0`/`setbit`).
  Port-source round trips are now canonical/raw-pass-through.
