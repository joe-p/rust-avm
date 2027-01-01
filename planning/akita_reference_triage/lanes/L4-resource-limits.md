# L4-resource-limits

Status: **complete** (investigation only; no code/artifact changes)

Assigned entries: 20, 92, 109, 111, 112, 125. Evidence files:
`../EVIDENCE/L4-resource-limits/` (`program-sizes.tsv`, per-block dossiers, `commands-and-scratch.md`).
Proposed RC IDs below are lane-local; Phase 2 can remap to global `RC-###`.

## Summary classification

| Block | Proposed RC | Classification | Owner | Confidence |
|---:|---|---|---|---|
| 20 | `RC-L4-01` | **True puya-rs codegen/size defect** — AuctionPlugin approval 4118 B > 4096 B limit; reference 3809 B | `rustc_codegen_puya`/macro trait dispatch + SDK inlining | High (cause), med-high (share split) |
| 92 | `RC-L4-02` | **True contract-port logic defect** — `reclaim_app_stake` pays Staking itself, not caller pool; missing 34900 µAlgo return → pool drops to 65100 < 100000 min | `akita_staking` Rust port source (`lib.rs:1019`) | High |
| 109, 112 | `RC-L4-03` | **True puya-rs codegen/size defect** — Guild approval 14605 B vs reference 12958 B (+1647 B) pushes group read budget to 6709 > 6144 | `rustc_codegen_puya`/macro/SDK inlining | High (chain), medium (split) |
| 111 | `RC-L4-04` | **True puya-rs codegen efficiency/opcode-cost defect** — FixedSigner `addMembers(16)` consumes 14072 vs reference 11291 opcodes (+2781), needing 18 vs 14 carriers; 1+18 > 16 txn max | `rustc_codegen_puya`/macro/SDK inlining | High |
| 125 | `RC-L4-03` (same as 109/112) | **True puya-rs size defect** — Guild 14605 B exceeds 14182 B one-group chunk threshold; plan splits → ACCT-3 refusal. Not harness/ABI metadata | `rustc_codegen_puya`/macro/SDK inlining | High |
| (124) | `RC-L4-03` | Same blocker as 125 (cross-lane note for L5b) | same | High |

Cross-cutting program sizes (approval bytes; puya-rs vs Puya-TS reference, from `target/puya-parity-target/puya-unknown-unknown/release/*.approval.bin` and reference `*.arc56.json.byteCode.approval`):

| Contract | puya-rs | reference | delta |
|---|---:|---:|---:|
| AuctionPlugin | 4118 | 3809 | +309 (+8.1%) |
| Auction | 8562 | 8521 | +41 (+0.5%) |
| Guild | 14605 | 12958 | +1647 (+12.7%) |
| GuildFactory | 2637 | 2421 | +216 (+8.9%) |
| FixedSignerGuildConsensus | 6327 | 5523 | +804 (+14.6%) |
| StakingPool | 14096 | 13472 | +624 (+4.6%) |
| Staking | 7708 | 7302 | +406 (+5.6%) |
| AkitaDAO | 12875 | 10866 | +2009 (+18.5%) — cross-lane L5b/block126 |

---

## Block 20 — AuctionPlugin approval program too long (4118 > 4096)

