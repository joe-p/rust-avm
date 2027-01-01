# Wave 3 port follow-up — account / dao / guild_core

## Scope
Owned groups only (`akita_arc58_account`, `akita_arc58_dao`, `akita_arc58_guild_core`).
No shared crates/macros/backend/manifest/BENCHMARKS/snapshots edited.

Note: during the final rebuild the main `target/debug/librustc_codegen_puya.so`
(14:52 local) was stale relative to concurrent frozen shared source edits
(`puya-macros/src/contract.rs`, `puya-sdk/src/intrinsics.rs`,
`rustc_codegen_puya/src/puya_backend/{lower,intrinsics}.rs` at ~14:56-57 local),
causing `unknown AVM intrinsic __puya_contract_traits_have_non_default_oc`.
I built an isolated backend binary from the current frozen shared source in
`target/port-account-wave3-target` (no shared files touched) and measured all
owned contracts with that backend + current macros/SDK. Final integration should
rebuild the main `target/debug` backend from the same shared source.

## Results (approval + clear bytes, algod compile)

| Contract | Wave3 baseline* | Final | Delta | Ref delta (final) |
|---|---:|---:|---:|---:|
| `akita_abstracted_account` | 8841 | 8836 | -5 (shared) | -91 |
| `akita_abstracted_account_balance_reader` | 262 | 261 | -1 (shared) | -26 |
| `akita_abstracted_account_factory` | 3594 | 3586 | -8 (shared) | -36 |
| `akita_abstracted_account_mbr` | 370 | 369 | -1 (shared) | +53 |
| `akita_arc58_agent_probe_plugin` | 286 | 285 | -1 (shared) | -10 |
| `akita_arc58_agent_revoker` | 130 | 129 | -1 (shared) | +10 |
| `akita_arc58_dao` (target) | 11754 | 11101 | **-653** | **+231** |
| `akita_arc58_dao_proposal_validator` | 3846 | 3845 | -1 (shared) | -232 |
| `akita_arc58_dao_types` (target) | 993 | 992 | -1 (shared) | **+26** |
| `akita_arc58_social_claim` | 2679 | 2673 | -6 (shared) | -28 |
| `akita_arc58_guild` | 12863 | 12856 | -7 (shared) | -106 |
| `akita_arc58_guild_factory` (target) | 2594 | 2448 | **-146** | **+23** |

\* Wave3 baseline equals refreshed `BENCHMARKS.md` deltas (`dao +884`,
`guild_factory +169`, `dao_types +27`, `guild -99`, `abstracted -86`) measured
before the concurrent shared macro/SDK/backend edits landed.

Touched-target improvements:
- `akita_arc58_dao`: **+884 -> +231** (-653 B)
- `akita_arc58_guild_factory`: **+169 -> +23** (-146 B)

ARC-56 checks:
- `arc56_compare.py` on owned filtered set: 10 compared / 10 passed / 0 failed.
- `arc56_validate.py` on DAO / GuildFactory / DAOTypes artifacts: 3 valid.
- GuildFactory method set + storage keys verified equal to reference ARC-56.

## Changes

### `tests/puya_parity/akita_arc58_dao/akita_arc58_dao/src/lib.rs`
- **Raw settings bytes internally (largest win):** added checked
  `raw_settings_global` (`app_global_get_ex_bytes` + `assert`, preserving prior
  `GlobalState::value()` missing-key trap semantics) and converted
  `maxSettings`, `updateFieldSettings`, `getProposalSettings`, and
  `proposal_cost_bytes` to operate on raw 40-byte `ProposalSettings` bytes
  (`extract_u64` / `concat`), matching reference layout. `maxSettings` goes from
  proto `10 5` to `2 1`; removes repeated 5-field struct flatten/decode across
  settings branches and 9 max calls.
- **ExecutePlugin raw extraction after strict validation:** in
  `getProposalSettings` and `executeProposal`, `ProposalExecutePlugin` payloads
  are still strictly validated with `arc4::validate_bytes`, then only needed
  fields are extracted raw (`plugin`, dynamic `escrow` with length-header strip,
  `executionKey`, dynamic `groups`, `firstValid`, `lastValid`). Removes outlined
  `arc4_decode_unchecked` calls/tuple pops; strictness unchanged.
- **`governanceWeight` packed bytes:** returns 16-byte bytes `(power, weight)`
  instead of `(u64, u64)` multi-return (reference returns single bytes);
  callers extract offsets 0/8. Small (-3 B) but removes a discard tuple return.

### `tests/puya_parity/akita_arc58_guild_core/akita_arc58_guild_factory/src/lib.rs`
- **Move base trait default methods to inherent impl:** removed method-bearing
  `impl FeeGeneratorBase/ProgramRegistryBase/AkitaBase for GuildFactory` and
  copied their default methods (`validate_program_name`, `require_program`,
  `program_chunk`, `pages_count`, `initialize_program`, `load_program`,
  `program_mbr`, `program_funding`, `updateAkitaDAOEscrow` (kept existing
  inherent override to avoid duplicate selector), `get_akita_dao_wallet`,
  `update`, `update_akita_dao`, `op_up`) into the existing inherent contract
  impl. Kept the three state-only traits (`AkitaBaseState`,
  `FeeGeneratorState`, `ProgramRegistryState`) so storage keys/types/order are
  unchanged. Eliminates contract-trait dispatch router bloat while keeping ABI
  method names/selectors/actions identical (-144 B).
- **Inline `inner_pay` calls in `newGuild`:** two payment inner-txn sites
  expanded directly (matching reference's inlined `itxn.payment`), removing the
  extra `inner_pay` subroutine without changing shared Guild behavior (-2 B).

## Rejected experiments (reverted)
- DAO `addPlugin` taking raw `ProposalAddNamedPlugin` bytes (+141 B: encode +
  decode round trip more expensive than flattened call for ADD_PLUGIN).
- DAO raw `lockedThrough` return Bytes (build interrupted; not worth churn;
  `governanceWeight` bytes alone was -3 B).
- DAO raw `ProposalUpdateField` field extraction (byte-neutral, reverted).
- GuildFactory duplicate copied `updateAkitaDAOEscrow` (removed; existing
  inherent override remains).

## Remaining blockers
- `akita_arc58_dao` (+231 B): residual is dominated by C1 stack/frame ops
  (fixed frame prologue + `dig`/`bury`/`frame_dig`), macro C7 router shape,
  C8 `select` lowering (37 vs ref 6, largely `maxSettings` / choice diamonds in
  backend `diamond_select.rs`), and C5 duplicate/strict array validation
  (`static_array_validate` 17 calls, `dyn_body_validate_elem` 8 calls plus
  strict action-payload validation required by RC-009). Port-only box/getter
  and helper factoring wins have reached diminishing returns.
- `akita_arc58_guild_factory` (+23 B): residual is macro router/C7 layout and
  C10 checked-vs-unchecked global reads (`app_global_get` + vs
  `app_global_get_ex`; reference TS uses `.value`, Rust port uses unchecked
  `.get()` — matching reference would increase bytes and only changes behavior
  on uninitialized/corrupt state).
- `akita_arc58_dao_types` (+26 B): reduced by shared macro/backend lane from
  +152 B; residual is the macro `outline_codec = n == 6` 6-field codec outline
  path/generic validation for shape methods.
