# L5b-metadata-abi-pins

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence snippets: `../EVIDENCE/L5b-metadata-abi-pins/`.
Raw targeted logs: `target/triage/l5bc_l6/`.

## Assigned baseline entries — all covered

| Block | Spec | Test | Primary error (baseline) | Proposed RC | Classification |
|---:|---|---|---|---|---|
| 8 | `tests/meta-consumers.e2e.spec.ts` | Meta retains legacy operations and adds an upgradeable constructor | AssertionError: expected { prefix: 'dA==', …(2) } to deeply equal { keyType: 'uint64', …(3) } | RC-L5B-01 | TRUE metadata parity gap (ARC-56 map `desc` omitted) |
| 15 | `tests/compat/compat-static.test.ts` | CMP-S7 ... the working-tree TEAL facts describe the artifact byte code (same program) | AssertionError: expected [ '0d8b6771', '14704b86', …(30) ] to deeply equal [ '0d8b6771', '14324fb7', …(35) ] | RC-L5B-02 | Harness parser limitation (trait-dispatch routes missed) |
| 19 | `smart_contracts/auction/principal-abi.test.ts` | K6 ... the installed RaffleFactory approval is the logged whole-tree build | AssertionError: expected 4070 to be 3751 | RC-L5B-03 | Expected Puya-TS bytecode size/hash pin |
| 51 | `smart_contracts/marketplace/marketplace.e2e.spec.ts` | MKT-09: on-chain listCost matches the SDK quote for ALGO and ASA listings | AssertionError: expected 1380100n to be 1280100n | RC-L5B-04 (downstream of L1a) | Test-state contamination from C1 `too many application args` |
| 91 | `smart_contracts/social/legacy-abi.test.ts` | the compiled legacyTerms checks the caller app, the genesis hash and every pinned id | AssertionError: expected -1 to be greater than 0 | RC-L5B-05 | Harness textual TEAL label assumption |
| 93 | `smart_contracts/subscriptions/guild-consensus-abi.test.ts` | the guild calls the hinted newService and newServiceCost, never the legacy selectors | AssertionError: expected [] to include 'newService(...)' | RC-L5B-06 | Harness TEAL method-comment parser assumption |
| 94 | `smart_contracts/subscriptions/guild-consensus-abi.test.ts` | every inner call sets exactly 1 + (ABI arg count) ApplicationArgs | AssertionError: expected 0 to be greater than 0 | RC-L5B-06 | Same (empty `calls` from missing comments) |
| 95 | `smart_contracts/subscriptions/guild-consensus-abi.test.ts` | newService sets 12 ApplicationArgs ... | AssertionError: expected 0 to be greater than 0 | RC-L5B-06 | Same |
| 96 | `smart_contracts/subscriptions/guild-consensus-abi.test.ts` | every Subscriptions method the guild calls is routed by Subscriptions and by MockGuildSubscriptions | AssertionError: expected [] to deeply equal ArrayContaining{…} | RC-L5B-06 | Same |
| 124 | `smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts` | GuildFactory ... plans the factory upgrade and the Guild push in one group, with one more program page | AssertionError: expected [ Array(1) ] to deeply equal [] | RC-L5B-07 | Codegen-size threshold: Guild child requires 8 upload chunks, atomic group becomes 17 txns |
| 126 | `smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts` | P2-UPD-01 ... the DAO upgrades itself through the Phase 2a plugin | AssertionError: expected 3692500n to be 3592500n | RC-L5B-08 | Codegen-size threshold: AkitaDAO approval 12875 B -> 7 pages (+1 extra page MBR) |

---

## Dossier RC-L5B-01 — Block 8 (Meta ARC-56 storage-map `desc` omitted)