- **ID / tests:** `smart_contracts/auction/principal.e2e.spec.ts` › `Auction principal resolution (§6.6)` › `P2-REF-02: mixed generations` › `the v3 plugin bids on a DEPLOYED child (no seller_referrer) through the legacy ABI` (matrix block 20).
- **Minimal reproduction:** frozen workdir, serialized: `flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child" --reporter=verbose'` → `target/triage/l4/repro_20.log`. Static: compare `target/test-out/puya_parity/akita_auction_plugin/akita_auction_plugin.approval.teal` (compiled 4118 B) vs reference `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/arc58/plugins/auction/AuctionPlugin.arc56.json` (byteCode.approval 3809 B).
- **Observed failure:** fresh repro: `Error: Resource discovery failed: approval program too long. (4118 > 4096)` at `AuctionPluginFactory` deployment with `extraProgramPages: 1` (`appCreateMethodCall` → `AppFactory.parseMethodCallReturn`). Approval limit with 1 extra page is 4096 B; exceeds by 22 B.
- **Expected behavior:** reference AuctionPlugin approval = 3809 B, deploys with the same `extraProgramPages: 1`. No hash/size-pin assertion is involved; this is a deployability limit.
- **Comparison evidence:**
  - Size: puya 4118 B vs ref 3809 B, **+309 B (+8.1%)**.
  - Dedicated teal regions (byte-accounted from algod sourcemap): puya-rs trait dispatch `__puya_contract_trait_dispatch_0` (lines 1835–1888) = 92 B, `_1` (1889–1911) = 64 B, main fallback lines 20–41 = 28 B, create-path duplicate fallback lines 1812–1831 = 29 B → **213 B**. These implement `AkitaBase::updateAkitaDAO`, `opUp`, and `AuctionPluginTail::mbr` from `#[contract]` traits (`akita_auction_plugin/src/lib.rs:32-55`, `common.rs:1058-1090`). Reference routes the same methods directly: mbr route 41 B + opUp route 2 B + updateAkitaDAO subroutine 52 B = 95 B (plus 3 selectors in shared match). Net trait-dispatch overhead ≈ **+100–130 B**; the create-path duplicate alone (29 B) exceeds the 22 B overage.
  - General codegen/ABI expansion: 2254 vs 2099 instructions; puya-rs has fewer `callsub` (22 vs 48, i.e. more inlining) and more `dig` +64, `bury` +62, `bz` +46, `frame_dig` +38, `itob` +31, `btoi` +20. Direct `.teal.map` PC→source attribution puts 2824 B (68.6%) in `puya-sdk` files (`types.rs` 1242, `lib.rs` 967, `arc4.rs` 433, `abi_txn.rs` 121, arrays/storage 135) vs reference helper files 789 B (20.7%). Note source-map attribution conventions differ (puya-rs maps inlined SDK lines to SDK files; reference maps many inlined utils to caller lines), so use opcode/byte deltas as primary evidence.
- **Attribution:** true puya-rs size/codegen defect (trait-dispatch emission + inlined SDK/ABI expansion). Confidence high that size is cause and trait dispatch is major contributor; medium-high on exact split.
- **Candidate validation:** throwaway private-workdir compile with direct main-match routing of the three trait methods (or removal of create-path duplicate dispatch) should drop ≥29–100 B and bring approval ≤4096 B; do not retain patch.

---

## Block 92 — sponsored SOFT pool entry leaves pool below min balance

- **ID / tests:** `smart_contracts/staking-pool/staking-pool.e2e.spec.ts` › `Staking Pool Contract` › `2026-10 audit regressions` › `sponsored storage (2026-11-15)` › `a sponsored SOFT pool entry returns the pool storage and the Staking commitment's storage to the sponsor` (matrix block 92).
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/staking-pool/staking-pool.e2e.spec.ts -t "a sponsored SOFT pool entry returns" --reporter=verbose'` → `target/triage/l4/repro_92.log`.
- **Observed failure:** fresh repro: `Resource discovery failed: transaction EYAB...: account KOMOIJ3SBG35XU4VNJIS4ABX4I4LCLW2LK7MYPSM6LIJULZXHICN3UM7RU balance 65100 below min 100000 (0 assets)` at `pool.removeEntry` (spec line 4184). Baseline had same shape with address `JR5...`.
- **Expected behavior:** reference `smart_contracts/staking/contract.algo.ts:824-831` `reclaimAppStake` deletes commitment box and pays `AppStakesMBR` (34900) to `Global.callerApplicationAddress` (the pool). Pool then receives 34900, pays refund 131700, and ends at exact min balance 100000; test asserts sponsor receives `cost + PAYER_RECORD_MBR` and pool free funds unchanged.
- **Comparison evidence:**
  - Algod account query for repro address KOMO...: `amount=196800, min-balance=196800, total-boxes=4, total-box-bytes=217, created-apps=[]` — the StakingPool **app account** with its 4 boxes still present after the failed simulation. Pool's box MBR = 4*2500 + 217*400 = 96800; min = 196800; after deleting 4 boxes min = 100000.
  - Payout arithmetic: refund = `27300 + 22100 + 18900 + 34900 + 28500 = 131700`; `196800 - 131700 = 65100`. Missing inbound is exactly `APP_STAKES_MBR = 34900`, explaining 65100 vs 100000.
  - Source diff: reference line 830 `itxn.payment({ receiver: Global.callerApplicationAddress, amount: AppStakesMBR })`; port `tests/puya_parity/akita_staking/akita_staking/src/lib.rs:1019` uses `AbiPayment::new(global::current_application_address(), APP_STAKES_MBR).submit()`.
  - TEAL diff: puya-rs `target/test-out/puya_parity/akita_staking/akita_staking.approval.teal:1522-1533` has `box_del ... itxn_begin ... global CurrentApplicationAddress; itxn_field Receiver; intc 5 // 34900; itxn_field Amount`. Reference `Staking.approval.teal:3661-3669` has `box_del ... itxn_begin ... global CallerApplicationAddress; intc 6 // 34900; itxn_field Amount ...`. Puya-rs `akita_staking.approval.teal` has **0** `CallerApplicationAddress` occurrences; reference has one at line 3666.
