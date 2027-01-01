# Evidence for RC-015 — AbstractedAccount omits create-time initialization of GlobalState initialValue (rekey_index=0)

- **Lane(s):** L5a
- **Affected entries (12):** 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 122
- **Classification:** TRUE parity defect — hand-written port missing implicit GlobalState(initialValue) write
- **Owner:** tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs (create() missing `rekey_index.set(0)` / #[puya_sdk::init]; SDK has no initialValue constructor)
- **Confidence:** High

## Root cause

Reference Puya-TS declares `rekeyIndex = GlobalState<uint64>({initialValue: 0, key: ...})` and emits an unconditional creation-time `app_global_put("rekey_index", 0)` before the router (reference AbstractedAccount.approval.teal lines 9-15). The puya-rs port declares plain `GlobalState<u64>` and never writes `rekey_index` in create or any init method; it only writes it later in verifyAuthAddress/rekeyToPlugin. After creation and rejected-only scenarios, `state.global.getAll().rekeyIndex` is undefined instead of 0n. ARC-56 schema/keys/client decoding match. Differential proof: cooldown variants that perform one successful invokeRaw (which writes rekey_index=0) pass; expiry variant fails.

## Evidence index

- all files from EVIDENCE/L5a-state-undefined
- L7 missing-global-inits.tsv (latent class also in Meta, Raffle, CollectibleVariations, StakingPool, SubscriptionGate)

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/account/agent-delegation.e2e.spec.ts -t "safe-denies expiry in both preflight and execution"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/nfd/auto-renew.e2e.spec.ts -t "purchase rejects a seller price raised above maxPrice"
```

Cross-links: Latent systemic class: audit other Akita ports for missing initialValue writes; not shared with L5b metadata issues.
