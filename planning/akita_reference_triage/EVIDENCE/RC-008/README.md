# Evidence for RC-008 — RafflePlugin gated ALGO enter emits inner group [payment, gate, raffle] instead of [gate, payment, raffle]

- **Lane(s):** L3c
- **Affected entries (1):** 75
- **Classification:** TRUE parity defect — hand-written port inner transaction order
- **Owner:** tests/puya_parity/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:387-430 (same order issue in gated ALGO add at :535-547)
- **Confidence:** High

## Root cause

The port emits the gated ALGO inner group as `[payment, gate, raffle]`; reference emits `[gateTxn, payment, raffle]`. The deployed child `gatedEnter` asserts GroupIndex-2 is the gate ApplicationCall (`pushint 6; ==; assert` at pc=2634); puya-rs supplies the payment (TypeEnum=1) there and traps. Apply the same ordering fix to gated ALGO `add`.

## Evidence index

- EVIDENCE/L3c-misc-logic-eval/block75-raffle-plugin-gated-order.md

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "P2-REF-02"
```

Cross-links: Also latent in gated add path; independent of RC-001 (creation C1) and RC-006 (err surface).
