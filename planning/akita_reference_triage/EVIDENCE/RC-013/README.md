# Evidence for RC-013 — FixedSignerGuildConsensus opcode-cost bloat (14,072 vs 11,291) requires 18 resource carriers (max 16)

- **Lane(s):** L4
- **Affected entries (1):** 111
- **Classification:** TRUE puya-rs codegen efficiency/opcode-cost defect
- **Owner:** rustc_codegen_puya / puya-macros / SDK inlining (ARC4 codec/member loop opcode cost)
- **Confidence:** High

## Root cause

FixedSignerGuildConsensus first addMembers(16) consumes 14,072 opcodes vs reference 11,291 (+2,781, +24.6%) with identical discovered resources (1 app, 17 boxes). It needs 18 vs 14 opcode carriers; since 1 + 18 > 16 txns, client raises `AccessListCapacityError: Access capacity requires 18 additional safe resource-carrier call(s)`. Program size is 6,327 vs 5,523 B (+804 B).

## Evidence index

- EVIDENCE/L4-resource-limits/block111-fixed-signer-opcodes.md
- EVIDENCE/L4-resource-limits/program-sizes.tsv

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts
```

Cross-links: Same codegen-efficiency family as RC-011/RC-012; controlled repro swaps only child FixedSigner approval to confirm 14 carriers with reference artifact.
