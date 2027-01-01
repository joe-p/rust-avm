# L7-cross-cutting-teal-diff

Status: **COMPLETE** (read-only artifact/ARC-56/TEAL diff analysis; no compiler/SDK/macro/fixture/artifact changes made).

Inputs: `target/test-out/puya_parity/` (puya-rs), `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/` (reference via manifest paths `../akita-sc/...` resolved from `tests/references/puya`), `tests/puya_parity/manifest.tsv` (95 Akita rows), `planning/completed/akita_reference_triage/AKITA_TEST_FAILS.txt` (138 entries / 136 shared blocks), and frozen `target/akita-ref-tests` only for reading enriched compiled bytecode sizes. Compiled puya-rs sizes/PC maps were generated statelessly via algod `/v2/teal/compile?sourcemap=true` (serialized under `flock /tmp/akita-localnet.lock`) into `target/triage/l7/compiled/`.

## Method & artifacts produced

- Mapped every failing block/test to primary/related manifest contract IDs using error details (`app=,pc=,opcodes=`), compiled-TEAL PC → source maps, test imports, and test titles: **`EVIDENCE/L7-cross-cutting-teal-diff/block-to-contract.tsv`** (all 138 blocks).
- Diffed all 30 failing-related contracts against reference artifacts: approval/clear compiled byte size, opcode histograms, ARC-56 methods/selectors/actions, state schema/keys/maps/prefixes, template vars, pragma, compilerInfo, hot blocks. Machine-readable data: **`EVIDENCE/L7-cross-cutting-teal-diff/contract-diffs.json`**, **`contract-diff-table.tsv`**, **`top-size-deltas.tsv`**.
- Extracted hot TEAL blocks + source-map locations around failing PCs: **`EVIDENCE/L7-cross-cutting-teal-diff/hot-blocks.json`**, **`hot-blocks.md`**.
- Detailed shared-signature dossiers with exact paths/line numbers/PCs: **`EVIDENCE/L7-cross-cutting-teal-diff/shared-signatures.md`**, supported by **`update-route-order.tsv`** and **`missing-global-inits.tsv`**.
- Scratch scripts/outputs: `target/triage/l7/` (`analyze.py`, `hotblocks.py`, `compile_all.py`, `inner_calls.py`, `fails.json`, etc.).

**Broad invariants across the 30 failing-related contracts:** ARC-56 method signature sets, 4-byte selectors, method actions, state schema (`global/local ints/bytes`), state keys/maps key+prefix+keyType/valueType, and `templateVariables` are **identical to reference in all 30** (0 substantive differences). All differences are behavioral TEAL/source-port specific, TEAL formatting/shape, missing metadata (`compilerInfo` + state `desc`), or compiled size/opcode mix. `desc` metadata is absent for every reference state key/map entry (331 missing across the 30; 497 across all 93), and `compilerInfo` is absent in all 93 puya-rs ARC-56 files.

## Per-failing-contract compact diff table

Legend: P = primary failing contract, R = related caller/dependency; `puya→ref (Δ)` compiled bytecode bytes (approval; clear in next column); `same(N)` = N method signatures+selectors+actions match reference; `desc-only -N` = N reference state descriptions missing, all schema/keys/maps/prefixes match; top opcode deltas = puya count − reference count (approval). Full opcode histograms and every state diff are in `contract-diffs.json`; hot PC windows are in `hot-blocks.md`.

