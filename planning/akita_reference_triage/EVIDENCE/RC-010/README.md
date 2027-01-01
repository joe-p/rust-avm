# Evidence for RC-010 — Staking port reclaim_app_stake pays the Staking app itself instead of the caller pool

- **Lane(s):** L4
- **Affected entries (1):** 92
- **Classification:** TRUE parity defect — hand-written port logic
- **Owner:** tests/puya_parity/akita_staking/akita_staking/src/lib.rs:1019 (`current_application_address()` should be `caller_application_address()`)
- **Confidence:** High

## Root cause

`reclaim_app_stake` pays `global::current_application_address()` (the Staking app account) rather than `caller_application_address()` (the StakingPool that owned the stake). Reference Staking.approval.teal uses `Global.callerApplicationAddress` (line ~3666; puya-rs has zero occurrences). The pool fails to receive the 34,900 µAlgo `APP_STAKES_MBR`, ending at 65,100 µAlgo < 100,000 min balance during Resource discovery.

## Evidence index

- EVIDENCE/L4-resource-limits/block92-staking-reclaim.md

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/staking-pool/staking-pool.e2e.spec.ts -t "a sponsored SOFT pool entry returns"
```

Cross-links: Not a size/funding precondition; repro account KOMO... is the 4-box pool app after the failed simulation.
