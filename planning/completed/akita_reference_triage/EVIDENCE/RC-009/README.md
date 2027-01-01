# Evidence for RC-009 — SubscriptionGuildConsensus strict 16-byte struct decode rejects stale 48-byte test config input

- **Lane(s):** L3c
- **Affected entries (1):** 110
- **Classification:** Reference test/fixture stale input exposed by stricter ARC-4 decoder; decoder-strictness parity question (not contract logic bug, not an accepted K6 break)
- **Owner:** Reference harness test input (`factory.e2e.spec.ts:206` passes 48-byte `(uint64,address,uint64)`) vs puya-rs `Arc4Codec::arc4_decode` fixed-struct len check (`akita_arc58_guild_consensus/common.rs:462` / compiled pc=2613)
- **Confidence:** High

## Root cause

The test builds a 48-byte `encodeAbi("(uint64,address,uint64)", ...)` and passes it where `SubscriptionConsensusConfig` is a 16-byte `(uint64,uint64)` struct. Reference `decodeArc4<Struct>` validates the outer dynamic header then reads the first 16 bytes leniently; puya-rs `Arc4Codec::arc4_decode` asserts `len == 16` (`pushint 16; ==; assert` at pc=2613) and traps. Validate with a private test-copy using `(1n,1n)`; and decide whether runtime decode strictness should match Puya-TS leniency.

## Evidence index

- EVIDENCE/L3c-misc-logic-eval/block110-subscription-config-decode.md
- L7 shared signature S-08

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts -t "deploys and permanently binds fixed-signer and subscription consensus programs"
```

Cross-links: Potential broader strictness parity question only if other contracts receive oversized runtime ABI payloads.
