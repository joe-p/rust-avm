# Wave 2 follow-up — account / dao / guild_core

## Scope
Same exclusive ownership: `tests/puya_parity/akita_arc58_account/**`,
`tests/puya_parity/akita_arc58_dao/**`,
`tests/puya_parity/akita_arc58_guild_core/**` only. No shared files edited.
Final report verified via `algod /v2/teal/compile` on LocalNet for all owned
contracts.

Note: during the final rebuild, concurrent shared macro/SDK/backend edits
(`puya-macros/src/contract.rs`, `puya-sdk/src/arrays.rs`, `pipeline.rs` etc.)
landed in the working tree; that is why untouched guards
`akita_arc58_dao_proposal_validator` (-59 B), `akita_arc58_dao_types` (-117 B),
and `akita_arc58_social_claim` (-28 B) also shrank in the final table below.

## Final algod sizes (approval + clear bytes)

| Contract | Wave2 baseline | Final | Delta | Ref delta (final) |
|---|---:|---:|---:|---:|
| `akita_abstracted_account` (target) | 8910 | 8910 | 0 | **-17** |
| `akita_arc58_dao` (target) | 12213 | 11955 | **-258** | **+1085** |
| `akita_arc58_dao_types` (target) | 1118 | 1001 | -117 (shared lane) | **+35** |
| `akita_arc58_guild` (target) | 13418 | 13005 | **-413** | **+43** |
| `akita_arc58_guild_factory` (target) | 2594 | 2594 | 0 | **+169** |
| `akita_abstracted_account_balance_reader` | 267 | 267 | 0 | -20 |
| `akita_abstracted_account_factory` | 3599 | 3599 | 0 | -23 |
| `akita_abstracted_account_mbr` | 375 | 375 | 0 | +59 |
| `akita_arc58_agent_probe_plugin` | 294 | 294 | 0 | -1 |
| `akita_arc58_agent_revoker` | 135 | 135 | 0 | +16 |
| `akita_arc58_dao_proposal_validator` | 4088 | 4029 | -59 (shared lane) | -48 |
| `akita_arc58_social_claim` | 2704 | 2676 | -28 (shared lane) | -25 |

No owned contract regressed.

## Changes

### `tests/puya_parity/akita_arc58_dao/common.rs`
- **C9 plain-assert alignment:** `calc_percent` (`errIpct`) and
  `percentage_of` (`errIpoa`) changed from `logged_assert!` to
  `puya_sdk::assert_msg!`, matching reference `utils/functions.ts`
  `assert(..., errInvalidPercentage/errInvalidPercentOfArgs)`. Audit of all
  owned `common.rs` / `src/lib.rs` found no other reference-plain-assert
  mismatches: account plain asserts (`validateAllowance`, `resolveCallerType`,
  `createInstantDisbursement`, etc.) were already plain; Guild registry/base
  helpers use `loggedAssert` in reference and are unchanged.

### `tests/puya_parity/akita_arc58_dao/akita_arc58_dao/src/lib.rs`
- **C4/C6 raw pass-through after strict validation:** `updateField` now
  validates each global-struct payload with the same
  `T::arc4_validate(value)` checks, then writes the already-canonical bytes
  directly via `intrinsics::app_global_put_bytes(state.key(), value)` instead
  of `set(arc4::decode::<T>(value))` (avoids decode→re-encode for all 24 struct/
  array branches).
- **C3/C5 duplicate decode elimination:** fused AddPlugin / AddNamedPlugin
  handling in `proposal_cost_bytes` so plugin settings selection and MBR
  handling decode/validate each action payload once instead of twice, and
  removed the now-unreachable branch from `getProposalSettings`.
- **C6 single-field box reads/writes:** `deleteProposal` tally voteCount check
  uses `field_voteCount`; `voteProposal` participation read uses
  `participation.exists` + `field_votes().get()` instead of whole-struct
  `maybe()` + `record.votes`.
- **C6 upgrade lease boxes:** `recordUpgradeLease` / `isUpgradeLease` scan raw
  box bytes via `StateBox::extract` (2-byte count + 40-byte entries) and write
  the filtered raw array bytes back, mirroring reference `box_extract`/
  `box_put` behavior.

### `tests/puya_parity/akita_arc58_guild_core/akita_arc58_guild/src/lib.rs`
- **C5/C4 duplicate strict validation elimination:**
  - In `validateAction`, branches for `GuildProposalExecution`,
    `GuildProposalSetSettings`, `GuildProposalConsensusActionSettings`, and
    `GuildProposalSetPluginSettings` now use `arc4::decode_unchecked` after the
    preceding `getProposalSettings(t, data)` has already strictly decoded the
    same payload (no validation weakened; duplicate validation removed).
  - In `executeProposal`, all per-action decodes use
    `arc4::decode_unchecked` because `validateEachAction(actions)` strictly
    validated every action before any state modification.
  - In `proposal_cost_bytes`, the `SetConsensusActionSettings` code extraction
    uses `decode_unchecked` after `getProposalSettings` already validated that
    payload.

## Rejected experiments (reverted, measured regressions)
- DAO cached `proposal.box_at(...)` handle across multi-field lifecycle methods
  (+22 B due to longer live ranges/frame pressure).
- DAO raw field extraction helpers for `ProposalAddPlugin`/`AddNamed`/`Execute`
  after `validate_bytes` (-2 B only; not worth added offset helper code, so
  reverted).
- Guild per-field proposal box accessors (+44 to +60 B; whole `get` is cheaper
  for multi-field reads on dynamic `GuildProposal`).
- Guild `strongerSettings` mutable-assignment branch form (+11 B vs select
  form).
- Guild `proposal_cost_bytes` SetConsensusActionSettings inlined fusion (+42 B
  due to duplicated settings/consensus code).

## Remaining blockers
- **`akita_arc58_dao` (+1085 B):** residual is mostly C1 stack/frame scheduling
  and router shape, C5 near-duplicate array-element validators
  (`dyn_body_validate_elem_*`) for distinct element layouts, and strict action
  payload validation that must be preserved (RC-009). Port-only box
  field/decode passes now show diminishing returns.
- **`akita_arc58_guild` (+43 B):** residual is almost entirely C7 router shape,
  C1 stack/frame ops (114 prologue slots), and select lowering; validation/
  duplicate-decode port wins already captured.
- **`akita_arc58_guild_factory` (+169 B):** unchanged; residual is router/C7
  macro shape and C10 checked-vs-unchecked global state pattern.
- **`akita_arc58_dao_types` (+35 B):** reduced by shared macro/SDK lane from
  +152 B; residual is still the macro `outline_codec = n == 6` path for
  `ProposalExecutePlugin` shape / generic static-array validation helpers.
