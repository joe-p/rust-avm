# Evidence for RC-019 — Frozen reference workdir copy lacks valid `.git`, so `git ls-files *.ts` fails

- **Lane(s):** L6
- **Affected entries (1):** 12
- **Classification:** Harness/environment issue (not a compiler/artifact defect)
- **Owner:** tests/puya_parity/run_akita_reference_tests.py:94-97 `shutil.copytree(..., ignore=... ".git")` leaves a broken `.git` file pointing at the original submodule gitdir
- **Confidence:** High

## Root cause

`plugin-index.test.ts` runs `git ls-files *.ts` in the copied workdir; the copy ignores `.git` directories/files (and the copied `.git` pointer resolves to a non-existent original submodule path), so git fails. Other 4 tests in the file pass. Unrelated to compiler/TEAL.

## Evidence index

- EVIDENCE/L6-tooling/block-12-plugin-index.txt

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/plugin-index.test.ts
```

Cross-links: Harness-only; can be fixed by initializing/pointing git metadata in the workdir or adapting the test.
