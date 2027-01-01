# L1c-other-args

Status: COMPLETE (investigation only)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence snippets are in `../EVIDENCE/L1c-other-args/`; scratch tooling is under
`target/triage/l1c_l3c/`.

## Summary

Block 11 is the same root cause as L1b's RaffleFactory `pc=2929` C1 failures:
`RaffleFactory::create_child_app` in the puya-rs Akita port manually emits **17**
raw `itxn_field ApplicationArgs` (selector + 16 ABI args) for the child `create`
call, whereas Puya-TS packs the last two args (`akitaDAOEscrow`, `sellerReferrer`)
into an ARC-4 tuple at `ApplicationArgs[15]` (16 total). AVM traps on the 17th
field with `too many application args`.

## Dossier — RC-L1c-01 (merge with L1b RC-L1b-01): RaffleFactory child-create 17 args

- **ID / tests:** Block 11 — `tests/migration-scripts.e2e.spec.ts > migration deployment and update scripts > updates an existing raffle and preserves its sale state`.
  Contract/group: `akita_raffle_factory` (`tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/Cargo.toml`);
  failure occurs when `boot.raffleFactory!.newRaffle(...)` is called
  (`tests/references/akita-sc/projects/akita-sc/tests/migration-scripts.e2e.spec.ts:129`).
- **Minimal reproduction:**
  - Contract/artifact compile:
    ```bash
    PUYA_PARITY_FILTER=akita_raffle_factory cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture
    ```
  - Frozen suite (serialized):
    ```bash
    flock /tmp/akita-localnet.lock bash -c 'cd target/akita-ref-tests/projects/akita-sc && ../../node_modules/.bin/vitest run tests/migration-scripts.e2e.spec.ts -t "updates an existing raffle and preserves its sale state"'
    ```
    (or equivalent `run_akita_reference_tests.py --skip-overlay --skip-build ...`).
  - Precondition: normal LocalNet bootstrap from the frozen workdir (migration test
    `beforeAll` bootstraps the DAO/universe, including the overlaid puya-rs
    `RaffleFactory`).
- **Observed failure:** `logic eval error: too many application args. Details: app=121539, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs`.
  Static mapping of `akita_raffle_factory.approval.teal` (`map_tool.py`) gives
  PC 2929 -> TEAL line 1692, the 17th `itxn_field ApplicationArgs` in
  `create_child_app` (selector line 1643 + 16 fields through line 1692; source-map
  entry resolves to inlined `crates/puya-sdk/src/lib.rs:1095`
  `itxn_field_application_args` from `src/lib.rs` `create_child_app`).
- **Expected behavior:** `newRaffle` succeeds and creates the raffle child;
  the test then updates it via `updateChildren` and asserts the sale state is
  preserved (`migration-scripts.e2e.spec.ts:119-135`). Reference
  `factory.algo.ts:141-170` uses `raffle.call.create({ args: [16 args] })`;
  Puya-TS emits 16 total `ApplicationArgs` (selector + 14 individual args +
  packed tail tuple of `akitaDAOEscrow` and `sellerReferrer`, built with
  `pushbytes 0x0022; ...; concat` before the selector; reference TEAL lines
  3245-3265, 3365-3400).
- **Comparison evidence:**
  - `planning/completed/akita_reference_triage/EVIDENCE/L1c-other-args/block11-raffle-child-appargs.md`
    contains the full TEAL/source/ref excerpts and counts (ours 17 vs reference 16).
  - puya-rs source `tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs:189-214`
    has 17 `field_application_args` calls (selector + 16), bypassing `AbiCall` /
    ARC-4 >15-arg tail packing. The child `Raffle::create` ABI itself has 16 params
    (`akita_raffle/src/lib.rs:485-503`), so ARC-4 tail packing (last two params)
    is required to stay within the 16-arg AVM limit.
  - Same `pc=2929` and identical opcodes/stack context (`itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs`)
    appear in the L1b RaffleFactory blocks (e.g. blocks 5, 16, 60-74, 76-90, 123);
    this is the same `create_child_app` call site.
- **Attribution:** True parity defect in the **puya-rs parity fixture/source port**
  (`akita_raffle_factory/src/lib.rs` manual itxn construction missing ARC-4
  >15-param tail packing), not `rustc_codegen_puya` lowering. Confidence: **high**.
  Expected-vs-bug: **bug** (contract/port source). Explains block 11 and the
  L1b `pc=2929` cluster (merge with L1b RC).
- **Candidate validation:** Static comparison above is sufficient; optional
  throwaway patch in a private copy: wrap the child `create` args in an
  `AbiCall`/16-arg tuple builder or pack `(akitaDAOEscrow, sellerReferrer)` as a
  tuple in `create_child_app`, rebuild only this parity contract, and re-run the
  migration spec — the `pc=2929` trap should disappear. Also check whether
  `Raffle::create` decoding accepts the packed tail (the SDK supports >15 ABI
  args) before applying.