| Contract | Role | Failing blocks (P / related) | Approval B puya→ref (Δ) | Clear B | Methods | State metadata | TVars | Top opcode histogram deltas | Hot failing PC(s) |
|---|---|---|---|---|---|---|---:|---|---|---|---|
| `akita_abstracted_account` | P | 98-108,122 | 9217→8923 (+294) | 4→4 | same(43) | desc-only -28 | same | bury+104 dig+90 intc_1-78 bnz-48 return-42 frame_dig+41 |  |
| `akita_arc58_dao` | P | 126 | 12875→10866 (+2009) | 4→4 | same(24) | desc-only -41 | same | dig+398 bury+241 dup+183 pushint+157 assert+108 bytec-102 |  |
| `akita_arc58_guild` | P | 109,112 / rel 124-125 | 14605→12958 (+1647) | 4→4 | same(39) | desc-only -25 | same | dig+453 pushint+259 bury+204 extract_uint64+199 bytec-177 itob+165 |  |
| `akita_arc58_guild_factory` | P | 124-125 / rel 110 | 2637→2421 (+216) | 4→4 | same(15) | desc-only -2 | same | dig+45 bz+32 bury+31 bnz-22 swap-20 err-17 | 542@L204 main_trait_dispatch_next@133 `itxn_submit` |
| `akita_arc58_nfd_plugin` | R |  / rel 122 | 4709→4042 (+667) | 4→4 | same(22) | desc-only -1 | same | dig+140 bury+113 cover-86 bz+77 uncover-55 b+39 |  |
| `akita_auction` | P | 10 | 8562→8521 (+41) | 4→4 | same(26) | desc-only -39 | same | swap-84 bnz-81 bz+70 dig+65 bytec-56 bury+43 | 1111@L297 main `assert` |
| `akita_auction_factory` | P | 97,131 | 4854→4867 (-13) | 4→4 | same(18) | desc-only -4 | same | frame_dig+64 itxn_field-62 bz+45 bnz-42 swap-34 bytec-32 | 218@L14 main `assert` |
| `akita_auction_plugin` | P | 20 | 4118→3809 (+309) | 4→4 | same(17) | desc-only -2 | same | uncover-86 dig+64 bury+62 bz+46 frame_dig+38 itob+31 |  |
| `akita_collectible_variations` | P | 21-29 | 6661→8022 (-1361) | 4→4 | same(15) | desc-only -2 | same | uncover-172 bury+120 pushint-87 select-82 >=-76 swap-71 | 4344@L2722 resolve_creator_36 `itxn_submit`; 5968@L3826 check_writer_set_53 `extract 1 33` |
| `akita_fixed_signer_guild_consensus` | P | 111 | 6327→5523 (+804) | 4→4 | same(22) | desc-only -15 | same | dig+100 frame_dig+82 concat+71 itob+70 bnz-58 bury+54 |  |
| `akita_guild_consensus_factory` | R |  / rel 110 | 1521→1399 (+122) | 4→4 | same(10) | desc-only -2 | same | bz+25 bnz-16 dig+16 bury+13 swap-13 frame_dig+12 |  |
| `akita_inference_network` | P | 30-31 | 7008→6894 (+114) | 4→4 | same(39) | desc-only -5 | same | dig+137 bury+112 bnz-63 intc_1-61 frame_dig+56 swap-44 | 216@L21 main `assert`; 4920@L2842 require_storage_payment_58 `err` |
| `akita_listing` | P | 39-40 | 3277→3326 (-49) | 4→4 | same(8) | desc-only -19 | same | dig+47 bury+38 uncover-35 assert-32 bz+26 intc_0-26 |  |
| `akita_marketplace` | P | 2-4,18,32-51,113-120,132 | 6068→5753 (+315) | 4→4 | same(23) | desc-only -4 | same | bz+81 frame_dig+76 itxn_field-46 bnz-43 dig+41 assert-33 | 357@L14 main `assert`; 5797@L3440 createListingChild_61 `itxn_field ApplicationArgs` |
| `akita_marketplace_plugin` | R |  / rel 113-120 | 2927→2650 (+277) | 4→4 | same(8) | desc-only -2 | same | dig+145 bury+65 uncover-65 bz+51 cover-41 itob+29 | 1964@L1109 main `itxn_submit`; 2569@L1492 main `itxn_submit` |
| `akita_meta` | P | 6-8,52-59,121,130 | 5237→5209 (+28) | 4→4 | same(27) | desc-only -8 | same | bury+63 dig+47 bnz-46 b+33 ==-31 bz+27 | 242@L15 main `assert`; 4038@L2359 currentRecordRevision_56 `box_get` |
| `akita_meta_plugin` | R |  / rel 121 | 4309→4075 (+234) | 4→4 | same(13) | desc-only -1 | same | dup+37 cover+34 frame_dig+30 bz+29 assert+28 bnz-26 | 1768@L1081 main `itxn_submit` |
| `akita_poll_factory` | P | 134 | 4388→4305 (+83) | 4→4 | same(13) | desc-only -4 | same | frame_dig+42 bz+23 frame_bury+21 bnz-18 swap-15 b+14 | 97@L14 main `assert` |
| `akita_prize_box_factory` | P | 135 | 2334→2150 (+184) | 4→4 | same(13) | desc-only -4 | same | bz+27 frame_dig+22 b+16 return-12 swap-12 bnz-11 | 110@L13 main `assert` |
| `akita_raffle` | R |  / rel 60,73-74,76,78,123 | 7855→8151 (-296) | 4→4 | same(29) | desc-only -35 | same | intc_0-170 app_global_get_ex-161 assert-160 app_global_get+134 bnz-87 swap-83 |  |
| `akita_raffle_factory` | P | 5,11,16-17,19,60-74,76-90,123,127-129,133 | 4070→3751 (+319) | 4→4 | same(15) | desc-only -4 | same | frame_dig+50 bz+48 assert-37 frame_bury+31 bnz-30 dig+30 | 135@L14 main `assert`; 189@L30 main_trait_dispatch_true@185 `assert`; 2929@L1692 create_child_app_29 `itxn_field ApplicationArgs` |
| `akita_raffle_plugin` | P | 75 / rel 60,73-74,123 | 4439→4300 (+139) | 4→4 | same(17) | desc-only -2 | same | swap-80 uncover-71 bz+41 bury+37 dig+37 frame_dig+36 | 1262@L692 main_trait_dispatch_next@459 `itxn_submit`; 2634@L1564 main_trait_dispatch_next@459 `assert`; 3422@L2056 newRaffleImpl_25 `itxn_submit` |
| `akita_social` | P | 91,138 | 15166→11693 (+3473) | 4→4 | same(48) | desc-only -14 | same | dig+515 bury+342 bz+297 b+147 ==+115 concat+66 | 484@L24 main `assert` |
| `akita_social_plugin` | P | 15 | 7983→7915 (+68) | 4→4 | same(37) | desc-only -2 | same | uncover-154 bury+148 pushint-67 callsub-66 itob+64 b+54 |  |
| `akita_staking` | R |  / rel 92 | 7708→7302 (+406) | 4→4 | same(41) | desc-only -3 | same | dig+220 bury+201 bytec-96 bz+93 bnz-91 log-60 |  |
| `akita_staking_pool` | P | 9,13-14,92 | 14096→13472 (+624) | 4→4 | same(41) | desc-only -34 | same | dig+264 bury+144 concat+129 bytec-110 frame_dig+110 bnz-107 | 761@L122 main `assert` |
| `akita_staking_pool_factory` | P | 136 | 3809→3972 (-163) | 4→4 | same(16) | desc-only -4 | same | swap-41 bnz-30 bz+25 pop-21 frame_dig+19 callsub+16 | 172@L14 main `assert` |
| `akita_subscription_guild_consensus` | P | 93-96,110 | 5508→4687 (+821) | 4→4 | same(19) | desc-only -14 | same | dig+137 concat+68 itob+68 frame_dig+59 bury+50 bnz-39 | 2613@L1502 main `assert` |
| `akita_subscriptions` | P | 137 / rel 93-96 | 11799→10818 (+981) | 4→4 | same(57) | desc-only -9 | same | dig+223 bury+126 concat+113 bnz-103 bz+90 frame_dig+87 | 392@L14 main `assert` |
| `akita_update_akita_dao_plugin` | R |  / rel 9-10,13-14,30,97,127-138 | 2951→2809 (+142) | 4→4 | same(11) | desc-only -2 | same | frame_dig+48 uncover-33 bz+27 frame_bury+25 bnz-24 dup+16 | 2526@L1510 push_update_19 `itxn_submit` |

