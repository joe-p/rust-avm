# Lane 3B — Cost-aware diamond/select lowering (C8)

Files changed: `crates/rustc_codegen_puya/src/puya_backend/diamond_select.rs` only.

## Current folding criteria (before change)

`fold_simple_diamonds` folded every recognized diamond whose arms were:
- straight-line, single-definition assignments of safe eager nodes
  (`Register`/constants/`Intrinsic` of `Bzero` (const <=4096),
  `Itob/Len/Not/Eq/Neq/Lt/Lte/Gt/Gte/Select`), and
- single/multi-scalar phis (`Uint64`/`Bytes`) at a 2-predecessor merge.

There was no cost check: any number of phis, any number of arm ops, any arm
constants, and every repeated/compact subroutine were converted to one
`select` per phi with all arm ops moved into the head block. AVM `select`
evaluates both operands eagerly, so:

- `maxSettings` (5 sequential `if a.field > b.field`) and `strongerSettings`
  (6) became compact register-to-register select chains. Because the converted
  helpers shrank, Puya inlined them at every call site (9x for DAO `maxSettings`,
  3x for guild `strongerSettings`), duplicating select/stack-shuffle code.
  Keeping the branches left those helpers large enough to stay outlined.
- Sequential `at_rest_principal_of` `Bytes` selects and a few other compact
  repeated chains cost a few extra bytes each.

## Implemented heuristic

All existing safety constraints and existing beneficial folds stay intact.
Added conservative cost guards in `diamond_select.rs`:

1. **Eager budget (`diamond_within_eager_budget`)**
   - Skip when moved arm ops exceed `2 * phis + 2` (arms substantially more
     complex than the selects they replace). Existing Bzero/multi-phi,
     pure-computation, and bytes-constant tests remain folded.
   - Skip when eagerly moving an arm would materialize a `BytesConstant` wider
     than 32 bytes in the head block (wide immediate push).
2. **Repeated compact no-op chain (`noop_chain_skip_policy`)**
   - Precomputes subroutine call counts (`compute_call_counts`).
   - For a repeated (`calls >= 2`), compact (`<= 48` blocks, `<= 24` ops)
     subroutine not marked `#[inline(never)]` (`inline != Some(false)`):
     - keep branches for a chain of `>= 3` no-op single-phi `Uint64` diamonds
       (`maxSettings`/`strongerSettings` shape);
     - keep branches for `>= 2` no-op single-phi `Bytes` diamonds
       (`at_rest_principal_of` shape).
   - Explicitly outlined helpers (`#[inline(never)]`) continue folding because
     the select version is smaller when emitted once.
3. Kept folding multi-phi diamonds, `Bzero` arms, constant arms, nested-select
   arms, and loop-body update diamonds: ablation showed skipping any of these
   regresses targets/others (e.g. skipping multi-phi in `staking_pool` +345 B,
   `createShuffleDisbursement_153` alone +249 B when skipped, skipping the loop
   update diamonds in `proposalCost` +33 B on DAO). Therefore no blanket
   loop-based or multi-phi skip was added.

No sub/source-name heuristics are used; rules are shape/cost/inline/call-count
based.

## Measurements (algod `/v2/teal/compile` bytecode size)

### HEAD baseline vs final working tree

Baseline was captured from clean HEAD (`87f3c33`) before edits, using the
isolated backend/cargo-puya. Final is the current working tree after this lane;
other agents were concurrently editing port/SDK files, so the final delta also
contains their changes.

| Contract | HEAD baseline | Final tree | Delta | select lines (base -> final) |
|---|---:|---:|---:|---:|
| `akita_arc58_dao` | 12887 | 12209 | -678 | 77 -> 37 |
| `akita_arc58_guild` | 14021 | 13414 | -607 | 44 -> 24 |
| `akita_staking_pool` | 14046 | 14037 | -9 | 45 -> 43 |
| `akita_raffle` (non-target) | 7833 | 7760 | -73 | 11 -> 11 |
| `akita_gate` (non-target) | 3050 | 3046 | -4 | 7 -> 7 |

All five compile with algod (`ok=True`).

### Controlled old-vs-new backend on frozen source snapshots

To isolate this lane from concurrent edits, old (`HEAD` `diamond_select.rs`) and
new backends were measured on two frozen snapshots.

Clean HEAD contracts (`/tmp/select-head-snapshot`):

| Contract | Old | New | Delta | select old -> new |
|---|---:|---:|---:|---:|
| `akita_arc58_dao` | 12887 | 12640 | -247 | 77 -> 32 |
| `akita_arc58_guild` | 14021 | 13918 | -103 | 44 -> 25 |
| `akita_staking_pool` | 14046 | 14042 | -4 | 45 -> 43 |
| `akita_raffle` | 7833 | 7833 | 0 | 11 -> 11 |
| `akita_gate` | 3050 | 3050 | 0 | 7 -> 7 |

Working-tree snapshot captured mid-run (includes concurrent port/SDK edits):

| Contract | Old | New | Delta | select old -> new |
|---|---:|---:|---:|---:|
| `akita_arc58_dao` | 12209 | 12209 | 0 | 37 -> 37 |
| `akita_arc58_guild` | 13884 | 13883 | -1 | 32 -> 31 |
| `akita_staking_pool` | 14041 | 14037 | -4 | 45 -> 43 |
| `akita_raffle` | 7760 | 7760 | 0 | 11 -> 11 |
| `akita_gate` | 3046 | 3046 | 0 | 7 -> 7 |

Additional working-tree snapshot contracts (old -> new): `akita_fixed_signer_guild_consensus`
5988 -> 5987, `akita_locked_token_guild_consensus` 3488 -> 3487,
`akita_subscription_guild_consensus` 5174 -> 5173. Unchanged:
`akita_arc58_dao_types` (1114), `akita_arc58_dao_proposal_validator` (4084),
`akita_merkle_address_gate` (806), `akita_raffle_factory` (3718),
`akita_social` (11778), `akita_staking` (7540), `akita_subscriptions` (11683).
No regressions observed.

(DAO `maxSettings` and guild `strongerSettings` in the mid-run snapshot already
had `#[inline(never)]` added by concurrent port lanes, which is why the new
heuristic deliberately keeps folding there and the HEAD-frozen snapshot shows
the larger C8 win.)

## Validation

- `CARGO_TARGET_DIR=$PWD/target/select-lane-target cargo +nightly-2026-12-27 test --offline -p rustc_codegen_puya diamond_select`
  — 18 passed, 0 failed (11 existing + 7 new cost-guard tests).
- Clippy: `CARGO_TARGET_DIR=$PWD/target/select-lane-target cargo +nightly-2026-12-27 clippy --offline -p rustc_codegen_puya --all-targets -- -D warnings` — clean.
- Full backend crate tests: 87 passed, 0 failed.
- Built isolated backend + `cargo-puya` in `target/select-lane-target`, contract
  target/output dirs isolated under `target/select-lane-*`.

## Risks / blockers

- Contract/SDK files are being edited concurrently by other Wave 1 lanes; total
  HEAD->final deltas combine lanes. The controlled old/new snapshots isolate this
  lane's effect and show no regressions.
- The repeated-chain heuristic depends on call counts and the `inline` attribute
  (`#[inline(never)]` bypasses the skip). Thresholds (compact <=48 blocks/<=24
  ops, chain counts) are conservative; if future port changes remove
  `#[inline(never)]` from settings helpers, this lane will again keep branches
  there, matching the HEAD snapshot win. Loop-based/multi-phi skips were tested
  and intentionally rejected because they regressed sizes.
