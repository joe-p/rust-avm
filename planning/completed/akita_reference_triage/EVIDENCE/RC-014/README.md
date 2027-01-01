# Evidence for RC-014 — Exact bytecode size/hash and program-page threshold pins differ from Puya-TS

- **Lane(s):** L5b
- **Affected entries (2):** 19, 126
- **Classification:** EXPECTED pin / size-threshold consequence of larger puya-rs codegen (not a behavioral/ABI mismatch)
- **Owner:** Expected test pins vs puya-rs codegen size (RaffleFactory 4,070 vs 3,751 B; AkitaDAO 12,875 vs 10,866 B crossing 6->7 pages and +100,000 sponsored MBR)
- **Confidence:** High

## Root cause

Block 19 pins the logged Puya-TS RaffleFactory approval size/hash (3751 B / 56c5f5a9); puya-rs emits 4070 B (sha a67ca127) with identical 15 method signatures and schema. Block 126 hardcodes sponsoredMbrAfter=3,592,500 assuming 10,866 B / 3 pages for AkitaDAO; puya-rs is 12,875 B (+2,009 B), crossing a program-page threshold and raising the quoted sponsored MBR to 3,692,500 (+100,000). Neither is an ABI/selector/metadata difference; both are expected consequences of codegen-size divergence and should not be blindly updated without deciding the size budget.

## Evidence index

- EVIDENCE/L5b-metadata-abi-pins/block-19-rafflefactory-pin.txt
- EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt
- L7 top-size-deltas.tsv

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal-abi.test.ts
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts -t "the DAO upgrades itself"
```

Cross-links: Codegen-size family with RC-011/RC-012/RC-013; block 124/125 size threshold is functional and is RC-012, not RC-014.
