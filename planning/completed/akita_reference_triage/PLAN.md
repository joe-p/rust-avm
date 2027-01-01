# Akita Reference Test Failure Investigation Plan (`puya-rs`)

**Status:** completed (2027-01-01) — investigation and the follow-up parity fix bundles (A–F) landed; see `FINDINGS.md`, `IMPLEMENTATION_PROPOSAL.md`, `IMPLEMENTATION_NOTES.md`, and the `run_akita_reference_tests.py` harness patch.  
**Started:** 2027-01-01  
**Scope:** investigation and root-cause attribution only — no compiler, SDK, macro, artifact,
or test fixes are made under this plan.  
**Inputs:** `planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt` (138 failing Vitest test entries / 136 report blocks from
the full Akita reference suite run against puya-rs artifacts), `tests/puya_parity/run_akita_reference_tests.py`,
`tests/puya_parity/manifest.tsv`, `target/test-out/puya_parity/`, `target/akita-ref-tests/`,
and the read-only reference sources/artifacts in `tests/references/akita-sc/` and
`tests/references/puya/`.  
**Related docs:** `AGENTS.md` §1 (Puya parity commands), §3 (ABI/storage/contract rules),
and `tests/puya_parity/akita_PORTING.md`.

## 1. Purpose & Goal

The full Akita reference suite currently reports **138 failing test entries**. The raw
Vitest output mixes primary AVM failures with downstream assertions, expected bytecode-pin
mismatches, and environment/tooling errors. We need a deterministic, evidence-backed map
from every failing test to its actual root cause before writing any fixes.

The goals of this plan are:

1. Reproduce and minimize each failure to a specific contract, method/inner transaction,
   TEAL PC/opcode, and source-map location.
2. Group failures that share a single underlying cause, including causes that cross the
   initial error-message categories (for example, an inner-transaction failure surfacing
   through a downstream `AssertionError`).
3. Classify each root cause by owning component: `rustc_codegen_puya` lowering/passes,
   `puya-sdk`/`puya-macros`, ARC-56/ABI metadata, `cargo-puya`/artifact packaging, the
   Akita reference harness, a real AVM resource constraint, or an expected test pin
   (for example Puya-TS bytecode hashes/sizes and accepted K6 breaks named in test titles).
4. Produce a minimal-repro and evidence packet per root cause, plus a recommended fix
   ordering and parallelization plan for the implementation phase.

### Non-goals

- Do not change compiler/SDK/macro/reference-test code or fixtures.
- Do not update `tests/references/akita-sc` or the `puya/` submodule; both are read-only.
- Do not blindly update expected bytecode sizes, hashes, storage descriptors, or snapshots.
- Do not treat a downstream `AssertionError` wrapper as the root cause when the message
  embeds a `logic eval error` / `Resource discovery failed` failure.
- Do not attempt to fix failures already explicitly documented as accepted breaks or
  expected Puya-TS bytecode pins without recording the evidence and confirming the
  classification with the plan review.

---

## 2. Baseline Failure Inventory (`planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt`)

All 138 entries were categorized by the primary error signature in the Vitest output:

| ID | Category / signature | Count |
|---|---|---:|
| C1 | Inner txn `too many application args` (`itxn_field ApplicationArgs`) | 62 |
| C2 | Inner txn `assert failed` at `txn OnCompletion; !; assert` | 18 |
| C3 | `box_get produced a too big (…) byte-array` (>4096 B) | 11 |
| C4 | `extraction end 34 is beyond length: 33` (`extract 1 33`) | 8 |
| C5 | `err opcode executed` | 4 |
| C6 | `assert failed` at `pushint N; ==; assert` | 2 |
| C7 | `read budget exceeded (6709 > 6144)` (HTTP 400) | 2 |
| C8 | `AccessListCapacityError` (needs 18 resource-carrier calls; max 16) | 1 |
| C9 | `approval program too long (4118 > 4096)` | 1 |
| C10 | Account `balance 65100 below min 100000` | 1 |
| C11 | `Phase 2 refused:` | 1 |
| C12 | `AssertionError: expected undefined to be 0n` (global state read) | 12 |
| C13 | Value/expectation `AssertionError` mismatch | 11 |
| C14 | `TypeError: Cannot read properties of undefined (reading 'client')` | 2 |
| C15 | `artifacts were built by more than one compiler …` | 1 |
| C16 | `Command failed: git ls-files *.ts` | 1 |
| | **Total** | **138** |

