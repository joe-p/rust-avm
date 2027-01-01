# Evidence for RC-001 — Hand-written Akita port inner app calls omit ARC-4 >15-argument packed-tail encoding

- **Lane(s):** L1a / L1b / L1c (+ downstream L5b block 51, L5c blocks 39-40)
- **Affected entries (65):** 2, 3, 4, 5, 11, 16, 18, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 60, 61, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 113, 114, 115, 116, 117, 118, 119, 120, 123
- **Classification:** TRUE parity defect — hand-written port fixture code (not compiler/SDK/macros/ARC-56/client)
- **Owner:** tests/puya_parity Akita port fixtures: akita_marketplace createListingChild (`akita_marketplace/src/lib.rs:246-299`, fields 279-296) and akita_raffle_factory create_child_app (`akita_raffle_factory/src/lib.rs:189-214`)
- **Confidence:** High

## Root cause

Marketplace `createListingChild` manually fields Listing.create's 17 ABI args as 17 separate `itxn_field ApplicationArgs` plus selector = 18 fields, instead of packing args 14..16 (`prizeAmount`, `sellerReferrer`, `float`) into one ARC-4 tail tuple in ApplicationArgs[15]. AVM traps at Marketplace pc=5797 (TEAL line 3440) on the 17th field. RaffleFactory `create_child_app` has the same defect: selector + 16 individual args = 17 fields for Raffle.create (16 ABI args), trapping at factory pc=2929 (TEAL line 1692). Both child routers (Listing and Raffle) already decode the packed-tail layout correctly, and ARC-56 signatures/selectors/generated TS clients match the reference. The same tail-packing pattern is present in 62 C1 entries; block 33's expected `errPrlo` is masked by the trap, and blocks 39/40/51 are downstream test-state consequences of the failed Marketplace list().

## Evidence index

- all files from EVIDENCE/L1a-marketplace-args, EVIDENCE/L1b-raffle-args, EVIDENCE/L1c-other-args
- L7 shared signature S-01 and hot blocks `akita_marketplace@5797` / `akita_raffle_factory@2929`

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/marketplace/marketplace.e2e.spec.ts -t "should create a new ASA listing"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/raffle.e2e.spec.ts -t "should create a new ALGO ticket raffle"
```

Cross-links: Also check `akita_auction_factory` as a positive control (already packs its tail via `tail.arc4_encode()`).
