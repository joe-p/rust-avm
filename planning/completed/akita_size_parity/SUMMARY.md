# Akita Size Parity — Completion Summary

## Outcome

- Target set (34 Akita contracts with baseline delta ≥ +100 B):
  - Baseline aggregate delta: **+16,091 B**
  - Final aggregate delta: **-1,965 B** (aggregate **1,965 B smaller** than the Puya-TS reference)
  - Reduction: **18,056 B (112.2% of the original target excess; plan target was ≥ 50% / ~8 KB)**
- All 95 Akita contracts: **-21,138 B** total vs baseline, **0 contracts larger** than baseline.
- Contracts still ≥ +100 B (5 of 34, down from 34):
  - `akita_subscription_guild_consensus` +227 B
  - `akita_fixed_signer_guild_consensus` +116 B
  - `akita_sunset_contract` +116 B
  - `akita_arc58_nfd_plugin` +114 B
  - `akita_locked_token_guild_consensus` +104 B
- All other 29 target contracts are below +100 B; many are now smaller than reference
  (e.g. `akita_social` -350, `akita_subscriptions` -406, `akita_staking_pool` -380,
  `akita_revenue_manager_plugin` -336, `akita_arc58_dao` +48, `akita_arc58_guild` -307).

## Residual causes / intentional divergences

- **C1 stack/frame scheduling** (~1,073 prologue slots across targets vs reference 0,
  `dig`/`bury`/`frame_dig` excess): root cause identified in Puya MIR stack allocation
  (`f_stack::f_stack_allocation` preallocates cross-block single-use transit locals because
  `x_stack::expensive_transits`/`schedule_edge_sets` excludes them). No `puya/` edits were
  made; the proposed minimal upstreamable patch is documented in
  `notes/backend-wave4.md`. Backend `sink_guarded_byte_extracts` already reduced target
  prologue slots 1,197 → 1,073.
- **C5 strict ARC-4 validation (RC-009/B2)**: where reference Puya-TS lazily extracts fields,
  puya-rs intentionally keeps strict external validation (malformed payload rejection).
  Consensus and merkle gate residuals include this intentional strictness; `notes/b2-c9-analysis.md`
  records the per-contract matrix and decision gate.
- **C7 router/trait dispatch**: macro fast path + backend trait metadata folding + chained
  selector-switch merge landed; remaining macro/router attributed bytes (~9 KB metric) mostly
  come from generated storage/trait plumbing and fixed slot/stack layout rather than dead
  dispatch branches.
- **C9 error/constant pooling**: audit found total error-literal bytes nearly equal to
  reference and zero intra-contract duplicate ERR literals; blindly pooling single-use
  inline errors regresses size. The real wins were plain-assert alignment in ports (landed)
  and fail-block/control-flow shape.
- **C6/C10** port-level whole-box decode/encode and micro-pattern divergences were addressed
  in the box-heavy contracts; remaining diffs are shared codegen shape.

## Landed changes (by area)

- **Backend** (`crates/rustc_codegen_puya/src/puya_backend/`):
  - `diamond_select.rs`: cost-aware diamond→select guards + repeated no-op chain policy.
  - `gap.rs` / `pipeline.rs`: post-opt/post-aggregate ICF, validator outer-loop sharing,
    redundant `box_len`/`box_read` folding, chained selector-switch merge,
    guarded byte-extract sinking into single-use blocks.
  - `intrinsics.rs` / `lower.rs` / `contract_traits.rs`: const-folded contract trait
    metadata (`have_non_default_oc`, `all_default_disallow`, checked guardless dispatch).
- **Macros** (`crates/puya-macros/src/contract.rs`):
  - Replaced blanket `outline_codec = n == 6` with dynamic-field-aware heuristic.
  - Reference-style router specialization and trait dispatch fast path (RC-002 preserved).
- **SDK** (`crates/puya-sdk/src/`):
  - `arc4.rs`: bool decode via MSB `getbit`; byte-seq validation classification.
  - `arrays.rs`: branchless `dyn_body_validate_elem` loop arithmetic, shared non-generic
    byte/string/u8 array validator (`dyn_body_validate_byte_seq`).
  - `intrinsics.rs`: new const trait metadata intrinsics for router specialization.
- **Parity ports** (`tests/puya_parity/akita_*/**`):
  - Removed over-eager `#[inline(always)]` on high-level helpers reference keeps outlined;
    outlined shared helpers where measured (e.g. rekey/spending-account, maxSettings).
  - Replaced large multi-return getters (`get_akita_app_list`, fee/plugin/settings getters,
    provider/pool/ticket views) with single-field/raw-bytes accessors.
  - Migrated hot whole-box paths to generated `field_*`/`BoxView` field ops (staking_pool,
    subscriptions, marketplace, revenue manager, social, abstracted account, etc.).
  - Raw pass-through after strict validation for pass-through ABI args/inner calls (NDF
    plugin, inference/hyper-swap/auction plugins, poll/update plugins, subscriptions).
  - Plain-assert alignment for helpers where reference uses plain `assert` comments.
- **Tests / diagnostics**:
  - `tests/puya_parity/akita_size_diag.py`: offline Phase 0 diagnostic tool.
  - `crates/cargo-puya/tests/arc4_validation.rs`: added `select` opcode support to the
    test-local AVM interpreter (needed by branchless array validation).
  - `tests/snapshots/counter_arc4_approval.snap`: intentionally updated for router
    specialization (removed redundant OC assert branch / prologue ops).

## Verification (final integrated tree)

- `cargo +nightly-2026-12-27 build --offline` — pass
- `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings` — pass
- `cargo +nightly-2026-12-27 test --offline` — pass (all workspace/unit/integration tests +
  snapshots; `rustc_codegen_puya` 95 tests)
- `cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity` — pass:
  - 445/445 contracts compiled; `compare.py` reports **Algod verification: 445/445 compiled cleanly**
  - ARC-56 validation: 295 artifacts valid
  - ARC-56 semantic comparison: 98 compared / 98 passed / 2 skipped (LogicSig no reference) / 0 failed
- `cargo +nightly-2026-12-27 metadata --offline --no-deps --format-version 1` — pass
- `BENCHMARKS.md` regenerated intentionally from refreshed artifacts.
- `puya/` submodule clean at `0241bdc02b499073e68e37b2a6643a4cd228ee4d` (no submodule edits).

## Notes

Detailed per-lane reports and measured A/B tables are in `notes/`:
`phase0-diagnostics.md`, `b2-c9-analysis.md`, `sdk-codecs*.md`, `select-lowering.md`,
`macro-codecs-router.md`, `router-fastpath.md`, `backend-core.md`, `backend-wave4.md`,
`port-*.md`.