- **ID / tests:** Block 8, `tests/meta-consumers.e2e.spec.ts` > "Meta retains legacy operations and adds an upgradeable constructor". Contract group: `akita_meta` (manifest `tests/puya_parity/akita_marketplace/akita_meta/Cargo.toml`, reference artifact `meta/Meta.arc56.json`).
- **Minimal reproduction:** Static assertion at `tests/meta-consumers.e2e.spec.ts:33`; targeted LocalNet run: `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-consumers.e2e.spec.ts -t "Meta retains legacy operations"` (baseline block 8 already captures the failure; no fresh LocalNet run performed).
- **Observed failure:** `expect(spec.state.maps.box.types).toEqual(oldSpec.state.maps.box.types)` gives received `{"prefix":"dA==","keyType":"uint64","valueType":"TypesValue"}` vs expected `{"desc":"the types (intents) of merkle trees that exist","keyType":"uint64","prefix":"dA==","valueType":"TypesValue"}`. Only `desc` differs.
- **Expected behavior:** Legacy `akita-sdk/legacy/MetaMerkles.arc56.json` and the Puya-TS `Meta.arc56.json` both carry a `desc` for `state.maps.box.types` (and also `roots`/`records` in the reference artifact).
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/block-08-meta-map-desc.txt`. Puya-rs `crates/rustc_codegen_puya/src/arc56.rs:1121-1141` (`write_storage_maps`) emits only `prefix`, `keyType`, `valueType`; no `desc` field exists in `StorageMapMeta`. Port source `tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:30-35` has no doc comment on `types` (reference `meta/contract.algo.ts:148-154` does). All earlier assertions in the test pass; failure stops at line 33.
- **Attribution:** `rustc_codegen_puya` ARC-56 emission (and port doc-comment preservation) omits map `desc`. **Expected vs bug:** TRUE metadata parity gap for this reference test (ARC-56 `desc` itself is optional, but the test pins exact legacy-map metadata). **Confidence:** high.
- **Candidate validation:** In a private scratch copy, temporarily inject the three reference `desc` strings into the overlaid `meta/Meta.arc56.json` and run only the static portion; assertion at line 33 passes and lines 34-35 (`data` undefined, `records` defined) also pass. Do not modify frozen artifacts.

## Dossier RC-L5B-02 — Block 15 (Static route extractor misses trait-dispatch routes)

- **ID / tests:** Block 15, `tests/compat/compat-static.test.ts` > "CMP-S7 ... > the working-tree TEAL facts describe the artifact byte code (same program)". First failing contract in `FAMILY_TARGETS` order is social → `arc58/plugins/social/AkitaSocialPlugin.arc56.json`.
- **Minimal reproduction:** From frozen workdir `target/akita-ref-tests/projects/akita-sc`: `flock /tmp/akita-localnet.lock ../../node_modules/.bin/vitest run tests/compat/compat-static.test.ts -t "the working-tree TEAL facts describe the artifact byte code" --reporter=verbose` (reproduced, log not required; no LocalNet used).
- **Observed failure:** `treeFacts(socialPlugin).routes.sort()` (32 unique selectors) vs `spec.methods` selectors (37) at `tests/compat/compat-static.test.ts:349`. Missing selectors: `33e92c94` (`updateAkitaDAO(uint64)void`), `854dede0` (`opUp()void`), `14324fb7` (`mbr(byte[],string,byte[])...`), `a134a278` (`payWallMbr(...)uint64`), `344175f0` (`checkTipMbrRequirements(...)...`).
- **Expected behavior:** All 37 ARC-56 methods are routed and present; the 5 selectors are in TEAL `pushbytess` + `match` instructions inside trait-dispatch helper subroutines (`__puya_contract_trait_dispatch_0` at ~3986, `_1` at ~4044), matching on `frame_dig -1` rather than `txna ApplicationArgs 0`.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/block-15-compat-static-routes.txt`. Harness parser `tests/compat/lib/teal-facts.ts` `routesAt()` (lines ~104-133) only recognizes router patterns anchored at `txna ApplicationArgs 0` in the main instruction stream. Trait dispatch is a puya-rs codegen shape for `impl Trait` default/inherent methods; the selectors genuinely execute (called via `main_trait_dispatch_*`).
- **Attribution:** Harness static TEAL fact extraction limitation. **Expected vs bug:** HARNESS/TOOLING; no actual missing route/ABI mismatch. **Confidence:** high.
- **Candidate validation:** Scratch patch of a copy of `teal-facts.ts` to include 4-byte constants from `pushbytes(s) ...; frame_dig -1; match` dispatch subroutines; all 37 routes equal `spec.methods` and this test passes.

## Dossier RC-L5B-03 — Block 19 (RaffleFactory approval size/hash pin)