Notes on non-table-specific rows:
- `akita_raffle_plugin` block 75's failing inner app (`app=50123, pc=2634, pushint 6; ==; assert`) matches **no manifest contract approval**; the test uses deployed/legacy compat artifacts. Do not attribute that PC to the new plugin's `pc=2634` (new plugin has an unrelated length check there). Related outer caller is new RafflePlugin.
- `akita_listing` appears as primary only because blocks 39-40 reference both Marketplace/Listing; their root failure is the Marketplace SDK TypeError downstream of block 38 (C1 list failure).
- `akita_meta_plugin`, `akita_marketplace_plugin`, `akita_update_akita_dao_plugin`, `akita_raffle` are related callers/dependencies; their own ABI/state match reference.
- Blocks 1 and 12 are global tooling failures (no single contract): block 1 = missing `compilerInfo` in all puya-rs ARC-56; block 12 = frozen workdir lacks submodule `.git`.

## Hot blocks around failing PCs (summary; full windows in `hot-blocks.md`)

| Contract@PC | Blocks | TEAL line / label / instruction | Nearest contract source |
|---|---|---|---|
| `akita_marketplace@5797` | 2-4,18,32-38,41-50,113-120 | L3440 `createListingChild_61`: `itxn_field ApplicationArgs` (17th of 18 in inner call) | `crates/akita_marketplace/akita_marketplace/src/lib.rs:300` |
| `akita_raffle_factory@2929` | 5,11,16,60-61,63-74,76-90,123 | L1692 `create_child_app_29`: `itxn_field ApplicationArgs` (17th of 17) | `crates/akita_raffle_collectible/akita_raffle_factory/src/lib.rs:215` |
| `akita_meta@4038` | 6-7,52-59,121 | L2359 `currentRecordRevision_56`: `box_get` after `box_len` (full box read) | `crates/akita_marketplace/akita_meta/src/lib.rs:113` |
| `akita_collectible_variations@5968` | 21-27,29 | L3826 `check_writer_set_53`: `extract 1 33` (needs 34 bytes; input 33) | `.../akita_collectible_variations/src/lib.rs:1013` (Rust `set.extract(1, 33)` at line 1015) |
| `akita_inference_network@4920` | 31 | L2842 `require_storage_payment_58`: `err` (`ERR:errInbp`) | `.../akita_inference_network/src/lib.rs:474`; MBR const `common.rs:135` |
| `akita_collectible_variations@4344` | 28 | L2722 `resolve_creator_36`: inner app call submit; selector `0x2e9b9038` at L2714 | `.../akita_collectible_variations/src/lib.rs:694` (marker line 1428) |
| `akita_subscription_guild_consensus@2613` | 110 | L1502 `main`: `assert` after `len == 16` (`pushint 16; ==; assert`) | `.../akita_subscription_guild_consensus/src/../../common.rs:462` |
| `akita_raffle_factory@135` / `@189` | 127-129,133 / 17,62 | L14 `main`: top `txn OnCompletion; !; assert`; L30 trait-dispatch fallback `assert` | `.../akita_raffle_factory/src/lib.rs:49` |
| `akita_meta@242` | 130 | L15 `main`: top `txn OnCompletion; !; assert` | `.../akita_meta/src/lib.rs:42` |
| `akita_auction_factory@218`, `akita_marketplace@357`, `akita_staking_pool@761`, `akita_auction@1111`, `akita_inference_network@216`, `akita_poll_factory@97`, `akita_prize_box_factory@110`, `akita_staking_pool_factory@172`, `akita_subscriptions@392`, `akita_social@484` | C2 blocks | all are top-of-main `main` `assert` after `txn OnCompletion; !` | contract entry source lines |
| `akita_update_akita_dao_plugin@2526` | 9-10,13-14,30,97,127-138 | L1510 `push_update_19`: `itxn_submit` (inner UpdateApplication to target) | `.../akita_update_akita_dao_plugin/src/lib.rs:390` |

