# L2-dao-oncompletion

Status: **COMPLETE** (static investigation; no source/artifact mutations)
Evidence dir: `../EVIDENCE/L2-dao-oncompletion/`  
Scratch: `target/triage/l2/` (`probe_pcs.py`, `pc_probe_output.txt`,
`router_compare.txt`, `table_data.txt`)

## Executive summary

All 18 assigned blocks share **one root cause**, proposed `RC-L2-01`:

> `puya-macros` generates a concrete contract approval router that runs the
> default `OnCompletion == NoOp` assertion (`txn OnCompletion; !; assert`) before
> falling back to `__puya_contract_traits_dispatch`. Every affected target
> defines its `update(string)void` method with
> `#[puya_sdk::method(..., allow_actions = ["UpdateApplication"])]` in a shared
> `#[puya_sdk::contract]` **trait** (not in the concrete contract impl), so the
> concrete router does not include `update` in its non-default OnCompletion
> grouping. The DAO/Update plugin submits the inner transaction correctly with
> `OnCompletion = UpdateApplication (4)`, but the target approval program
> rejects it at the outer `!OnCompletion` assert before trait dispatch can run.

No exceptions were found: blocks 9/10/13/14 (StakingPool/Auction child updates)
and block 30 (InferenceNetwork) hit the same generated early guard as the
factory/singleton upgrades (blocks 97, 127-129, 131-138). Block 130's
`AssertionError` expecting `errNdao` is the same guard firing before Meta's
`update` method can emit its `errNdao` logged error; blocks 13/14's
`AssertionError` expecting `'test interruption'` is the same StakingPool
early-guard failure (pc=761) happening during resource simulation before the
test's injected interruption point is reached.

Classification: **true parity defect** in `puya-macros` router codegen, not an
expected bytecode pin, metadata mismatch, harness bug, or resource limit.
Confidence: **high** (static TEAL/map/ARC-56/source comparison across all 12
distinct target contracts).

## All 18 blocks → target contract / PC / router evidence

Full table in `../EVIDENCE/L2-dao-oncompletion/pc_map.tsv`. Every failing PC is
the `assert` line immediately after `txn OnCompletion; !`; the puya-rs
`.approval.teal.map` maps each one to `crates/puya-sdk/src/lib.rs:97:5`
(SDK `assert` helper). TEAL line numbers below are from the puya-rs
`.approval.teal`.