- **Attribution:** true contract-port logic defect in `akita_staking` Rust source (wrong global address intrinsic), not bytecode size/box-MBR difference and not test funding/precondition. `puya-sdk` already exposes `global::caller_application_address()` (`crates/puya-sdk/src/lib.rs:762`). Confidence high.
- **Candidate validation:** in a throwaway private workdir, replace line 1019 with `global::caller_application_address()` and rerun targeted spec; expected pass (not applied here).

---

## Blocks 109 & 112 — Guild read budget exceeded (6709 > 6144)

- **ID / tests:**
  - Block 109: `smart_contracts/arc58/guilds/tests/audit-remediation.e2e.spec.ts` › `Guild audit remediation (2026-10-02)` › `L-2: a committed self-upgrade still applies after its proposer closes their account`.
  - Block 112: `smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts` › `Guild production ARC-58 wallet integration` › `executes only the exact voted Guild update group, consumes its authorization, and refunds its storage`.
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts -t "executes only the exact voted Guild update group" --reporter=verbose'` (and analogous `audit-remediation` filter); both include 3 explicit box references (3×2048 = 6144 B budget). Static budget comparison uses Guild approval 14605+4 vs reference 12958+4.
- **Observed failure:** `TransactionPool.Remember: transaction ...: read budget exceeded (6709 > 6144)` in both tests (`spec lines 371` / `296`).
- **Expected behavior:** reference Guild approval+clear = 12962 B → program bytes above 8192 = 4770; with the same 292 B non-program box-read component = 5062 ≤ 6144, passes. Observed puya-rs = 6709; difference 6709−5062 = **1647 B**, exactly the Guild approval size delta.
- **Comparison evidence:**
  - Sizes: puya-rs Guild 14605 B vs reference 12958 B (+1647 B, +12.7%); clear both 4 B.
  - Budget arithmetic: puya program excess = `(14605+4)-8192 = 6417`; residual `6709-6417 = 292` identical across compilers. Reference `(12958+4)-8192 = 4770`; `4770+292 = 5062 ≤ 6144`. Threshold for pass with 3 refs is approval ≤ 14040 B (need ≥565 B shrink).
  - Guild size/opcode profile: 8325 vs 7484 instructions (+841); +453 `dig`, +259 `pushint`, +204 `bury`, +199 `extract_uint64`, +165 `itob`, +141 `dup`, +86 `concat`, +86 `app_global_get`, +39 `select`; fewer `bytec` -177, `app_global_get_ex`/`pop` -95 each. Direct PC→source attribution: `#[arc4_struct]` generated codecs for shared structs (`common.rs:208` GuildProposalSettings 1158 B, `common.rs:240` GuildProposal 456 B, `common.rs:233` GuildBaseConfig 346 B, `common.rs:454`/`431` add-plugin structs 398 B) ≈ 2358 B; inlined SDK helpers (`types.rs` 2515, `abi_txn.rs` 787, `lib.rs` 739, `arc4.rs` 689, `storage/arrays` 797).
- **Attribution:** true puya-rs codegen/size defect; same Guild approval size root cause as block 125/124. Not ABI/resource encoding or harness failure; constant 292 B residual is compiler-independent. Confidence high on causal chain; medium on exact size-delta source split.
- **Candidate validation:** temporary private-workdir build that shrinks Guild approval ≥565 B (or reduces codegen growth) and rerun both targeted specs should clear 6709 > 6144.

---

## Block 111 — maximum-members AccessListCapacityError (needs 18 carriers; max 16)

