# Phase 0 Diagnostics: Akita Size Parity

Offline diagnostic script: `tests/puya_parity/akita_size_diag.py` (stdlib only).

## Usage

```bash
# All 95 Akita manifest contracts (default scope)
python3 tests/puya_parity/akita_size_diag.py

# The 34 target contracts from planning/todo/akita_size_parity/PLAN.md §3
python3 tests/puya_parity/akita_size_diag.py --targets

# Substring filter on contract id/category
python3 tests/puya_parity/akita_size_diag.py --filter akita_social

# Machine-readable rows (per-contract nested rust/reference metrics)
python3 tests/puya_parity/akita_size_diag.py --targets --json /tmp/akita_diag.json
```

The script is offline, deterministic, workspace-root-relative, and only reads
`target/test-out/puya_parity`, `tests/references/...` paths from
`tests/puya_parity/manifest.tsv`, and source files for `.teal.map` line text
(`target/puya-parity-workspace/...` first, then `tests/puya_parity/...`).

## Metric definitions

- **Bytes**: Rust size is `*.teal.map` mappings length (exact assembled size);
  reference size is computed by the script's AVM v11/v13 TEAL size calculator.
  For all 34 target contracts this matches `BENCHMARKS.md` byte deltas. Template
  placeholders default to empty bytes, matching Rust map sizes for `TMPL_*`
  (`akita_sunset_contract` is 1 B smaller than algod's dummy substitution on both
  sides, so its delta is unchanged).
- **Stack/frame ops**: counts of `dig`, `bury`, `frame_dig`, `frame_bury`,
  `uncover`, `cover`, `swap`. **Prologue slots** are the sum of `dupn N` operands
  in the `main` slot-reservation prologue (`intc_0; dupn N; <empty-bytes>; dupn M`).
- **Macro/router attributed bytes**: decoded Source Map v3 segments whose source
  line text starts with `#[puya_sdk::contract`, `#[puya_macros::contract`,
  `#[contract`, or contains `__puya_`. All mapped PCs align with parsed op starts
  (0 unmatched PCs for all 95 Akita Rust artifacts; exact op-size reconstruction
  is validated against map byte lengths).
- **Multi-return subroutine callers**: subroutines whose `proto <params> <returns>`
  has `returns > 1`; a callsite is counted as discarding when a `popn` or `cover`
  appears within the immediate post-call window (up to 12 instructions, stopping
  at branch/call/ret/err). Popn slots sum the operands of those `popn`s; cover
  ops count `cover` occurrences.
- **Duplicate validators**: exact duplicate groups are alpha-equivalent canonical
  subroutine bodies (labels normalized by relative target). Near-duplicate
  validator groups cluster validator-named subroutines (names containing
  `validate`/`validator`) with the same base name (`_<digits>` stripped) and
  `difflib.SequenceMatcher` opcode-sequence ratio >= 0.85 (or ratio >= 0.98
  across families). Table `dupV` shows `copies(+extra)` for near-duplicate
  validator groups.
- **Inline literals**: `pushbytes` literal payload bytes count hex and
  quoted-string literals (matching the PLAN baseline definition; base64/base32
  encoded program chunks are excluded). `ERR` bytes are payload bytes starting
  with `ERR:`. `bytecblock` entries are tokenized entries in the pool (quoted
  strings containing spaces count as one entry; naive whitespace splitting
  over-counts `" - Rewards"` in `akita_staking_pool` by 2, explaining PLAN's
  788 vs the exact 786 reference entries).
- **Select/branch**: counts of `select`, `bz`, `b`, `bnz`.

## Current aggregate summary — 34 target contracts

Command: `python3 tests/puya_parity/akita_size_diag.py --targets`
(34/34 paired; Rust 174,206 B vs reference 158,115 B, **+16,091 B**):

```text
Contracts: 34 (paired 34) | bytes 174206 vs 158115 (+16091 B)
Prologue slots: 1626 vs 0 | stack ops total 22774 vs 17238 (+5536)
Stack/frame ops R/ref(delta): dig=7238/3622(+3616), bury=3553/986(+2567), frame_dig=4059/2921(+1138), frame_bury=985/520(+465), uncover=2367/3353(-986), cover=1501/2051(-550), swap=3071/3785(-714)
Macro/router attributed bytes: 9638
Multi-return subroutines: 66 (calls 267, discard calls 145, popn slots 659, cover ops 214) vs ref 47 (calls 153, discard calls 72, popn slots 48, cover ops 74)
Duplicate/validator subroutines: validators 98 (dyn_body_validate 34), exact duplicate groups 1 (extra 1 / 106 B), near-duplicate validator groups 11 (24 subroutines, extra 13 / 1472 B) | ref validators 29 (dyn_body_validate 0), near-duplicate validator groups 0 (extra 0)
Inline literals: pushbytes 1283 (9041 B) vs ref 1220 (7968 B); ERR pushes 480 (5281 B) vs ref 356 (3917 B); bytecblock entries 621 (ERR 117) vs ref 786 (ERR 237)
Select/branch R/ref(delta): select=285/131(+154), bz=3460/2023(+1437), b=1811/1068(+743), bnz=556/1687(-1131)
```

