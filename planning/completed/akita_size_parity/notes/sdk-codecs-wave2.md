# Wave 2 SDK lane (2B/2C helpers) — array validators and generic codecs

## Scope

Edited files (within owned scope):

- `crates/puya-sdk/src/arrays.rs`
- `crates/puya-sdk/src/arc4.rs`
- this report: `planning/todo/akita_size_parity/notes/sdk-codecs-wave2.md`

No changes to `storage.rs`, macros, backend, port files, or `puya/**`.

## Final changes

### 1. `dyn_body_validate_elem` loop / branch reduction (`arrays.rs`)

- Kept `#[inline(never)]` on `dyn_body_validate_elem` (removing it regressed
  `akita_subscription_guild_consensus` +353 B and `akita_staking_pool` +112 B
  because Puya auto-inlined the validation loop at every call site).
- Rewrote the loop to iterate with `head_off` (advancing by 2) and
  `remaining` (decrementing) instead of `i * 2` / `i + 1`, eliminating the
  per-iteration multiply by 2 and the inner conditional branch.
- Replaced the `next_idx < count` branch for the last element's end offset
  with the same branchless `select_u64(total_len, extract_u16(next_off),
  remaining > 1)` pattern already used by `dyn_body_get`. Valid dynamic ARC-4
  elements encode to at least 2 bytes, so the next head slot is in bounds for
  valid payloads; malformed short payloads still trap (assert or out-of-bounds
  `extract_uint16`), so strict validation is not weakened.

### 2. Shared byte-sequence dynamic element validator (`arc4.rs` + `arrays.rs`)

- Added default `Arc4Codec::IS_ARC4_BYTE_SEQ: bool = false`, documenting that
  strict validation is exactly the 2-byte length-prefixed byte sequence check
  (`extract_u16(0) + 2 == len`).
- Set it to `true` for `Bytes`, `NativeString`, `arc4::String`, `DynamicBytes`,
  `Array<T>` / `ImmutableArray<T>` when `!T::IS_BOOL && !T::IS_DYNAMIC &&
  T::FIXED_LEN == 1`, and `AvmVec<T>` when `T::ENCODED_LEN == 1`. All other
  types keep the default `false` (safe opt-in).
- Added non-generic `#[inline(never)] fn dyn_body_validate_byte_seq` with the
  same strict head/tail checks plus the byte-length check per element, and
  `#[inline(always)] fn dyn_body_validate_typed<T>` that selects it at compile
  time. This removes duplicate monomorphized validator subroutines when a
  contract validates e.g. `Array<Bytes>` and `Array<String>` (the duplicate pair
  in `akita_poll_plugin_contract`).

### 3. Rejected experiments (measured, not kept)

- Removing `#[inline(never)]` from `dyn_body_validate_elem`: +353 B on
  `akita_subscription_guild_consensus`, +112 B on `akita_staking_pool`, small
  regressions elsewhere.
- `#[inline(always)]` on `static_array_validate` (or making it generic over
  `T` with inline): +52 B `akita_arc58_dao_types`, +41 B fixed-signer
  consensus (duplicated validation at 8–10 call sites despite constant folding).
- Removing `#[inline(never)]` from `dyn_array_get`: wins on single-call sites
  (`akita_arc58_nfd_plugin` -35 B, `akita_subscriptions` -19 B) but Puya then
  auto-inlined it in multi-call contracts, regressing `akita_gate` +157 B,
  `akita_arc58_guild` +133 B, `akita_abstracted_account_factory` +59 B,
  `akita_poll` +59 B, `akita_poll_factory` +54 B, `akita_revenue_manager_plugin`
  +19 B. Reverted to `#[inline(never)]`.
- `bool_packed_len` `div_ceil(8)` -> `(count + 7) / 8`: 0 B delta on the
  measured sample (no contract in sample exercised `bool_packed_len` at codegen
  time in a way that changed output), so left unchanged.
- `dyn_array_validate_elem` removing `#[inline(always)]`: small regressions
  (+1..+6 B) across several contracts; kept `#[inline(always)]`.

## Measurement method

