# Phase 0 — Frozen Baseline (Akita reference triage)

Recorded during Phase 0 setup. Investigation lanes must treat this state as frozen.

## Toolchain / repository identity

- Repo HEAD: `51989e8b1ce91f0449760834780eb8c8691f8c04` (`Akita test fail triage`)
- `puya/` submodule pin: `6df5bfb6bb882af8c318eddce767589d20f6e5e4`
- rustc: `rustc 1.103.0-nightly (087137af9 2026-12-26)` (`+nightly-2026-12-27`)
- Backend binary: `target/debug/librustc_codegen_puya.so` built 2026-12-30 17:11
- `cargo-puya`: `target/debug/cargo-puya` built 2026-12-30 17:11
- Parity artifacts (`target/test-out/puya_parity/<id>/`): 445 entries, Akita artifacts emitted
  2026-12-30 18:08 (after the backend build, so fresh for this tree).
- Working tree at Phase 0 start: clean.

## Frozen Akita reference workdir

- Workdir: `target/akita-ref-tests/` (copy of `tests/references/akita-sc` with `node_modules`
  installed and puya-rs artifacts overlaid).
- Pubya-rs artifact overlay completed 2027-01-01 08:47; generated clients / SDK built at
  2027-01-01 08:47.
- Verification: for all 95 Akita manifest entries, every overlaid
  `*.approval.teal` / `*.clear.teal` / `*.lsig.teal` in the workdir is byte-identical to
  `target/test-out/puya_parity/<id>/` (0 mismatches).
- Baseline reproduction check: `tests/release-manifest.test.ts` reproduces the same
  `artifacts were built by more than one compiler: undefined ...` error as
  `AKITA_TEST_FAILS.txt` block 1.
- Do **not** re-run `overlay_puya_rs_artifacts()` or `npm run build` during lane work.
  Use `--skip-overlay --skip-build` or run vitest directly in the frozen workdir.

## LocalNet

- `ALGOD_URL=http://localhost:4001`, token
  `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa`
- Health check OK (`last-round` 55628 at baseline capture).
- `tests/global-setup.ts` funds the zero address once.

## Concurrency / isolation decision

The Vitest config serializes specs within one process (`pool: forks`, `singleFork: true`),
but separate Vitest processes still share the same LocalNet (`algod`) and the default
AlgoKit LocalNet accounts/dispenser. Tests use shared default accounts and can assert
balances/state and deploy apps; concurrent processes can therefore interfere.

**Rule for all lanes:**

- Static artifact/source comparison (TEAL, ARC-56, maps, TS clients, reference sources)
  is read-only and may run fully in parallel with no lock.
- Any LocalNet / Vitest run must be serialized with the shared lock:
  ```bash
  flock /tmp/akita-localnet.lock \
    <command...>
  ```
  Run from the frozen workdir with `--skip-overlay --skip-build` when using the harness, or
  run vitest directly in `target/akita-ref-tests/projects/akita-sc`.
- If a lane needs a mutated overlay or regenerated clients, use a private copy under
  `target/` and coordinate with the coordinator; do not mutate `target/akita-ref-tests`.

## Useful paths

- Baseline failures (138 blocks): `planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt`
- Lane assignments: `planning/completed/akita_reference_triage/lanes/<lane>.md`
- Matrix skeleton: `planning/completed/akita_reference_triage/CAUSE_MATRIX.tsv`
- Evidence dir: `planning/completed/akita_reference_triage/EVIDENCE/<RC-or-lane>/`
- puya-rs artifacts: `target/test-out/puya_parity/<contract_id>/`
- frozen overlaid artifacts: `target/akita-ref-tests/projects/akita-sc/smart_contracts/artifacts/`
- reference Puya-TS artifacts: `tests/references/puya/<rel>` (paths from
  `tests/puya_parity/manifest.tsv` Akita rows) and original artifacts under
  `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/` (original
  reference artifacts were overwritten only in the workdir copy, never in the submodule).
- Reference TS contract sources:
  `tests/references/akita-sc/projects/akita-sc/smart_contracts/**/*.algo.ts`
- puya-rs port sources: `tests/puya_parity/akita_*/`
- Manifest (contract ID → reference artifact paths): `tests/puya_parity/manifest.tsv`

## Notes

- `AKITA_TEST_FAILS.txt` report block numbers 1..138 (in file order) are used as
  `block_id` everywhere; some blocks correspond to one test entry.
- Downstream `AssertionError`s whose `Received` text embeds a `logic eval error` are
  classified by the embedded primary failure, not by the outer assertion.
