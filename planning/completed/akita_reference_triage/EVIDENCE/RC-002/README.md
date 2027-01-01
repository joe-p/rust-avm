# Evidence for RC-002 — Trait-provided UpdateApplication methods are routed after the concrete router's default NoOp OnCompletion guard

- **Lane(s):** L2
- **Affected entries (18):** 9, 10, 13, 14, 30, 97, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138
- **Classification:** TRUE parity defect — puya-macros concrete-router dispatch order
- **Owner:** crates/puya-macros/src/contract.rs (`emit_router_body` / `emit_grouped_abi_dispatch` vs trait dispatch `__puya_contract_trait_dispatch_*`)
- **Confidence:** High

## Root cause

All 18 entries are the same router-order failure. Target contracts declare `update(string)void` with `allow_actions=["UpdateApplication"]` in a shared `#[puya_sdk::contract]` trait, not in the concrete contract impl. The concrete approval router emits the default `txn OnCompletion; !; assert` (NoOp guard) before its fallback to `__puya_contract_traits_dispatch_*`; the UpdateApplication inner call therefore fails the NoOp guard before trait dispatch can reach the correct `OnCompletion == 4` route. Trait dispatch already contains the update route, and ARC-56 `actions.call=["UpdateApplication"]` matches reference. Reference Puya-TS flattens inherited methods and routes `update` before the default guard. Blocks 13/14 and 130 are downstream assertions masking this same trap.

## Evidence index

- all files from EVIDENCE/L2-dao-oncompletion
- L7 `update-route-order.tsv` (20 of 25 update contracts route only inside trait dispatch after top guard)

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts -t "should upgrade AuctionFactory to MockAuctionFactory"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/update-akita-dao.e2e.spec.ts -t "Meta upgrades require DAO authorization"
```

Cross-links: Explicitly contract-defined update (e.g. akita_abstracted_account) routes correctly and is a positive control. Latent in other trait-update artifacts (guild consensus factory, raffle, social graph/impact/moderation, hyper_swap, staking).