## Shared-cause candidates (details/citations in `EVIDENCE/L7-cross-cutting-teal-diff/shared-signatures.md`)

1. **S-01 (High) — Caller-side >15 ABI tail packing missing on child creation calls; explains all 62 C1 blocks + downstream blocks 39-40,51.** Marketplace `createListingChild` emits 18 `itxn_field ApplicationArgs` (`PW` lines 3388-3443; failing line 3440/PC 5797), reference emits 16 (`REF marketplace` lines 4289-4320). RaffleFactory `create_child_app` emits 17 (`PW` lines 1642-1692; failing line 1692/PC 2929), reference emits 16 (`REF raffle/RaffleFactory` lines 3366-3395). Both reference callers pack tail args into `ApplicationArgs[15]`; both puya-rs child routers already decode the packed 48-byte/tuple tail identically to reference (Listing `PW` 1062-1077; Raffle `PW` 2070-2122), so only caller code/SDK helper usage is missing packing. Affected: `akita_marketplace`, `akita_raffle_factory` (+ related plugins `akita_marketplace_plugin`, `akita_raffle_plugin`). Downstream: blocks 39/40 read undefined `listingSDK` because block 38 failed; block 51 on-chain listCost is +100,000 because earlier list/settle paths never opted Rewards into the prize asset.