Notes from the baseline output:

- Two blocks report two failing tests under one shared error (C12 agent-delegation
  rekey-rollback pair; C13-style one block split across tests), hence 136 blocks but 138
  test entries.
- Some C12/C13 entries are downstream assertions whose embedded `Received` message is a
  logic-eval failure (e.g. C1/C4/C2), so lanes must classify by the embedded primary error,
  not only by the outer assertion text.
- C1 is concentrated in Marketplace/Auction/Raffle and plugin tests; C2 in DAO
  upgrade/update/migration flows; C3 in Meta; C4 in Collectible Variations.

---

## 3. Investigation Standard (Evidence Required per Finding)

Every failure must have a dossier entry containing:

- **ID / tests:** all Vitest test names and report block number(s), contract/group ID from
  `tests/puya_parity/manifest.tsv`.
- **Minimal reproduction:** exact Vitest spec/filter command, contract compile command, and
  localnet setup/precondition if relevant.
- **Observed failure:** exact error string, failing app ID/transaction, TEAL PC, opcodes,
  source-map location/file/line, and decoded stack/args context where available.
- **Expected behavior:** from the Akita reference test/spec and the Puya-TS/Java/Python
  reference artifact or source; cite the exact expected ABI/state/transaction field.
- **Comparison evidence:** diff of puya-rs TEAL/ARC-56/source map vs reference artifacts
  (in `target/akita-ref-tests` before/after overlay or `tests/references/puya/`), inner
  transaction group composition, generated client method signature/arg count, state
  schema/key metadata, program size/cost.
- **Attribution:** proposed component owner, root-cause statement, confidence
  (high/medium/low), whether it is a true parity defect vs expected test pin vs harness/
  environment issue, and which other C-categories/tests it explains.
- **Candidate validation:** the smallest experiment that would confirm/refute the cause
  (inspection, targeted artifact compare, or a temporary throwaway patch — not retained).

### Working directories & artifacts

- Artifacts emitted by `cargo +nightly-2026-12-27 test --offline -p cargo-puya --test
  puya_parity` live in `target/test-out/puya_parity/<id>/` (`.approval.teal`,
  `.clear.teal`, `.lsig.teal`, `.arc56.json`, `.map`).
- The reference test harness copies/overlays into throwaway `target/akita-ref-tests/`
  via `tests/puya_parity/run_akita_reference_tests.py`; the source reference repo
  `tests/references/akita-sc/` is never modified.
- Use `--skip-overlay --skip-build` for re-runs once a frozen overlay/client build exists.
  Any overlay/client rebuild (`npm run build`) mutates the shared workdir and must be
  coordinated (see §5).
- Investigation scratch files go under `target/` or this plan directory's `EVIDENCE/`; no
  source edits are committed during this plan.

---

## 4. Phases & Workstreams

### Phase 0 — Setup & Freeze Baseline (serial; one owner)

Deliverables:

1. Record toolchain/build identity: `git rev-parse HEAD`, rustc version, `puya` submodule
   pin, LocalNet URL/health, artifact timestamps.
2. Rebuild the puya-rs parity artifacts from the current tree and re-run the harness if
   possible so the baseline is known-stale-or-fresh (or explicitly record "using prebuilt
   artifacts from the provided `planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt` run" if a fresh full run is too
   expensive; use targeted re-runs for repros).
3. Prepare a frozen `target/akita-ref-tests` overlay/client build once; record the exact
   prep command and make subsequent lane runs use `--skip-overlay --skip-build`.
4. Create lane report files under `planning/completed/akita_reference_triage/lanes/`:
   - `L1a-marketplace-args.md`, `L1b-raffle-args.md`, `L1c-other-args.md`,
   - `L2-dao-oncompletion.md`, `L3a-meta-box.md`, `L3b-collectible-extract.md`,
   - `L3c-misc-logic-eval.md`, `L4-resource-limits.md`, `L5a-state-undefined.md`,
   - `L5b-metadata-abi-pins.md`, `L6-tooling.md`, `L7-cross-cutting-teal-diff.md`.