| Block | Spec / test | Target contract (app from baseline) | PC | TEAL line (`assert`) | Trait defining `update` (`allow_actions=["UpdateApplication"]`) |
|---:|---|---|---:|---:|---|
| 9 | `tests/migration-scripts.e2e.spec.ts` > updates an existing pool… | StakingPool (122702) | 761 | 122 | `AkitaBase` (`akita_staking_pool/common.rs:1625`) |
| 10 | `tests/migration-scripts.e2e.spec.ts` > updates an existing auction… | Auction (122722) | 1111 | 297 | `FeeGeneratorBase` (`akita_auction_poll/common.rs:1693`) |
| 13 | `tests/update-resume.e2e.spec.ts` > executed proposal (status 50) | StakingPool (142835) | 761 | 122 | `AkitaBase` (`akita_staking_pool/common.rs:1625`) |
| 14 | `tests/update-resume.e2e.spec.ts` > approved not yet executed (status 40) | StakingPool (142848) | 761 | 122 | `AkitaBase` (`akita_staking_pool/common.rs:1625`) |
| 30 | `inference/inference-dao.e2e.spec.ts` > DAO upgrades network… | InferenceNetwork (108366) | 216 | 21 | `AkitaBase` (`akita_social_other/common.rs:1265`) |
| 97 | `sunset/sunset-integration.e2e.spec.ts` > DAO updates AuctionFactory… | AuctionFactory (138235) | 218 | 14 | `FeeGeneratorBase` (`akita_auction_poll/common.rs:1693`) |
| 127 | `update-akita-dao/rollout.e2e.spec.ts` > Phase 2 one group | RaffleFactory (59719) | 135 | 14 | `AkitaBase` (`akita_raffle_collectible/common.rs:1946`) |
| 128 | `update-akita-dao/rollout.e2e.spec.ts` > Phase 2 split | RaffleFactory (59719) | 135 | 14 | `AkitaBase` (`akita_raffle_collectible/common.rs:1946`) |
| 129 | `update-akita-dao/rollout.e2e.spec.ts` > Phase 2 window later | RaffleFactory (59719) | 135 | 14 | `AkitaBase` (`akita_raffle_collectible/common.rs:1946`) |
| 130 | `update-akita-dao.e2e.spec.ts` > Meta upgrades require DAO authorization | Meta (37014) | 242 | 15 | `FeeGeneratorBase` (`akita_marketplace/common.rs:1526`) |
| 131 | `dao.upgrade.e2e.spec.ts` > upgrade AuctionFactory | AuctionFactory (41163) | 218 | 14 | `FeeGeneratorBase` (`akita_auction_poll/common.rs:1693`) |
| 132 | `dao.upgrade.e2e.spec.ts` > upgrade Marketplace | Marketplace (41171) | 357 | 14 | `FeeGeneratorBase` (`akita_marketplace/common.rs:1526`) |
| 133 | `dao.upgrade.e2e.spec.ts` > upgrade RaffleFactory | RaffleFactory (41176) | 135 | 14 | `AkitaBase` (`akita_raffle_collectible/common.rs:1946`) |
| 134 | `dao.upgrade.e2e.spec.ts` > upgrade PollFactory | PollFactory (41183) | 97 | 14 | `FeeGeneratorBase` (`akita_auction_poll/common.rs:1693`) |
| 135 | `dao.upgrade.e2e.spec.ts` > upgrade PrizeBoxFactory | PrizeBoxFactory (41184) | 110 | 13 | `AkitaBase` (`akita_staking/common.rs:709`) |
| 136 | `dao.upgrade.e2e.spec.ts` > upgrade StakingPoolFactory | StakingPoolFactory (41143) | 172 | 14 | `AkitaBase` (`akita_staking_pool/common.rs:1625`) |
| 137 | `dao.upgrade.e2e.spec.ts` > upgrade Subscriptions | Subscriptions (41142) | 392 | 14 | `FeeGeneratorBase` (`akita_subscriptions/common.rs:1194`) |
| 138 | `dao.upgrade.e2e.spec.ts` > upgrade AkitaSocial | AkitaSocial (41158) | 484 | 24 | `AkitaBase` (`akita_social_core/common.rs:1444`) |

## Root-cause detail (shared by all clusters)

### Observed failure / PC mapping

All blocks except the downstream wrappers (13, 14, 130) show the primary error:

```text
logic eval error: inner tx 0 failed: logic eval error: assert failed pc=<PC>.
Details: app=<target>, pc=<PC>, opcodes=txn OnCompletion; !; assert.
Details: app=<outer>, pc=2526, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit
```

- `<outer>` (`app=121656`, `141881`, `107423`, `138365`, `60837`, `41294`) is the
  `UpdateAkitaDAOPlugin`; its pc=2526 maps to approval TEAL line 1510
  (`itxn_submit`, map `crates/puya-sdk/src/lib.rs:992:9`). The plugin's
  `push_update` intentionally sets
  `itxn::field_on_completion(OnCompletion::UpdateApplication)` (port
  `akita_update_akita_dao_plugin/src/lib.rs:359,378`; reference TS
  `update-akita-dao/contract.algo.ts:210,228`).
- `<target>` approval TEAL starts (after optional init branch) with the
  concrete router's default `NoOp` guard `txn OnCompletion; !; assert`; the
  reported PC is that `assert` line (see table). For StakingPool/Auction there
  is an explicit `delete` route before it; for Social/InferenceNetwork there is
  an init branch before it. None route `update` before it.
