# Evidence for RC-012 — Guild approval codegen bloat (14,605 B vs 12,958 B) crosses read-budget and one-group chunk thresholds

- **Lane(s):** L4 (+ L5b block 124)
- **Affected entries (4):** 109, 112, 124, 125
- **Classification:** TRUE puya-rs codegen/size defect
- **Owner:** rustc_codegen_puya / puya-macros / SDK inlining (Guild approval size/opcode bloat)
- **Confidence:** High (causal chain), medium (exact codegen attribution split)

## Root cause

Guild approval is 14,605 B vs reference 12,958 B (+1,647 B, +12.7%). For blocks 109/112 this makes the read budget `(14609-8192)+292=6709 > 6144` supplied by 3 box references (reference: `(12962-8192)+292=5062`). The same size exceeds the 7*2026=14,182 B one-group upload threshold: planner totals 5 factory txns + 10 child txns + 2 = 17 > max 16, splits the factory/child groups, and triggers the ACCT-3 blocker/`Phase 2 refused` (blocks 124/125). Reference totals 16 txns and passes atomically. ARC-56 methods/schema match.

## Evidence index

- EVIDENCE/L4-resource-limits/block109-112-guild-read-budget.md
- EVIDENCE/L4-resource-limits/block125-guild-factory-group.md
- EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt
- EVIDENCE/L4-resource-limits/program-sizes.tsv

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts -t "executes only the exact voted Guild update group"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts -t "plans the factory upgrade"
```

Cross-links: Block 124/125 were initially routed to L5b metadata; evidence shows planner/size threshold, not metadata; block 126 is a separate AkitaDAO page threshold (RC-014).