5. Create the shared dossier schema / ID convention (e.g. `RC-001`) and the running
   `CAUSE_MATRIX` skeleton listing all 138 test entries from `planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt`.
6. Confirm LocalNet isolation/parallel-run behavior: can multiple specs run simultaneously
   against the same LocalNet and frozen workdir, or do they need per-lane workdirs /
   serialization? Record the answer so parallel lanes know the safe execution mode.

**Exit criteria:** frozen baseline + reusable targeted test invocation documented; lane
reports exist; every failing test is assigned to exactly one primary lane (cross-reference
to L7 allowed); no workdir mutation remains necessary for lane runs.

### Phase 1 — Parallel Investigation Lanes

Lanes L1–L7 are independent and can run concurrently after Phase 0. Each lane owns only its
own report file and read-only access to shared artifacts. Running actual specs requires
coordination only for LocalNet/workdir contention.

#### L1 — Inner-call `too many application args` (62 tests; split into 3 sublanes)

Primary question: why do inner transactions emit/field more `ApplicationArgs` than the AVM
16-arg limit or than the reference expects, and which layer creates the excess?

- **L1a — Marketplace/Auction (~29 tests):**
  `smart_contracts/marketplace/{compat,marketplace,principal,audit-09}.e2e.spec.ts`,
  `arc58/plugins/marketplace/marketplace.e2e.spec.ts`, related `tests/compat/compat.e2e.spec.ts`.
- **L1b — Raffle (~31 tests):**
  `smart_contracts/raffle/{raffle,principal}.e2e.spec.ts`,
  `arc58/plugins/raffle/raffle.e2e.spec.ts`, related `tests/compat/compat.e2e.spec.ts`.
- **L1c — Other (3 tests):**
  `tests/migration-scripts.e2e.spec.ts` (raffle update) and remaining
  compat/marketplace cross-tests not covered by L1a/L1b.

Collect for each failing method/group: the failing TEAL PC (`itxn_field ApplicationArgs`),
a stack/argument trace from the map, the number of args expected by the ARC-4 method
signature and the generated TS client, the inner app/method being called, whether args are
duplicated/split/packed (e.g. >15 ABI args, tuple tail packing, router reverse decoding),
and compare the puya-rs TEAL/ARC-56 method signature/client encoding with the Puya-TS
reference. Determine whether all 62 share one mechanism or multiple (e.g. router unpacking
vs plugin call forwarding vs tuple/group arg handling).

#### L2 — DAO upgrade / migration `OnCompletion` assertion failures (18 tests)

Tests in `arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts` (8),
`arc58/plugins/update-akita-dao/{rollout,update-akita-dao}.e2e.spec.ts` (4),
`tests/migration-scripts.e2e.spec.ts` (2), `tests/update-resume.e2e.spec.ts` (2),
`inference/inference-dao.e2e.spec.ts` (1), `sunset/sunset-integration.e2e.spec.ts` (1).

Primary question: which inner transaction's `OnCompletion` field is non-NoOp (or which
assertion at that PC is checking field 0?) — trace the failing app, PC, inner transaction
being constructed, expected update/migration call shape, and compare against the Puya
reference and existing test expectations, including whether the failure is in the test
harness's update/resume path or in the contract's inner-call construction.

#### L3a — Meta `box_get produced a too big byte-array` (11 tests)

`smart_contracts/meta/records.e2e.spec.ts` (8), `tests/meta-audit.e2e.spec.ts` (2),
`arc58/plugins/meta/meta.e2e.spec.ts` (1).

Primary question: what box key/size is requested at the failing `box_get` PC (15012,
16343+, 4106, etc.), why does the runtime box length exceed the expected 4096-byte limit,
and how do Meta's box layout/key/prefix/offset helpers in puya-rs compare with the
reference? Check box key construction, offsets, dynamic value length, and whether this is
a storage layout/key mismatch, an unbounded box read, or a test fixture expectation.

#### L3b — Collectible Variations extraction bounds (8 tests + 1 `err` test)

`smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts` (all C4
extract failures and the C5 `err` test).

Primary question: what bytes value/offset is being extracted at PC 5968 (`extract 1 33`,
expected 33-byte value) or at the `err` PC, what input length was actually produced by
the contract/client, and where does offset/length encoding differ from the reference
(ARC-4 dynamic tuple/struct/array decoding, 2-byte header offsets, or client encoding).

