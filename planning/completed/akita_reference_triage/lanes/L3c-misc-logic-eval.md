# L3c-misc-logic-eval

Status: COMPLETE (investigation only)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence snippets are in `../EVIDENCE/L3c-misc-logic-eval/`; scratch tooling is
under `target/triage/l1c_l3c/`.

## Summary of proposed RCs

| RC (provisional) | Blocks | Primary finding | Owner | Confidence |
|---|---|---|---|---|
| `RC-L3c-01` | 17, 62 | Router selector-miss `err` folded into `assert false` (`assert failed pc=189`) | `puya` IR optimizer `simplify_control_ops` / router lowering | high |
| `RC-L3c-02` | 31 | Wrong fixture constant `INFERENCE_ATTESTATION_MBR=31_700` vs reference `34_900`; `setAttestation` rejects correct payment with `errInbp` | puya-rs parity fixture `akita_social_other/common.rs` | high |
| `RC-L3c-03` | 75 | RafflePlugin gated ALGO `enter` emits inner group `[pay, gate, raffle]` instead of `[gate, pay, raffle]`; deployed child asserts `GroupIndex-2 == appl` | puya-rs parity fixture `akita_raffle_plugin` | high |
| `RC-L3c-04` | 110 | Test passes 48-byte `(uint64,address,uint64)` where 16-byte `SubscriptionConsensusConfig` expected; reference `decodeArc4` is lenient, puya-rs asserts `len == 16` | reference test fixture (stale input) / decoder strictness parity | high |

---

## Dossier 1 — RC-L3c-01 (blocks 17 & 62): K6 accepted-break rejection uses `assert failed` instead of `err opcode executed`

- **ID / tests:**
  - Block 17 — `tests/compat/compat.e2e.spec.ts > ... > B5. raffle ... > K6 (accepted break): the May plugin's newRaffle has no route on the upgraded RaffleFactory (err opcode), and nothing is created`.
    Contract/group: `akita_raffle_factory` (new factory app 28825) called by the
    May plugin (app 30838).
  - Block 62 — `smart_contracts/raffle/principal.e2e.spec.ts > Raffle principal resolution (§6.8) > creation: seller_referrer > K6: the DEPLOYED creation selectors have no route on the new factory (err opcode); nothing is created`.
    Contract/group: `akita_raffle_factory` (new factory app 48680) called
    directly with `DEPLOYED_NEW_RAFFLE` selector.
- **Minimal reproduction:**
  - Compile: `PUYA_PARITY_FILTER=akita_raffle_factory cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture`.
  - Frozen suite:
    ```bash
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run tests/compat/compat.e2e.spec.ts -t "K6 \\(accepted break\\)"'
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/raffle/principal.e2e.spec.ts -t "K6: the DEPLOYED creation selectors"'
    ```
  - Preconditions: frozen overlay/clients; deployed May `RafflePlugin` fixture for
    block 17; `universe.raffleFactory` new puya-rs factory.
- **Observed failure:**
  - Block 17: `AssertionError: expected [Function] to throw error matching /err opcode executed/ but got '... inner tx 2 failed: ... assert failed pc=189. Details: app=28825, pc=189, opcodes=bz label7; label9:; intc_1 // 1; label12:; assert; label14:. Details: app=30838, pc=879, ... itxn_submit'`.
  - Block 62: `AssertionError: expected [Function] to throw error matching /err opcode executed/ but got '... assert failed pc=189. Details: app=48680, pc=189, opcodes=bz label7; label9:; intc_1 // 1; label12:; assert; label14:'`.
  - Static mapping of puya-rs `akita_raffle_factory.approval.teal`: PC 185
    `bz main_trait_dispatch_next@186`, PC 188 `intc_1 // 1`, PC 189 `assert`
    (mapped to the generated contract router at `src/lib.rs:49`), PC 190
    `intc_1; return`. Unknown selector -> all trait dispatches return false ->
    `intc_0; b main_block@29` -> `assert(0)` at PC 189 -> `assert failed`.