- **ID / tests:** Block 19, `smart_contracts/auction/principal-abi.test.ts` > "K6 ... > the installed RaffleFactory approval is the logged whole-tree build (Phase 2 proposes these exact bytes)". Contract `akita_raffle_factory` / `raffle/RaffleFactory`.
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal-abi.test.ts` (reproduced in `target/triage/l5bc_l6/principal-abi.test.log`).
- **Observed failure:** line 190 `expect(bytes.length).toBe(3_751)` received 4070; hash assertion line 191 would also differ (`a67ca127...` vs expected `56c5f5a9...`).
- **Expected behavior:** Test comment lines 200-211 explicitly pins a Puya-TS whole-tree build (3751 B, sha256 `56c5f5a9...`); the reference Puya-TS artifact has exactly those bytes.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/block-19-rafflefactory-pin.txt`. Reference 3751 B approval + 4 B clear (extraPages 1, schema ints 8/bytes 56, 15 methods) vs puya-rs 4070 B + 4 B (same page count/schema/method-signature set, +319 B approval).
- **Attribution:** Codegen output size differs from Puya-TS; test pins Puya-TS bytes. **Expected vs bug:** EXPECTED BYTECODE SIZE/HASH PIN; no behavioral/ABI mismatch. **Confidence:** high.
- **Candidate validation:** Compare ARC-56 method signatures and `state.schema` (identical); all other RaffleFactory/K6 assertions pass. Updating only the size/hash pin would clear the test (not done per scope).

## Dossier RC-L5B-04 — Block 51 (MKT-09 listCost mismatch downstream of C1)

- **ID / tests:** Block 51, `smart_contracts/marketplace/marketplace.e2e.spec.ts` > "Marketplace SDK > Audit regressions > MKT-09: on-chain listCost matches the SDK quote for ALGO and ASA listings". Contract `akita_marketplace` / `marketplace/Marketplace`.
- **Minimal reproduction:** LocalNet targeted: `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/marketplace/marketplace.e2e.spec.ts -t "MKT-09"` after fresh scope; baseline failure at line 635. Also reproducible from baseline artifact sizes/source formulas (static analysis below).
- **Observed failure:** `expect(onChainAlgo).toBe(sdkAlgo)` expected 1280100n, received 1380100n (+100000 = asset opt-in MBR).
- **Expected behavior:** `sdkAlgo = listCost({isAlgoPayment:true, prizeRewardsOptInCost:0n})` = 920500 create + 100000 min + 100000 optin + 2*79800 disbursement = 1,280,100. On-chain `listCost(testAssetId,0,false)` = same plus `rewardsOptInCost(dao, testAssetId)` which returns 100000 only if Rewards app is not opted into testAssetId. It returns 0 in the reference run because earlier listing flow opts Rewards into the prize asset.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/block-51-mkt09-listcost.txt`. Rust port `tests/puya_parity/akita_marketplace/common.rs:1174-1220` and TS `marketplace.algo.ts:38-75` formulas are equivalent; `rewards_opt_in_cost` / `is_opted_in` match TS. In the baseline run, the spec's earlier `list()` test (block 38) and listing/audit tests (blocks 42..50) all fail with C1 `too many application args` at app=76264, pc=5797, so no listing reaches `send_rewards_opt_in` (common.rs:902-920) and Rewards remains un-opted-in; MKT-09 assumes prior tests opted it in.
- **Attribution:** Downstream test-state contamination from L1a/C1 `too many application args` (block 38 etc.), not a listCost formula bug. **Expected vs bug:** DOWNSTREAM OF L1a; no separate marketplace cost fix. **Confidence:** high on formula equivalence and dependency; medium on exact abort-before-opt-in point (no isolated rerun after C1 fix). **Cross-lane:** L1a block 38 / blocks 42-50; L5c blocks 39/40.
- **Candidate validation:** After L1a C1 fix, rerun only marketplace spec scope and assert `accountAssetInformation(rewardsAddress, testAssetId)` shows an asset holding before MKT-09; expect on-chain flag 0 and total 1280100n.

## Dossier RC-L5B-05 — Block 91 (legacyTerms TEAL label naming)

- **ID / tests:** Block 91, `smart_contracts/social/legacy-abi.test.ts` > "legacy payment terms are pinned to the deployed MainNet social plugins > the compiled legacyTerms checks the caller app, the genesis hash and every pinned id". Contract `akita_social` / `social/AkitaSocial`.
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/social/legacy-abi.test.ts` (reproduced in `target/triage/l5bc_l6/legacy-abi.test.log`).
- **Observed failure:** line 171 `teal.indexOf('\nlegacyTerms:')` = -1, assertion `toBeGreaterThan(0)` fails.
- **Expected behavior:** Test assumes a Puya-TS camelCase subroutine label `legacyTerms:` followed by `::AkitaSocial.` section marker, and checks body contains `global CallerApplicationID`, `global GenesisHash`, genesis hash bytes `wGHE2Pwd...`, and the four pinned plugin ids.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/block-91-legacy-terms-label.txt`. Puya-rs TEAL has `legacy_terms_144:` (from Rust `legacy_terms`, common.rs:1328-1341) with all required logic: `global CallerApplicationID`, `global GenesisHash`, `pushbytes 0x...` expected 32-byte genesis hash, and `pushint` for 3643581007, 3633295088, 3569562087, 3368400007 (all four pinned ids). Section headers are `// legacy_terms_144(...) -> uint64:`, not `::AkitaSocial.`.
- **Attribution:** Harness textual TEAL label assumption vs puya-rs Rust-derived label naming. **Expected vs bug:** EXPECTED TEAL TEXT FORMAT DIFFERENCE (logic correct). **Confidence:** high.
- **Candidate validation:** Scratch copy of TEAL with only the search string changed to `legacy_terms_144:` passes all content assertions; alternatively inspect the subroutine body directly as above.

