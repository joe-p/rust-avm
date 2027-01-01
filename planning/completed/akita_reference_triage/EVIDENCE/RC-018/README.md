# Evidence for RC-018 — puya-rs ARC-56 artifacts omit compilerInfo (mixed-compiler manifest error)

- **Lane(s):** L6
- **Affected entries (1):** 1
- **Classification:** TRUE ARC-56 metadata packaging omission (reference release-manifest test expects compilerInfo)
- **Owner:** crates/rustc_codegen_puya/src/arc56.rs:845-1061 (emits no `compilerInfo`, also no `sourceInfo`); overlay script adds only networks/source/byteCode
- **Confidence:** High

## Root cause

`release-manifest.mjs:50-62` collects `compilerInfo.compilerName/Version/...`; the 93 overlaid puya-rs ARC-56 artifacts have no `compilerInfo` (producing `undefined undefined.undefined.undefined`), while 72 reference artifacts report `puya 5.10.1`, so `compilers.size !== 1` throws. All 93 raw puya-rs ARC-56 files lack compilerInfo.

## Evidence index

- EVIDENCE/L6-tooling/block-01-release-manifest.txt
- L7 shared signature S-11

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/release-manifest.test.ts
```

Cross-links: Same ARC-56 metadata theme as RC-016 (state desc) but different fields/consumer.