- **Expected behavior:** The tests deliberately pin an **accepted K6 break**
  (creation shim removed): the factory must reject the deployed selector and
  create nothing. The assertion expects rejection via `/err opcode executed/`
  (`compat.e2e.spec.ts:627-657`; `principal.e2e.spec.ts:227-252`, including the
  second `DEPLOYED_NEW_PRIZE_BOX_RAFFLE` selector check). Reference Puya-TS
  `RaffleFactory.approval.teal` routes unmatched selectors to `err` (lines
  29-39 and 55-67). Functional state outcome is identical (revert, zero created
  apps/assets unchanged); only the failure opcode differs.
- **Comparison evidence:** `.../EVIDENCE/L3c-misc-logic-eval/block17-62-router-err-vs-assert.md`
  (puya-rs TEAL/source-map excerpt, reference TEAL excerpt, test expectations).
  The folding happens in `puya/crates/puya-ir/src/optimize/control_op_simplification.rs`
  (`simplify_control_ops`, `"inlining condition branch to err block into an assert false"`),
  run as part of `ssa.opt` in `puya_backend/pipeline.rs`; it turns the
  `abort()`/`Fail{explicit:true}` (`err`) reject block into an `Assert` node.
- **Attribution:** True opcode-level parity defect; owner is the shared Puya IR
  optimizer pass (or router/`abort` lowering if explicit `err` must be preserved).
  Not a functional contract behavior bug. Confidence: **high**.
- **Candidate validation:** In a throwaway build set
  `PUYA_OPT_LEVEL=0` (or disable `simplify_control_ops` in a private copy) for
  `akita_raffle_factory` and check PC 189 in `approval.teal` becomes `pushbytes
  "ERR:..."`/`err` (or at least `err` instead of `assert`), then re-run only
  blocks 17/62. Confirm reference reporter behavior remains `err opcode executed`.

---

## Dossier 2 — RC-L3c-02 (block 31): InferenceNetwork `setAttestation` rejects correct MBR (`errInbp`)

- **ID / tests:** Block 31 — `smart_contracts/inference/inference.e2e.spec.ts > InferenceNetwork > providers > the owner can publish an attestation and change metadata, nobody else can`.
  Contract/group: `akita_inference_network` (`tests/puya_parity/akita_social_other/akita_inference_network/Cargo.toml`).
- **Minimal reproduction:**
  - Compile: `PUYA_PARITY_FILTER=akita_inference_network cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture`.
  - Frozen suite:
    ```bash
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/inference/inference.e2e.spec.ts -t "the owner can publish an attestation"'
    ```
- **Observed failure:** `logic eval error: err opcode executed. Details: app=43915, pc=4920, opcodes=bytec 21 // "ERR:errInbp"; log; err`.
  PC 4920 maps to `require_storage_payment_58_block@9` (TEAL line 2842);
  `setAttestation` route (TEAL lines 1580-1608) calls
  `require_storage_payment(payment, cost)` where `cost` is selected from
  `31700` / `0` based on `box_len` (line 1600 `pushint 31700`).
  The stranger call at test line 228 passes `errInow`; the **owner** call at
  test line 231 fails because `require_storage_payment` compares
  `payment.amount` (test pays `ATTESTATION_MBR = 34900`) against `amount = 31700`.
- **Expected behavior:** Owner `setAttestation` pays `ATTESTATION_MBR =
  2_500 + 400*(9+8+32+32) = 34_900` (`inference.e2e.spec.ts:30,230-232`) and succeeds;
  reference `constants.ts:37` defines `INFERENCE_ATTESTATION_MBR` to the same
  34_900, and reference `InferenceNetwork.approval.teal` line 1840 pushes
  `pushint 34900` in `setAttestation`.
- **Comparison evidence:** `.../EVIDENCE/L3c-misc-logic-eval/block31-inference-attestation-mbr.md`.
  puya-rs `tests/puya_parity/akita_social_other/common.rs:135` has
  `INFERENCE_ATTESTATION_MBR = 31_700` — it omits the `+8` bytes for the
  `uint64 kind` field (`2_500 + 400*(9+32+32) = 31_700`) versus reference
  `2_500 + 400*(9+8+32+32) = 34_900`.
- **Attribution:** True parity fixture bug (wrong constant in the Rust port);
  owner `tests/puya_parity/akita_social_other/common.rs` (and any other port
  constant typo check). Confidence: **high**. Expected-vs-bug: **bug**.