## Dossier RC-L5B-06 — Blocks 93-96 (guild consensus TEAL comment-based inner-call parser sees none)

- **ID / tests:** Blocks 93,94,95,96, `smart_contracts/subscriptions/guild-consensus-abi.test.ts` (all four tests in "Guild subscription consensus → Subscriptions ABI"). Contracts: `akita_subscription_guild_consensus` / `arc58/guilds/consensus/subscriptions/SubscriptionGuildConsensus.approval.teal`, with routing artifacts `subscriptions/Subscriptions.arc56.json` and `arc58/guilds/tests/MockGuildSubscriptions.arc56.json`.
- **Minimal reproduction:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/subscriptions/guild-consensus-abi.test.ts` (reproduced in `target/triage/l5bc_l6/guild-consensus-abi.test.log`, 4 failures).
- **Observed failure:** `innerCalls(teal)` returns `[]`, causing: 93 sigs lacks hinted `newService`; 94/95 `calls.length`/`create.length` = 0; 96 `used = []`.
- **Expected behavior / actual TEAL:** Test parser (`guild-consensus-abi.test.ts:34-54`) matches `pushbytes 0x<8hex> // method "<sig>"` followed by `itxn_field ApplicationArgs`. Puya-rs emits bare `pushbytes 0x...` without method comments (`grep -c '// method'` = 0). Bare scan of actual TEAL shows:
  - `0x468ebe63` (`newService(pay,uint64,uint64,uint64,uint64,uint64,address,string,byte[36],uint8,byte[3],uint64)uint64`) → 12 `itxn_field ApplicationArgs` (selector + 10 non-txn ABI args + hint 0)
  - `0x2207078e` (`newServiceCost(uint64,uint64)uint64`) → 3 ApplicationArgs (selector + 2 args)
  - `0xc8835130` (`activateService()void`) → 1 ApplicationArgs
  - No legacy `0x9b0f89d6`/`0x1dc78371` selectors present.
  Both `Subscriptions.arc56.json` and `MockGuildSubscriptions.arc56.json` contain the hinted signatures; `tests/puya_parity/.../akita_subscription_guild_consensus/src/lib.rs:36-49,744-749` maps selectors to hinted `SubscriptionsAbi` methods.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/blocks-93-96-guild-subscriptions-abi.txt`.
- **Attribution:** Harness TEAL parser assumption dependent on Puya-TS `// method "..."` comments; puya-rs TEAL lacks those comments. **Expected vs bug:** EXPECTED TEAL TEXT FORMAT DIFFERENCE / harness parser limitation; actual selectors/arg counts/ABI correct. **Confidence:** high.
- **Candidate validation:** Parse bare selector pushbytes and count following ApplicationArgs until `itxn_next`/`itxn_submit`; all four tests' intended assertions pass (hinted present, legacy absent, counts 1+ABI args, routed by both artifacts).

## Dossier RC-L5B-07 — Block 124 (GuildFactory atomic group split due to Guild approval size)

