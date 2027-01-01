# Implementation Proposal — Akita Reference Parity Fix Bundles

**Status:** implemented — all bundles (A–F) landed; see `IMPLEMENTATION_NOTES.md` for the as-implemented changes, validation results, and remaining expected pins.  
**Inputs:** `FINDINGS.md`, `CAUSE_MATRIX.tsv`, `MINIMAL_REPROS.md`, and `EVIDENCE/RC-###/`.

## Recommended fix ordering and parallel bundles

Bundles are grouped by disjoint ownership/files so they can be implemented and validated in parallel after the review gate agrees on scope/classification. Ordering reflects test-count/risk leverage and shared prerequisites.

### Bundle A — Port fixture ARC-4 tail packing (`RC-001`; 65 entries including downstream)

- **Files:** `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs` (`createListingChild`, lines 246-299); `tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs` (`create_child_app`, lines 189-214).
- **Change:** pack args 14+ into the ARC-4 tail tuple at `ApplicationArgs[15]` exactly as `akita_auction_factory` already does (`let tail = (...); field_application_args(tail.arc4_encode())`). Consider adding a reusable SDK helper for manual inner calls so future ports cannot omit this.
- **Why first:** clears 62 C1 failures and unblocks downstream blocks 39/40/51; also unmasks any secondary assertions that will need retriage.
- **Dependencies:** none. The two files can be fixed in parallel sub-edits.
- **Validation:** rebuild `akita_marketplace` / `akita_raffle_factory`; rerun targeted Marketplace/Raffle/principal/plugin/compat specs; inspect `itxn_field ApplicationArgs` count = 16 for Listing.create and 16 for Raffle.create (Raffle: 1 selector + 14 args + packed tail; Marketplace same pattern for 17-arg Listing.create).

### Bundle B — Trait action routing (`RC-002`; 18 entries)

- **Files:** `crates/puya-macros/src/contract.rs` (concrete router emission + trait-dispatch integration). No port fixture changes.
- **Change:** emit non-default OnCompletion selector routes (including trait-provided `allow_actions`) before the default NoOp guard, or defer the default NoOp guard until after trait dispatch while preserving create/call split and explicit contract-defined route order.
- **Why early:** highest single compiler-side leverage (18 entries); root cause impacts any `#[contract]` trait with Update/Delete actions.
- **Dependencies:** none from Bundle A; must regression-test explicit create/delete routes and explicit contract-defined update (e.g. `akita_abstracted_account` positive control).
- **Validation:** rebuild backend; rerun DAO upgrade (`should upgrade AuctionFactory to MockAuctionFactory`), update-akita-dao, migration, update-resume, sunset specs; verify `txn OnCompletion` guard no longer precedes trait update route in `akita_marketplace` TEAL.

### Bundle C — Port translation bugs (`RC-003`, `RC-004`, `RC-005`, `RC-007`, `RC-008`, `RC-010`, `RC-015`; 35 entries total)

These are localized Rust port/constant/ABI fixes in disjoint files and can run in parallel:

| RC | File(s) | Fix sketch | Entries |
|---|---|---|---:|
| RC-003 | `tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-118` (optional SDK ergonomics) | Read 8-byte revision via `box_len` + `box_extract(0,8)` / partial box read instead of whole `BoxMap::get` | 11 |
| RC-004 | `tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1015, 1042, 1053` | Change `extract(1,33)` to end-exclusive slice semantics matching `slice(1,33)` (32 bytes) | 8 |
| RC-005 | `.../akita_collectible_variations/src/lib.rs:1427-1429` | Declare `get_asset_config` argument as `asset`/resource-indexed AssetId or explicit ABI override to selector `0xce2f05f3` | 1 |
| RC-007 | `tests/puya_parity/akita_social_other/common.rs:135` | Update `INFERENCE_ATTESTATION_MBR` 31_700 -> 34_900 | 1 |
| RC-008 | `tests/puya_parity/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:387-430, 535-547` | Emit gate txn before payment txn in gated ALGO enter/add groups | 1 |
| RC-010 | `tests/puya_parity/akita_staking/akita_staking/src/lib.rs:1019` | Pay `caller_application_address()` instead of `current_application_address()` | 1 |
| RC-015 | `tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs` (`create`/init) | Write `rekey_index = 0` at create (and audit latent ports in L7 `missing-global-inits.tsv`) | 12 |

- **Validation:** rebuild affected contracts, rerun each RC's command in `MINIMAL_REPROS.md`; for RC-015 also consider adding an SDK `GlobalState` initial-value API/audit. No dependencies on B/D except backend rebuild sequencing.

### Bundle D — Codegen size/opcode-cost reductions (`RC-011`, `RC-012`, `RC-013`; 6 entries; shared with `RC-014` pins)