- **Candidate validation:** Static constant arithmetic is decisive; optionally
  patch `INFERENCE_ATTESTATION_MBR` to `34_900` in a private copy, rebuild
  `akita_inference_network`, and re-run the single inference test; or compare
  `pushint 31700` vs `pushint 34900` directly in TEAL.

---

## Dossier 3 — RC-L3c-03 (block 75): RafflePlugin gated `enter` inner-tx order

- **ID / tests:** Block 75 — `smart_contracts/raffle/principal.e2e.spec.ts > Raffle principal resolution (§6.8) > P2-REF-02: the v3 plugin on a DEPLOYED child > a deployed raffle (no seller_referrer, gates on Txn.sender) is entered through the legacy ABI`.
  Contract/groups: `akita_raffle_plugin` (app 50101) + deployed MainNet
  `Raffle` child (app 50123, program from
  `raffle/compat/deployed/Raffle.arc56.json`).
- **Minimal reproduction:**
  - Compile: `PUYA_PARITY_FILTER=akita_raffle_plugin cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture`.
  - Frozen suite:
    ```bash
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/raffle/principal.e2e.spec.ts -t "P2-REF-02"'
    ```
  - Preconditions: legacy deployed factory/child fixtures, v3 plugin created with
    `factory: legacy.appId`; `v3Enter` passes `args: [EMPTY_ARG]` so the plugin
    takes the gated path, and the deployed child (ALGO ticket, no
    `seller_referrer`) takes the legacy gated ALGO branch.
- **Observed failure:** `logic eval error: inner tx 2 failed: logic eval error: assert failed pc=2634. Details: app=50123, pc=2634, opcodes=pushint 6; ==; assert. Details: app=50101, pc=1262, ... itxn_submit`.
  Disassembly of the deployed child bytecode at PC 2623-2646 checks
  `gtxns GroupIndex-2 TypeEnum == 6` (ApplicationCall) then
  `gtxns GroupIndex-1 TypeEnum == 1` (Payment). puya-rs plugin emits inner
  transactions in order **`[payment, gate ApplicationCall, raffle call]`**
  (`akita_raffle_plugin/src/lib.rs:396-430`; TEAL lines 1210 payment,
  1268 gate, 1287 raffle, shared submit at line 692 = PC 1262). Thus
  `GroupIndex-2` is the payment (`TypeEnum 1`), not the gate (`6`), so the first
  assert at PC 2634 fails. `app=50101` is the puya-rs `RafflePlugin`; PC 1262 is
  the shared `itxn_submit` at `main_block@722` (TEAL line 692).
- **Expected behavior:** Reference `RafflePlugin` v3 (`contract.algo.ts:358-395`)
  constructs `gateTxn` and `payment`, then submits `abiCall<...legacyGatedEnter>(
  { args: [gateTxn, payment, marketplace] })`; reference artifact
  `RafflePlugin.approval.teal:1120-1192` emits `[gate itxn_begin, payment
  itxn_next, raffle itxn_next, submit]`, satisfying the deployed child checks.
  The test expects the entry to succeed and `entriesByAddress` box to be set
  (`principal.e2e.spec.ts:548-579`).
- **Comparison evidence:** `.../EVIDENCE/L3c-misc-logic-eval/block75-raffle-plugin-gated-order.md`.
  Also note Rust `RafflePlugin::add` gated ALGO branch
  (`akita_raffle_plugin/src/lib.rs:535-547`) has the same reversed
  `emit_payment` then `emit_gate_call` order, so it will fail analogous
  `GroupIndex` checks too.
- **Attribution:** True parity defect in the **puya-rs fixture** inner-tx
  construction order for gated ALGO `enter` (and `add`), not the compiler/router.
  Confidence: **high**. Expected-vs-bug: **bug**.
- **Candidate validation:** In a private copy swap the two calls in the gated
  ALGO branch to emit gate first (`emit_gate_call(true, ...)`), then payment
  (`emit_payment(false, ...)`), keep raffle last, rebuild plugin, and re-run
  P2-REF-02. Alternatively inspect reference plugin TEAL lines 1120-1192 vs ours
  TEAL lines 1207-1299 (already decisive).

---