- The `update` selector (`0xea9180dd` for `update(string)void`) appears only
  deep inside `__puya_contract_trait_dispatch_*` (line numbers in `pc_map.tsv`),
  which is unreachable because the default guard traps first. Inside trait
  dispatch the update route is already correct
  (`txn OnCompletion; pushint 4; ==; assert`, see
  `ROUTER_DIFF_EVIDENCE.md` §2).

### Expected reference behavior

Reference Puya-TS flattens inherited methods into the router. Every target's
reference approval TEAL dispatches `ApplicationArgs[0]` via `match` including
`main_update_route@...` before the fallthrough `txn OnCompletion; !; assert`;
the update route explicitly asserts `txn OnCompletion; pushint 4 // UpdateApplication;
==; txn ApplicationID; &&; assert` and branches to `update`
(`ROUTER_DIFF_EVIDENCE.md` §3; exact lines in `pc_map.tsv`). ARC-56 metadata in
puya-rs already matches reference for all 12 contracts:
`methods[update].actions.call = ["UpdateApplication"]`. Thus only the emitted
router ordering differs.

### Component attribution & confidence

- **Owner:** `puya-macros` contract router generation
  (`crates/puya-macros/src/contract.rs`: `emit_router_body` /
  `emit_grouped_abi_dispatch` ~lines 3563, 3910; interaction with trait dispatch
  metadata in `crates/rustc_codegen_puya/src/contract_traits.rs` is only
  relevant if trait method actions are not currently exposed to the concrete
  router).
- **Root cause:** concrete router emits the default-group `NoOp` assert before
  invoking trait dispatch; trait-contributed methods with non-default
  `allow_actions` are absent from the concrete router's `OcMethodGroup` set.
  Explicit contract `#[method(allow_actions=["UpdateApplication"])]` methods work
  (counterexample below).
- **Confidence:** high.
- **Expected-vs-bug:** bug (true parity defect).

### Candidate validation

1. **Explicit-method counterexample already in tree:** `akita_abstracted_account`
   declares `update` with `allow_actions=["UpdateApplication"]` in its concrete
   impl (`src/lib.rs:898`). Its approval TEAL routes `0xea9180dd` at line 14 with
   `txn OnCompletion; pushint 4; ==; assert` before the `!OnCompletion` guard at
   line 69. `akita_arc58_guild` similarly routes explicit update at line 33
   before guard line 262. This isolates the miss to trait-contributed methods.
2. **Trait dispatch subroutine is already correct:** `__puya_contract_trait_dispatch_*`
   for all affected contracts contains the selector route and
   `OnCompletion == 4` assert; only its reachability is blocked.
3. **Throwaway fix experiment (not retained):** in a scratch copy/worktree,
   include trait `AbiMethodSpec`s in the concrete router's OC grouping (or emit
   trait fallback/dispatch before the default-group OC assert, keeping explicit
   `create`/default routes intact), rebuild `librustc_codegen_puya`, then check
   `akita_auction_factory` approval TEAL has `pushbytes 0xea9180dd` + update route
   before any `!OnCompletion` guard and rerun one targeted spec (e.g. block 131
   `dao.upgrade.e2e.spec.ts -t "should upgrade AuctionFactory to MockAuctionFactory"`
   and block 130 Meta test). Expected: update route asserts UpdateApplication,
   reaches `update(string)`, and block 130 yields `errNdao`.

---

## Dossier A — DAO/plugin upgrades of factory & singleton contracts (RC-L2-01)

- **Blocks / tests:** 30 (`inference-dao.e2e.spec.ts`), 97
  (`sunset-integration.e2e.spec.ts`), 127, 128, 129 (`rollout.e2e.spec.ts`),
  131–138 (`arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts`, 8 tests).
  Total 13 blocks: 30, 97, 127-129, 131-138.
- **Minimal repro:** see `MINIMAL_REPROS.md` cluster A; e.g.
  `flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts -t "should upgrade AuctionFactory to MockAuctionFactory"`.
  Static: `target/test-out/puya_parity/akita_auction_factory/...approval.teal`
  vs reference artifact path in `pc_map.tsv`.
