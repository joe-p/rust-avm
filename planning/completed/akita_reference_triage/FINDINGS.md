# Akita Reference Test Failure Investigation — Findings

**Status:** investigation complete (Phase 1 lanes complete; Phase 2 convergence + Phase 3 deliverables)  
**Baseline:** 138 failing Vitest test entries from `AKITA_TEST_FAILS.txt` (136 report blocks; 138 FAIL entries after splitting two shared blocks), reproduced against the frozen Phase 0 overlay/workdir (`BASELINE.md`).  
**Inputs:** lane reports in `lanes/`, per-RC evidence in `EVIDENCE/RC-###/`, machine-readable mapping in `CAUSE_MATRIX.tsv`, minimal repros in `MINIMAL_REPROS.md`, and the follow-up plan in `IMPLEMENTATION_PROPOSAL.md`.  
**Scope guardrail:** investigation only — no compiler, SDK, macro, fixture, reference, or artifact edits were made; no git submodule changes.

## Executive summary

All 138 entries are mapped to **19 unique root causes (`RC-001` … `RC-019`)**. The dominant pattern is **not** compiler/ABI metadata drift: for the 30 failing-related contracts, ARC-56 method signature sets, 4-byte selectors, actions, state schema (`global/local ints/bytes`), state keys/maps/prefixes, and template variables match the reference exactly (L7 diff table). The failures split into four main classes:

1. **62 C1 entries + 3 downstream (RC-001, 65 entries total):** hand-written Akita port inner calls (`Marketplace.createListingChild`, `RaffleFactory.create_child_app`) emit >16 individual `ApplicationArgs` because they manually field ARC-4 arguments without packing >15-argument tails into the `ApplicationArgs[15]` tuple. The child routers already decode the packed tail correctly.
2. **18 activation/routing entries (RC-002):** `#[contract]` trait methods with `allow_actions = ["UpdateApplication"]` are unreachable in the generated concrete approval router because its default `txn OnCompletion; !; assert` guard runs before `__puya_contract_traits_dispatch_*`.
3. **47 entries from port-specific logic/constant/box/ABI mistakes and reference-harness text assumptions** (RC-003 … RC-010, RC-015 … RC-019): e.g. Meta whole-box `box_get`, Collectible `extract(1,33)` off-by-one and wrong `asset` selector, Inference MBR constant, RafflePlugin gate/order, Staking reclaim address, missing `GlobalState(initialValue)` create-time writes, ARC-56 metadata omissions, and harness static-TEAL parsers.
4. **8 entries caused by puya-rs codegen size/opcode-cost divergence** (RC-011 … RC-014): AuctionPlugin 4118 B > 4096 B, Guild 14,605 B vs 12,958 B crossing read budget and one-group chunk threshold, FixedSigner opcode cost requiring 18 resource carriers, plus expected exact size/hash/page-count pins.

### Root-cause summary table