To avoid concurrent macro/backend/port edits shifting numbers mid-experiment,
I froze the SDK baseline working tree at Wave 2 start into a temporary snapshot
(including contract sources at that moment and a fixed copy of the current
`librustc_codegen_puya.so`, sha256
`1f904151e21dac93bc9491184744f7fe2c3deb878443aa6bd0c98e629b48d500`). Both
baseline and final runs used the same snapshot, backend, offline target dir,
and LocalNet `algod /v2/teal/compile` (via `tests/puya_parity/compare.py`
`algod_compile`). The real working tree's `target/debug/librustc_codegen_puya.so`
was verified byte-identical to that snapshot at the end.

### Task-listed target contracts (approval bytes, clean A/B)

| Contract | Before | After | Delta |
|---|---:|---:|---:|
| `akita_arc58_dao_types` | 997 | 997 | 0 |
| `akita_fixed_signer_guild_consensus` | 5972 | 5966 | -6 |
| `akita_locked_token_guild_consensus` | 3472 | 3472 | 0 |
| `akita_subscription_guild_consensus` | 5147 | 5144 | -3 |
| `akita_poll_plugin_contract` | 1192 | 1081 | -111 |
| `akita_arc58_nfd_plugin` | 4333 | 4321 | -12 |
| `akita_update_akita_dao_plugin` | 2932 | 2922 | -10 |
| `akita_staking_pool_plugin` | 2709 | 2697 | -12 |
| `akita_merkle_address_gate` | 806 | 806 | 0 |
| `akita_merkle_asset_gate` | 889 | 889 | 0 |
| `akita_staking_pool` | 14038 | 14028 | -10 |
| `akita_subscriptions` | 10514 | 10508 | -6 |

`akita_poll_plugin_contract` accounts for -111 B: the duplicate
`dyn_body_validate_elem_{16,26}` subroutines (Bytes/String element arrays)
collapse into one `dyn_body_validate_byte_seq`, plus the loop rewrite.

### Full Akita manifest sweep (95 contracts)

Built and `algod`-checked all 95 `category == akita` entries in
`tests/puya_parity/manifest.tsv` from the frozen snapshot:

- **33 contracts reduced** (3–18 B each except poll -111 B)
- **62 unchanged**
- **0 regressions**
- **Aggregate delta: -337 B**

Additional wins outside the task list include:
`akita_guild_plugin` -18, `akita_arc58_dao` -15,
`akita_arc58_dao_proposal_validator` -15, `akita_poll_factory` -10,
`akita_meta_plugin` -7, `akita_abstracted_account` -6,
`akita_auction_plugin` -6, `akita_marketplace_plugin` -6,
`akita_raffle_plugin` -6, `akita_sunset_contract` -6.

### Real-tree final verification

Also built the 12 task-listed contracts in the live working tree with
`CARGO_TARGET_DIR=$PWD/target/sdk-codecs-target`, `target/debug/cargo-puya`,
and `target/debug/librustc_codegen_puya.so` into
`target/sdk-codecs-out/w2_final_<id>`; all 12 compiled through `algod`
successfully (live-tree sizes differ slightly from snapshot only because of
concurrent port/macro edits, e.g. poll now 1061 B).

## Tests / checks

- `CARGO_TARGET_DIR=$PWD/target/sdk-codecs-target cargo +nightly-2026-12-27 test --offline -p puya-sdk`
  — pass (2 unit tests, including new `arc4::tests::byte_seq_validation_classification`;
  3 ignored doctests).
- `CARGO_TARGET_DIR=$PWD/target/sdk-codecs-target cargo +nightly-2026-12-27 clippy --offline -p puya-sdk --all-targets -- -D warnings`
  — pass.
- LocalNet `algod` compile success for all 95 snapshot contracts and all 12
  live-tree builds.
- `puya-sdk` remains dependency-free (`core`/`std` only).

## Risks

- `IS_ARC4_BYTE_SEQ` must remain an accurate classification for any future
  `Arc4Codec` impl that opts in; default `false` is conservative and existing
  structs/tuples/fixed arrays are unaffected.
- Branchless `select` in dynamic validators intentionally reads the next head
  entry eagerly (same assumption as existing `dyn_body_get`). Strict malformed
  payloads still trap, but a malformed short header may trap on
  `extract_uint16` rather than the explicit `assert`; accepted/rejected sets
  are unchanged for valid and invalid canonical inputs.
- No blockers.