- **Observed:** inner `UpdateApplication` from UpdateAkitaDAOPlugin fails in
  the target at `assert failed pc=<PC>` (`txn OnCompletion; !; assert`) with
  PCs 216/218/135/97/110/172/357/392/484 mapping to the early router assert in
  each target (table above; `ROUTER_DIFF_EVIDENCE.md` §1).
- **Expected:** reference router routes `update` selector before `!OnCompletion`
  and asserts `UpdateApplication (4)` in the route; upgrade writes `version` and
  preserves state (see reference `AuctionFactory.approval.teal:16-18,69-78`;
  similar `pc_map.tsv` lines for every contract). For block 127-129 the target
  is RaffleFactory; for block 97 AuctionFactory; block 30 InferenceNetwork.
- **Comparison evidence:** reference vs puya-rs TEAL router diff in
  `ROUTER_DIFF_EVIDENCE.md` §1-§3; ARC-56 update actions equal; inner plugin tx
  construction equal (`ROUTER_DIFF_EVIDENCE.md` §4).
- **Attribution:** `puya-macros` concrete router trait-method OC gap; confidence
  high; true parity defect.
- **Candidate validation:** explicit-update counterexamples and scratch patch
  test described above.

## Dossier B — Migration script updates existing child contracts (RC-L2-01)

- **Blocks / tests:** 9 (`tests/migration-scripts.e2e.spec.ts > updates an
  existing pool through DAO governance and preserves state`), 10 (`… updates an
  existing auction and preserves its sale state`).
- **Minimal repro:** see `MINIMAL_REPROS.md` cluster B.
- **Observed:** `updateChildren(ctx, 'staking-pool', factory, [pool], false)`
  and `updateChildren(ctx, 'auction', factory, [child], false)` call the
  Update plugin; inner UpdateApplication fails at StakingPool pc=761 / Auction
  pc=1111. PC maps: StakingPool pc 761 → approval TEAL line 122 `assert` in
  `main_block@5` after explicit `delete` route (TEAL lines 12-22 are explicit
  `delete(address)` route; line 122 is default guard); Auction pc 1111 → line
  297 `assert` in `main_block@15`. Both `.map` entries point to SDK
  `lib.rs:97:5`.
- **Expected:** `updateChildren` updates the live child's approval/clear via
  `UpdateApplication`, preserving existing global state (version changes to
  `ctx.options.version`; reference behavior per test assertions). Reference
  StakingPool/Auction routers route explicit `main_update_route@5/@6` through
  `match` at lines 55/81 before the NoOp guard at lines 64/91, and assert
  `OnCompletion == 4` in the update route (lines 94/120).
- **Comparison evidence:** `ROUTER_DIFF_EVIDENCE.md` §1-§3; `pc_map.tsv`
  rows 9,10. Trait definitions `akita_staking_pool/common.rs:1625` and
  `akita_auction_poll/common.rs:1693`.
- **Attribution:** same `RC-L2-01`; confidence high; true parity defect.
- **Candidate validation:** same scratch router fix; check StakingPool/Auction
  approval TEAL gets update route before line122/297 guard.

## Dossier C — `update-resume.e2e.spec.ts` downstream assertions (RC-L2-01)

- **Blocks / tests:** 13 (`executed proposal (status 50)`), 14 (`approved
  proposal not yet executed (status 40)`).