- **ID / tests:** `smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts` › `Fixed-signer capacity` › `recalculates maximum weight at 256 members and reuses a removed slot` (matrix block 111).
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts --reporter=verbose'` → `target/triage/l4/repro_111.log`. Controlled comparison in `target/triage/l4/repro_111.ts` with `REF_SIGNER=0/1` (same MockGuildConsensusHost call and 16-member action; swaps only child FixedSigner approval): `repro_111_P.log` / `repro_111_R.log`.
- **Observed failure:** fails on **first** `addMembers(2, 16 members)` call (memberCount 0): `AccessListCapacityError: Access capacity requires 18 additional safe resource-carrier call(s) (current encoded entries by eligible app call: 16; max 16 each).`
- **Expected behavior:** reference FixedSignerGuildConsensus approval 5523 B produces the same discovered resources but `requiredCarrierCount=14`; `original.length 1 + 14 = 15 ≤ 16` group max, so auto-carriers are appended (real test has registered carriers via `uploadGuildProgram`); reference passes. Need ≤15 carriers (`1+15 ≤ 16`) for puya-rs to fit.
- **Comparison evidence:**
  - Sizes: puya-rs FixedSignerGuildConsensus 6327 B vs reference 5523 B (**+804 B, +14.6%**); TEAL instructions 3544 vs 3117 (+427, +13.7%).
  - Simulation of raw single-txn `consensusAction(addMembers(16))` with `allowUnnamedResources=true, extraOpcodeBudget=320000`: **both** discover `apps=1, boxes=17, extraBoxRefs=undefined` (16 member boxes + `memberWeights`), so resource discovery asks 18 entries → 1 overflow resource carrier in both; that single resource carrier makes the error label say "Access capacity" even though the limiting value is opcode carriers.
  - `appBudgetConsumed`: **puya-rs 14072**, reference **11291**; `appBudgetAdded=322100` both. SDK formula `ceil((consumed - max(appCount*700, added-320000))/700)`: puya `ceil(11972/700)=18`; ref `ceil(9191/700)=14`. Exactly matches observed error counts. Difference +2781 opcodes (+24.6%) = 4 extra carriers; `1+18=19 > 16` triggers `buildAccessListGroup` pre-refusal (`access-list.ts:1364`), while `1+14=15` fits.
  - Opcode profile delta: +100 `dig`, +82 `frame_dig`, +71 `concat`, +70 `itob`, +54 `bury`, +50 `bz`, +44 `dup`, +27 `pushint`; fewer `cover` -33, `bytec` -29, `bnz` -58, `return` -21. PC→source top contributors: macro-generated ARC4 struct codecs in `common.rs` (`GuildConsensusBallot` 407 B, `GuildProposalSettings` 258 B, etc.) and SDK Bytes/storage/array wrappers (`types.rs` 1063 B, `lib.rs` 574 B, `storage.rs` 443 B, `arrays.rs` 400 B).
- **Attribution:** true puya-rs codegen opcode-cost/efficiency defect (larger inlined helper/struct codec expansion). Not ABI/resource encoding mismatch (identical resource report) and not harness/funding (same maxFee/covers). Note reference itself needs 14 carriers (near 16-txn limit); puya-rs must shave at least 1472 opcodes (to ≤12600 consumed / ≤15 carriers) to pass this call. Confidence high.
- **Candidate validation:** compile with reduced inlining/size for FixedSigner path or compare single change; confirm `appBudgetConsumed ≤ 12600`. Full end-to-end reference confirmation requires a private overlay copy with reference FixedSigner.approval and registered carrier app (our scratch only showed 14 required carriers without carrier registry).

---

## Block 125 — guild-factory-push Phase 2 refused (ACCT-3 group split)

