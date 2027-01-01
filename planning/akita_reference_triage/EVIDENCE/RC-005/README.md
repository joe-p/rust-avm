# Evidence for RC-005 — CollectibleVariations Smart ASA get_asset_config ABI declaration uses uint64 selector instead of asset selector

- **Lane(s):** L3b
- **Affected entries (1):** 28
- **Classification:** TRUE parity defect — hand-written port ABI declaration
- **Owner:** tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1427-1429 (trait declares `get_asset_config(&self, u64)` instead of resource-encoded AssetId/`asset`)
- **Confidence:** High

## Root cause

Outer resolveCreator inner call (pc=4344 itxn_submit) sends selector 0x2e9b9038 = `get_asset_config(uint64)(...)`, but the reference/MockSmartAsa method is `get_asset_config(asset)(...)` with selector 0xce2f05f3. The MockSmartAsa router rejects the unknown selector at inner app 31905 pc=64 with `err`. Fix via `resource_encoding="index"` + AssetId or an explicit ABI selector override.

## Evidence index

- EVIDENCE/L3b-collectible-extract/block28_selector_and_err.txt
- L7 shared signature S-06

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "the controlling app names the creator"
```

Cross-links: Only L3b block using the Smart ASA mock; independent of RC-004.
