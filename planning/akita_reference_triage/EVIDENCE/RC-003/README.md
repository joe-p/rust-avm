# Evidence for RC-003 — Meta currentRecordRevision reads the whole >4 KB record box with box_get instead of box_extract

- **Lane(s):** L3a
- **Affected entries (11):** 6, 7, 52, 53, 54, 55, 56, 57, 58, 59, 121
- **Classification:** TRUE parity defect — hand-written port translation (secondary SDK ergonomics gap for box_extract field projection)
- **Owner:** tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-118 (`BoxMap::get` whole-box read); secondary crates/puya-sdk ergonomics for partial struct/box field reads
- **Confidence:** High

## Root cause

Meta `currentRecordRevision` reads the full `m` record box via `BoxMap::get`, lowering to `box_get` at pc=4038. AVM rejects `box_get` for boxes >4096 B; all reported lengths (4106, 15012, 16343, 16345, 16355, 16357, 16360, 16373) are the expected 12-byte header plus record data. Reference Puya-TS lowers `records(id).value.revision` to `box_limit`/`box_len` + `box_extract 0 8` (reference Meta.approval.teal lines 3127-3155), so >4 KB records remain legal via box_resize/splice/extract. Key/prefix (`m`), offsets and client encoding match. This trap also masks block 52's expected `errMrev` and blocks 57/58's expected `errMrsl`.

## Evidence index

- all files from EVIDENCE/L3a-meta-box
- L7 shared signature S-04

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-audit.e2e.spec.ts -t "ALG-03: response loss"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/meta/records.e2e.spec.ts -t "stores payload lengths 4094"
```

Cross-links: MetaPlugin block 121 is the same Meta artifact trap reached via inner tx; block 8 (ARC-56 map desc) is separate metadata, not this read.