2. **S-02 (High) — Top-level `txn OnCompletion; !; assert` emitted before trait-dispatched `UpdateApplication` route; explains all 18 C2 blocks (9-10,13-14,30,97,127-138, incl. block 130).** 25 Akita contracts declare `update`; in 20 of them puya-rs places the update selector after the top guard (inside `__puya_contract_trait_dispatch_*`), while reference routes update before the guard in all 25 (`update-route-order.tsv`). Example: Marketplace puya guard lines 12-14, update selector line 1113; reference update route lines 16-18/61-70 before guard lines 29-31. Every C2 failing target is in the 20 blocked contracts.

3. **S-03 (High for 12 tests; latent for 5 more contracts) — Missing create-time `GlobalState` `initialValue` writes.** Reference AbstractedAccount `REF` lines 11-16 writes `rekey_index=0` when `ApplicationID==0`; puya-rs has no top-of-main app_global_put (`PW` lines 5-14). `rekeyIndex` reads undefined in blocks 98-108 (11 agent-delegation tests) + 122 (`auto-renew`, same wallet assertion). Missing top init counts (`missing-global-inits.tsv`): AbstractedAccount 0 vs 1, Meta 0 vs 2, Raffle 0 vs 11, CollectibleVariations 0 vs 1, StakingPool 0 vs 7, SubscriptionGate 1 vs 3. ARC-56 state keys match reference exactly. SDK `GlobalState::new` has no initial-value parameter (`crates/puya-sdk/src/storage.rs:941-985`).

4. **S-04 (High) — Meta `currentRecordRevision` does full `box_get` instead of 8-byte `box_extract`; explains all 11 C3 blocks (6-7,52-59,121).** Puya `PW akita_meta` lines 2350-2363 `box_get` at line 2359/PC 4038; reference `REF meta/Meta` lines 3128-3154 uses `box_extract` at 3143-3146. Rust source `akita_meta/src/lib.rs:112-118` uses `BoxMap::get` full value (`crates/puya-sdk/src/storage.rs:2006-2020`); reference `meta/contract.algo.ts:214-216` compiles `.value.revision` as prefix extraction.

5. **S-05 (High) — CollectibleVariations `extract(1, 33)` vs reference `slice(1, 33)`; explains all 8 C4 blocks (21-27,29).** Rust `akita_collectible_variations/src/lib.rs:1015` passes length 33 (`set.extract(1,33)`), requiring 34 bytes; reference `contract.algo.ts:867` uses end-index slice 33 (32 bytes, clamped). Puya TEAL `PW` line 3826/PC 5968 `extract 1 33`; reference TEAL lines 4829-4855 uses `substring3`.

6. **S-06 (High) — CollectibleVariations external `get_asset_config` marker uses `u64` instead of ABI `asset` type; explains block 28.** Rust marker `akita_collectible_variations/src/lib.rs:1428-1429` computes selector `0x2e9b9038`; reference/MockSmartAsa use `0xce2f05f3` (`REF` CollectibleVariations line 3515; `MockSmartAsa` line 19). Failing inner app=31905 is non-manifest `MockSmartAsa`.

7. **S-07 (High) — InferenceNetwork `INFERENCE_ATTESTATION_MBR` wrong constant; explains block 31.** Rust `akita_social_other/common.rs:135` = `31_700`; reference `inference/constants.ts:37` = `34_900`; puya TEAL line 1600 `pushint 31700` vs reference TEAL line 1840 `pushint 34900`; failure `errInbp` at PC 4920.