#### L3c — Remaining sporadic logic-eval failures (5 tests)

`tests/compat/compat.e2e.spec.ts` (K6 accepted-break test), `inference/inference.e2e.spec.ts`
(attestation), `raffle/principal.e2e.spec.ts` (K6 deployed-selector test),
`raffle/principal.e2e.spec.ts` (P2-REF-02 `pushint 6; ==; assert`),
`arc58/guilds/tests/factory.e2e.spec.ts` (`pushint 16; ==; assert`).

Primary question: distinguish expected route-missing `err` behavior (K6 accepted breaks) from
unexpected assertion failures; map the `pushint N; ==; assert` comparisons to the contract
logic/source lines and determine which compared value differs.

#### L4 — Resource / program-size / capacity limits (6 tests)

- `read budget exceeded (6709 > 6144)`: `arc58/guilds/tests/audit-remediation.e2e.spec.ts`,
  `arc58/guilds/tests/real-wallet.e2e.spec.ts`.
- `AccessListCapacityError`: `arc58/guilds/tests/maximum-members.e2e.spec.ts`.
- `approval program too long (4118 > 4096)`: `auction/principal.e2e.spec.ts`.
- `account balance below min`: `staking-pool/staking-pool.e2e.spec.ts`.
- `Phase 2 refused`: `arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts`.

Primary question: for each, determine whether it is caused by larger puya-rs bytecode /
more inner transactions / resource references than the reference (hence a codegen-size or
ABI/resource-encoding issue), or by test funding/preconditions/harness behavior. Compare
program sizes and opcode/budget profiles against the reference Puya-TS artifacts.

#### L5a — Global state `undefined` reads (12 tests)

`arc58/account/agent-delegation.e2e.spec.ts` (11),
`arc58/plugins/nfd/auto-renew.e2e.spec.ts` (1).

Primary question: which global state keys are missing/undefined in the app state after the
scenario (`rekeyIndex`, `spendingAddress`? etc.), whether the contract wrote them under
different keys/prefixes, whether state schema (local/global ints/bytes) or generated client
`state.global.getAll()` decoding differs from Puya-TS, and whether the scenario actually
reached the state-mutating method. Compare ARC-56 state schema/key metadata and TEAL state
puts/gets with reference.

#### L5b — Metadata / ABI / bytecode-pin / value mismatches (11 tests)

Tests: `tests/meta-consumers.e2e.spec.ts`; `tests/compat/compat-static.test.ts`;
`smart_contracts/auction/principal-abi.test.ts`;
`smart_contracts/marketplace/marketplace.e2e.spec.ts` (MKT-09 listCost);
`smart_contracts/social/legacy-abi.test.ts`;
`smart_contracts/subscriptions/guild-consensus-abi.test.ts` (4 tests);
`smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts`;
`smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts`.

For each: capture expected vs received value, check whether it is a known Puya-TS
bytecode/approval-size/ABI selector pin (expected difference per harness docs), an ARC-56
metadata/schema field difference, a fee/cost formula difference, or a real behavioral/ABI
mismatch (e.g. guild inner call arg count/selectors).

#### L5c — Marketplace SDK `TypeError` (2 tests)

`smart_contracts/marketplace/marketplace.e2e.spec.ts` (`getListing()`, `purchase()`).

Primary question: why generated client/scenario object is `undefined`; check whether this is
a consequence of earlier setup calls/artifact-broken method or a client generation/harness
issue (correlate with L1a/L5b).

#### L6 — Tooling / environment failures (2 tests)

- `tests/release-manifest.test.ts`: `artifacts were built by more than one compiler:
  undefined …, puya 5.10.1`.
- `tests/plugin-index.test.ts`: `Command failed: git ls-files *.ts`.

Determine whether these are artifact-overlay metadata omissions (e.g. PR/complierInfo fields
missing from puya-rs ARC-56 output expected by the reference repo) or harness/repo checkout
issues (missing `.git` in copied workdir). Low effort; can run alongside all lanes.

#### L7 — Cross-cutting TEAL/ARC-56 diff analysis (read-only; all lanes)

