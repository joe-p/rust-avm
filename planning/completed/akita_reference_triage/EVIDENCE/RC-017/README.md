# Evidence for RC-017 — Reference harness static TEAL parsers assume Puya-TS textual conventions (route tables, comments, labels)

- **Lane(s):** L5b
- **Affected entries (6):** 15, 91, 93, 94, 95, 96
- **Classification:** Harness/reference-parser issue (puya-rs ABI routes/logic are correct; tests parse TEAL text)
- **Owner:** Akita reference harness static TEAL extractors (`teal-facts.ts`, `legacy-abi.test.ts`, `guild-consensus-abi.test.ts`) — or optionally emit compatible TEAL comments/labels
- **Confidence:** High

## Root cause

Block 15's route extractor sees 32/37 SocialPlugin methods because 5 inherited trait methods live in `__puya_contract_trait_dispatch_*` subroutines (`pushbytess ...; frame_dig -1; match`) rather than the top-level `txna ApplicationArgs 0` table; all 37 ARC-56 routes exist. Block 91 searches `\nlegacyTerms:` but puya-rs emits `legacy_terms_144:` (logic contains all pinned checks). Blocks 93-96 parse `pushbytes 0x... // method "sig"` followed by `itxn_field ApplicationArgs`; puya-rs emits bare `pushbytes 0x...` (no `// method` comments across all 93 artifacts), so call lists are empty even though actual TEAL has hinted newService (12 AppArgs), newServiceCost (3), activateService (1) with no legacy selectors.

## Evidence index

- EVIDENCE/L5b-metadata-abi-pins/block-15-compat-static-routes.txt
- EVIDENCE/L5b-metadata-abi-pins/block-91-legacy-terms-label.txt
- EVIDENCE/L5b-metadata-abi-pins/blocks-93-96-guild-subscriptions-abi.txt
- L7 shared signature S-10

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/compat/compat-static.test.ts -t "the working-tree TEAL facts describe the artifact byte code"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/subscriptions/guild-consensus-abi.test.ts
```

Cross-links: ABI/route functionality is correct; this is distinct from RC-006 (router error surface) and RC-002 (router action ordering).
