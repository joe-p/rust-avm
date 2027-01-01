# L6-tooling

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence: `../EVIDENCE/L6-tooling/`. Raw logs: `target/triage/l5bc_l6/release-manifest.test.log`, `plugin-index.test.log`.

## Assigned baseline entries — all covered

| Block | Spec | Test | Primary error (baseline) | Proposed RC | Classification |
|---:|---|---|---|---|---|
| 1 | `tests/release-manifest.test.ts` | (suite fails loading) | Error: the artifacts were built by more than one compiler: undefined undefined.undefined.undefined, puya 5.10.1 | RC-L6-01 | TRUE ARC-56 metadata packaging omission (`compilerInfo` absent from puya-rs artifacts) |
| 12 | `tests/plugin-index.test.ts` | @akita-protocol/plugin root module > the package directory has no module the bundle leaves out | Error: Command failed: git ls-files *.ts | RC-L6-02 | Harness/environment: copied reference repo lacks valid git metadata |

---

## Dossier RC-L6-01 — Block 1 (`release-manifest.test.ts` mixed compiler error)

- **ID / tests:** Block 1, `tests/release-manifest.test.ts` (module-level `const built = buildManifest()` fails before tests; baseline block 1).
- **Minimal reproduction:**
  `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/release-manifest.test.ts`
  (reproduced verbatim in `target/triage/l5bc_l6/release-manifest.test.log`). No LocalNet needed beyond lock.
- **Observed failure:**
  `Error: the artifacts were built by more than one compiler: undefined undefined.undefined.undefined, puya 5.10.1`
  at `scripts/release-manifest.mjs:62` via `tests/release-manifest.test.ts:14`.
- **Expected behavior:** All reference artifacts carry a single `compilerInfo` (`{"compiler":"puya","compilerVersion":{"major":5,"minor":10,"patch":1}}`); `buildManifest()` should see one compiler (`compilers.size === 1`).
- **Comparison evidence:** `EVIDENCE/L6-tooling/block-01-release-manifest.txt`.
  - Frozen workdir inventory: 165 `*.arc56.json`; **93 missing `compilerInfo`**, 72 present with `puya 5.10.1`. Reference source artifacts have 165/165 with compilerInfo. Manifest has 95 Akita entries (2 LogicSig + 93 ARC-56 overlays), matching the 93 overlaid artifacts.
  - `scripts/release-manifest.mjs:50-51` adds `` `${spec.compilerInfo?.compiler} ${v?.major}.${v?.minor}.${v?.patch}` `` for every spec: missing compilerInfo yields literal `"undefined undefined.undefined.undefined"`, while untouched reference artifacts yield `"puya 5.10.1"` -> set size 2 -> throw at line 62.
  - Producer: `crates/rustc_codegen_puya/src/arc56.rs:845-1061` emits `arcs`, `name`, `desc`, `methods`, `structs`, `state`, `bareActions`, `events`, optional `scratchVariables`, `templateVariables` and closes `}` with **no `compilerInfo`** (and no `sourceInfo`; reference ARC-56 also has `sourceInfo`). `grep -rn compilerInfo crates/rustc_codegen_puya/src` has no matches. Overlay script `run_akita_reference_tests.py:140-175` preserves the puya-rs ARC-56 and only adds `networks`/`source`/`byteCode`, never synthesizing `compilerInfo`.
  - Example: reference `marketplace/Marketplace.arc56.json` has `compilerInfo`; overlaid puya-rs version has keys `arcs, name, desc, methods, structs, state, bareActions, events, templateVariables, networks, source, byteCode` and no `compilerInfo`.
- **Attribution:** `rustc_codegen_puya` ARC-56 emission/packaging omission of `compilerInfo`. **Expected vs bug:** TRUE metadata packaging parity defect (reference release-manifest contract reads `compilerInfo`). **Confidence:** high.
- **Candidate validation:** In a scratch copy of the artifacts, inject `compilerInfo: {"compiler":"puya","compilerVersion":{"major":5,"minor":10,"patch":1}}` into one missing artifact (or all 93) and run `buildManifest()`; the mixed-compiler error disappears and the suite proceeds to manifest/content diffs. Do not mutate frozen artifacts.

## Dossier RC-L6-02 — Block 12 (`plugin-index.test.ts` `git ls-files *.ts` fails)

- **ID / tests:** Block 12, `tests/plugin-index.test.ts` > "@akita-protocol/plugin root module > the package directory has no module the bundle leaves out".
- **Minimal reproduction:**
  `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/plugin-index.test.ts`
  (reproduced in `target/triage/l5bc_l6/plugin-index.test.log`; other 4 tests in file pass).
- **Observed failure:** `execFileSync('git', ['ls-files', '*.ts'], { cwd: PLUGIN_DIR })` throws
  `fatal: not a git repository: /home/joe.guest/git/joe-p/puya-rs/target/akita-ref-tests/../../../.git/modules/tests/references/akita-sc`.
- **Expected behavior:** `PLUGIN_DIR` is the reference repo's `projects/akita-plugin` (`scripts/lib/plugin-index.ts:16`: `path.resolve(here, '../../../akita-plugin')`). The test wants the tracked `.ts` files (`constants.ts`, `types.ts`, `functions.ts`, `principal.ts`, `base.algo.ts`) in that directory, compared to `PLUGIN_MODULES`.
- **Comparison evidence:** `EVIDENCE/L6-tooling/block-12-plugin-index.txt`.
  - Reference submodule at `tests/references/akita-sc` has `.git` file `gitdir: ../../../.git/modules/tests/references/akita-sc` which resolves correctly to `repo/.git/modules/tests/references/akita-sc`.
  - Workdir `target/akita-ref-tests` has a copied `.git` file with the same relative content, resolving to `/home/joe.guest/git/joe-p/.git/modules/tests/references/akita-sc` (does not exist); `target/akita-ref-tests/projects/akita-sc/.git` does not exist.
  - Harness copy explicitly drops git metadata: `tests/puya_parity/run_akita_reference_tests.py:94-97`
    `shutil.copytree(REF_REPO, WORKDIR, ignore=shutil.ignore_patterns("node_modules", ".git"))`.
    A freshly copied workdir has no reference git index at all; `git` from `target/.../projects/akita-plugin` can only reach parent `puya-rs` repo metadata (where this copy is untracked/ignored), not the reference submodule's tracked files.
- **Attribution:** Harness/environment copy outside valid git metadata; not a compiler/SDK/artifact defect. **Expected vs bug:** HARNESS/ENVIRONMENT issue. **Confidence:** high.
- **Candidate validation:** Run the equivalent `git ls-files '*.ts'` in the real checkout `tests/references/akita-sc/projects/akita-plugin` (where `.git` resolves to the actual submodule gitdir); it lists the tracked module files. Fixing the harness copy to preserve/relocate git metadata (or copying the file list/using reference submodule path) would make the test pass without compiler changes.

## Cross-lane links

- RC-L6-01 (ARC-56 metadata completeness) is related in theme to L5b RC-L5B-01 (ARC-56 map `desc` omission) but affects different fields/consumers (`compilerInfo` packaging vs `state.maps` descriptions).
