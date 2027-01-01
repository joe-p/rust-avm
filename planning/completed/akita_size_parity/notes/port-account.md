# Wave 1 port lane — account / dao / guild_core

## Scope
Owned groups: `akita_arc58_account/**`, `akita_arc58_dao/**`,
`akita_arc58_guild_core/**` only. No shared files, backend, SDK, macro, or
manifest edits.

Targets: `akita_abstracted_account`, `akita_arc58_dao`,
`akita_arc58_dao_types`, `akita_arc58_guild`, `akita_arc58_guild_factory`.
Guard contracts: the remaining contracts in the three groups.

## Measurement method
Built each contract with:
```
CARGO_TARGET_DIR=$PWD/target/port-account-target \
  target/debug/cargo-puya build --offline \
  --manifest-path tests/puya_parity/<group>/<contract>/Cargo.toml \
  --backend $PWD/target/debug/librustc_codegen_puya.so \
  --out-dir $PWD/target/port-account-out/<contract>
```
Sizes are `algod /v2/teal/compile` approval + clear bytes via
`tests/puya_parity/compare.py::algod_compile` against LocalNet at
`http://localhost:4001`. All final contracts compiled cleanly with algod.
The full `puya_parity` test was not run (shared `target/test-out` contention).

Note: another lane concurrently edited `crates/puya-sdk/src/arc4.rs` (bool
getbit decode), which is picked up by contract builds even without rebuilding
`target/debug/librustc_codegen_puya.so`. That explains a few 2–30 byte shifts
on contracts with no edits here (e.g. `akita_abstracted_account` baseline
9189 B measured before that SDK rebuild; the same untouched source rebuilt
against the updated SDK would be ~9159 B). Deltas below are against the
initial baseline recorded at lane start.

## Results (total approval + clear bytes)

| Contract | Baseline | Final | Delta | Ref | Ref delta (final) |
|---|---:|---:|---:|---:|---:|
| `akita_abstracted_account` (target) | 9189 | 8910 | **-279** | 8927 | **-17** |
| `akita_arc58_dao` (target) | 12891 | 12213 | **-678** | 10870 | **+1343** |
| `akita_arc58_dao_types` (target) | 1118 | 1118 | 0 | 966 | +152 |
| `akita_arc58_guild` (target) | 14025 | 13419 | **-606** | 12962 | **+457** |
| `akita_arc58_guild_factory` (target) | 2594 | 2594 | 0 | 2425 | +169 |
| `akita_abstracted_account_balance_reader` | 267 | 267 | 0 | 287 | -20 |
| `akita_abstracted_account_factory` | 3601 | 3599 | -2 (SDK lane) | 3622 | -23 |
| `akita_abstracted_account_mbr` | 375 | 375 | 0 | 316 | +59 |
| `akita_arc58_agent_probe_plugin` | 298 | 294 | -4 (SDK lane) | 295 | -1 |
| `akita_arc58_agent_revoker` | 135 | 135 | 0 | 119 | +16 |
| `akita_arc58_dao_proposal_validator` | 4088 | 4088 | 0 | 4077 | +11 |
| `akita_arc58_social_claim` | 2704 | 2704 | 0 | 2701 | +3 |

No guard contract regressed.

## Changes by file

### `tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs`
- `is_on_cooldown`: `#[inline(never)]` to match reference `isOnCooldown`
  subroutine (3 callers; -54 B).
- `method_check`: replaced whole `PluginInfo` `get`/`set` round trip with
  generated `PluginInfoBoxExt`/`BoxView<Array<MethodInfo>>` `get_item`/
  `set_item` on the methods array plus `field_useRounds()` read (-107 B).
- `verify_allowance`: replaced whole `AllowanceInfo` `set` with targeted
  `field_spent().set(...)` / `field_last().set(...)` writes on flat, window,
  and drip paths (-61 B).
- Replaced single-field whole-struct box reads with generated field accessors:
  escrow `locked`/`id`/`address`, plugin `admin`/`delegationType`/`escrow`/
  `coverFees`/`canReclaim`/`useRounds`/`useExecutionKey`/methods length,
  execution `lastValid`/`groups.len`, named-plugin key `plugin` (-27 B).