- **Minimal repro:** see `MINIMAL_REPROS.md` cluster C.
- **Observed:** outer failure is `AssertionError: expected [Function] to throw
  error including 'test interruption' but got 'Resource discovery failed:
  transaction … logic eval error: inner tx 0 failed: assert failed pc=761 …
  app=142835/142848, pc=761, opcodes=txn OnCompletion; !; assert; app=141881
  pc=2526 itxn_submit'`. Both are the StakingPool update method failing in
  resource discovery (`updateChildren` builds/simulates the Update plugin
  group inside `usePlugin` before the test's mocked interruption point).
- **Expected:** the test expects the update construction/send path to reach its
  injected interruption (`execution.send` throw in block 13; `executeProposal`
  rejection in block 14) and then resume; instead `usePlugin` fails earlier at
  the target's NoOp guard. Reference router routes StakingPool update before
  the guard (see Dossier B).
- **Comparison evidence:** identical to blocks 9/13/14 StakingPool pc=761;
  `ROUTER_DIFF_EVIDENCE.md`; `pc_map.tsv` rows 13,14.
- **Attribution:** downstream assertion masking `RC-L2-01`; confidence high;
  true parity defect (not a test harness issue).
- **Candidate validation:** after fixing `RC-L2-01`, rerun block 13/14; update
  group simulation should pass and hit the injected interruption.

## Dossier D — Unauthorized Meta update expecting `errNdao` (RC-L2-01)

- **Blocks / tests:** 130 (`smart_contracts/arc58/plugins/update-akita-dao/
  update-akita-dao.e2e.spec.ts > UpdateAkitaDAO plugin contract > Meta upgrades
  require DAO authorization and preserve records, roots, and types`).
- **Minimal repro:** see `MINIMAL_REPROS.md` cluster D.
- **Observed:** `meta.client.send.update.update({ args: { newVersion:
  'unauthorized' } })` fails with `logic eval error: assert failed pc=242.
  Details: app=37014, pc=242, opcodes=txn OnCompletion; !; assert`, not
  `/errNdao/`. Meta pc=242 maps to approval TEAL line 15 `assert`; its `update`
  selector is only in trait dispatch line 1833. Meta's `update` implementation
  (`akita_marketplace/common.rs:1526-1539`) would emit logged error `errNdao`
  if reached (reference `UpgradeableAkitaBaseContract.update` does the same via
  `errNotAkitaDao = 'errNdao'`, `errors.ts:24`; test spec lines 137-138 expect
  `RegExp(errNotAkitaDao)` and unchanged version `0.0.1`).
- **Expected:** unauthorized UpdateApplication call enters `update`, fails
  sender check, emits `ERR:errNdao`, leaves `version` unchanged. Reference Meta
  update route is at TEAL line 59 / match line 28 before guard line 34.
- **Comparison evidence:** `ROUTER_DIFF_EVIDENCE.md` §1-§3; `pc_map.tsv` row
  130.
- **Attribution:** same `RC-L2-01`; confidence high; true parity defect.
- **Candidate validation:** after router fix, run block 130 test; it should
  throw `errNdao` instead of `assert failed`.

---

## Unresolved / next experiments

- No unresolved cause for the 18 assigned blocks. The only open implementation
  choice belongs to the fix owner: include trait-derived method OC groups in the
  concrete router dispatch vs. reorder default `NoOp` assert after trait
  fallback. Either must preserve explicit `create`/`delete` routing (already
  working).
- Latent same-pattern contracts outside L2 that were not in these failing tests
  (for reference during fix validation): `akita_guild_consensus_factory`,
  `akita_raffle`, `akita_social_graph`, `akita_social_impact`,
  `akita_social_moderation`, `akita_hyper_swap`, `akita_staking` also emit
  trait-defined update selector after an earlier `!OnCompletion` guard. These
  may affect future upgrade tests and are good regression targets.

## Cross-lane links

- **L4 / update-akita-dao guild-factory-push:** shares the same Update plugin /
  factory upgrade path; if any failure there is an inner `UpdateApplication`
  rejected by a factory whose `update` lives in `common.rs` trait, it is
  `RC-L2-01` rather than a resource/phase-guard issue.
- **L5b metadata/pins:** ARC-56 `update` method `actions.call` already matches
  reference for all 12 targets; do not attribute L2 failures to ARC-56 metadata.
- **L7 cross-cutting TEAL diff:** the router-order signature (`!OnCompletion`
  before selector match; update selector only inside
  `__puya_contract_trait_dispatch_*`) appears in 21 Akita artifacts (including
  a couple of intentional/stub false positives), so it is a shared codegen
  pattern rather than 12 independent contract-port defects.
