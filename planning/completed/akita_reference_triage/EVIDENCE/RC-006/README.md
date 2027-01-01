# Evidence for RC-006 — Router selector-miss explicit err is folded into assert failed (error-surface parity)

- **Lane(s):** L3c
- **Affected entries (2):** 17, 62
- **Classification:** TRUE opcode-level parity defect (behavioral rejection/no-creation is correct, but expected `/err opcode executed/` surfaces as `assert failed pc=189`)
- **Owner:** puya IR optimizer `simplify_control_ops` / router lowering preserving explicit Fail/err branches
- **Confidence:** High

## Root cause

For missing-route K6 checks, reference RaffleFactory routes unmatched selectors to `err`; puya-rs optimizes the explicit Fail/err branch into `bz label7; intc_1; assert` at pc=189, so the test sees `assert failed` instead of `/err opcode executed/`. The missing route is still rejected and nothing is created, so this is a surface parity issue rather than a functional routing hole. Candidate validation: compare a throwaway PUYA_OPT_LEVEL=0 / simplify_control_ops-disabled build.

## Evidence index

- EVIDENCE/L3c-misc-logic-eval/block17-62-router-err-vs-assert.md
- L7 shared signature S-09 (unknown-selector fallback assert vs err)

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "K6: the DEPLOYED creation selectors"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/compat/compat.e2e.spec.ts -t "K6 (accepted break)"
```

Cross-links: Related router shape to RC-002/RC-017 but distinct: RC-002 is OnCompletion ordering; RC-017 is harness parser assumption.
