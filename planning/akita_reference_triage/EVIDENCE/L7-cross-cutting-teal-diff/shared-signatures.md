# L7 shared-signature candidates (read-only artifact analysis)

All line numbers are 1-based unless marked PC (compiled bytecode offset). Artifact roots:
`PW=<repo>/target/test-out/puya_parity/<id>/<id>.approval.teal`, `REF=<repo>/tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/...` (manifest path resolved from `tests/references/puya`). Full data: `contract-diff-table.tsv`, `contract-diffs.json`, `hot-blocks.json`, `hot-blocks.md`, `update-route-order.tsv`, `missing-global-inits.tsv`, `top-size-deltas.tsv`, `block-to-contract.tsv`.

## S-01 High — Caller-side >15 ABI tail packing missing on child creation calls (all 62 C1 blocks)
- **Affected blocks:** `2-4,18,32-38,41-50,113-120` (29 blocks, Marketplace `pc=5797`) and `5,11,16,60-61,63-74,76-90,123` (33 blocks, RaffleFactory `pc=2929`).
- **Marketplace:** `akita_marketplace` approval inner create call spans `PW` lines 3362-3446 and contains **18** `itxn_field ApplicationArgs` (lines 3388..3443); the 17th is line 3440 / PC 5797 (failing opcode `itxn_field ApplicationArgs`). Reference inner create call spans `REF marketplace/Marketplace.approval.teal` lines 4076-4358 and has **16** ApplicationArgs (lines 4289..4320). Source: `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs:246-310` (`createListingChild`, per-arg `itxn::field_application_args` calls at 279-296).
- **RaffleFactory:** `akita_raffle_factory` `create_child_app_29` spans `PW` lines 1564-1754 with **17** `itxn_field ApplicationArgs` (lines 1642..1692); failing PC 2929 is line 1692 (17th). Reference `REF raffle/RaffleFactory.approval.teal` lines 3188-3400 has **16** ApplicationArgs (lines 3366..3395). Source: `tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs:139-218` (`create_child_app`, args at 192-214).
- **Reference encoding:** both reference calls encode a 16-Arg/17-Arg ABI method by sending selector + 14 individual args + 1 packed-tail tuple in `ApplicationArgs[15]`. The puya-rs child routers already match reference and expect the packed tail: `Listing.create` puya `PW akita_listing` lines 1062-1077 decodes `ApplicationArgs 15` as a 48-byte tuple (vs ref `Listing.approval.teal` lines 785-810); `Raffle.create` puya lines 2070-2122 decode the packed tail similarly. Only the caller emits one ApplicationArg per ABI arg, exceeding AVM max 16.
- **Downstream:** blocks `39-40` are TypeErrors reading `listingSDK.client` because block 38's list call failed (test `marketplace.e2e.spec.ts:152-180`); block `51` is listCost 1,380,100 vs SDK quote 1,280,100 (+100,000 rewards opt-in) because earlier list/settle paths never ran, so the rewards app was never opted into the prize asset; contract `listing_cost` matches reference (diff table: Marketplace op/size delta only).
- **Confidence:** high. **Owner:** akita port caller code / typed `AbiCall`/`AbiPackedTailArgs` usage rather than router lowering (router side already matches).