- **Files:** `rustc_codegen_puya` / `puya-macros` / `puya-sdk` inlining and ARC-4 codec generation; especially trait-dispatch wrapper duplication (AuctionPlugin) and Guild/FixedSigner ARC4 codecs/inlining.
- **Targets:**
  - AuctionPlugin approval <=4096 B (currently 4118; trait-dispatch overhead ~213 B locally) — RC-011.
  - Guild approval <=14,040 B to clear read budget blocks 109/112 and <=14,182 B to clear one-group blocks 124/125 (currently 14,605 vs reference 12,958) — RC-012.
  - FixedSignerGuildConsensus addMembers(16) opcode consumption <=12,600 (currently 14,072 vs reference 11,291; needs 18 vs 14 carriers) — RC-013.
- **Dependencies:** may interact with Bundle B router shape (sharing trait-dispatch/router fixes); treat as a shared backend/macro codegen track. Start with local size/opcode attribution experiments from lane evidence (`fee`/hot-block analyses), then fix highest-leverage inlining/codec emission.
- **Validation:** rebuild backend; rerun blocks 20, 109, 111, 112, 124, 125 targeted specs; confirm reference-swap controls in `target/triage/l4/repro_111.ts` and planner arithmetic.
- **Note:** RC-014 exact pins (RaffleFactory 4070 vs 3751 B hash/size, AkitaDAO 12,875 vs 10,866 B page threshold) should **not** be blindly updated. Treat as expected pin consequences until size reductions land; revisit after Bundle D and document any deliberate pin update.

### Bundle E — ARC-56 metadata completeness (`RC-016`, `RC-018`; 2 entries)

- **Files:** `crates/rustc_codegen_puya/src/arc56.rs` (`write_storage_maps` desc emission / doc-comment extraction; `compilerInfo` emission) and relevant port doc comments.
- **Change:** decide policy for optional `desc` (extract doc comments; reference has descriptions on 497 state entries) and emit `compilerInfo` matching reference consumer expectations (`compilerName`/`compilerVersion` etc. as expected by `release-manifest.mjs`). Also consider `sourceInfo` parity if consumers require it.
- **Validation:** rebuild affected contracts or ARC-56 emission; rerun `tests/meta-consumers.e2e.spec.ts`, `tests/release-manifest.test.ts`; validate ARC-56 against `arc56_validate.py`/`arc56_compare.py`.

### Bundle F — Reference harness / environment (`RC-006` optional, `RC-009`, `RC-017`, `RC-019`; 10 entries)

- **RC-017 (6):** update harness static TEAL extractors to recognize trait-dispatch `pushbytess`/`match` routes, no-comment inner-call selectors, and snake_cased helper labels (`legacy_terms_*`), or decide to emit compatible TEAL comments/labels (emitting comments would also help external static tools but adds bytes to already size-pressured programs — prefer harness adaptation).
- **RC-009 (1):** fix stale 48-byte test input or decide whether runtime `arc4_decode` fixed-struct length checking should match Puya-TS leniency; document policy.
- **RC-019 (1):** make the frozen workdir copy retain/init valid git metadata (or adapt `plugin-index.test.ts`), since copytree ignores `.git`.
- **RC-006 (2):** `puya` IR optimizer / router lowering should preserve explicit `err`/`Fail` instructions instead of folding selector-miss fallthrough to `assert` (verify with disabled `simplify_control_ops`). This is a compiler-side correctness/error-surface fix; schedule alongside Bundle B/C or as its own small track.

## Parallelization map (implementation phase)

| Track | RCs | Delivery owner | Parallel-safe? | Notes |
|---|---|---|---|---|
| A | RC-001 | port fixture editor | yes (two files) | Unblocks 39/40/51; rerun masked assertions |
| B | RC-002 | macro/router | parallel with A/C | backend rebuild needed; regression-test explicit routes |
| C | RC-003..005,007,008,010,015 | port fixture editors | parallel disjoint files | several tiny one-line/constant fixes |
| D | RC-011..013 | backend/macro/SDK codegen | parallel with A/F initially, may touch macro files shared with B | size/opcode cost; coordinate with B |
| E | RC-016,018 | ARC-56 emitter | parallel | metadata only; coordinate with D on backend rebuild |
| F | RC-006,009,017,019 | harness / IR optimizer | parallel | harness changes in references/workdir tooling; RC-006 in puya IR optimizer |

**Suggested execution order:** Bundle A + Bundle C (highest immediate pass-count gain, disjoint fixtures) in parallel with Bundle B (macro) and Bundle F harness fixes; then Bundle D (size/opcode) using unmasked failures and updated pin decisions; Bundle E; finally re-baseline the full Akita suite and update `CAUSE_MATRIX.tsv`/expected pins only with review evidence.

## Risks / guardrails for implementation

- Rebuild `rustc_codegen_puya.so`/`cargo-puya` and refresh targeted parity artifacts before repros; beware cargo fingerprint cache (touch/clean target contract crates after backend edits).
- Rebuild a fresh private Akita reference workdir after fixture/backend changes (overlay + `npm run build`) rather than mutating the frozen Phase 0 workdir; serialize LocalNet runs with `flock /tmp/akita-localnet.lock`.
- Do not blindly change exact bytecode size/hash/MBR pins (RC-014) or accepted K6 breaks; use the classification in `CAUSE_MATRIX.tsv` and review gate.
