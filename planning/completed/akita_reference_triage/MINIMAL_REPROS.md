# Minimal Reproduction Commands (per RC)

All LocalNet/Vitest commands use the frozen Phase 0 workdir and must be serialized with the shared lock (`BASELINE.md`). `run_akita_reference_tests.py --skip-overlay --skip-build` runs Vitest inside `target/akita-ref-tests/projects/akita-sc` without mutating the overlay or regenerating clients. Direct Vitest form (equivalent, also under the lock):

```bash
flock /tmp/akita-localnet.lock bash -c \
  'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run <spec> -t "<filter>"'
```

Compile a contract artifact if a fresh puya-rs build is needed (run from repo root; note backend fingerprint caveat in AGENTS.md):

```bash
PUYA_PARITY_FILTER=<contract_id> cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture
```

The Phase 0 frozen artifacts in `target/test-out/puya_parity/` already match the current backend build (see `BASELINE.md`), so the commands below reproduce the baseline without recompiling.


## RC-001 — Hand-written Akita port inner app calls omit ARC-4 >15-argument packed-tail encoding

Affected entries: 2, 3, 4, 5, 11, 16, 18, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 60, 61, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 113, 114, 115, 116, 117, 118, 119, 120, 123

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/marketplace/marketplace.e2e.spec.ts -t "should create a new ASA listing"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/raffle.e2e.spec.ts -t "should create a new ALGO ticket raffle"
```

Expected baseline effect: TRUE parity defect — hand-written port fixture code (not compiler/SDK/macros/ARC-56/client)

## RC-002 — Trait-provided UpdateApplication methods are routed after the concrete router's default NoOp OnCompletion guard

Affected entries: 9, 10, 13, 14, 30, 97, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts -t "should upgrade AuctionFactory to MockAuctionFactory"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/update-akita-dao.e2e.spec.ts -t "Meta upgrades require DAO authorization"
```

Expected baseline effect: TRUE parity defect — puya-macros concrete-router dispatch order

## RC-003 — Meta currentRecordRevision reads the whole >4 KB record box with box_get instead of box_extract

Affected entries: 6, 7, 52, 53, 54, 55, 56, 57, 58, 59, 121

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-audit.e2e.spec.ts -t "ALG-03: response loss"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/meta/records.e2e.spec.ts -t "stores payload lengths 4094"
```

Expected baseline effect: TRUE parity defect — hand-written port translation (secondary SDK ergonomics gap for box_extract field projection)

## RC-004 — CollectibleVariations writer-set decode uses extract(1, 33) off-by-one instead of slice(1, 33)

Affected entries: 21, 22, 23, 24, 25, 26, 27, 29

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "Meta writer sets"
```

Expected baseline effect: TRUE parity defect — hand-written port translation off-by-one

## RC-005 — CollectibleVariations Smart ASA get_asset_config ABI declaration uses uint64 selector instead of asset selector

Affected entries: 28

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "the controlling app names the creator"
```

Expected baseline effect: TRUE parity defect — hand-written port ABI declaration

## RC-006 — Router selector-miss explicit err is folded into assert failed (error-surface parity)

Affected entries: 17, 62

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "K6: the DEPLOYED creation selectors"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/compat/compat.e2e.spec.ts -t "K6 (accepted break)"
```

Expected baseline effect: TRUE opcode-level parity defect (behavioral rejection/no-creation is correct, but expected `/err opcode executed/` surfaces as `assert failed pc=189`)

## RC-007 — InferenceNetwork INFERENCE_ATTESTATION_MBR port constant is 31_700 instead of 34_900

Affected entries: 31

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/inference/inference.e2e.spec.ts -t "the owner can publish an attestation"
```

Expected baseline effect: TRUE parity defect — hand-written port constant

## RC-008 — RafflePlugin gated ALGO enter emits inner group [payment, gate, raffle] instead of [gate, payment, raffle]

Affected entries: 75

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "P2-REF-02"
```

Expected baseline effect: TRUE parity defect — hand-written port inner transaction order

## RC-009 — SubscriptionGuildConsensus strict 16-byte struct decode rejects stale 48-byte test config input

Affected entries: 110

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts -t "deploys and permanently binds fixed-signer and subscription consensus programs"
```

Expected baseline effect: Reference test/fixture stale input exposed by stricter ARC-4 decoder; decoder-strictness parity question (not contract logic bug, not an accepted K6 break)

## RC-010 — Staking port reclaim_app_stake pays the Staking app itself instead of the caller pool

Affected entries: 92

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/staking-pool/staking-pool.e2e.spec.ts -t "a sponsored SOFT pool entry returns"
```

Expected baseline effect: TRUE parity defect — hand-written port logic

## RC-011 — AuctionPlugin approval exceeds 4096 B (4118 B vs reference 3809 B)

Affected entries: 20

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child"
```

Expected baseline effect: TRUE puya-rs codegen/size defect

## RC-012 — Guild approval codegen bloat (14,605 B vs 12,958 B) crosses read-budget and one-group chunk thresholds

Affected entries: 109, 112, 124, 125

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts -t "executes only the exact voted Guild update group"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts -t "plans the factory upgrade"
```

Expected baseline effect: TRUE puya-rs codegen/size defect

## RC-013 — FixedSignerGuildConsensus opcode-cost bloat (14,072 vs 11,291) requires 18 resource carriers (max 16)

Affected entries: 111

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts
```

Expected baseline effect: TRUE puya-rs codegen efficiency/opcode-cost defect

## RC-014 — Exact bytecode size/hash and program-page threshold pins differ from Puya-TS

Affected entries: 19, 126

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal-abi.test.ts
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts -t "the DAO upgrades itself"
```

Expected baseline effect: EXPECTED pin / size-threshold consequence of larger puya-rs codegen (not a behavioral/ABI mismatch)

## RC-015 — AbstractedAccount omits create-time initialization of GlobalState initialValue (rekey_index=0)

Affected entries: 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 122

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/account/agent-delegation.e2e.spec.ts -t "safe-denies expiry in both preflight and execution"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/nfd/auto-renew.e2e.spec.ts -t "purchase rejects a seller price raised above maxPrice"
```

Expected baseline effect: TRUE parity defect — hand-written port missing implicit GlobalState(initialValue) write

## RC-016 — ARC-56 state.maps.box.types omits legacy `desc` field

Affected entries: 8

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-consumers.e2e.spec.ts -t "Meta retains legacy operations"
```

Expected baseline effect: TRUE ARC-56 metadata parity gap for this test (desc is optional in ARC-56 but pinned by the legacy Meta consumer test)

## RC-017 — Reference harness static TEAL parsers assume Puya-TS textual conventions (route tables, comments, labels)

Affected entries: 15, 91, 93, 94, 95, 96

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/compat/compat-static.test.ts -t "the working-tree TEAL facts describe the artifact byte code"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/subscriptions/guild-consensus-abi.test.ts
```

Expected baseline effect: Harness/reference-parser issue (puya-rs ABI routes/logic are correct; tests parse TEAL text)

## RC-018 — puya-rs ARC-56 artifacts omit compilerInfo (mixed-compiler manifest error)

Affected entries: 1

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/release-manifest.test.ts
```

Expected baseline effect: TRUE ARC-56 metadata packaging omission (reference release-manifest test expects compilerInfo)

## RC-019 — Frozen reference workdir copy lacks valid `.git`, so `git ls-files *.ts` fails

Affected entries: 12

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/plugin-index.test.ts
```

Expected baseline effect: Harness/environment issue (not a compiler/artifact defect)
