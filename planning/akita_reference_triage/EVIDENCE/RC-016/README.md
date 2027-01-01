# Evidence for RC-016 — ARC-56 state.maps.box.types omits legacy `desc` field

- **Lane(s):** L5b
- **Affected entries (1):** 8
- **Classification:** TRUE ARC-56 metadata parity gap for this test (desc is optional in ARC-56 but pinned by the legacy Meta consumer test)
- **Owner:** crates/rustc_codegen_puya/src/arc56.rs `write_storage_maps` (and port doc-comment preservation)
- **Confidence:** High

## Root cause

The test deep-compares the Meta storage map metadata including `desc: "the types (intents) of merkle trees that exist"` on `state.maps.box.types`. puya-rs ARC-56 `write_storage_maps` emits only prefix/keyType/valueType (arc56.rs:1121-1141), and the port Meta source lacks the doc comment; reference state maps carry desc. All 497 reference state descriptions are absent across puya-rs artifacts (331 across failing contracts).

## Evidence index

- EVIDENCE/L5b-metadata-abi-pins/block-08-meta-map-desc.txt
- L7 shared signature S-11 / contract-diff-table.tsv

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-consumers.e2e.spec.ts -t "Meta retains legacy operations"
```

Cross-links: Related to RC-018 (compilerInfo missing) as ARC-56 metadata completeness; separate fields/consumers from RC-003 box read.