### `tests/puya_parity/akita_arc58_dao/akita_arc58_dao/src/lib.rs`
- `maxSettings`: `#[inline(never)]` (reference outlines it; removes 14 inlined
  five-field select diamonds; -281 B).
- Added `ProposalDetails` field accessors via generated `BoxExt`
  (`proposal_status`, `proposal_creator`, `proposal_voting_ts`,
  `proposal_created`, `proposal_fees_paid`, `set_proposal_status`,
  `proposal_actions` raw tail slice at offset 117) and used them in
  `validEditOrSubmit`, `editProposal`, `editProposalWithPayment`,
  `cancelProposal`, `deleteProposal`, `voteProposal`, `finalizeProposal`,
  `executeProposal`, and `createOrUpdateProposal` instead of full
  `ProposalDetails` get/set round trips; `submitProposal` now writes
  `votingTs`/`status` fields directly; `voteProposal` writes votes bytes
  directly at offset 37; `deleteProposalVotes` updates
  `field_voteCount()` in place (-~350 B).
- Internal `proposal_cost_bytes`, raw-bytes `votingRules`, and raw-bytes
  `tallyVote` avoid multi-slot struct returns/popn/cover in internal callers;
  public `proposalCost` wrapper keeps the ARC-4 struct signature/ABI. Preserves
  strict `arc4_validate`/length checks where they existed.
- Guarded against the full proposal-field refactor regression seen earlier in
  Guild by keeping accesses at call sites rather than helper outlines.

### `tests/puya_parity/akita_arc58_guild_core/akita_arc58_guild/src/lib.rs`
- `strongerSettings` and `isUpdateGuildAction`: `#[inline(never)]` matching
  reference subroutines (-137 B and -76 B respectively).
- Settings helpers now stay in raw ARC-4 bytes internally:
  `raw_settings_global`, `classSettings`, `strongerSettings`,
  `getProposalSettings`, `consensus_action_settings_bytes` (avoiding six-field
  scalar decode/re-encode; -234 B). Public `getConsensusActionSettings` keeps
  its struct return/ABI.
- `proposal_cost_bytes` internal raw bytes + `algoFee`/`tokenFee` on raw cost
  bytes avoid 9-field struct flattening in internal callers (-14 B); public
  `proposalCost` wrapper unchanged.
- Added private `RawAbiBytes` pass-through `Arc4Codec` and `get_ballot_raw`:
  internal `requireAttainable` validates the 73-byte `GuildConsensusBallot`
  with `arc4::validate_bytes` then extracts only offsets 9/49/57/65
  (`eligiblePower`, approvals, rejections, abstains); public `getBallot`
  validates + decodes as before (-144 B).
- Replaced `proposals.modify` whole-value closure updates with targeted
  `field_feesPaid`/`field_feeTokensPaid`/`field_votingTs`/`field_status`
  writes (-1 B after backend fusion).

## Notes / residual
- `akita_arc58_dao_types` (+152 B) is driven by the macro's
  `outline_codec = n == 6` rule: `ProposalExecutePlugin` has exactly 6 fields,
  so its codec stays outlined and prevents raw validate/pass-through
  elimination for `proposalExecutePluginShape`, plus repeated generic
  `static_array_validate` helpers. Needs macro/backend lane (C2/C5); no safe
  port-only change identified.
- `akita_arc58_guild_factory` (+169 B) residuals are mostly macro router shape
  (C7), unchecked `app_global_get` vs reference `app_global_get_ex; assert`
  (C10; changing to checked would add bytes), and `len`/branch differences.
  Attempted field/validate-only rewrites of `getAkitaAppList`/`getGuildCreateFee`
  were byte-neutral and reverted.
- Shared `target/debug/librustc_codegen_puya.so` was last built before the
  concurrent SDK/backend edits; rebuild backend in the integration lane before
  regenerating `BENCHMARKS.md`.