Using the emitted artifacts in `target/test-out/puya_parity` and reference artifacts, build
a compact diff table for every failing contract: approval/clear program byte size, opcode
histogram deltas, method selectors/signatures, state schema/key/prefix metadata, template
vars, and hot blocks around each failing PC. Look for shared signatures across categories
(e.g. repeated arg-encoding/forwarding sequences, box offset helper duplication, array
parse patterns, big approval size). Feed candidate shared causes to lane owners rather than
duplicating per-test work. This lane does not modify artifacts.

**Phase 1 exit criteria:** every lane report has one dossier per failure/test cluster with
the required evidence fields, and a candidate attribution/confidence (not just "failed at
PC x"). Any unresolved/unknown item is explicitly flagged with the next experiment needed.

### Phase 2 — Convergence, Dedup & Root-Cause Classification (serial review)

1. Merge lane reports into unique root-cause IDs (`RC-###`). For each RC record:
   affected tests/count, primary category IDs, contract groups, evidence links, owning
   component, confidence, expected-vs-bug classification, and whether it is a prerequisite
   for another RC (e.g. shared codegen size issue causing budget failures).
2. Re-check cross-category overlap: ensure downstream assertions are attached to the
   embedded primary failure, not double-counted as separate causes.
3. Mark categories that are expected/documented differences (e.g. K6 accepted breaks,
   Puya-TS bytecode pins) with an explicit rationale and evidence, rather than omitting them.
4. Produce minimal reproduction commands per RC and verify they reproduce deterministically
   (`PUYA_PARITY_FILTER`, targeted Vitest spec with `--skip-overlay --skip-build`).
5. Propose implementation-phase fix bundles: group RCs that can be fixed in parallel
   (disjoint components/files), identify shared prerequisite fixes, and rank by
   test-count/risk leverage.

### Phase 3 — Deliverables & Review Gate

Commit (under this plan directory):

- `FINDINGS.md` — root-cause catalog with narrative/evidence summary and confidence.
- `CAUSE_MATRIX.tsv` — one row per failing test entry (all 138) → report block → category →
  RC ID → expected-vs-bug → owner/component → confidence → minimal repro command.
- `MINIMAL_REPROS.md` — exact commands/filters per RC.
- `EVIDENCE/<RC-id>/` — TEAL/source-map snippets, diff summaries, command outputs (large
  raw files may be referenced by path under `target/` instead of committed).
- `IMPLEMENTATION_PROPOSAL.md` — recommended fix bundles, dependencies, and parallelizable
  lanes for the follow-up implementation plan.

**Review gate:** do not start fixes until the matrix covers all 138 entries and the plan
review agrees on which RCs are true parity defects vs expected test pins/harness issues.

---

## 5. Parallelization Map

### Dependency graph (text)

```text
Phase 0 (serial setup, frozen workdir + tracker skeleton)
   ├── L1a (marketplace app-args)        ┐
   ├── L1b (raffle app-args)             │
   ├── L1c (other app-args)              │
   ├── L2  (DAO OnCompletion asserts)    │
   ├── L3a (meta box too big)            ├── all parallel after Phase 0
   ├── L3b (collectible extract OOB)     │   (read-only shared artifacts;
   ├── L3c (misc logic eval)             │    coordinate LocalNet/workdir use)
   ├── L4  (resource/program limits)     │
   ├── L5a (state undefined)             │
   ├── L5b (metadata/ABI/pins)           │
   ├── L5c (marketplace TypeError)       │
   ├── L6  (tooling/manifest)            │
   └── L7  (cross-cutting TEAL/ARC56 diff)┘
                         |
                 Phase 2 convergence (serial)
                         |
                 Phase 3 deliverables + review gate
                         |
                 follow-up implementation plan
```

### Lane ownership & concurrency rules

| Lane | Depends on | Safe to run concurrently with | Writes / shared resource notes |
|---|---|---|---|
| Phase 0 | — | nobody (must complete first) | prepares `target/akita-ref-tests`; creates `lanes/` files and matrix skeleton |
| L1a/L1b/L1c | Phase 0 | all lanes | separate report files; coordinate LocalNet/workdir per Phase 0 guidance |
| L2 | Phase 0 | all lanes | separate report file; DAO specs may create many apps on LocalNet |
| L3a/L3b/L3c | Phase 0 | all lanes | separate report files; L3a/L3b can run in parallel |
| L4 | Phase 0 | all lanes | separate report file |
| L5a/L5b/L5c | Phase 0 | all lanes | separate report files |
| L6 | Phase 0 | all lanes | quick; may only need artifact/workspace inspection |
| L7 | Phase 0 (can start from existing artifacts earlier if no overlay needed) | all lanes (read-only) | no mutation of shared artifacts; publish findings to lane owners |
| Phase 2 | all lanes | nobody (merge) | updates `FINDINGS.md`, `CAUSE_MATRIX.tsv` |
| Phase 3 | Phase 2 | nobody | final review |

### Shared-resource constraints

- **Single mutable workdir:** `target/akita-ref-tests` is mutated by overlay + `npm run
  build`; only Phase 0 (or one designated coordinator) should do that. Lanes must use
  `--skip-overlay --skip-build` or read artifacts directly. If a lane needs a different
  overlay, it uses a private `--workdir` copy under `target/`.
- **LocalNet:** concurrent Vitest runs share LocalNet/algod state and ports. Phase 0 must
  verify whether parallel specs are isolated; if not, serialize test-bearing lanes or give
  each lane its own isolated LocalNet/workdir and record the decision. Artifact/TEAL
  inspection lanes (L7, parts of L5b/L6) do not need LocalNet and can always run in
  parallel.
- **File ownership:** each lane owns its `lanes/*.md`; only the Phase 2 owner edits the
  merged `FINDINGS.md` / `CAUSE_MATRIX.tsv`. No lane edits code, reference tests, or
  artifacts outside its own scratch/evidence directory.

---

## 6. Risks & Guardrails

- **Stale/cross-run artifacts:** Cargo does not fingerprint `librustc_codegen_puya.so` in
  crate fingerprints; ensure the parity artifacts used for repros come from the current
  backend build (touch/clean targeted contract crates if needed) and record timestamps.
- **Overlay/client rebuild drift:** running `run_akita_reference_tests.py` without
  `--skip-overlay --skip-build` refreshes registry artifacts and generated TS clients; keep
  one frozen prepared state per investigation wave and document any refresh.
- **Harness/reference changes:** never modify `tests/references/akita-sc`; use copies under
  `target/` for any experiments.
- **Misattribution:** separate true behavioral defects from (a) expected bytecode-size/
  hash pins noted in the harness docstring, (b) accepted breaks named in test titles,
  (c) harness/LocalNet/tooling issues, and (d) downstream assertions masking an earlier
  logic-eval failure.
- **Coverage gap:** every one of the 138 failing test entries must appear in
  `CAUSE_MATRIX.tsv`; unresolved entries must be marked `UNRESOLVED` with next experiment,
  not dropped.
- **Scope creep:** investigation-only; propose fixes in a separate follow-up plan.

---

## 7. Definition of Done

- [x] Phase 0 frozen baseline, lane files, and matrix skeleton committed.
- [x] All 12 parallel lanes (L1a/L1b/L1c/L2/L3a/L3b/L3c/L4/L5a/L5b/L5c/L6 + L7) complete
      with evidence-backed dossiers.
- [x] All 138 test entries mapped to a root-cause ID or explicit expected/environment
      classification in `CAUSE_MATRIX.tsv`.
- [x] Unique root causes deduplicated, prioritized, and attributed to owning components,
      with expected-vs-bug status and confidence.
- [x] Deterministic minimal reproduction commands documented and verified.
- [x] `IMPLEMENTATION_PROPOSAL.md` lists fix bundles, dependencies, and parallelizable
      work for the implementation phase.
- [x] Review gate passed; no source or test changes made under this plan.

## 8. Completion Record

- Investigation completed in commit `1c63670` (`FINDINGS.md`, `CAUSE_MATRIX.tsv`,
  `MINIMAL_REPROS.md`, `IMPLEMENTATION_PROPOSAL.md`, lane reports, and evidence).
- Follow-up implementation bundled in `d8bd1ca` and finalized by the reference-harness
  patch in `65ffb46`; see `IMPLEMENTATION_NOTES.md` for bundle-by-bundle notes,
  validation results, and the pinned `puya/` submodule commit.
