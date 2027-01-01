# L5c-marketplace-typeerror

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence: `../EVIDENCE/L5c-marketplace-typeerror/blocks-39-40-marketplace-typeerror.txt`.

## Assigned baseline entries — all covered

| Block | Spec | Test | Primary error (baseline) | Proposed RC | Classification |
|---:|---|---|---|---|---|
| 39 | `smart_contracts/marketplace/marketplace.e2e.spec.ts` | Marketplace SDK > MarketplaceSDK > getListing() > should return ListingSDK for existing listing | TypeError: Cannot read properties of undefined (reading 'client') | RC-L5C-01 (downstream of L1a) | Test-state consequence of C1 block 38 |
| 40 | `smart_contracts/marketplace/marketplace.e2e.spec.ts` | Marketplace SDK > MarketplaceSDK > purchase() > should allow purchasing with ALGO | TypeError: Cannot read properties of undefined (reading 'client') | RC-L5C-01 (downstream of L1a) | Same |

## Dossier RC-L5C-01 — Blocks 39 & 40 (undefined `listingSDK` after failed `list()`)

- **ID / tests**:
  - Block 39: `smart_contracts/marketplace/marketplace.e2e.spec.ts` > "Marketplace SDK > MarketplaceSDK > getListing() > should return ListingSDK for existing listing" (fails at line 179 reading `listingSDK.client.appId`).
  - Block 40: same spec > "Marketplace SDK > MarketplaceSDK > purchase() > should allow purchasing with ALGO" (fails at line 196 reading `listingSDK.client.appId`).
  - Contract group: `akita_marketplace` (`marketplace/Marketplace`, `marketplace/Listing`). Generated clients are from the overlaid puya-rs ARC-56 artifacts (no separate client-generation failure observed).
- **Minimal reproduction:** Targeted marketplace e2e scope on LocalNet with fresh state: `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/marketplace/marketplace.e2e.spec.ts` (baseline run: block 38 fails first, then blocks 39 and 40 raise TypeError in the same file). Static reproduction is direct from the test file and baseline output.
- **Observed failure:** Both tests evaluate `listingSDK.client` where `listingSDK` is `undefined`. `listingSDK` is a module-scope `let listingSDK: ListingSDK` (spec line 42) assigned only by the earlier `list()` test:
  `marketplace.e2e.spec.ts:148-175` `listingSDK = await akitaUniverse.marketplace.list({...})`.
  That earlier test is baseline block 38 and fails before returning:
  `Error: Resource discovery failed: transaction GQSMGIWPLLZNGXVEJBTGJQRFKBPNSXM5SH4A6KZFQS6DPHLJBXXQ: logic eval error: too many application args. Details: app=76264, pc=5797, opcodes=itxn_field ApplicationArgs; frame_dig -2; itxn_field ApplicationArgs`.
- **Expected behavior:** When the listing is created successfully, `listingSDK` is an instance of `ListingSDK` and `listingSDK.client.appId` exists; `getListing()` returns `ListingSDK` for that app id and `purchase()` uses it as the listing app id.
- **Comparison evidence:** `EVIDENCE/L5c-marketplace-typeerror/blocks-39-40-marketplace-typeerror.txt`. The same C1 failure (app=76264, pc=5797, `too many application args`) hits BOTH `list()` (block 38), `ListingSDK` beforeAll/describe (block 3), and all audit-regression listing tests (blocks 42-50), all in the same marketplace spec. No artifact/client generation fault is specific to `getListing`/`purchase`; the generated client classes were rebuilt and exist (`ListingSDK` is imported/constructed normally elsewhere in reference artifacts). Correlation with L5b block 51: MKT-09 also depends on prior listing tests completing (Rewards opt-in), confirming the same state-ordering effect.
- **Attribution:** Downstream test-state consequence of L1a/C1 `too many application args` in marketplace listing creation (`itxn_field ApplicationArgs` at app=76264 pc=5797). Not a generated-client or `getListing`/`purchase` implementation bug. **Expected vs bug:** DOWNSTREAM OF L1a (no separate fix for L5c). **Confidence:** high. **Cross-lane:** L1a block 38 (and blocks 3, 41-50); L5b block 51.
- **Candidate validation:** Fix/reproduce L1a C1 for `list()` first in a private workdir/state; once block 38 succeeds `listingSDK` is assigned and blocks 39/40 execute without accessing undefined. No artifact/client change is required for the TypeError itself.