8. **S-08 (Medium-high) — SubscriptionGuildConsensus strict fixed-struct decode asserts decoded length 16; explains block 110.** Puya `PW akita_subscription_guild_consensus` lines 1487-1502 (`len == 16` assert at PC 2613) vs reference `create` lines 1666-1738 (validates dynamic header; reads 16 bytes without total-length assert). Test `factory.e2e.spec.ts:206` passes 48-byte `(uint64,address,uint64)` config; reference succeeds, puya strict `arc4_decode` traps (`src/lib.rs:635-637`).

9. **S-09 (High) — Trait-dispatch router shape + unknown-selector fallback `assert` instead of `err`; explains blocks 15,17,62 (+ likely future static/err tests).** SocialPlugin top-level pushbytess line 17 has 32 routes; 5 inherited methods (`updateAkitaDAO`, `opUp`, `mbr`, `payWallMbr`, `checkTipMbrRequirements`) are only in `__puya_contract_trait_dispatch_0/1` lines 3973+/3986/4044; reference includes all 37 in top-level match line 17 → block 15 expects 37 vs receives 32. RaffleFactory unknown selector falls to trait-dispatch false → `intc_0; b main_block@29; assert` line 30/PC 189 vs reference `match ...; err` lines 37-39 → blocks 17/62.

10. **S-10 (High) — TEAL textual conventions: no `// method "..."` comments, snake_case function labels, hex `pushbytes` vs reference method comments/labels/base64; explains blocks 91,93-96.** All 93 puya approval TEALs have 0 `// method "..."` comments (reference SubscriptionGuildConsensus has 7 incl. `newService` line 3752); tests 93-96 parse that exact pattern and see `[]`. Block 91 looks for `\nlegacyTerms:` and `pushbytes base64(...)`; puya emits `legacy_terms_144:` (`PW akita_social` line 7530) and `pushbytes 0xc061...` line 7545 (reference lines 7204/7238).

11. **S-11 (High) — ARC-56 metadata gaps: missing `compilerInfo` and all state `desc`.** All 93 raw puya ARC-56 lack `compilerInfo` (reference all `puya 5.10.1`), explaining block 1's mixed-compilers `undefined` vs `puya 5.10.1`. All 497 reference state descriptions missing in puya (331 across 30 failing), explaining block 8 Meta `state.maps.box.types` missing `desc`. All schema/keys/prefixes match.

12. **S-12 (High for 19,20,124-125,126; medium/low for 109,111,112,92) — Approval byte-size growth crosses AVM page/limit boundaries.** Key numbers: AuctionPlugin 4118 vs 3809 → block 20 >4096; RaffleFactory 4070 vs 3751 → block 19 pin; DAO 12875 vs 10866 → block 126 extra page +100,000 (3,692,500 vs 3,592,500); Guild 14605 vs 12958 → 10 vs 9 upload txns (`1+ceil(size/2026)+1`), combined GuildFactory plan `2+5+10=17 > 16` → ACCT-3 split blocker blocks 124-125; Guild/consensus sizes correlate with block 109/112 read budget `6709 > 6144` and block 111 `AccessListCapacityError` on FixedSignerConsensus 6327 vs 5523 (4 vs 3 pages) — assign L4 for exact budget proof; block 92 StakingPool +624 B plus 7 missing initial writes.

### Unresolved / follow-up experiments
- **Block 75**: identifies legacy/compat child artifact, not a manifest contract; inspect `tests/references/akita-sc/projects/akita-sc/smart_contracts/raffle/compat/deployed/` with `--workdir` copy for exact `pushint 6; ==; assert` PC (L3c).
- **Blocks 109/111/112**: confirm resource-budget/capacity attribution by comparing group counts/box/page read sizes with reference artifacts or temporary reference bytecode substitution (L4).
- **Blocks 39/40/51/8/1**: downstream/metadata variants covered by S-01/S-11; if lane owners need minimal repros, use existing filtered specs without LocalNet mutation for static/metadata ones.