- **ID / tests:** `smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts` › `GuildFactory: the first Guild program push on the deployed factory` › `one UpgradeApp proposal upgrades the factory and stages the tree Guild program` (matrix block 125). Related block 124 (`plans the factory upgrade and the Guild push in one group, with one more program page`) fails on the same single blocker.
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts --reporter=verbose'`. Static exact check from `scripts/lib/principal-rollout.ts` constants `MAX_GROUP_SIZE=16`, `PLUGIN_UPLOAD_CHUNK=2026`, `planGroups`/`appSegmentTxns`/`childSegmentTxns`.
- **Observed failure:** `Error: Phase 2 refused:\n  GuildFactory: the factory and its Guild child must land in one group (ACCT-3); do not split them` from `principal-rollout-run.ts:845` via `planTarget` blocker (`groups && !groups.atomic`). Block 124 shows `plan.blockers` contains only this one blocker.
- **Expected behavior:** reference Guild approval 12958 B → child segment `1 + ceil(12958/2026) + 1 = 1+7+1 = 9`; GuildFactory 2421 B → app segment `1+1+ceil(2421/2026)+1 = 5`; wrap 2; total `2+5+9 = 16 ≤ 16` → `planGroups` keeps one atomic group, `atomic=true`, blockers `[]`.
- **Comparison evidence:**
  - puya-rs Guild 14605 B → `ceil(14605/2026)=8`, child segment 10; GuildFactory 2637 B → app segment 5; total `2+5+10 = 17 > 16` → `planGroups` splits (`app: true,child:false` then `app:false,child:true`), `atomic=false` → ACCT-3 blocker.
  - One-group child approval threshold with GuildFactory at 2637 B = `7 * 2026 = 14182 B`; puya-rs Guild 14605 B exceeds by **423 B** (and reference by 1647 B). Same root cause as blocks 109/112 (`RC-L4-03`).
  - Not metadata/ABI: block 124's `plan.blockers` contains only the ACCT-3 message; `childPushProblems` (factory create selector + child clear program) produced no blockers; no ARC-56 selector/ABI acknowledgment error precedes the refusal. Not harness expected split: `child.atomic = true` in `PHASE2_RIDE_ALONG_TARGETS` (`principal-rollout.ts:619-620`) and test explicitly asserts one group.
- **Attribution:** true puya-rs program-size defect crossing the 16-txn group packing threshold; not harness/funding/metadata. Confidence high.
- **Candidate validation:** shrink Guild approval to ≤14182 B (or reduce GuildFactory chunk count) in a private build and rerun blocks 125 and 124; both should pass. Cross-lane: block 126 (`rollout.e2e.spec.ts` expects `sponsoredMbrAfter=3592500n`, gets 3692500n) differs by exactly 100000 µAlgo = one extra program page because puya-rs AkitaDAO approval is 12875 B (6 pages) vs reference 10866 B (5 pages); L5b should treat as same program-size/page-threshold family rather than metadata/ABI.

---

## Cross-lane links

- **L7 (cross-cutting TEAL/ARC-56):** shared program-size table and opcode/source-attribution artifacts (`../EVIDENCE/L4-resource-limits/program-sizes.tsv`, `target/triage/l4/opcode_hist.py`, `size_by_source.py`). All four size-driven failures (20, 109/112, 111, 125) are instances of general puya-rs size/instruction overhead vs Puya-TS O2, with auction plugin trait dispatcher and Guild/FixedSigner ARC4 macro/inlining as notable local amplifiers.
- **L5b (metadata/ABI/pins):** block 124 is **not** metadata/ABI — same `planGroups` size threshold as block 125; block 126 is DAO program-size page threshold (12875 vs 10866 B → 6 vs 5 pages → +100000 MBR), not ARC-56 metadata; please dedup with `RC-L4-03`.
- **L1a/L1b:** no direct dependency, but AuctionPlugin trait-dispatch routing and inlined ABI/SDK expansion patterns may be visible in Marketplace/Raffle plugins; L7 should check shared trait-dispatch overhead across `#[contract]` trait users.
- **L2:** blocks 127–129 (`rollout` factory path OnCompletion asserts) are different; no link to L4 size except shared `planGroups` machinery if metadata/selector differences appear.

## Unresolved / next experiments

1. `RC-L4-01`: reproduce size reduction via direct routing of trait methods in AuctionPlugin in a throwaway private build (expected ≤4096 B) to confirm trait-dispatch share vs general SDK inlining.
2. `RC-L4-03`: same for Guild (shrink ≤14040 B clears 109/112; ≤14182 B clears 125/124) and confirm block 126 page threshold with same build.
3. `RC-L4-04`: end-to-end reference confirmation with reference FixedSigner approval in a private overlay + registered carrier app (expected 14 carriers, test passes); then trial fix reducing `appBudgetConsumed` ≤12600.
4. `RC-L4-02`: throwaway patch `akita_staking/src/lib.rs:1019` to `caller_application_address()` and rerun targeted spec.
