# Evidence for RC-004 — CollectibleVariations writer-set decode uses extract(1, 33) off-by-one instead of slice(1, 33)

- **Lane(s):** L3b
- **Affected entries (8):** 21, 22, 23, 24, 25, 26, 27, 29
- **Classification:** TRUE parity defect — hand-written port translation off-by-one
- **Owner:** tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1015 (and latent same bug at :1042 and :1053)
- **Confidence:** High

## Root cause

`check_writer_set` calls `set.extract(1, 33)` (start=1, length=33 => bytes [1..34)) on a 33-byte writer set `0x04 || root32`, trapping `extraction end 34 is beyond length: 33` at pc=5968 (`extract 1 33`). Reference `set.slice(1, 33)` is end-exclusive (32 bytes) and compiles to bounded `substring3` (reference contract.algo.ts:867, artifact lines 4828-4866). Same latent off-by-one exists in `sync_meta_root` update_root/add_root. Input/client encoding is correct; block 21's expected `errCvBa` is masked by this trap.

## Evidence index

- EVIDENCE/L3b-collectible-extract/pc5968_extract_teal_map_source.txt
- reference_checkWriterSet_slice.txt
- L7 shared signature S-05

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "Meta writer sets"
```

Cross-links: Independent of RC-005 (block 28 selector).