| RC | Title | Entries | Baseline category | Classification | Owner | Confidence |
|---|---|---:|---|---|---|---|
| RC-001 | Hand-written Akita port inner app calls omit ARC-4 >15-argument packed-tail encoding | 65 | C1, C13, C14 | TRUE parity defect — hand-written port fixture code (not compiler/SDK/macros/ARC-56/client) | tests/puya_parity Akita port fixtures: akita_marketplace createListingChild (`akita_marketplace/src/lib.rs:246-299`, fields 279-296) and akita_raffle_factory create_child_app (`akita_raffle_factory/src/lib.rs:189-214`) | High |
| RC-002 | Trait-provided UpdateApplication methods are routed after the concrete router's default NoOp OnCompletion guard | 18 | C2 | TRUE parity defect — puya-macros concrete-router dispatch order | crates/puya-macros/src/contract.rs (`emit_router_body` / `emit_grouped_abi_dispatch` vs trait dispatch `__puya_contract_trait_dispatch_*`) | High |
| RC-003 | Meta currentRecordRevision reads the whole >4 KB record box with box_get instead of box_extract | 11 | C3 | TRUE parity defect — hand-written port translation (secondary SDK ergonomics gap for box_extract field projection) | tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-118 (`BoxMap::get` whole-box read); secondary crates/puya-sdk ergonomics for partial struct/box field reads | High |
| RC-004 | CollectibleVariations writer-set decode uses extract(1, 33) off-by-one instead of slice(1, 33) | 8 | C4 | TRUE parity defect — hand-written port translation off-by-one | tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1015 (and latent same bug at :1042 and :1053) | High |
| RC-005 | CollectibleVariations Smart ASA get_asset_config ABI declaration uses uint64 selector instead of asset selector | 1 | C5 | TRUE parity defect — hand-written port ABI declaration | tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1427-1429 (trait declares `get_asset_config(&self, u64)` instead of resource-encoded AssetId/`asset`) | High |
| RC-006 | Router selector-miss explicit err is folded into assert failed (error-surface parity) | 2 | C5 | TRUE opcode-level parity defect (behavioral rejection/no-creation is correct, but expected `/err opcode executed/` surfaces as `assert failed pc=189`) | puya IR optimizer `simplify_control_ops` / router lowering preserving explicit Fail/err branches | High |
| RC-007 | InferenceNetwork INFERENCE_ATTESTATION_MBR port constant is 31_700 instead of 34_900 | 1 | C5 | TRUE parity defect — hand-written port constant | tests/puya_parity/akita_social_other/common.rs:135 (should match reference ATTESTATION_MBR = 34_900) | High |
| RC-008 | RafflePlugin gated ALGO enter emits inner group [payment, gate, raffle] instead of [gate, payment, raffle] | 1 | C6 | TRUE parity defect — hand-written port inner transaction order | tests/puya_parity/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:387-430 (same order issue in gated ALGO add at :535-547) | High |
| RC-009 | SubscriptionGuildConsensus strict 16-byte struct decode rejects stale 48-byte test config input | 1 | C6 | Reference test/fixture stale input exposed by stricter ARC-4 decoder; decoder-strictness parity question (not contract logic bug, not an accepted K6 break) | Reference harness test input (`factory.e2e.spec.ts:206` passes 48-byte `(uint64,address,uint64)`) vs puya-rs `Arc4Codec::arc4_decode` fixed-struct len check (`akita_arc58_guild_consensus/common.rs:462` / compiled pc=2613) | High |
| RC-010 | Staking port reclaim_app_stake pays the Staking app itself instead of the caller pool | 1 | C10 | TRUE parity defect — hand-written port logic | tests/puya_parity/akita_staking/akita_staking/src/lib.rs:1019 (`current_application_address()` should be `caller_application_address()`) | High |
| RC-011 | AuctionPlugin approval exceeds 4096 B (4118 B vs reference 3809 B) | 1 | C9 | TRUE puya-rs codegen/size defect | rustc_codegen_puya / puya-macros / SDK inlining (notably dedicated trait-dispatch emission ~213 B in AuctionPlugin plus general inlined SDK/ABI expansion) | High (cause), medium-high (share split) |
| RC-012 | Guild approval codegen bloat (14,605 B vs 12,958 B) crosses read-budget and one-group chunk thresholds | 4 | C11, C13, C7 | TRUE puya-rs codegen/size defect | rustc_codegen_puya / puya-macros / SDK inlining (Guild approval size/opcode bloat) | High (causal chain), medium (exact codegen attribution split) |
| RC-013 | FixedSignerGuildConsensus opcode-cost bloat (14,072 vs 11,291) requires 18 resource carriers (max 16) | 1 | C8 | TRUE puya-rs codegen efficiency/opcode-cost defect | rustc_codegen_puya / puya-macros / SDK inlining (ARC4 codec/member loop opcode cost) | High |
| RC-014 | Exact bytecode size/hash and program-page threshold pins differ from Puya-TS | 2 | C13 | EXPECTED pin / size-threshold consequence of larger puya-rs codegen (not a behavioral/ABI mismatch) | Expected test pins vs puya-rs codegen size (RaffleFactory 4,070 vs 3,751 B; AkitaDAO 12,875 vs 10,866 B crossing 6->7 pages and +100,000 sponsored MBR) | High |
| RC-015 | AbstractedAccount omits create-time initialization of GlobalState initialValue (rekey_index=0) | 12 | C12 | TRUE parity defect — hand-written port missing implicit GlobalState(initialValue) write | tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs (create() missing `rekey_index.set(0)` / #[puya_sdk::init]; SDK has no initialValue constructor) | High |
| RC-016 | ARC-56 state.maps.box.types omits legacy `desc` field | 1 | C13 | TRUE ARC-56 metadata parity gap for this test (desc is optional in ARC-56 but pinned by the legacy Meta consumer test) | crates/rustc_codegen_puya/src/arc56.rs `write_storage_maps` (and port doc-comment preservation) | High |
| RC-017 | Reference harness static TEAL parsers assume Puya-TS textual conventions (route tables, comments, labels) | 6 | C13 | Harness/reference-parser issue (puya-rs ABI routes/logic are correct; tests parse TEAL text) | Akita reference harness static TEAL extractors (`teal-facts.ts`, `legacy-abi.test.ts`, `guild-consensus-abi.test.ts`) — or optionally emit compatible TEAL comments/labels | High |
| RC-018 | puya-rs ARC-56 artifacts omit compilerInfo (mixed-compiler manifest error) | 1 | C15 | TRUE ARC-56 metadata packaging omission (reference release-manifest test expects compilerInfo) | crates/rustc_codegen_puya/src/arc56.rs:845-1061 (emits no `compilerInfo`, also no `sourceInfo`); overlay script adds only networks/source/byteCode | High |
| RC-019 | Frozen reference workdir copy lacks valid `.git`, so `git ls-files *.ts` fails | 1 | C16 | Harness/environment issue (not a compiler/artifact defect) | tests/puya_parity/run_akita_reference_tests.py:94-97 `shutil.copytree(..., ignore=... ".git")` leaves a broken `.git` file pointing at the original submodule gitdir | High |

## Deduplication and downstream-assertion handling

- Downstream `AssertionError`s whose `Received`/cause embeds a logic-eval failure are attached to the primary RC instead of double-counting: block 33 → RC-001; blocks 39/40 and 51 → RC-001; blocks 52/57/58 → RC-003; block 21 → RC-004; blocks 13/14/130 → RC-002.
- Blocks 124/125 were split between L4 and L5b: both are the same Guild size-threshold cause (RC-012), not metadata/ABI. Block 126 is an AkitaDAO page-threshold pin consequence (RC-014).
- RC-001 merges the L1a/L1b/L1c instances because the underlying mechanism is identical (missing ARC-4 packed-tail in manual port inner calls), while documenting the two distinct fixture source sites for parallel fixing.
- Category counts match the baseline table in `PLAN.md`: C1 62, C2 18, C3 11, C4 8, C5 4, C6 2, C7 2, C8 1, C9 1, C10 1, C11 1, C12 12, C13 11, C14 2, C15 1, C16 1.

## Root-cause catalog


### RC-001 — Hand-written Akita port inner app calls omit ARC-4 >15-argument packed-tail encoding

- **Affected entries (65):** 2, 3, 4, 5, 11, 16, 18, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 60, 61, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 113, 114, 115, 116, 117, 118, 119, 120, 123
- **Lane(s):** L1a / L1b / L1c (+ downstream L5b block 51, L5c blocks 39-40)
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port fixture code (not compiler/SDK/macros/ARC-56/client)
- **Owner / component:** tests/puya_parity Akita port fixtures: akita_marketplace createListingChild (`akita_marketplace/src/lib.rs:246-299`, fields 279-296) and akita_raffle_factory create_child_app (`akita_raffle_factory/src/lib.rs:189-214`)
- **Confidence:** High

Marketplace `createListingChild` manually fields Listing.create's 17 ABI args as 17 separate `itxn_field ApplicationArgs` plus selector = 18 fields, instead of packing args 14..16 (`prizeAmount`, `sellerReferrer`, `float`) into one ARC-4 tail tuple in ApplicationArgs[15]. AVM traps at Marketplace pc=5797 (TEAL line 3440) on the 17th field. RaffleFactory `create_child_app` has the same defect: selector + 16 individual args = 17 fields for Raffle.create (16 ABI args), trapping at factory pc=2929 (TEAL line 1692). Both child routers (Listing and Raffle) already decode the packed-tail layout correctly, and ARC-56 signatures/selectors/generated TS clients match the reference. The same tail-packing pattern is present in 62 C1 entries; block 33's expected `errPrlo` is masked by the trap, and blocks 39/40/51 are downstream test-state consequences of the failed Marketplace list().

- **Evidence:** all files from EVIDENCE/L1a-marketplace-args, EVIDENCE/L1b-raffle-args, EVIDENCE/L1c-other-args; L7 shared signature S-01 and hot blocks `akita_marketplace@5797` / `akita_raffle_factory@2929`
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/marketplace/marketplace.e2e.spec.ts -t "should create a new ASA listing"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Also check `akita_auction_factory` as a positive control (already packs its tail via `tail.arc4_encode()`).

### RC-002 — Trait-provided UpdateApplication methods are routed after the concrete router's default NoOp OnCompletion guard

- **Affected entries (18):** 9, 10, 13, 14, 30, 97, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138
- **Lane(s):** L2
- **Classification / expected-vs-bug:** TRUE parity defect — puya-macros concrete-router dispatch order
- **Owner / component:** crates/puya-macros/src/contract.rs (`emit_router_body` / `emit_grouped_abi_dispatch` vs trait dispatch `__puya_contract_trait_dispatch_*`)
- **Confidence:** High

All 18 entries are the same router-order failure. Target contracts declare `update(string)void` with `allow_actions=["UpdateApplication"]` in a shared `#[puya_sdk::contract]` trait, not in the concrete contract impl. The concrete approval router emits the default `txn OnCompletion; !; assert` (NoOp guard) before its fallback to `__puya_contract_traits_dispatch_*`; the UpdateApplication inner call therefore fails the NoOp guard before trait dispatch can reach the correct `OnCompletion == 4` route. Trait dispatch already contains the update route, and ARC-56 `actions.call=["UpdateApplication"]` matches reference. Reference Puya-TS flattens inherited methods and routes `update` before the default guard. Blocks 13/14 and 130 are downstream assertions masking this same trap.

- **Evidence:** all files from EVIDENCE/L2-dao-oncompletion; L7 `update-route-order.tsv` (20 of 25 update contracts route only inside trait dispatch after top guard)
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts -t "should upgrade AuctionFactory to MockAuctionFactory"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Explicitly contract-defined update (e.g. akita_abstracted_account) routes correctly and is a positive control. Latent in other trait-update artifacts (guild consensus factory, raffle, social graph/impact/moderation, hyper_swap, staking).

### RC-003 — Meta currentRecordRevision reads the whole >4 KB record box with box_get instead of box_extract

- **Affected entries (11):** 6, 7, 52, 53, 54, 55, 56, 57, 58, 59, 121
- **Lane(s):** L3a
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port translation (secondary SDK ergonomics gap for box_extract field projection)
- **Owner / component:** tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-118 (`BoxMap::get` whole-box read); secondary crates/puya-sdk ergonomics for partial struct/box field reads
- **Confidence:** High

Meta `currentRecordRevision` reads the full `m` record box via `BoxMap::get`, lowering to `box_get` at pc=4038. AVM rejects `box_get` for boxes >4096 B; all reported lengths (4106, 15012, 16343, 16345, 16355, 16357, 16360, 16373) are the expected 12-byte header plus record data. Reference Puya-TS lowers `records(id).value.revision` to `box_limit`/`box_len` + `box_extract 0 8` (reference Meta.approval.teal lines 3127-3155), so >4 KB records remain legal via box_resize/splice/extract. Key/prefix (`m`), offsets and client encoding match. This trap also masks block 52's expected `errMrev` and blocks 57/58's expected `errMrsl`.

- **Evidence:** all files from EVIDENCE/L3a-meta-box; L7 shared signature S-04
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-audit.e2e.spec.ts -t "ALG-03: response loss"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** MetaPlugin block 121 is the same Meta artifact trap reached via inner tx; block 8 (ARC-56 map desc) is separate metadata, not this read.

### RC-004 — CollectibleVariations writer-set decode uses extract(1, 33) off-by-one instead of slice(1, 33)

- **Affected entries (8):** 21, 22, 23, 24, 25, 26, 27, 29
- **Lane(s):** L3b
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port translation off-by-one
- **Owner / component:** tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1015 (and latent same bug at :1042 and :1053)
- **Confidence:** High

`check_writer_set` calls `set.extract(1, 33)` (start=1, length=33 => bytes [1..34)) on a 33-byte writer set `0x04 || root32`, trapping `extraction end 34 is beyond length: 33` at pc=5968 (`extract 1 33`). Reference `set.slice(1, 33)` is end-exclusive (32 bytes) and compiles to bounded `substring3` (reference contract.algo.ts:867, artifact lines 4828-4866). Same latent off-by-one exists in `sync_meta_root` update_root/add_root. Input/client encoding is correct; block 21's expected `errCvBa` is masked by this trap.

- **Evidence:** EVIDENCE/L3b-collectible-extract/pc5968_extract_teal_map_source.txt; reference_checkWriterSet_slice.txt; L7 shared signature S-05
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "Meta writer sets"`
- **Cross-links / notes:** Independent of RC-005 (block 28 selector).

### RC-005 — CollectibleVariations Smart ASA get_asset_config ABI declaration uses uint64 selector instead of asset selector

- **Affected entries (1):** 28
- **Lane(s):** L3b
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port ABI declaration
- **Owner / component:** tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1427-1429 (trait declares `get_asset_config(&self, u64)` instead of resource-encoded AssetId/`asset`)
- **Confidence:** High

Outer resolveCreator inner call (pc=4344 itxn_submit) sends selector 0x2e9b9038 = `get_asset_config(uint64)(...)`, but the reference/MockSmartAsa method is `get_asset_config(asset)(...)` with selector 0xce2f05f3. The MockSmartAsa router rejects the unknown selector at inner app 31905 pc=64 with `err`. Fix via `resource_encoding="index"` + AssetId or an explicit ABI selector override.

- **Evidence:** EVIDENCE/L3b-collectible-extract/block28_selector_and_err.txt; L7 shared signature S-06
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts -t "the controlling app names the creator"`
- **Cross-links / notes:** Only L3b block using the Smart ASA mock; independent of RC-004.

### RC-006 — Router selector-miss explicit err is folded into assert failed (error-surface parity)

- **Affected entries (2):** 17, 62
- **Lane(s):** L3c
- **Classification / expected-vs-bug:** TRUE opcode-level parity defect (behavioral rejection/no-creation is correct, but expected `/err opcode executed/` surfaces as `assert failed pc=189`)
- **Owner / component:** puya IR optimizer `simplify_control_ops` / router lowering preserving explicit Fail/err branches
- **Confidence:** High

For missing-route K6 checks, reference RaffleFactory routes unmatched selectors to `err`; puya-rs optimizes the explicit Fail/err branch into `bz label7; intc_1; assert` at pc=189, so the test sees `assert failed` instead of `/err opcode executed/`. The missing route is still rejected and nothing is created, so this is a surface parity issue rather than a functional routing hole. Candidate validation: compare a throwaway PUYA_OPT_LEVEL=0 / simplify_control_ops-disabled build.

- **Evidence:** EVIDENCE/L3c-misc-logic-eval/block17-62-router-err-vs-assert.md; L7 shared signature S-09 (unknown-selector fallback assert vs err)
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "K6: the DEPLOYED creation selectors"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Related router shape to RC-002/RC-017 but distinct: RC-002 is OnCompletion ordering; RC-017 is harness parser assumption.

### RC-007 — InferenceNetwork INFERENCE_ATTESTATION_MBR port constant is 31_700 instead of 34_900

- **Affected entries (1):** 31
- **Lane(s):** L3c
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port constant
- **Owner / component:** tests/puya_parity/akita_social_other/common.rs:135 (should match reference ATTESTATION_MBR = 34_900)
- **Confidence:** High

The Rust port's `INFERENCE_ATTESTATION_MBR` is 31_700 (omits +8 for the `kind` uint64). The test pays the reference `ATTESTATION_MBR` 34_900; `setAttestation` requires 31_700 and `require_storage_payment` rejects the exact payment with `ERR:errInbp` at pc=4920. Update the constant to 34_900.

- **Evidence:** EVIDENCE/L3c-misc-logic-eval/block31-inference-attestation-mbr.md; L7 shared signature S-07
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/inference/inference.e2e.spec.ts -t "the owner can publish an attestation"`
- **Cross-links / notes:** None outside L3c.

### RC-008 — RafflePlugin gated ALGO enter emits inner group [payment, gate, raffle] instead of [gate, payment, raffle]

- **Affected entries (1):** 75
- **Lane(s):** L3c
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port inner transaction order
- **Owner / component:** tests/puya_parity/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:387-430 (same order issue in gated ALGO add at :535-547)
- **Confidence:** High

The port emits the gated ALGO inner group as `[payment, gate, raffle]`; reference emits `[gateTxn, payment, raffle]`. The deployed child `gatedEnter` asserts GroupIndex-2 is the gate ApplicationCall (`pushint 6; ==; assert` at pc=2634); puya-rs supplies the payment (TypeEnum=1) there and traps. Apply the same ordering fix to gated ALGO `add`.

- **Evidence:** EVIDENCE/L3c-misc-logic-eval/block75-raffle-plugin-gated-order.md
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/raffle/principal.e2e.spec.ts -t "P2-REF-02"`
- **Cross-links / notes:** Also latent in gated add path; independent of RC-001 (creation C1) and RC-006 (err surface).

### RC-009 — SubscriptionGuildConsensus strict 16-byte struct decode rejects stale 48-byte test config input

- **Affected entries (1):** 110
- **Lane(s):** L3c
- **Classification / expected-vs-bug:** Reference test/fixture stale input exposed by stricter ARC-4 decoder; decoder-strictness parity question (not contract logic bug, not an accepted K6 break)
- **Owner / component:** Reference harness test input (`factory.e2e.spec.ts:206` passes 48-byte `(uint64,address,uint64)`) vs puya-rs `Arc4Codec::arc4_decode` fixed-struct len check (`akita_arc58_guild_consensus/common.rs:462` / compiled pc=2613)
- **Confidence:** High

The test builds a 48-byte `encodeAbi("(uint64,address,uint64)", ...)` and passes it where `SubscriptionConsensusConfig` is a 16-byte `(uint64,uint64)` struct. Reference `decodeArc4<Struct>` validates the outer dynamic header then reads the first 16 bytes leniently; puya-rs `Arc4Codec::arc4_decode` asserts `len == 16` (`pushint 16; ==; assert` at pc=2613) and traps. Validate with a private test-copy using `(1n,1n)`; and decide whether runtime decode strictness should match Puya-TS leniency.

- **Evidence:** EVIDENCE/L3c-misc-logic-eval/block110-subscription-config-decode.md; L7 shared signature S-08
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts -t "deploys and permanently binds fixed-signer and subscription consensus programs"`
- **Cross-links / notes:** Potential broader strictness parity question only if other contracts receive oversized runtime ABI payloads.

### RC-010 — Staking port reclaim_app_stake pays the Staking app itself instead of the caller pool

- **Affected entries (1):** 92
- **Lane(s):** L4
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port logic
- **Owner / component:** tests/puya_parity/akita_staking/akita_staking/src/lib.rs:1019 (`current_application_address()` should be `caller_application_address()`)
- **Confidence:** High

`reclaim_app_stake` pays `global::current_application_address()` (the Staking app account) rather than `caller_application_address()` (the StakingPool that owned the stake). Reference Staking.approval.teal uses `Global.callerApplicationAddress` (line ~3666; puya-rs has zero occurrences). The pool fails to receive the 34,900 µAlgo `APP_STAKES_MBR`, ending at 65,100 µAlgo < 100,000 min balance during Resource discovery.

- **Evidence:** EVIDENCE/L4-resource-limits/block92-staking-reclaim.md
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/staking-pool/staking-pool.e2e.spec.ts -t "a sponsored SOFT pool entry returns"`
- **Cross-links / notes:** Not a size/funding precondition; repro account KOMO... is the 4-box pool app after the failed simulation.

### RC-011 — AuctionPlugin approval exceeds 4096 B (4118 B vs reference 3809 B)

- **Affected entries (1):** 20
- **Lane(s):** L4
- **Classification / expected-vs-bug:** TRUE puya-rs codegen/size defect
- **Owner / component:** rustc_codegen_puya / puya-macros / SDK inlining (notably dedicated trait-dispatch emission ~213 B in AuctionPlugin plus general inlined SDK/ABI expansion)
- **Confidence:** High (cause), medium-high (share split)

AuctionPlugin approval is 4118 B with extraProgramPages=1, 22 B over the 4096 B limit; reference is 3809 B (+309 B). Traits/trait-dispatch emission accounts for ~213 B locally (__puya_contract_trait_dispatch_0/1 plus duplicated main/create fallback); remaining growth is general SDK/ABI expansion. Validate with a throwaway direct-routing build expected <=4096 B.

- **Evidence:** EVIDENCE/L4-resource-limits/block20-auction-plugin.md; L7 program-size table and hot blocks
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child"`
- **Cross-links / notes:** Same codegen-size family as RC-012/RC-013; distinct contract and threshold; related trait-dispatch shape to RC-002.

### RC-012 — Guild approval codegen bloat (14,605 B vs 12,958 B) crosses read-budget and one-group chunk thresholds

- **Affected entries (4):** 109, 112, 124, 125
- **Lane(s):** L4 (+ L5b block 124)
- **Classification / expected-vs-bug:** TRUE puya-rs codegen/size defect
- **Owner / component:** rustc_codegen_puya / puya-macros / SDK inlining (Guild approval size/opcode bloat)
- **Confidence:** High (causal chain), medium (exact codegen attribution split)

Guild approval is 14,605 B vs reference 12,958 B (+1,647 B, +12.7%). For blocks 109/112 this makes the read budget `(14609-8192)+292=6709 > 6144` supplied by 3 box references (reference: `(12962-8192)+292=5062`). The same size exceeds the 7*2026=14,182 B one-group upload threshold: planner totals 5 factory txns + 10 child txns + 2 = 17 > max 16, splits the factory/child groups, and triggers the ACCT-3 blocker/`Phase 2 refused` (blocks 124/125). Reference totals 16 txns and passes atomically. ARC-56 methods/schema match.

- **Evidence:** EVIDENCE/L4-resource-limits/block109-112-guild-read-budget.md; EVIDENCE/L4-resource-limits/block125-guild-factory-group.md; EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt; EVIDENCE/L4-resource-limits/program-sizes.tsv
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts -t "executes only the exact voted Guild update group"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Block 124/125 were initially routed to L5b metadata; evidence shows planner/size threshold, not metadata; block 126 is a separate AkitaDAO page threshold (RC-014).

### RC-013 — FixedSignerGuildConsensus opcode-cost bloat (14,072 vs 11,291) requires 18 resource carriers (max 16)

- **Affected entries (1):** 111
- **Lane(s):** L4
- **Classification / expected-vs-bug:** TRUE puya-rs codegen efficiency/opcode-cost defect
- **Owner / component:** rustc_codegen_puya / puya-macros / SDK inlining (ARC4 codec/member loop opcode cost)
- **Confidence:** High

FixedSignerGuildConsensus first addMembers(16) consumes 14,072 opcodes vs reference 11,291 (+2,781, +24.6%) with identical discovered resources (1 app, 17 boxes). It needs 18 vs 14 opcode carriers; since 1 + 18 > 16 txns, client raises `AccessListCapacityError: Access capacity requires 18 additional safe resource-carrier call(s)`. Program size is 6,327 vs 5,523 B (+804 B).

- **Evidence:** EVIDENCE/L4-resource-limits/block111-fixed-signer-opcodes.md; EVIDENCE/L4-resource-limits/program-sizes.tsv
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts`
- **Cross-links / notes:** Same codegen-efficiency family as RC-011/RC-012; controlled repro swaps only child FixedSigner approval to confirm 14 carriers with reference artifact.

### RC-014 — Exact bytecode size/hash and program-page threshold pins differ from Puya-TS

- **Affected entries (2):** 19, 126
- **Lane(s):** L5b
- **Classification / expected-vs-bug:** EXPECTED pin / size-threshold consequence of larger puya-rs codegen (not a behavioral/ABI mismatch)
- **Owner / component:** Expected test pins vs puya-rs codegen size (RaffleFactory 4,070 vs 3,751 B; AkitaDAO 12,875 vs 10,866 B crossing 6->7 pages and +100,000 sponsored MBR)
- **Confidence:** High

Block 19 pins the logged Puya-TS RaffleFactory approval size/hash (3751 B / 56c5f5a9); puya-rs emits 4070 B (sha a67ca127) with identical 15 method signatures and schema. Block 126 hardcodes sponsoredMbrAfter=3,592,500 assuming 10,866 B / 3 pages for AkitaDAO; puya-rs is 12,875 B (+2,009 B), crossing a program-page threshold and raising the quoted sponsored MBR to 3,692,500 (+100,000). Neither is an ABI/selector/metadata difference; both are expected consequences of codegen-size divergence and should not be blindly updated without deciding the size budget.

- **Evidence:** EVIDENCE/L5b-metadata-abi-pins/block-19-rafflefactory-pin.txt; EVIDENCE/L5b-metadata-abi-pins/blocks-124-126-size-thresholds.txt; L7 top-size-deltas.tsv
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/auction/principal-abi.test.ts` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Codegen-size family with RC-011/RC-012/RC-013; block 124/125 size threshold is functional and is RC-012, not RC-014.

### RC-015 — AbstractedAccount omits create-time initialization of GlobalState initialValue (rekey_index=0)

- **Affected entries (12):** 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 122
- **Lane(s):** L5a
- **Classification / expected-vs-bug:** TRUE parity defect — hand-written port missing implicit GlobalState(initialValue) write
- **Owner / component:** tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs (create() missing `rekey_index.set(0)` / #[puya_sdk::init]; SDK has no initialValue constructor)
- **Confidence:** High

Reference Puya-TS declares `rekeyIndex = GlobalState<uint64>({initialValue: 0, key: ...})` and emits an unconditional creation-time `app_global_put("rekey_index", 0)` before the router (reference AbstractedAccount.approval.teal lines 9-15). The puya-rs port declares plain `GlobalState<u64>` and never writes `rekey_index` in create or any init method; it only writes it later in verifyAuthAddress/rekeyToPlugin. After creation and rejected-only scenarios, `state.global.getAll().rekeyIndex` is undefined instead of 0n. ARC-56 schema/keys/client decoding match. Differential proof: cooldown variants that perform one successful invokeRaw (which writes rekey_index=0) pass; expiry variant fails.

- **Evidence:** all files from EVIDENCE/L5a-state-undefined; L7 missing-global-inits.tsv (latent class also in Meta, Raffle, CollectibleVariations, StakingPool, SubscriptionGate)
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/account/agent-delegation.e2e.spec.ts -t "safe-denies expiry in both preflight and execution"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** Latent systemic class: audit other Akita ports for missing initialValue writes; not shared with L5b metadata issues.

### RC-016 — ARC-56 state.maps.box.types omits legacy `desc` field

- **Affected entries (1):** 8
- **Lane(s):** L5b
- **Classification / expected-vs-bug:** TRUE ARC-56 metadata parity gap for this test (desc is optional in ARC-56 but pinned by the legacy Meta consumer test)
- **Owner / component:** crates/rustc_codegen_puya/src/arc56.rs `write_storage_maps` (and port doc-comment preservation)
- **Confidence:** High

The test deep-compares the Meta storage map metadata including `desc: "the types (intents) of merkle trees that exist"` on `state.maps.box.types`. puya-rs ARC-56 `write_storage_maps` emits only prefix/keyType/valueType (arc56.rs:1121-1141), and the port Meta source lacks the doc comment; reference state maps carry desc. All 497 reference state descriptions are absent across puya-rs artifacts (331 across failing contracts).

- **Evidence:** EVIDENCE/L5b-metadata-abi-pins/block-08-meta-map-desc.txt; L7 shared signature S-11 / contract-diff-table.tsv
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/meta-consumers.e2e.spec.ts -t "Meta retains legacy operations"`
- **Cross-links / notes:** Related to RC-018 (compilerInfo missing) as ARC-56 metadata completeness; separate fields/consumers from RC-003 box read.

### RC-017 — Reference harness static TEAL parsers assume Puya-TS textual conventions (route tables, comments, labels)

- **Affected entries (6):** 15, 91, 93, 94, 95, 96
- **Lane(s):** L5b
- **Classification / expected-vs-bug:** Harness/reference-parser issue (puya-rs ABI routes/logic are correct; tests parse TEAL text)
- **Owner / component:** Akita reference harness static TEAL extractors (`teal-facts.ts`, `legacy-abi.test.ts`, `guild-consensus-abi.test.ts`) — or optionally emit compatible TEAL comments/labels
- **Confidence:** High

Block 15's route extractor sees 32/37 SocialPlugin methods because 5 inherited trait methods live in `__puya_contract_trait_dispatch_*` subroutines (`pushbytess ...; frame_dig -1; match`) rather than the top-level `txna ApplicationArgs 0` table; all 37 ARC-56 routes exist. Block 91 searches `\nlegacyTerms:` but puya-rs emits `legacy_terms_144:` (logic contains all pinned checks). Blocks 93-96 parse `pushbytes 0x... // method "sig"` followed by `itxn_field ApplicationArgs`; puya-rs emits bare `pushbytes 0x...` (no `// method` comments across all 93 artifacts), so call lists are empty even though actual TEAL has hinted newService (12 AppArgs), newServiceCost (3), activateService (1) with no legacy selectors.

- **Evidence:** EVIDENCE/L5b-metadata-abi-pins/block-15-compat-static-routes.txt; EVIDENCE/L5b-metadata-abi-pins/block-91-legacy-terms-label.txt; EVIDENCE/L5b-metadata-abi-pins/blocks-93-96-guild-subscriptions-abi.txt; L7 shared signature S-10
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/compat/compat-static.test.ts -t "the working-tree TEAL facts describe the artifact byte code"` (see `MINIMAL_REPROS.md` for all commands)
- **Cross-links / notes:** ABI/route functionality is correct; this is distinct from RC-006 (router error surface) and RC-002 (router action ordering).

### RC-018 — puya-rs ARC-56 artifacts omit compilerInfo (mixed-compiler manifest error)

- **Affected entries (1):** 1
- **Lane(s):** L6
- **Classification / expected-vs-bug:** TRUE ARC-56 metadata packaging omission (reference release-manifest test expects compilerInfo)
- **Owner / component:** crates/rustc_codegen_puya/src/arc56.rs:845-1061 (emits no `compilerInfo`, also no `sourceInfo`); overlay script adds only networks/source/byteCode
- **Confidence:** High

`release-manifest.mjs:50-62` collects `compilerInfo.compilerName/Version/...`; the 93 overlaid puya-rs ARC-56 artifacts have no `compilerInfo` (producing `undefined undefined.undefined.undefined`), while 72 reference artifacts report `puya 5.10.1`, so `compilers.size !== 1` throws. All 93 raw puya-rs ARC-56 files lack compilerInfo.

- **Evidence:** EVIDENCE/L6-tooling/block-01-release-manifest.txt; L7 shared signature S-11
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/release-manifest.test.ts`
- **Cross-links / notes:** Same ARC-56 metadata theme as RC-016 (state desc) but different fields/consumer.

### RC-019 — Frozen reference workdir copy lacks valid `.git`, so `git ls-files *.ts` fails

- **Affected entries (1):** 12
- **Lane(s):** L6
- **Classification / expected-vs-bug:** Harness/environment issue (not a compiler/artifact defect)
- **Owner / component:** tests/puya_parity/run_akita_reference_tests.py:94-97 `shutil.copytree(..., ignore=... ".git")` leaves a broken `.git` file pointing at the original submodule gitdir
- **Confidence:** High

`plugin-index.test.ts` runs `git ls-files *.ts` in the copied workdir; the copy ignores `.git` directories/files (and the copied `.git` pointer resolves to a non-existent original submodule path), so git fails. Other 4 tests in the file pass. Unrelated to compiler/TEAL.

- **Evidence:** EVIDENCE/L6-tooling/block-12-plugin-index.txt
- **Minimal repro:** `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build tests/plugin-index.test.ts`
- **Cross-links / notes:** Harness-only; can be fixed by initializing/pointing git metadata in the workdir or adapting the test.

## Shared signatures confirmed by the L7 cross-cutting diff

- Reference/Puya-TS compilers flatten inherited trait methods and emit special `allowActions` routes (`update`/`deleteApplication`) before the default `!OnCompletion` guard; puya-rs trait dispatch is behind that guard (RC-002) and emits extra trait-dispatch wrapper code contributing to size growth (RC-011/RC-012).
- Puya-TS automatically packs >15 ABI args into `ApplicationArgs[15]` for both external calls and generated inner calls; hand-written puya-rs port inner calls must explicitly construct that tail tuple (RC-001). The generated routers already implement the packed-tail decoder.
- Puya-TS lowering of struct-field/box-field projections emits partial `box_extract` reads; `BoxMap::get` in the port emits a full `box_get` (RC-003) and the SDK has no initial-value constructor for `GlobalState` (RC-015).
- Reference TEAL contains `// method "..."` comments, uses original identifier labels, and routes `err` directly; puya-rs TEAL strips comments, snake_cases/mangles helper labels, and folds explicit `err` to `assert` in some control-flow shapes (RC-006, RC-017).
- Generator-size divergence is pervasive but only crosses functional thresholds in specific contracts (RC-011/RC-012/RC-013) and expected exact pins in others (RC-014).

## Unresolved / follow-up validation experiments

Every RC has a concrete candidate validation in its lane dossier; the main remaining validation experiments (none blocks classification) are:

1. RC-001: throwaway packed-tail patch in both port sites; rerun targeted Marketplace/Raffle/principal/plugin specs to expose any secondary assertions currently masked by the setup trap.
2. RC-002: fix trait OC group ordering in concrete router; validate block 131 and block 130 targeted specs and confirm explicit create/delete routing remains intact; regression-check other trait-update contracts.
3. RC-006: confirm a throwaway `PUYA_OPT_LEVEL=0` or disabled `simplify_control_ops` build restores `err` at pc=189 for blocks 17/62.
4. RC-009: confirm a private test-copy edit to `(1n,1n)` passes block 110; decide ARC-4 runtime decode strictness parity policy.
5. RC-011/RC-012/RC-013: private fixture-size/opcode-cost reduction experiments (direct trait routing, Guild <=14,040/14,182 B, FixedSigner `appBudgetConsumed <=12,600`) and reference-swap controls.
6. RC-014/RC-015/RC-003/RC-004/RC-005/RC-007/RC-008/RC-010: single-line/small port fixture fixes validated by their targeted specs.

## Phase 3 deliverables checklist

- [x] `FINDINGS.md` — catalog with evidence summary and confidence.
- [x] `CAUSE_MATRIX.tsv` — all 138 entries mapped to report marker, category, RC, owner, confidence, minimal repro.
- [x] `MINIMAL_REPROS.md` — exact filtered commands per RC.
- [x] `EVIDENCE/RC-###/` — per-RC evidence copies + READMEs (lane raw evidence retained under `EVIDENCE/L*/`).
- [x] `IMPLEMENTATION_PROPOSAL.md` — fix bundles, dependencies, parallelization, priority.
- [x] No source/SDK/macro/fixture/reference/artifact edits made; `target/akita-ref-tests` frozen overlay untouched.
