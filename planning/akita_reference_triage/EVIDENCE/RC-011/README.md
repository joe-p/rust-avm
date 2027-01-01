# Evidence for RC-011 — AuctionPlugin approval exceeds 4096 B (4118 B vs reference 3809 B)

- **Lane(s):** L4
- **Affected entries (1):** 20
- **Classification:** TRUE puya-rs codegen/size defect
- **Owner:** rustc_codegen_puya / puya-macros / SDK inlining (notably dedicated trait-dispatch emission ~213 B in AuctionPlugin plus general inlined SDK/ABI expansion)
- **Confidence:** High (cause), medium-high (share split)

## Root cause

AuctionPlugin approval is 4118 B with extraProgramPages=1, 22 B over the 4096 B limit; reference is 3809 B (+309 B). Traits/trait-dispatch emission accounts for ~213 B locally (__puya_contract_trait_dispatch_0/1 plus duplicated main/create fallback); remaining growth is general SDK/ABI expansion. Validate with a throwaway direct-routing build expected <=4096 B.

## Evidence index

- EVIDENCE/L4-resource-limits/block20-auction-plugin.md
- L7 program-size table and hot blocks

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child"
```

Cross-links: Same codegen-size family as RC-012/RC-013; distinct contract and threshold; related trait-dispatch shape to RC-002.