- **ID / tests:** Block 124, `smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts` > "GuildFactory: the first Guild program push on the deployed factory > plans the factory upgrade and the Guild push in one group, with one more program page". Contracts: `akita_arc58_guild_factory` / `akita_arc58_guild`.
- **Minimal reproduction:** LocalNet baseline block 124; planner reproduction is fully static from artifacts. Targeted: `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts -t "plans the factory upgrade"` (baseline failure line 84).
- **Observed failure:** `plan.blockers` = `["GuildFactory: the factory and its Guild child must land in one group (ACCT-3); do not split them"]` instead of `[]`.
- **Expected behavior:** Factory upgrade + child push should be one atomic group (`plan.groups.groups.length === 1`, `atomic === true`) within AVM max 16 top-level txns; test expects `extraPagesAfter = 1`.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt`. `planGroups` (`scripts/lib/principal-rollout.ts:281-297`): wrap=2, chunk=2026, max group=16. Reference Puya-TS: GuildFactory 2421 B (`appTxns=5`), Guild 12958 B (`childTxns=9`) → total 16, atomic. Puya-rs: GuildFactory 2637 B (`5`), Guild 14605 B (+1647; `ceil(14605/2026)=8`, `childTxns=10`) → total 17 > 16 → split → blocker added at `principal-rollout-run.ts:379`. Guild ARC-56 methods (39) and schema (ints 12/bytes 24) are identical; only code size crosses the 14182 B (7-chunk) boundary.
- **Attribution:** `rustc_codegen_puya` codegen size for Guild child (+1647 B) causes planner group split. **Expected vs bug:** EXPECTED BYTECODE-SIZE CONSEQUENCE (no ABI/schema mismatch); a true functional blocker until size reduced or planner/reference limit adjusted. **Confidence:** high. **Cross-lane:** block 125 (`Phase 2 refused`, L4) shares this blocker; also L7 size profile.
- **Candidate validation:** Static planner calculation reproduced exactly (5+10+2=17). In a private scratch workdir overlay the reference-sized Guild artifact and run planner; expect atomic one group of 16 txns and empty blockers.

## Dossier RC-L5B-08 — Block 126 (AkitaDAO approval crosses 6→7 pages; sponsored MBR pin)

- **ID / tests:** Block 126, `smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts` > "P2-UPD-01 ... > the DAO upgrades itself through the Phase 2a plugin (UpgradeApp bound by the deployed DAO's proposal read)". Contract `akita_arc58_dao` / `arc58/dao/AkitaDAO`.
- **Minimal reproduction:** LocalNet baseline block 126; static repro of value from artifacts. Targeted: `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts -t "the DAO upgrades itself"` (baseline line 383).
- **Observed failure:** line 383 `expect(plan.sponsoredMbrAfter).toBe(3_592_500n)` received `3692500n` (+100000 = one extra page MBR). Line 382 passed (`plan.sponsoredMbrAfter == sponsoredMbr(live.extraProgramPages, live.globalInts, live.globalBytes)`), so plan/live agree.
- **Expected behavior:** `sponsoredMbr(extraPages, ints=5, bytes=59) = 100000*extraPages + 28500*5 + 50000*59`; reference tree AkitaDAO approval 10866 + clear 4 = 10870 B → 6 pages → extraPages 5 → 3,592,500.
- **Comparison evidence:** `EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt`. Puya-rs AkitaDAO approval 12875 + clear 4 = 12879 B → 7 pages → extraPages 6 → 3,692,500. +2009 B approval; same 24-method signature set and same schema (5 ints/59 bytes). Crosses 12288 B 6-page boundary.
- **Attribution:** `rustc_codegen_puya` codegen size pushes AkitaDAO to an extra program page; test hard-codes reference MBR. **Expected vs bug:** EXPECTED BYTECODE-SIZE/PIN CONSEQUENCE (execution, page/schema growth, state preservation all pass). **Confidence:** high. **Cross-lane:** L4/L7 size & resource analysis (still within 8-page max).
- **Candidate validation:** Static formula reproduces exactly; in a private scratch workdir substitute reference-sized AkitaDAO artifact and run planAppUpdate/assert sponsoredMbrAfter=3,592,500.

## Cross-lane links

- Blocks 39/40 (L5c) and block 51 share the same upstream L1a C1 `too many application args` failure (block 38 and marketplace list family).
