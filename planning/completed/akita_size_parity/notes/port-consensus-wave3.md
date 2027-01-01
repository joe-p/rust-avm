# Wave 3 Port Lane — Consensus / Subscriptions / Gates (deep residual triage)

Owned groups: `akita_arc58_guild_consensus`, `akita_subscriptions`,
`akita_gates_a`, `akita_gates_b`. Port-source only; shared crates/macros frozen
for this pass.

## Measurement

Rebuilt all 24 owned contracts with isolated
`target/port-consensus3-target` / `target/port-consensus3-out`, using the
current `target/debug/cargo-puya` + `target/debug/librustc_codegen_puya.so`.
Sizes are exact algod `/v2/teal/compile` approval bytes (LocalNet). All target
approval/clear programs compile cleanly; ARC-56 semantic comparison passed 7/7
selected contracts and `arc56_validate.py` passed all 24 emitted artifacts.

## Per-contract sizes

| Contract | Wave-3 baseline | Final | Wave-3 change | Ref | Final delta vs ref |
|---|---:|---:|---:|---:|---:|
| `akita_fixed_signer_guild_consensus` | 5912 | 5777 | **-135** | 5523 | **+254** |
| `akita_locked_token_guild_consensus` | 3465 | 3426 | **-39** | 3282 | **+144** |
| `akita_subscription_guild_consensus` | 5107 | 5043 | **-64** | 4687 | **+356** |
| `akita_subscriptions` | 10415 | 10415 | 0 | 10818 | **-403** |
| `akita_merkle_address_gate` | 797 | 794 | **-3** | 696 | **+98** |
| `akita_merkle_asset_gate` | 880 | 877 | **-3** | 769 | **+108** |
| `akita_guild_consensus_factory` | 1488 | 1488 | 0 | 1399 | **+89** |

No owned contract regressed. Target contracts reduced by **-244 B** in Wave 3
and **-1873 B** cumulatively from the original pre-Wave-1 baseline (including
`akita_subscriptions` now -403 B below reference). Guard contracts unchanged by
this lane (current algod sizes: referrer 855, asset 758, gate 3013, governance
830, moderator 847, nfd 727, nfd_root 901, poll 624, social_activity 810,
social_follower_count 776, social_follower_index 787, social_impact 707,
social_moderator 757, staking_amount 991, staking_power 837, subscription 1638,
subscription_streak 1831).

## Changes in Wave 3

### Consensus contracts

`tests/puya_parity/akita_arc58_guild_consensus/common.rs` +
`akita_fixed_signer_guild_consensus/src/lib.rs`,
`akita_locked_token_guild_consensus/src/lib.rs`,
`akita_subscription_guild_consensus/src/lib.rs`:

1. **Duplicate strict action validation removed (-44/-31/-8 B)**: in
   `apply_consensus_action`, the payload was strictly decoded/validated once via
   `validate_consensus_action(data)`, then strictly decoded again in every
   apply branch (including full `Array<FixedSignerMember>` /
   `SubscriptionConsensusConfiguration` array validators). Apply now uses
   `arc4::decode_unchecked` after `validate_consensus_action` has already
   validated the same immutable `data`/`payload`; strict validation semantics
   and accepted set are unchanged (validated once before payment check).
2. **Raw 48-byte guild-settings loop (-33/-31/-33 B)**: `read_guild_settings`
   now returns the concatenated validated 9×48 raw bytes (`Bytes`) instead of
   an ARC-4 `Array<GuildProposalSettings>` with `0x0009` header;
   `validate_guild_settings` iterates fixed offsets and calls
   `arc4_decode_unchecked` before `validate_settings`. Per-setting
   `GuildProposalSettings::arc4_validate` (strict len==48 for every entry) is
   retained in `read_guild_setting_raw` (RC-009 preserved). Loop no longer
   computes array length header / `extract3` index header.
3. **`weight_mode` raw global read (-58 B fixed signer)**: replaced
   `GlobalState<arc4::UInt8>::value()` reads (which expand via SDK
   `StateValue::global_get_ex` to a default-zero `bzero`/`select` + assert on
   every read) with a small `weight_mode_value()` helper using
   `app_global_get_ex_bytes` + explicit `assert(exists)` +
   `arc4::UInt8::from_bytes_unchecked`. Same existence assert and stored bytes,
   removes default/select overhead across ~9 reads.
4. Audited remaining helper boundaries/read-modify-write patterns:
   - Box/global access counts already align with reference (fixed: 15 get/9 put/
     3 replace vs ref 17/8/5; locked 7/5/5? vs ref 7/5; subscription 13 get/10
     put/2 replace vs ref 14/10/2).
   - Fixed-signer field-accessor migration was retried and again measured +2 B,
     so it remains omitted.
   - Reference consensus TS uses only `loggedAssert`/`loggedErr` (no plain
     `assert` sites); no assertion-style divergence to fix.

### Merkle gates (-3 B each)

`tests/puya_parity/akita_gates_a/akita_merkle_{asset,address}_gate/src/lib.rs`:

- **Register validate-once + raw store**: replaced
  `arc4::decode::<Merkle*GateRegistryInfo>(args)` + `BoxMap::set` with explicit
  canonical validation of `(address,string)` (`len >= 34`, head tail pointer at
  32 == 34, string length header + 2 == tail length) followed by the same
  dynamic box write (`box_del` + `box_put` of raw validated `args`). Validation
  accepted set/trap order matches the generated struct validator
  (`assert len >= 34` then `extract_u16(32) == 34` then string header check);
  removes struct decode/extract/substring shuffle overhead.
- `getEntry` already raw `box_get` from Wave 2. Manual `CheckParams`/`Proof`
  validation in `check` measured +3 B on asset (and 0 B on address) and was
  reverted; `register`/`getEntry` are now validate-once/raw where possible.

## Residual blockers / notes

- **Macro/router/C7**: macro-generated router accounts for ~245–418 B attributed
  on consensus and ~188–196 B on merkle gates (OnCompletion/ApplicationID/trait
  dispatch split, repeated `ApplicationArgs[0]`, selector pools, extra return
  blocks). Merkle `getRegistrationShape`/`getCheckShape` also inherit
  macro-generated `len >= head` checks (redundant with `extract_uint16` traps)
  and extra validation instructions vs reference. These require macro/backend
  changes, not port source.
- **C1 stack/frame**: consensus still carries 40–48 prologue slots and
  `dig`/`bury`/`frame_dig` stack deltas (+125/+156/+166 stack ops; `bz`
  +28/+29/+45 vs ref) driven by backend slot allocation/destructuring and
  shared fail branches; port-source changes cannot eliminate this.
- **Strict validation residual**: consensus strict decoders for external action
  arrays (`dyn_body_validate_elem`/`static_array_validate`) and merkle strict
  `CheckParams`/`Proof` validation remain intentionally per RC-009/B2; reference
  is lazy in these places. Removing them would weaken malformed-input rejection
  and was not done.
- **Merkle bool return decode/re-encode**: both port and reference decode the
  Meta.verify bool via `getbit` and re-encode with `setbit`; no port-only delta
  remains.
