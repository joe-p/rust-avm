# Wave 1 Port Lane — Consensus / Subscriptions / Gates

Scope: `akita_arc58_guild_consensus`, `akita_subscriptions`, `akita_gates_a`,
`akita_gates_b` (whole group ownership for this lane).

## Method

- Built every owned contract individually with
  `CARGO_TARGET_DIR=$PWD/target/port-consensus-target target/debug/cargo-puya build --offline ... --out-dir target/port-consensus-out/<id>`.
- Sizes below are exact approval-program bytes from `algod /v2/teal/compile`
  (`compare.py::algod_compile`, LocalNet `http://localhost:4001`); reference
  bytes also compiled with algod from the manifest paths.
- All 24 owned clear-state programs compiled cleanly (4 B each), and ARC-56
  semantic comparison + validation passed for all emitted artifacts
  (`arc56_compare.py`: 7/7 selected changed/target contracts passed; full
  emitted set 24 artifacts valid via `arc56_validate.py`).

## Per-contract algod approval bytes (before -> after)

| Contract | Before | After | Change | Ref | Delta before | Delta after |
|---|---:|---:|---:|---:|---:|---:|
| `akita_fixed_signer_guild_consensus` | 6259 | 5988 | **-271** | 5523 | +736 | +465 |
| `akita_locked_token_guild_consensus` | 3796 | 3488 | **-308** | 3282 | +514 | +206 |
| `akita_subscription_guild_consensus` | 5432 | 5163 | **-269** | 4687 | +745 | +476 |
| `akita_subscriptions` | 11772 | 11526 | **-246** | 10818 | +954 | +708 |
| `akita_merkle_address_gate` | 820 | 806 | **-14** | 696 | +124 | +110 |
| `akita_merkle_asset_gate` | 903 | 889 | **-14** | 769 | +134 | +120 |
| `akita_guild_consensus_factory` | 1495 | 1495 | 0 | 1399 | +96 | +96 |
| `akita_akita_referrer_gate` | 862 | 862 | 0 | 803 | +59 | +59 |
| `akita_asset_gate` | 765 | 765 | 0 | 712 | +53 | +53 |
| `akita_gate` | 3050 | 3046 | -4* | 3320 | -270 | -274 |
| `akita_governance_participation_gate` | 845 | 845 | 0 | 791 | +54 | +54 |
| `akita_moderator_activity_gate` | 862 | 862 | 0 | 801 | +61 | +61 |
| `akita_nfd_gate` | 734 | 734 | 0 | 702 | +32 | +32 |
| `akita_nfd_root_gate` | 908 | 908 | 0 | 936 | -28 | -28 |
| `akita_poll_gate` | 632 | 630 | -2* | 572 | +60 | +58 |
| `akita_social_activity_gate` | 817 | 817 | 0 | 756 | +61 | +61 |
| `akita_social_follower_count_gate` | 782 | 782 | 0 | 736 | +46 | +46 |
| `akita_social_follower_index_gate` | 794 | 794 | 0 | 739 | +55 | +55 |
| `akita_social_impact_gate` | 713 | 713 | 0 | 670 | +43 | +43 |
| `akita_social_moderator_gate` | 763 | 763 | 0 | 718 | +45 | +45 |
| `akita_staking_amount_gate` | 998 | 998 | 0 | 982 | +16 | +16 |
| `akita_staking_power_gate` | 844 | 844 | 0 | 862 | -18 | -18 |
| `akita_subscription_gate` | 1656 | 1653 | -3* | 1599 | +57 | +54 |
| `akita_subscription_streak_gate` | 1848 | 1845 | -3* | 1840 | +8 | +5 |

Target contracts total reduction: **-1122 B** (consensus contracts -848 B,
subscriptions -246 B, merkle gates -28 B). No owned contract regressed.

`*` The small reductions on untouched `akita_gate`, `akita_poll_gate`,
`akita_subscription_gate`, and `akita_subscription_streak_gate` are from
concurrent Wave 1 SDK/backend edits by other lanes (shared
`crates/puya-sdk/src/arc4.rs` / backend rebuild affecting all contract builds),
not from this lane's source edits. They are recorded here because the shared
`target/debug/librustc_codegen_puya.so` and `puya-sdk` sources moved during the
session; all target-contract savings above are dominated by the port-source
changes below (e.g. consensus `read_guild_settings` / inline audit and the
subscriptions getter refactors account for hundreds of bytes each).

## Changes (files owned/edited)

1. `tests/puya_parity/akita_arc58_guild_consensus/common.rs`
   - **C5/6-field settings codec loop**: replaced `read_guild_setting`
     (`GuildProposalSettings::arc4_decode` -> `Array::push` re-encode each of 9
     settings) with `read_guild_setting_raw` (reads global state, keeps raw
     `Bytes`, still strict via `GuildProposalSettings::arc4_validate`, preserving
     RC-009 length==48 checks) and `read_guild_settings` builds the ARC-4 array
     bytes directly (`0x0009` header + 9 raw concats) wrapped with
     `Array::from_bytes_unchecked`. Removes per-item decode/encode and
     `array_push_fixed` calls while keeping strict validation of every setting.
   - **C2 inline audit**: removed `#[inline(always)]` from `payment_matches`,
     `product_at_least`, `consensus_action_code`, and
     `consensus_action_payload`; Puya outlines these helpers (matching reference
     `productAtLeast` / `consensusActionCode` / `consensusActionPayload` and
     reducing duplicated code at call sites). Kept tiny selector/codec wrappers
     inline.
   - **C4 pass-through string**: changed `SubscriptionOffering.title` from
     native `String` to `arc4::String` (same ARC-56 `"string"` type) so decoded
     offering titles forwarded into inner `newService` app args keep their ARC-4
     encoding rather than strip/re-encode.