The aggregate byte delta, stack/frame opcode deltas, branch/select deltas, inline
`ERR:` pushes/bytes, inline pushbytes literal bytes, and Rust `bytecblock` entry
count reproduce the PLAN §1/§2/§3 baseline exactly (with reference bytecblock
entries 786 exact vs 788 from naive whitespace splitting, see above).

## Baseline findings / callouts

- **Prologue slots** total 1,626 across the 34 targets (reference 0). Largest:
  `akita_arc58_dao` 190, `akita_social` 153, `akita_arc58_guild` 119,
  `akita_arc58_nfd_plugin` 102, `akita_revenue_manager_plugin` 102,
  `akita_staking` 87, `akita_staking_pool` 86, `akita_subscriptions` 62,
  `akita_auction_plugin` 62, `akita_inference_network` 60. Small/router contracts
  (`merkle_*_gate`, `dao_types`) have 0–7 slots.
- **Stack/frame ops**: Rust 22,774 vs reference 17,238 (+5,536). `dig` (+3,616),
  `bury` (+2,567), `frame_dig` (+1,138), `frame_bury` (+465) dominate; Rust uses
  fewer `uncover` (-986), `swap` (-714), `cover` (-550).
- **Macro/router attribution**: 9,638 B across 34; top `akita_social` 869 B,
  `akita_staking_pool` 835, `akita_arc58_guild` 678, `akita_subscriptions` 664,
  `akita_abstracted_account` 594, `akita_arc58_dao` 534,
  `akita_inference_network` 510, `akita_staking` 448,
  `akita_fixed_signer_guild_consensus` 422,
  `akita_subscription_guild_consensus` 355. Current recomputed bytes can differ
  slightly from the PLAN §3 estimates due to map/source line resolution against
  the build workspace.
- **Multi-return callers**: 66 multi-return subroutines, 267 calls, 145 discarding
  calls, 659 `popn` slots, 214 `cover` ops (reference: 47 / 153 / 72 / 48 / 74).
  Top `popn` consumers: `get_akita_app_list_32` in `akita_rewards_plugin` (12
  returns, 11 calls, 110 popn slots), `get_akita_app_list_21` in
  `akita_staking_plugin` (12 returns, 10 calls, 110), `get_akita_app_list_156` in
  `akita_subscriptions` (12 returns, 9 calls, 97), `get_akita_app_list_27` in
  `akita_staking_pool_plugin` (12 returns, 4 calls, 44),
  `get_akita_app_list_52` in `akita_raffle_factory` (12 returns, 4 calls, 43),
  `must_get_provider_61` in `akita_inference_network` (7 returns, 8 calls, 33),
  `grant_info_44` in `akita_meta_plugin` (12 returns, 3 calls, 33),
  `must_get_pool_91` in `akita_inference_network` (8 returns, 8 calls, 31).
- **Duplicate validators**: 98 validator subroutines (34 `dyn_body_validate_elem_*`)
  vs 29 reference validator subroutines (0 `dyn_body_validate_elem_*`). One exact
  duplicate group (poll `dyn_body_validate_elem_16`/`_25`, 106 B extra). 11
  near-duplicate validator groups / 24 subroutines / 13 extra (1,472 B extra):
  `akita_guild_plugin` 3 copies (86/69/71 instrs), `akita_arc58_dao` 3
  (101/86/79), and 2 copies each in `akita_abstracted_account`,
  `akita_fixed_signer_guild_consensus`, `akita_arc58_nfd_plugin`,
  `akita_update_akita_dao_plugin`, `akita_staking_pool_plugin`,
  `akita_sunset_contract`, `akita_staking_pool`, `akita_meta_plugin`,
  `akita_poll_plugin_contract`.
- **Inline errors/literals**: 480 inline `ERR:` pushes totaling 5,281 B vs 356
  pushes / 3,917 B reference (matches PLAN). All inline `pushbytes` literals 9,041 B
  vs 7,968 B reference. `bytecblock` entries 621 vs 786; pooled `ERR:` entries 117
  vs 237 (Rust still inlines 124 more error pushes than reference pools). Highest
  inline error-literal contracts: `akita_staking_pool` 649 B,
  `akita_revenue_manager_plugin` 429, `akita_abstracted_account` 429,
  `akita_inference_network` 407, `akita_staking` 341, `akita_social` 319,
  `akita_subscriptions` 319, `akita_arc58_dao` 309, `akita_raffle_factory` 297.
- **Select/branch**: `select` 285 vs 131 (+154), `bz` 3,460 vs 2,023 (+1,437),
  `b` 1,811 vs 1,068 (+743), `bnz` 556 vs 1,687 (-1,131). Biggest per-contract
  select excess: `akita_arc58_dao` 77 vs 6 (+71), `akita_arc58_guild` 44 vs 5
  (+39), `akita_staking_pool` 45 vs 18 (+27); `bz` excess is largest in
  `akita_social` +298, `akita_staking` +94, `akita_subscriptions` +91,
  `akita_staking_pool` +85, `akita_marketplace` +82.

## Full per-contract data

Run with `--json <path>` for every metric and detail list (multi-return subroutine
breakdowns, duplicate groups, attr source lines, literal counts, stack/branch
counts for both Rust and reference).