## Dossier 4 — RC-L3c-04 (block 110): SubscriptionGuildConsensus create rejects test's 48-byte config

- **ID / tests:** Block 110 — `smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts > Guild factory > deploys and permanently binds fixed-signer and subscription consensus programs`.
  Contract/group: `akita_subscription_guild_consensus`
  (`tests/puya_parity/akita_arc58_guild_consensus/akita_subscription_guild_consensus/Cargo.toml`),
  invoked via `GuildFactory` (`akita_arc58_guild_factory`) -> `GuildConsensusFactory`
  (`akita_guild_consensus_factory`).
- **Minimal reproduction:**
  - Compile: `PUYA_PARITY_FILTER=akita_subscription_guild_consensus cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture`
    (plus guild factory/consensus factory artifacts if rebuilding chain).
  - Frozen suite:
    ```bash
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts -t "deploys and permanently binds fixed-signer and subscription consensus programs"'
    ```
- **Observed failure:** `inner tx 1 failed: inner tx 0 failed: assert failed pc=2613. Details: app=97138, pc=2613, opcodes=pushint 16; ==; assert. Details: app=97063, pc=377 ... itxn_submit. Details: app=97065, pc=542 ... itxn_submit`.
  Call chain: GuildFactory app 97065 (PC 542 = `newGuild` consensus call submit)
  -> GuildConsensusFactory app 97063 (PC 377 = `new_consensus` create-app submit)
  -> new `SubscriptionGuildConsensus` app 97138. The failing test call is the
  second `mintGuild` at `factory.e2e.spec.ts:203-207` with
  `governanceConfig = encodeAbi('(uint64,address,uint64)', [1n, creator, 1n])`
  (48 bytes).
  `akita_subscription_guild_consensus.approval.teal` PC 2613 = TEAL line 1502
  `assert` after `pushint 16; ==` in route `create(byte[])` (lines 1482-1510).
  Source map for PC 2610/2612 points to
  `crates/akita_arc58_guild_consensus/akita_subscription_guild_consensus/src/../../common.rs:462`
  (`#[arc4_struct] SubscriptionConsensusConfig`), i.e. the generated
  `Arc4Codec::arc4_decode` static-struct length check.
- **Expected behavior:** Contract source `create(governanceConfig)` decodes
  `SubscriptionConsensusConfig = { subscriptions: uint64, minimumApprovals: uint64 }`
  = **16 bytes** (`arc58/guilds/core/types.ts:145-148`; Rust port
  `common.rs:462-467`), and the test was intended to pass a subscription
  config (other tests use helper `subscriptionConfig(...)` =
  `encodeAbi('(uint64,uint64)', ...)`, `test-helpers.ts:382-383`). The test line
  206 appears stale: it passes a 48-byte tuple with an extra address. Reference
  Puya-TS artifact `SubscriptionGuildConsensus.approval.teal:1666-1745`
  validates only the outer ARC-4 `byte[]` header and then reads fields at raw
  offsets 2 and 10 **without** asserting the inner struct length is 16;
  puya-rs `Arc4Codec::arc4_decode` asserts `len == 16` at PC 2613, so it rejects
  the 48-byte input.
- **Comparison evidence:** `.../EVIDENCE/L3c-misc-logic-eval/block110-subscription-config-decode.md`.
- **Attribution:** Reference test/fixture input mismatch (stale 48-byte config)
  exposed by stricter puya-rs `arc4_decode` validation; reference passes only
  because its `decodeArc4<Struct>` is lenient. Not an accepted K6 break and not
  a subscription consensus logic defect. Confidence: **high**. Expected-vs-bug:
  **test/fixture bug** (with a secondary parity question: should puya-rs
  `arc4_decode` match Puya-TS leniency for runtime `decodeArc4`?).
- **Candidate validation:** In a private test copy replace line 206 with
  `encodeAbi('(uint64,uint64)', [1n, 1n])` (or `subscriptionConfig(1n, 1n)`) and
  re-run the test; it should create the consensus app and pass. Separately, check
  whether reference `decodeArc4<Struct>` intentionally omits static length
  checks (compare reference `FixedSignerGuildConsensus.create` too) before
  deciding whether to relax `Arc4Codec::arc4_decode`.