## S-02 High — `txn OnCompletion; !; assert` emitted before the `UpdateApplication` route (all 18 C2 blocks)
- **Affected blocks:** `9-10,13-14,30,97,127-138` (includes block 130's wrapped `assert failed pc=242` on Meta).
- **Pattern:** 25 contracts declare `update`; `update-route-order.tsv` shows 20 of them place the `update` selector after the top-level OnCompletion guard, all of them via `__puya_contract_trait_dispatch_*`; reference places `main_update_route` before the guard in all 25.
- **Examples:**
  - Marketplace: puya `PW akita_marketplace` lines 12-14 (`txn OnCompletion; !; assert`) before any routing; update selector dispatch at lines 1113-1121 inside `__puya_contract_trait_dispatch_0`. Reference `Marketplace.approval.teal` lines 16-18 route `update`, lines 29-31 do the guard, lines 61-70 check `OnCompletion == 4`.
  - Meta: puya `PW akita_meta` top guard line 13-15, update selector only at line 1833; ref lines 26-34 route update before guard.
  - Failing targets: StakingPool (pc761), Auction (pc1111), InferenceNetwork (pc216), AuctionFactory (pc218), Marketplace (pc357), RaffleFactory (pc135/189), Meta (pc242), PollFactory (pc97), PrizeBoxFactory (pc110), StakingPoolFactory (pc172), Subscriptions (pc392), AkitaSocial (pc484).
- **Confidence:** high. **Owner:** `rustc_codegen_puya`/macro router emission ordering for trait-dispatched `UpdateApplication` methods (allowActions metadata is correct in ARC-56, behavior wrong).

## S-03 High — Missing create-time `GlobalState` `initialValue` writes (12 C12 tests)
- **Affected tests:** blocks `98-108` (11 agent-delegation tests; two shared-error pairs collapse to fewer error records) and `122` (`auto-renew`); all fail `expect(global.rekeyIndex).toBe(0n)` with `undefined` (`agent-delegation.e2e.spec.ts:333-336`, `auto-renew.e2e.spec.ts:362-365`).
- **Evidence:** reference `AbstractedAccount.approval.teal` lines 11-16 emit on creation `txn ApplicationID; bnz main_after_if_else@2; bytec 21 // "rekey_index"; intc_0; app_global_put`. puya-rs `akita_abstracted_account` has no top-of-main init (`PW` lines 5-14 jump straight from blocks to update route/guard) and only writes `rekey_index` in other methods (`PW` lines 2549, 3688; Rust `tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs:1013`). ARC-56 state keys/schema are identical (key `rekey_index`, uint64).
- **Broader latent gap (`missing-global-inits.tsv`):** reference has more top-of-main `app_global_put` initial writes than puya for 6 contracts: AbstractedAccount 0 vs 1 (`rekey_index`), Meta 0 vs 2 (`types_id`,`type_fees`), Raffle 0 vs 11 (`entry_count`,`ticket_count`,...), CollectibleVariations 0 vs 1 (`revision`), StakingPool 0 vs 7 (`entry_count=1`,`reward_count=1`,...), SubscriptionGate 1 vs 3 (`registry_cursor=1`, shapes). Port fields use plain `GlobalState<T>` without initial values; SDK `GlobalState::new` has no initial-value parameter (`crates/puya-sdk/src/storage.rs:941-985`).
- **Confidence:** high for blocks 98-108,122; medium/latent for the other 5 contracts. **Owner:** SDK/macro initial-value support + port declarations.

## S-04 High — Meta `currentRecordRevision` loads full box with `box_get` instead of 8-byte `box_extract` (all 11 C3 blocks)
- **Affected blocks:** `6-7,52-59,121` (`box_get produced a too big (15012/16343/16355/16360/16373) byte-array`, Meta PC 4038).
- **Evidence:** puya `akita_meta` `currentRecordRevision_56`: `PW` lines 2350-2363 (`box_len` 2356, `box_get` line 2359 = PC 4038). Reference `Meta.approval.teal` `currentRecordRevision` lines 3128-3154 uses `box_len` then `intc_0; pushint 8; box_extract` at lines 3143-3146. Rust source `tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-118` uses `self.records.exists(id)` / `self.records.get(id).revision` (full `BoxMap::get` → `box_get`, `crates/puya-sdk/src/storage.rs:2006-2020`); reference `smart_contracts/meta/contract.algo.ts:214-216` reads `.value.revision` which compiles to prefix extraction.
- **Confidence:** high. **Owner:** `puya-sdk` box projection/partial read (or Meta port using box_extract).

## S-05 High — CollectibleVariations `extract(1, 33)` vs reference `slice(1, 33)` (all 8 C4 blocks)
- **Affected blocks:** `21-27,29` (`extraction end 34 is beyond length: 33`, `akita_collectible_variations` PC 5968).
- **Evidence:** Rust `tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:997-1019`, line 1015 `set.extract(1, 33)` (extract takes length 33 → requires 34 bytes). Reference `collectible-variations/contract.algo.ts:858-868`, line 867 `set.slice(1, 33)` (end index 33 → 32 bytes, clamped). puya TEAL `check_writer_set_53` lines 3820-3830 has `extract 1 33` at line 3826 (PC 5968); reference TEAL lines 4829-4855 uses clamped `substring3` (no `extract 1 33`).
- **Confidence:** high. **Owner:** port fixture typo (should `extract(1, 32)` or substring/slice).

## S-06 High — CollectibleVariations external `get_asset_config` selector uses `uint64` instead of ABI `asset`
- **Affected blocks:** `28` (inner app 31905 = `MockSmartAsa` err pc 64; outer `akita_collectible_variations` pc 4344).
- **Evidence:** Rust marker `tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1428-1429` declares `get_asset_config(&self, arg0: u64)`, producing selector `0x2e9b9038` (hash of `get_asset_config(uint64)(...)`) emitted at `PW akita_collectible_variations` line 2714 (pc 4344). Reference `MockSmartAsa.approval.teal` routes `0xce2f05f3` (`get_asset_config(asset)(...)`; TEAL line 19), and reference `CollectibleVariations.approval.teal` line 3515 emits `0xce2f05f3`.
- **Confidence:** high. **Owner:** port marker ABI type (`asset` transaction/ref type rather than `u64`).

## S-07 High — InferenceNetwork attestation MBR constant wrong
- **Affected blocks:** `31` (`setAttestation` fails `ERR:errInbp`, PC 4920 `require_storage_payment_58`).
- **Evidence:** puya `tests/puya_parity/akita_social_other/common.rs:135` `INFERENCE_ATTESTATION_MBR = 31_700`; reference `smart_contracts/inference/constants.ts:37` `2500 + 400*(9+8+32+32) = 34_900`. puya `PW akita_inference_network` line 1600 `pushint 31700`; reference `InferenceNetwork.approval.teal` line 1840 `pushint 34900`; error at puya PC 4920/`require_storage_payment_58` line 2842; test helper pays 34,900 (`inference.e2e.spec.ts:67-68,231`).
- **Confidence:** high. **Owner:** port constant.

## S-08 Medium-high — SubscriptionGuildConsensus strict fixed-struct length assert rejects 48-byte test config
- **Affected blocks:** `110` (`assert failed pc=2613`, `pushint 16; ==; assert`, inner app `akita_subscription_guild_consensus`).
- **Evidence:** puya `PW akita_subscription_guild_consensus` lines 1487-1502 decode dynamic `governanceConfig` then assert decoded content `len == 16` (line 1502 PC 2613). Reference `SubscriptionGuildConsensus.approval.teal` `create` lines 1666-1738 validates dynamic arg header, then reads fields at offsets 2 and 10 without asserting total content length 16. `tests/references/.../factory.e2e.spec.ts:203-207` passes `encodeAbi('(uint64,address,uint64)', [1,creator,1])` (48 bytes) for subscription config; reference succeeds reading first 16 bytes, puya strict `Arc4Codec::arc4_decode` (`akita_subscription_guild_consensus/src/lib.rs:635-637`) traps.
- **Confidence:** medium-high (either test passes oversized config relying on lenient decode, or port strict decoder must match Puya-TS). **Owner:** port/SDK arc4 decode strictness or test config.

## S-09 High — Trait-dispatch router shape: methods outside top-level selector table and unknown-route `assert` instead of `err`
- **Affected blocks:** `15` (static TEAL facts vs ARC-56 routes; `akita_social_plugin`); `17,62` (K6 expected `err opcode`, got `assert failed pc=189` on `akita_raffle_factory`).
- **Evidence:** `PW akita_social_plugin` top-level `pushbytess` line 17 has 32 selectors; the 5 inherited trait methods (`updateAkitaDAO` 0x33e92c94, `opUp` 0x854dede0, `mbr` 0x14324fb7, `payWallMbr` 0xa134a278, `checkTipMbrRequirements` 0x344175f0) appear only inside `__puya_contract_trait_dispatch_0/1` (lines 3973+, selectors at 3986,4044). Reference `AkitaSocialPlugin.approval.teal` line 15/17 puts all 37 same selectors in the top-level pushbytess/match. `treeFacts(...).routes` = 32 vs `spec.methods` = 37 (test failure block 15). For unknown selectors, `PW akita_raffle_factory` lines 20-47 falls through trait-dispatch chain to `intc_0; b main_block@29; main_block@29: assert` (line 30, PC 189), while reference `RaffleFactory.approval.teal` lines 37-39 ends top-level `match ...; err` (also update route 16-18 before guard per S-02).
- **Confidence:** high. **Owner:** `rustc_codegen_puya`/macro router generation (trait dispatch) or static-test parser expectation; behavior difference is assert vs err on unrouted selector.

## S-10 High — TEAL textual/comment conventions break static TEAL-parsing tests
- **Affected blocks:** `91` (`legacy-abi.test.ts`), `93-96` (`guild-consensus-abi.test.ts`).
- **Evidence:** all 93 puya approval TEALs contain **0** `// method "..."` comments (reference artifacts have them; e.g. reference `SubscriptionGuildConsensus.approval.teal` has 7, including `pushbytes 0x468ebe63 // method "newService(...)"` line 3752). Tests `guild-consensus-abi.test.ts:57-76` scan for `pushbytes 0x[0-9a-f]{8} // method "..."`, find `[]`, so blocks 93-96 fail before checking arg counts/routing. Block 91 expects `\nlegacyTerms:` and `pushbytes base64(wGHE...)`: puya emits label `legacy_terms_144:` (`PW akita_social` line 7530) and hex `pushbytes 0xc061...` (line 7545); reference has `legacyTerms:` (line 7204) and `pushbytes base64(...)` (line 7238).
- **Confidence:** high. **Owner:** TEAL emission conventions (`rustc_codegen_puya`) or reference-specific static test assumptions.

## S-11 High — ARC-56 metadata gaps: missing `compilerInfo` and all state `desc` fields
- **Affected blocks:** `1` (release manifest compiler mix: undefined vs puya 5.10.1), `8` (Meta `state.maps.box.types` expected `desc`).
- **Evidence:** all 93 raw puya-rs ARC-56 files lack `compilerInfo` (93/93 `None`); all 93 reference files have `compilerInfo` (`puya 5.10.1`). Every state entry description present in reference is absent in puya: 497 missing descriptions across 93 contracts; 331 across the 30 failing-related contracts (e.g. `akita_meta` 8 missing including `maps.box.types.desc`; block 8 diff expected `desc: "the types (intents) of merkle trees that exist"`). All schema ints/bytes, keys, keyType/valueType and prefixes match reference (substantive diff count 0 for all 30 contracts).
- **Confidence:** high. **Owner:** ARC-56 emission (`arc56.rs`/attrs) or harness metadata enrichment.

## S-12 High/medium — Approval program size growth crosses page/limit boundaries (blocks 19,20,126,124-125; likely 109,111,112)
- **Size table:** see `top-size-deltas.tsv` (93 contracts). Largest failing-related deltas: AkitaSocial +3473 (15166 vs 11693), DAO +2009 (12875 vs 10866), Guild +1647 (14605 vs 12958), Subscriptions +981, SubscriptionGuildConsensus +821, FixedSignerGuildConsensus +804, NFDPlugin +667, StakingPool +624, RaffleFactory +319 (4070 vs 3751), Marketplace +315, AuctionPlugin +309 (4118 vs 3809), AbstractedAccount +294 (9217 vs 8923). Some are smaller (CollectibleVariations -1361; Raffle -296; Listing -49).
- **Exact mechanical consequences:**
  - Block 20: `akita_auction_plugin` approval 4118 B > 4096 limit → app create fails “approval program too long (4118 > 4096)”; reference 3809 B.
  - Block 19: `akita_raffle_factory` 4070 B vs reference/pin 3751 B (byte-pin test).
  - Block 126: `akita_arc58_dao` 12875 B vs 10866 B → pages ceil((size+4)/2048)=7 vs 6, one extra page = 100,000 µALGO; test expects 3,592,500 got 3,692,500 (`rollout.e2e.spec.ts:383`).
  - Blocks 124-125: `akita_arc58_guild` 14605 B vs 12958 B. `planGroups` uses `PLUGIN_UPLOAD_CHUNK=2026`: child txns = 1+ceil(size/2026)+1 = 10 vs reference 9; factory app txns=5 both; wrap=2 → puya 2+5+10=17 > MAX_GROUP_SIZE 16, reference 2+5+9=16 → puya plan splits and hits ACCT-3 blocker “factory and Guild child must land in one group”. Exact evidence `scripts/lib/principal-rollout.ts:253-297`, `principal-rollout-run.ts:371-381`.
  - Blocks 109,112: both fail strict `read budget exceeded (6709 > 6144)` on Guild/real-wallet update groups; `akita_arc58_guild` +1647 B and its consensus deps are larger. Confidence medium/low for exact budget attribution (L4).
  - Block 111: `AccessListCapacityError` during `MockGuildConsensusHost.consensusAction`; `akita_fixed_signer_guild_consensus` approval 6327 B vs 5523 B crosses 3→4 pages. Likely size/resource-page effect; confidence low/medium.
  - Block 92: staking-pool sponsored storage balance 65100 < min 100000; StakingPool is +624 B and also missing 7 create-time state initializations (S-03); L4/L5a.
- **Confidence:** high for 19,20,124-125,126; medium/low for 109,111,112,92.

## Non-shared / specific items
- Block 75 (`pushint 6; ==; assert`, app=50123 pc=2634): failing inner app matches no manifest contract approval (legacy/deployed child artifact from test compat), outer caller is new `akita_raffle_plugin`; do not attribute to current manifest teal without legacy artifact. Investigate in L3c with compat deployed fixture.
- Block 28 inner mock app=31905 is `MockSmartAsa` (reference mock artifact, not in manifest); root cause is S-06 selector mismatch.
- Block 52/53 secondary app=61081 is `MockMetaReader` (not in manifest).
- Block 39/40 and 51 are downstream of S-01 as noted.