2. `tests/puya_parity/akita_subscriptions/common.rs` and
   `tests/puya_parity/akita_subscriptions/akita_subscriptions/src/lib.rs`
   - **C3 12-return getter refactor**: replaced `get_akita_app_list` (12-value
     multi-return subroutine, 9 calls with `cover`/`popn`) with field-specific
     helpers `akita_app_list_rewards/gate/wallet` over a single outlined field
     helper (`offset` parameter); kept the existing `len == 96` assertion.
     Updated all callsites (`principal_of`, `quote_referrer_of`,
     `owns_at_rest_of`, `at_rest_principal_of`, `legacy_wallet_of`,
     `gate_check`, `gate_check_ctx`, `cost_instant_disbursement`,
     `create_instant_disbursement`). Also refactored `get_plugin_app_list` and
     `get_subscription_fees` into single-field helpers (`plugin_app_list_update`,
     `plugin_app_list_revenue_manager`, `subscription_service_creation_fee`,
     `subscription_payment_percentage`, `subscription_trigger_percentage`) and
     updated `getAmounts`, `newServiceImpl`, `serviceCost`. Kept existing
     global-state length assertions (`24`/`96`).
   - **C4 pass-through strings**: changed `Service.title/description` and
     `SubscriptionInfoWithDetails.title/description` to `arc4::String` (same
     ARC-56 `"string"` schema and identical box/return encoding), avoiding
     native strip/re-encode on storage reads, ABI returns, and
     `getSubscriptionWithDetails`; updated `newServiceImpl`,
     `setServiceDescription`, `updateServiceTitle`, and
     `getSubscriptionWithDetails` to convert at native-string boundaries only.

3. `tests/puya_parity/akita_gates_a/common.rs`
   - **C4/merkle pass-through string**: changed
     `MerkleAddressGateRegistryInfo.name` and
     `MerkleAssetGateRegistryInfo.name` to `arc4::String`, removing the
     decode-to-native/re-encode round trip for `getRegistrationShape`,
     `register`, `check`, and `getEntry`. Strict decode/validation is unchanged
     (router/`arc4::decode` still validate the ABI tuple and string length).
   - Tried explicit `box_at().extract()` field reads for merkle `check`
     (replacing whole-box `get`); measured +2 B on `akita_merkle_asset_gate`
     and reverted (kept `registry.get` path).

No changes were made to `akita_gates_b` (guards unchanged), `crates/**`,
`BENCHMARKS.md`, `tests/puya_parity/manifest.tsv`, or `puya/**`.

## Risks / residual / codegen notes for other lanes

- **Strictness preserved**: all fixed-struct length checks from RC-009 remain
  (consensus settings still `arc4_validate` every 48-byte value; subscriptions
  and merkle types keep existing ABI decode validation). The `arc4::String`
  switch changes only Rust representation (native vs already-prefixed bytes);
  ARC-4 layout/validation and ARC-56 schemas are unchanged (verified by
  `arc56_compare.py` and `arc56_validate.py`).
- **Residual C5/C1**: consensus `validate_guild_settings` still extracts the six
  fields at the loop callsite and passes six scalar args into the outlined
  `validate_settings_7` validator, whereas reference passes the raw 48-byte
  slice into `validateSettings` and extracts inside. Changing that requires
  either changing the ABI method's parameter representation or backend struct
  calling-convention/lazy-decode handling (SDK/macro/backend lanes, not this
  lane). Remaining deltas (`fixed_signer` +465, `subscription` +476) are largely
  router/dispatch (C7), frame/stack shape (C1), and this struct-call
  representation.
- **Residual subscriptions delta +708**: after the getter/string fixes, most of
  the remaining gap is macro router/trait dispatch (C7), multi-return Principal
  struct call shuffling in `triggerCtx`/`subscribeImpl`, error literal pooling
  (C9), and box/storage path shape. `principal_of` returning six values vs
  reference packing a `Principal` byte blob is also a candidate for a later
  1B/2C pass if measured separately.
- **Residual merkle gates +110/+120**: dominated by macro router shape
  (OnCompletion/ApplicationID/trait dispatch and `dupn` slot prologue), strict
  full-struct validation of `CheckParams`/`Proof` in `check`/`register`, and
  SDK bool codec (`getbyte != 0`/`setbit` vs reference `getbit`, plus return
  re-encode) — macro/SDK/backend lanes. Port source alone has little left
  without weakening strict validation.
- **Concurrent drift**: other Wave 1 lanes were editing `crates/puya-sdk/src/arc4.rs`
  and the backend dylib during measurement; the shared backend/SDK changes
  account for the tiny improvements on untouched gates. Final integration
  should re-measure all 24 contracts from a single frozen backend build.
