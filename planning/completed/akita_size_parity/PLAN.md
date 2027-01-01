# Akita Size Parity: Contracts with ≥ +100 B Delta

## 1. Executive Summary

`BENCHMARKS.md` compares `puya-rs` (Rust MIR → Puya IR → TEAL) against the
Puya-TS 1.3.1 reference for 76 Akita contracts. This plan targets the **34 Akita
contracts with a byte delta of ≥ +100 B**.

Aggregate delta across those 34 contracts:

- **+16,091 B** total byte delta
- **+~7,068 instructions**
- **+6,175 stack/control-flow instructions**
- **+1,935 AVM/opcode instructions**
- **+659 comparison/logical instructions**
- **-1,504 constant instructions** (but inline literal bytes increase)
- Branch instructions roughly cancel in aggregate but swing heavily per contract
  (`bz +1,437`, `b +743`, `bnz -1,131`)

The largest deltas are `akita_social` (+3,452 B), `akita_arc58_dao` (+2,021 B),
`akita_arc58_guild` (+1,063 B), `akita_subscriptions` (+954 B),
`akita_subscription_guild_consensus` (+745 B),
`akita_fixed_signer_guild_consensus` (+736 B),
`akita_arc58_nfd_plugin` (+675 B), `akita_inference_plugin` (+602 B), and
`akita_staking_pool` (+574 B).

The excess comes from ten categories (C1–C10 below). The biggest are:

1. **C1 Stack scheduling / fixed frame slots / branch layout** — largest universal
   driver; fixed `dupn` slot prologues and heavy `dig`/`bury`/`frame_dig` use.
2. **C2 Inlining/outlining policy and helper factoring** — over-eager
   `#[inline(always)]` in port/SDK helpers vs reference shared subroutines, plus
   forced outlining of 6-field struct codecs and `#[inline(never)]` validators.
3. **C3 Multi-return helpers / dead-field elimination** — 6–15 slot helpers whose
   callers discard most results with `cover`/`popn`.
4. **C4 Eager ABI decoding and pass-through re-encoding** — reference keeps raw
   `ApplicationArgs` and lazily decodes; Rust decodes all args and re-encodes them.
5. **C5 ARC-4 struct/tuple representation, validation, and codec codegen** — generic
   eager validation/encode vs reference lazy encoded-bytes/specialized validation.
6. **C6 Box/storage access model** — whole-value `box_get`/decode/encode vs
   reference field-level `box_extract`/`box_replace`/`BoxView`.
7. **C7 Macro-generated router and trait dispatch** — extra branches, prologues,
   split selector matches, repeated `ApplicationArgs[0]` handling.
8. **C8 Select/ternary lowering** — eager `Select` diamonds vs reference branches
   and shared helpers (`akita_arc58_dao` `select 77 vs 6`).
9. **C9 Fail/error handling and constant pooling** — inline `pushbytes` error
   literals, `pushint`/`bytec` pool shifts, shared fail branches causing spills.
10. **C10 Opcode/SDK micro-patterns and port-specific divergences** — bool/u8 codecs,
    repeated globals/param checks, helper factoring differences, extra port checks.

**Target:** cut the aggregate delta by at least **50% (~8 KB)**, reduce the small
router/validation-heavy contracts (`merkle_*_gate`, `poll_plugin_contract`,
`sunset_*`, `dao_types`) from ≥ +100 B to near parity, preserve 445/445 `algod`
compilation, ARC-56 semantic parity, and avoid regressions on already-smaller
Akita contracts (`akita_raffle`, `akita_gate`, `akita_collectible_variations`,
etc.) and xGov/RETI/Puya parity tables.

---

## 2. Baseline & Measurement Method

- Source: `BENCHMARKS.md` Akita section (Puya-TS baseline).
- Rust artifacts: `target/test-out/puya_parity/<contract_id>/<contract_id>.approval.teal`
  and `.clear.teal`.
- Reference artifacts:
  `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/**`.
- Compile check:
  `python3 tests/puya_parity/compare.py` (with `ALGOD_URL` pointing at a reachable
  localnet/testnet or using the offline map sizes), or regenerate after building
  all artifacts.
- Semantic/ABI checks:
  `tests/puya_parity/arc56_compare.py`, `tests/puya_parity/arc56_validate.py`, and
  `cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity`.
- Before committing to a phase:
  ```bash
  cargo +nightly-2026-12-27 build --offline
  cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  ```
- For fast inspection while iterating:
  ```bash
  PUYA_PARITY_FILTER=akita_social cargo +nightly-2026-12-27 test --offline \
    -p cargo-puya --test puya_parity -- --nocapture
  ```
- Baseline opcode histogram across the 34 target contracts:
  - `dig +3616`, `bury +2567`, `frame_dig +1138`, `frame_bury +465`
  - `uncover -986`, `swap -714`, `cover -550`
  - `itob +670`, `concat +541`, `extract +213`, `len +264`, `getbyte +359`
  - `getbit -214`, `!= +128`, `bz +1437`, `b +743`, `bnz -1131`
  - `err -488`, `log -471`, `return -627`
  - `select +154`, `&& -73`, `|| -5`

---

## 3. Target Contract Inventory

All 34 Akita contracts with delta ≥ +100 B, sorted by byte delta. Category codes
refer to Section 4.

| Contract | Delta | Primary categories / concrete evidence |
|---|---:|---|
| `akita_social` | +3452 | C1 (+924 stack, 153 prologue slots); C7 878 attr bytes; C2 ~20 ref helpers inlined (`principalOf` etc); C4 itob+36/concat+66; C9 319 B inline errors; C5 validation; C6 whole-box updates; C10 `aal` reads 24 vs 7, `==+115`, `getbyte+24` |
| `akita_arc58_dao` | +2021 | C1 (+833, 190 slots); C8 select 77 vs 6 (`maxSettings` inlined 9×); C6 extract64 179 vs 94 / box_extract -29; C5 generic codecs + 3 duplicate validators; C7 534 attr; C9 309 B errors; C3 multi-return popn |
| `akita_arc58_guild` | +1063 | C1 (+682, 119 slots); C6 box_extract -44/extract64 +92; C5 6-field codec outlined (encode 24 calls, decode 20), 3 duplicate validators; C2 helper inlining; C7 678 attr; C9 165 B errors; C10 itob+42 |
| `akita_subscriptions` | +954 | C3 `get_akita_app_list_156` 12 returns × 9 calls with `popn`; C1 (+432, 62 slots); C4 concat+113/extract+86/itob+46; C6 box_extract -36; C2 helper inlining; C7 676 attr; C9 319 B errors |
| `akita_subscription_guild_consensus` | +745 | C5 6-field `GuildProposalSettings` validate/decode/encode per item; duplicate validators; C1 (+252, 41 slots); C2 helper inlining; C7 379 attr; C4 itob+20/concat+27; C9 88 B errors |
| `akita_fixed_signer_guild_consensus` | +736 | C5 same 6-field codec loop (`arc4_validate_72`+`decode_unchecked_73`+`encode_170` per item); duplicate validators; C1 (+267, 44 slots); C2 inlined helpers; C7 446 attr; C4 itob+22/concat+30 |
| `akita_arc58_nfd_plugin` | +675 | C2 `getControlledSpendingAccount` inlined 21×, `rekeyAddress` 17×; C5 `require_scoped_grant` + `dyn_body_validate_elem` 79 + `dyn_array_get` 33 for `PluginInfo` return, duplicate validators; C1 (+143, 102 slots); C4 getbyte+26/getbit-22/itob+16; C10 global+34/params extra; C9 110 B errors |
| `akita_inference_plugin` | +602 | C2 getControlledSpendingAccount/rekeyAddress/isAdminWindow/policy/grantInfo/grant inlined + helper refactor (`grant_context`, `policy_body`); C5 validation helpers; C1 (+158, 52 slots); C10 `==+26`, itob+19/concat+17; C7 86 attr; C9 99 B errors |
| `akita_staking_pool` | +574 | C1 (+388, 86 slots); C6 box_extract -87/box_replace -31/box_get+20, concat+129/itob+94/extract+50; C3 multi-return callers popn; C2 helper inlining; C5 validators; C7 839 attr; C9 649 B errors; C8 select+27 |
| `akita_locked_token_guild_consensus` | +514 | C5 6-field codec per item, outlined encode/validate/decode; C1 (+219, 48 slots); C2 helper inlining; C7 277 attr; C4 itob+17/concat+26; C9 143 B errors |
| `akita_staking` | +361 | C1 (+260, 87 slots); C2 getWeightedAge/releaseDeposit/assertPlainPayment/recordPayer inlined; C3 clampSoft multi-return popn; C4 itob+38/getbyte+15; C5 validators; C7 457 attr; C9 341 B errors; C10 bitlen+9 |
| `akita_revenue_manager_plugin` | +304 | C1 (+201, 102 slots); C2 rekeyAddress/getEscrow inlined; C4 concat+38/getbyte+25/itob+10/extract+15; C5 validators + `dyn_array_get`; C7 202 attr; C9 429 B errors |
| `akita_marketplace` | +293 | C1 (+141, 30 slots); C2 principalOf/childExtraPages/rewardsOptInCost/assertSafeAssetTransfer inlined, helper factoring; C10 !=+32/balance+9/min_balance+9/sha512+7; C7 347 attr; C5 validation; C4 eager encode; C9 187 B errors |
| `akita_marketplace_plugin` | +279 | C2 getControlledSpendingAccount 5×/rekeyAddress 8×/pluginPrincipalOf/gateCtx/isGenuineWallet inlined; C5 dyn_body_validate_elem(79) + wallet_controls_live; C1 (+69, 46 slots); C4 itob+29; C7 120 attr; C9 110 B errors |
| `akita_auction_plugin` | +277 | C2 getControlledSpendingAccount 12×/rekeyAddress 17×/gateSubject/isGenuineWallet inlined; C5 dyn_body_validate_elem(79); C1 (+58, 62 slots); C4 itob+31/btoi+20/getbyte+14; C7 210 attr; C10 global+19; C9 99 B errors |
| `akita_abstracted_account` | +262 | C1 (+144, 44 slots); C6 box_extract -36/box_get+14/box_replace -8; C10 getbyte+24/getbit-24, arithmetic diffs, port helper factoring; C2 helper refactor/inlining; C5 validation duplicates/dyn_array; C7 597 attr; C9 429 B errors |
| `akita_poll_plugin_contract` | +247 | C7 102 attr + trait dispatch; C2 getControlledSpendingAccount/rekeyAddress inlined; C5 static_array_validate + duplicate `dyn_body_validate_elem` ×2; C4 pass-through re-encode itob+6/getbyte+4, bool decode/encode; C1 (+66, 17 slots); C9 33 B errors |
| `akita_raffle_factory` | +246 | C3 `get_akita_app_list` 12 returns, `get_nft_fees` 15 returns, `get_plugin_app_list`/`child_costs`/`principal_of` multi-return popn; C1 (+84, 13 slots); C2 childApprovalChunk inlined 4×; C4 itob+10/concat+10/sha512+14; C5 static validator; C9 297 B errors |
| `akita_meta_plugin` | +234 | C2 getControlledSpendingAccount/rekeyAddress inlined + port helper factoring; method outlining mismatch (`addType` etc. outlined in ref, inlined in Rust); C5 two duplicate `dyn_body_validate_elem` + dyn_array_get; C1 (+118 stack); C10 itob+20/getbyte+12/getbit-9; C7 175 attr; C9 165 B errors |
| `akita_rewards_plugin` | +225 | C3 `get_akita_app_list_32` 12 returns × 11 calls with popn; C2 `BaseRewards.mbr` inlined 5×; C4 itob+31/getbyte+17/getbit-17; C1 (+36, 8 slots); C5 static validator; C7 246 attr; C9 22 B errors |
| `akita_arc58_dao_plugin` | +189 | C2 getControlledSpendingAccount 9×/rekeyAddress 10× inlined; C5 dyn_body_validate_elem; C1 (+52, 30 slots); C4 itob+10/getbyte+11/getbit-9; C7 97 attr; C9 22 B errors |
| `akita_hyper_swap_plugin` | +183 | C2 getControlledSpendingAccount 6×/rekeyAddress 7× inlined; C5 static_array_validate; C1 (+60, 36 slots); C4 itob+18/getbyte+6/getbit-6; C7 105 attr; C9 22 B errors |
| `akita_arc58_guild_factory` | +169 | C1 (+56, 30 slots); C2 inner_pay/helper factoring; C5 validation; C7 249 attr; C10 `app_global_get +15 / get_ex -13`, len+14; C9 99 B errors |
| `akita_sunset_contract` | +168 | C7 67 attr + custom action dispatch shape; C1 (+65, 9 slots); C2 `dynamic_array_read_dynamic_element` inlined 4×; C5 static_array_validate + two duplicate `dyn_body_validate_elem` + `dyn_array_get_34` (33 vs ref 29); C4 eager encoding |
| `akita_arc58_dao_types` | +152 | C5 generic tuple decode/validation/encode + 4 outlined codec helpers (decode30/encode33/validate36/static_array13) called 1–10× vs reference 0 helpers; C7 162 attr; C1 (+36 stack); C10 len+22/>=+14 |
| `akita_update_akita_dao_plugin` | +151 | C7 120 attr; C1 (+75, 9 slots); C5 two duplicate `dyn_body_validate_elem` + dyn_array_get + static_array_validate; C4 getbyte+10/getbit-9; C2 helper factoring; C9 11 B errors |
| `akita_guild_plugin` | +150 | C4 itob+45/extract+37/concat+24/getbyte+26/!=+24/btoi+19; C5 arc4 encode/decode/validate helpers + 3 duplicate `dyn_body_validate_elem` (86+71+69) + static_array_validate; C10 bool/u8 codec, wide-op offset (instr -30 but bytes +150); C7 212 attr; C1 mixed stack shifts |
| `akita_raffle_plugin` | +144 | C2 getControlledSpendingAccount 11×/rekeyAddress 21×/gateSubject/isGenuineWallet inlined; C5 dyn_body_validate_elem (79) + static_array_validate; C4 itob+11/getbyte+13/getbit-13; C1 stack ~flat; C7 211 attr; C9 88 B errors |
| `akita_merkle_asset_gate` | +134 | C7 206 attr + trait dispatch; C5 strict `arc4::decode` for `MerkleAssetGateRegistryInfo`/`CheckParams` vs reference lazy/minimum checks; C4 bool `getbyte !=0` + bool return decode/encode; C1 (+32, 8 slots); C6 whole-box get vs `box_extract`; C9 22 B errors |
| `akita_sunset_plugin` | +132 | C7 54 attr + action router shape; C1 (+61, 15 slots); C5 dyn_body_validate_elem + static_array_validate + `call_sunset_8`; C4 bool/u8 decode; C2 helper factoring; C9 11 B errors |
| `akita_staking_plugin` | +130 | C3 `get_akita_app_list_21` 12 returns × 10 calls popn; C5 static_array_validate; C4 itob+14/getbyte+13/getbit-11/!=10/btoi+8; C1 stack +11 only; C7 157 attr; C9 33 B errors |
| `akita_merkle_address_gate` | +124 | C7 ~198 attr bytes + trait dispatch; C5 strict `arc4::decode` for registry info/Proof vs reference unchecked field extraction; C4 bool `getbyte!=0`, bool return decode→encode; C2 validated helper inlining; C1 shared-fail-block spills; C6 box_get/box_extract |
| `akita_inference_network` | +101 | C1 (+190 stack, 60 slots), C7 522 attr, C4 itob+27/concat+14, C9 407 B inline error literals; C5/box mixed deltas; partially offset by Rust helper bodies being smaller than reference and fewer return/log/err sites |
| `akita_staking_pool_plugin` | +100 | C3 `get_akita_app_list_27` 12 returns × 4 calls popn; C5 duplicate `dyn_body_validate_elem_34/35` + arc4 codecs + static_array_validate; C1 (+57, 33 slots); C4 itob+16/getbyte+9/getbit-6; C7 95 attr; C9 55 B errors |

Note: `attr` bytes above are `.teal.map` bytes attributed to lines starting with
`#[puya_sdk::contract` (macro-generated router/trait/storage plumbing indicator,
not solely router bytes).

---

## 4. Root-Cause Categories and Proposed Changes

### C1. Stack scheduling, fixed frame slots, and branch layout

**Observed**

- Almost every Rust contract starts `main` with a fixed slot reservation prologue
  (`intc_0; dupn N; pushbytes ""; dupn M`); reference reserves zero slots.
  - 153 slots in `akita_social`, 190 in `akita_arc58_dao`, 119 in
    `akita_arc58_guild`, 102 in `akita_arc58_nfd_plugin` and
    `akita_revenue_manager_plugin`, etc.
- Rust uses `dig`/`bury`/`frame_dig`/`frame_bury` at fixed depths while reference
  uses stack scheduling with `uncover`/`cover`/`swap`.
- Rust emits more `bz`+`b` where reference uses `bnz` fallthrough; shared fail
  blocks are far branches that keep values live and force spills.
- `akita_guild_plugin` has 30 *fewer* instructions but +150 B because added ops are
  predominantly wide stack/frame ops (`frame_dig +61`, `bury +46`, `dig +33`,
  `frame_bury +21`) vs removed 1-byte ops.

**Why it happens**

- Rust MIR lowering produces long-lived SSA values across blocks (eager argument
  decoding, `logged_assert` branches, phis/locals, inlined helpers), and later
  destructuring/slot allocation spills them into fixed frame slots instead of
  stack-scheduling them.
- Branch shapes from router/fail-block lowering create far branches and shared
  blocks that extend live ranges.

**Plan**

1. Add/repair diagnostics to attribute stack/frame ops to source lines/functions;
   confirm the contribution of prologue slots vs branch spills.
2. Reduce live ranges before destructuring:
   - Sink computations into use blocks.
   - Delay argument decoding until use.
   - Rematerialize cheap constants/slices.
   - Avoid keeping all route arguments live across helper inlining.
3. Improve destructuring/slot allocation to avoid a fixed prologue frame when
   values can be scheduled on the stack; prefer `uncover`/`cover`/`swap` where
   reference does.
4. Canonicalize branch polarity/block layout (success falls through, fail/cold
   blocks out-of-line) and avoid preserving stack values across fail branches.
5. Measure on `akita_social`, `dao`, `guild`, `nfd`, `revenue`, consensus and
   full Akita set.

**Likely files:** `crates/rustc_codegen_puya/src/puya_backend/{lower,builder,pipeline,aggregate_cleanup}.rs`;
possibly Puya IR slot/destructure code via minimal upstreamable `puya/` change
(record any pinned submodule commit).

---

### C2. Inlining/outlining policy and helper factoring

**Observed**

- Port `common.rs` and SDK overuse `#[inline(always)]`, so Rust MIR inlines
  helpers the reference keeps as shared subroutines:
  - `get_controlled_spending_account` / `rekey_address` are `#[inline(always)]`
    in market/nfd/social/small/account plugin common files; reference keeps them
    as subroutines called 15–21 times.
  - `akita_social_core/common.rs`: ~20 reference helpers inlined
    (`principalOf` ~134 instr ×12 calls, `b16`, `gateCheck`, `gateCheckCtx`,
    `sendReferralPaymentTo`, `recordPayer`, `releaseDeposit`,
    `walletControlsLive`, `isGenuineWallet`, etc.).
  - Consensus/subscriptions common helpers (`product_at_least`,
    `consensus_action_code`, `consensus_action_payload`, etc.) inlined repeatedly.
- Conversely, SDK/port helpers are outlined where reference inlines or uses
  cheaper code:
  - `dyn_body_validate_elem` is `#[inline(never)]`
    (`crates/puya-sdk/src/arrays.rs`).
  - 6-field `#[arc4_struct]` codec heuristic `outline_codec = n == 6`
    (`crates/puya-macros/src/contract.rs`) forces `#[inline(never)]` on encode,
    decode and validate. `arc4_encode_63` in `akita_arc58_guild` is called 24
    times; `arc4_decode_unchecked_186` 20 times; `akita_arc58_dao_types` outlines
    single-call `arc4_validate_10`/`arc4_encode_39`/`arc4_decode_unchecked_12`.
  - Port-specific helper factoring (`grant_context`, `policy_body`,
    `require_scoped_grant`, `ensure_budget_with_fee_source`,
    `_puya_rs.array_push_fixed`, etc.) differs from TS helper boundaries.
- Reference outlines some ABI methods on plugin contracts (e.g.
  `MetaPlugin.addType`); Rust inlines them into `main`.

**Plan**

1. Audit and remove `#[inline(always)]` from high-level port helpers in
   `tests/puya_parity/akita_*/common.rs` and high-level SDK helpers; keep it only
   for genuinely tiny wrappers/intrinsics.
2. Replace blanket `outline_codec = n == 6` with cost-based inlining or call-count
   heuristics; evaluate single-call codec outlining.
3. Eliminate single-use subroutine outlining; let cost-based inlining handle it.
4. Align port helper factoring/boundaries with TS helpers where it changes shared
   code and inlining decisions.
5. Revisit cargo-puya MIR inliner flags (`-Z inline-mir=yes`,
   `inline-mir-threshold`, `inline-mir-forwarded/hint-threshold`,
   `cross-crate-inline-threshold`) once attributes are cleaned up.

**Likely files:** `tests/puya_parity/akita_*/common.rs`, contract `src/lib.rs`,
`crates/puya-sdk/src/**`, `crates/puya-macros/src/contract.rs`,
`crates/cargo-puya/src/main.rs`.

---

### C3. Multi-value helper returns and dead-field elimination

**Observed**

- Port helpers return large tuples/structs via multi-return subroutines
  (`proto X N`), while callers need one field and emit `cover`/`popn`:
  - `akita_subscriptions`: `get_akita_app_list_156` returns 12 values, called 9×,
    callers do `cover 11; popn 11`, `popn 10`, `popn 6`.
  - `akita_rewards_plugin`: `get_akita_app_list_32` returns 12, called 11×.
  - `akita_staking_plugin`: `get_akita_app_list_21` returns 12, called 10×.
  - `akita_raffle_factory`: `get_akita_app_list` (12), `get_nft_fees` (15),
    `get_plugin_app_list` (3), `principal_of` (6).
  - `akita_meta_plugin`: `grant_info_44` returns 12 values.
  - `akita_inference_network`: `must_get_provider_61` (7), `must_get_pool_91` (8),
    `wallet_principal_87` (6).
  - `akita_arc58_dao`/`guild`: `proposalCost`, `votingRules`, `getBallot` callers
    discard 2–5 of 6–11 returns.
- Reference inlines the getter and dead-code-eliminates unused fields, or extracts
  only the needed offset from raw app-global bytes.

**Plan**

1. Convert multi-field app-list/fee/settings helpers to single-field accessors or
   raw-bytes helpers that extract at the callsite.
2. Ensure dead tuple/struct-field elimination runs after inlining so unused fields
   are removed rather than materialized and popped.
3. Add/verify optimization for multi-return call results where only a subset is
   consumed (split or inline when profitable).

---

### C4. Eager ABI decoding and pass-through re-encoding (incl. bool/u8)

**Observed**

- Reference lazily decodes ABI arguments; pass-through args are forwarded raw and
  identity returns/inner-call results are logged raw.
- Rust eagerly decodes every route arg to native values and re-encodes them in
  inner calls/returns:
  - Aggregate: `itob +670`, `concat +541`, `extract +213`, `len +264`,
    `getbyte +359` (reference 4), `getbit -214`, `!= +128`.
  - `guild_plugin`: `itob+45`, `extract+37`, `concat+24`, `getbyte+26`, `!=+24`,
    `btoi+19`.
  - `auction_plugin`: `itob+31`, `btoi+20`, `getbyte+14`.
  - `poll_plugin_contract`: pass-through args re-encoded; bool return log
    decode→encode.
  - `merkle_*_gate`: bool `get_byte(0) != 0` and bool return re-encode vs reference
    `getbit`/raw log.
- `crates/puya-sdk/src/arc4.rs` bool/u8 codecs:
  - `bool::arc4_decode`: `assert(len==1); bytes.get_byte(0) != 0` instead of
    `getbit`/MSB.
  - `bool::arc4_encode`: `Bytes::from_slice(&[0]).set_bit(0, self)`.
  - `u8::arc4_encode`: `itob` + `extract(7,1)`; route `u8` decode/re-encode.

**Plan**

1. Preserve raw ABI arg bytes alongside decoded values or implement lazy
   decoding / raw forwarding for pass-through args.
2. Detect/skip encode(decode(x)) round trips for identity returns, logging, and
   inner-call arguments.
3. Optimize bool/u8 codecs to use `getbit`, direct byte constants/extraction, and
   avoid `!= 0` and `itob`/`extract` around pass-through bytes.
4. Confirm semantic strictness matches reference (malformed bool/u8 behavior must
   not silently diverge from protocol expectations).

---

### C5. ARC-4 struct/tuple representation, validation, and codec codegen

**Observed**

- Rust eagerly decodes/validates full ARC-4 structs/tuples/arrays via generic
  `Arc4Codec`; reference keeps encoded bytes with lazy field extraction and
  specialized inline validation.
- `akita_arc58_dao_types`: Rust emits 4 codec helpers (112 instr total) where
  reference has 0; shape methods perform generic tuple validation/encode instead
  of specialized offset/length checks; `len +22`, `>= +14`, `concat +8`.
- 6-field struct codec outlined and called per element in consensus loops:
  - `FixedSignerGuildConsensus.validate_guild_settings_49` calls
    `arc4_validate_72` + `arc4_decode_unchecked_73` + `arc4_encode_170` per setting
    (9×).
  - `read_guild_setting` calls strict `GuildProposalSettings::arc4_decode` and
    `Array::push`/`get` re-encodes/decodes per item; reference concatenates raw
    encoded settings and validates fields by slicing/extracting.
  - Same in `subscription_guild_consensus` and
    `locked_token_guild_consensus`.
- Duplicate validator subroutines because gap ICF runs before Puya inlines
  monomorphized `T::arc4_validate`:
  - identical `dyn_body_validate_elem_*` copies in poll, sunset, update plugin,
    guild plugin (3 copies), staking_pool_plugin, meta, nfd, fixed signer,
    staking_pool, dao, guild, abstracted account.
- Strict `arc4::decode` vs reference lazy decode:
  - `merkle_*_gate` validates full structs/arrays where reference checks minimum
    length and extracts box fields directly.
  - `akita_arc58_nfd_plugin` `require_scoped_grant` + `dyn_body_validate_elem_124`
    (79) + `dyn_array_get_115` (33) vs reference specialized 152-instr function.

**Plan**

1. Move struct/tuple field access and validation toward lazy encoded-bytes
   representation (decode on field access, avoid full decode→encode cycles; raw
   pass-through for stored/returned struct bytes where reference does).
2. Generate specialized per-layout validators (constant offsets, computed tail
   lengths, single final length assert) instead of generic recursive per-field
   validation; avoid revalidating fixed fields after parent length check.
3. Avoid `Array<T>` serialize/deserialize round trips for in-memory arrays of
   structs.
4. Deduplicate equivalent validators:
   - Run ICF after Puya inlining/aggregate lowering, or canonicalize monomorphized
     validators for identical encodings (`String` vs `Bytes`).
5. Re-evaluate `dyn_body_validate_elem` and 6-field codec `#[inline(never)]`
   choices by call count.
6. Verify semantics: where reference `decodeArc4` is lazy/less strict, match the
   intended protocol behavior (do not blindly weaken checks if the contract relies
   on them; document parity decisions).

---

### C6. Box/storage access: whole-value decode/encode vs field-level ops

**Observed**

- Aggregate: `box_extract -231`, `box_replace -105`, `box_get +74`, `box_put +56`.
- `akita_arc58_dao`: `extract_uint64 179 vs 94`, `box_extract 0 vs 29`,
  `box_put 19 vs 13`, `concat+59`, `itob+19`.
- `akita_arc58_guild`: `extract_uint64 182 vs 90`, `box_extract 0 vs 44`.
- `akita_staking_pool`: `box_extract 0 vs 87`, `box_replace` -31, `box_get +20`,
  `concat+129`, `itob+94`, `extract+50`.
- `akita_subscriptions`: `box_extract -36`, `box_get +13`, `box_put +12`.
- `akita_abstracted_account`: `box_extract -36`, `box_get +14`.
- `akita_merkle_*_gate`: whole-box read/validate vs reference raw payload/min check.

**Plan**

1. Use `BoxMap::box_at(key).field_*()` / `BoxView` field-level access and
   `box_extract`/`box_replace` for partial struct reads/writes instead of full
   `get`/`set` decode/encode.
2. Keep fixed-size field updates in place; avoid `box_del`+`box_put` unless value
   size is dynamic.
3. Use raw-box byte passthrough where reference stores/returns encoded payload
   unchanged.
4. Expand SDK/port tests/patterns for box field access and verify sizes on
   dao/guild/staking_pool/subscriptions/abstracted/merkle.

---

### C7. Macro-generated router and trait dispatch

**Observed**

- Rust router shape differs from reference: fixed slot prologue,
  `OnCompletion`/`ApplicationID`/action-group branching, split selector
  pools/matches for inherent vs trait methods, repeated `ApplicationArgs[0]`
  load/bury, extra return/branch blocks.
- Byte attribution to `#[puya_sdk::contract]` lines (router/trait/storage getters
  mapped to attribute spans) is large:
  - social 878, staking_pool 839, guild 678, subscriptions 676, abstracted 597,
    dao 534, inference_network 522, staking 457, fixed consensus 446,
    subscription consensus 379, marketplace 347, guild_plugin 212, raffle_plugin
    211, merkle_asset 206, merkle_address 198, meta 175, dao_types 162,
    staking_pool_plugin 95, poll 102, etc.
- For small contracts router/validation overhead is most of the delta:
  - `merkle_address_gate` +124 B with ~198 B attributed to macro contract/trait
    spans; `merkle_asset_gate` +134 B / 206 B; `dao_types` +152 B / 162 B;
    `poll_plugin_contract` +247 B / 102 B.
- Reference simple router:
  `txn OnCompletion; !; assert; txn ApplicationID; bz create; pushbytess selectors; txna ApplicationArgs 0; match ...; err`.
- Rust macro (`crates/puya-macros/src/contract.rs` `generate_router`,
  `emit_router_body`, `emit_oc_group_dispatch`,
  `__puya_contract_trait_dispatch`) emits generic action/create-mode grouping and
  separate trait dispatch.

**Plan**

1. Specialize router emission for common contracts (no action-restricted/bare
   methods, simple create mode): emit reference-style single selector list/match
   and shared `! assert`.
2. Merge inherent + trait ABI methods into one selector dispatch where possible;
   remove extra trait dispatch wrapper/selectors if statically mergeable.
3. Avoid storing selector/args across router branches; reuse `ApplicationArgs[0]`
   without repeated `txna`+`bury`/`dig`.
4. Collapse default create and OnCompletion checks; avoid per-arm checks when a
   common condition exists.

---

### C8. Select/ternary lowering and branch-vs-select decisions

**Observed**

- `fold_simple_diamonds` (`crates/rustc_codegen_puya/src/puya_backend/diamond_select.rs`)
  converts simple if/else diamonds to `Select` before optimization; Rust has
  `select +154`, `&& -73`, `|| -5`.
- `akita_arc58_dao`: `select 77 vs 6` (+71). `maxSettings` (5 conditional max
  fields, 102-instr reference subroutine called 9×) is inlined in Rust; each
  max field becomes a branchless select chain with heavy `cover`/`uncover`/`swap`.
- `akita_arc58_guild`: select +39; `akita_staking_pool`: select +27.

**Plan**

1. Make diamond→select conversion cost-aware; prefer branch/merge when arms are
   cheap, values large, or surrounding stack shuffling is expensive.
2. Keep min/max helper functions outlined or emit branch-based max/min over
   struct fields.
3. Preserve short-circuit `&&`/`||` chains where they avoid branch/select
   expansion.

---

### C9. Fail/error handling and constant pooling/immediate encoding

**Observed**

- Rust shares fail blocks (good: `err -488`, `log -471`, `return -627`), but:
  - Shared fail blocks at end of `main` force success paths to branch via `bz`
    and spill live values across the branch (e.g., merkle `dup; len; dup; bury N;
    ... bz shared_error`), contributing to C1.
  - Error messages often emitted inline as `pushbytes` rather than pooled `bytec`:
    Rust has 480 inline `ERR:` pushes totaling 5,281 B; reference uses pooled
    `bytecblock` strings (Rust `bytecblock` entries 621 vs reference 788; Rust
    inline pushbytes literal bytes 9,041 vs reference 7,968).
  - Per-contract inline error-literal deltas: staking_pool +649 B,
    revenue_manager_plugin +429, abstracted_account +429, inference_network +407,
    staking +341, social +319, subscriptions +319, dao +309, raffle_factory +297.
  - Pool/encoding shifts: `dao pushint +151 / bytec -102`; `guild pushint +183 /
    bytec -177`; `staking_pool concat +129 / bytec -112`; `guild_plugin` has
    fewer instructions but +150 B due to wider ops/immediate encoding and inline
    literals.
- Reference pools string literals including error messages in `bytecblock` and
  uses `bytec_N`/`bytec` refs.

**Plan**

1. Pool error/fail strings in `bytecblock` or shared fail data blocks where
   smaller; deduplicate repeated error messages across inlined helper copies.
2. Ensure fail blocks don't force spills of live success-path values; place cold
   fail blocks out-of-line and choose branch polarity to keep success fallthrough.
3. Evaluate shared-vs-inline fail block size tradeoff per contract.
4. Improve constant pool allocation/dedup and instruction choice
   (`intc_N`/`bytec_N`/`intc`/`bytec` vs `pushint`/`pushbytes`) based on use count
   and encoding width.
5. Audit `guild_plugin`-style byte growth with fewer instructions (wide stack ops
   and immediate/pool encoding) as a regression check.

---

### C10. Opcode/SDK micro-patterns and port-specific divergences

**Observed**

- Bool codec (`crates/puya-sdk/src/arc4.rs`): decode `get_byte(0) != 0` vs
  `getbit`; encode `set_bit` on `pushbytes 0x00`; totals `getbyte +359 vs ref 4`,
  `getbit -214`, `!= +128`.
- `u8` codec: `itob` + `extract`; pass-through decode/re-encode.
- Repeated checks/globals from inlined port helpers:
  - `akita_social`: `==+115`, `!=+43`, `global+55`, `app_global_get_ex+53`,
    `acct_params_get+21`, `app_params_get+17`, `sha512_256+13`; reads `"aal"` 24×
    vs reference 7×.
  - `akita_arc58_nfd_plugin`: `global+34`, `acct_params_get+20`,
    `app_params_get+16`, `extract+16`, `==+19`.
  - `akita_marketplace`: `!=+32`, `balance+9`, `min_balance+9`, `sha512_256+7`.
  - `akita_arc58_guild`: `app_global_get +86` vs `app_global_get_ex -95`
    (checked/unchecked state read pattern differs).
  - `akita_abstracted_account`: `box_extract -36`, `getbyte/getbit ±24`,
    `+ -32`, `* -17`, extra port helper factoring.
  - `akita_meta_plugin`: port helper factoring vs reference; method outlining
    mismatch (`addType` outlined in reference, inlined in Rust).
  - `akita_inference_plugin`: port helper factoring (`grant_context`,
    `policy_body`, `require_admin_window`) vs reference (`policy`, `grant_info`,
    `grant`, `isAdminWindow`).
- `bitlen` +53 overall (`akita_staking` +9), `sha512_256` +38,
  `divmodw` +16 from specific contract paths.

**Plan**

1. Fix bool/u8 ARC-4 codecs to single-op forms and eliminate `!= 0`/re-encode
   around pass-through bytes.
2. Audit repeated `global`/param/state reads created by inlined helpers; hoist or
   share helpers like the reference.
3. Align port helper factoring and checked/unchecked state-access patterns with
   TS reference where they affect byte size; document any intentional divergence.
4. Review specific contract code for extra assertions/checks or arithmetic not
   present in reference semantics.

---

## 5. Phased Implementation Plan

### Phase 0 — Baseline, instrumentation, and invariants (blocking)

1. Record this baseline in the plan/notes:
   - 34 contracts ≥ +100 B, aggregate **+16,091 B**; opcode deltas listed in
     Section 2.
   - Per-contract table from Section 3.
2. Verify baseline artifacts and `algod` compile:
   - `cargo +nightly-2026-12-27 build --offline`
   - `cargo +nightly-2026-12-27 test --offline`
   - Generate/compare Akita artifacts and confirm `algod` verifies 445/445.
3. Add lightweight, deterministic diagnostics (script or test helper) for:
   - stack/frame op counts and `dupn` prologue slot count;
   - macro/router attributed bytes;
   - multi-return subroutine callers with `popn`/`cover` discards;
   - duplicate validator subroutines;
   - inline error/literal bytes vs `bytecblock` entries;
   - `select`/branch counts.
   Keep diagnostics offline and out of benchmark report unless intentionally
   useful.
4. Guardrails:
   - ARC-56 semantic comparator and validator pass for all Akita/xGov entries.
   - `puya_parity` full suite passes; no change to negative-delta Akita contracts
     beyond intentional improvements.
   - Track `puya/` submodule clean; if a generic Puya fix is needed, make it
     minimal/upstreamable and record the pinned commit.

### Phase 1 — Low-risk SDK/port/helper reductions (C2, C3, C4 micro, C10)

Target: highest ratio of byte savings to risk.

1. **Inlining attribute audit (C2)**
   - Remove `#[inline(always)]` from `get_controlled_spending_account`,
     `rekey_address`, and other high-level port helpers that reference keeps as
     subroutines; keep only tiny SDK/intrinsic wrappers inline-always.
   - Review `#[inline(never)]` on `dyn_body_validate_elem` and 6-field struct
     codecs; replace blanket rules with call-count/cost heuristics.
2. **Multi-return getter refactor (C3)**
   - Replace `get_akita_app_list` 12-field and other large tuple helpers with
     single-field/raw-bytes accessors, or ensure inlined field DCE.
   - Prioritize subscriptions, rewards_plugin, staking_plugin,
     staking_pool_plugin, raffle_factory, meta_plugin, inference_network,
     dao/guild proposal/settings helpers.
3. **Bool/u8 codec micro-fixes (C4/C10)**
   - Bool decode via `getbit`; remove `!=0`; optimize bool encode.
   - Avoid u8 `itob`+`extract` and pass-through re-encode where raw bytes exist.
4. **Constant/error string pooling (C9 partial)**
   - Pool repeated error strings/literals into `bytecblock`; deduplicate error
     messages across inlined copies where smaller.
5. Re-run Akita parity and record per-contract deltas; target early ~15–25%
   aggregate reduction.

### Phase 2 — ABI lazy decode/re-encode + ARC-4/codec + box model (C4, C5, C6)

1. **Raw ABI pass-through (C4)**
   - Preserve raw `ApplicationArgs` bytes for unchanged pass-through args; add
     `encode(decode(x))` elimination for identity/log/return/box-store paths.
2. **ARC-4 codec and validation specialization (C5)**
   - Specialize tuple/struct validation; avoid generic per-field rechecks after
     parent length checks; avoid full decode→encode cycles.
   - Handle 6-field/struct arrays in consensus contracts without per-element
     encode/decode round trips.
   - Add/verify post-inline/post-aggregate ICF for equivalent validators
     (including `String` vs `Bytes`).
3. **Box field-level access (C6)**
   - Migrate hot whole-box get/mutate/set paths to `box_at`/`BoxView`
     `box_extract`/`box_replace`; avoid full decode for single-field reads and
     full re-encode for single-field writes.
4. Verify semantic strictness vs reference on malformed inputs; keep parity
   behaviour intentional and tested.
5. Re-run full parity + algod; target ~35–45% aggregate reduction.

### Phase 3 — Router/dispatch, select/branch lowering, fail blocks (C7, C8)

1. **Router specialization (C7)**
   - Emit reference-style single selector `match`/`pushbytess` and shared
     `OnCompletion` check for simple contracts.
   - Merge inherent + trait dispatch where statically possible; remove repeated
     `ApplicationArgs[0]` loads and extra router stores.
   - Focus first on small contracts (`merkle_*_gate`, `poll_plugin_contract`,
     `sunset_*`, `dao_types`) and then `social`/`dao`/`guild`/`subscriptions`.
2. **Select/ternary lowering (C8)**
   - Make `fold_simple_diamonds` cost-aware; avoid converting expensive
     branch/stack-heavy select chains (e.g. `maxSettings`).
   - Keep max/min helpers outlined or branch-based where reference is smaller.
3. **Fail-block/constant encoding (C9)**
   - Move cold fail blocks out-of-line without spilling success-path values;
     review shared vs inline fail block tradeoff; finish constant-pool width
     optimizations.
4. Verify router/ABI behavior with ARC-56 compare/validate and validation-error
   tests.
5. Re-run Akita benchmark; target ~50% aggregate reduction.

### Phase 4 — Stack scheduling, live ranges, frame slots (C1)

This is the largest universal overhead and should be done after the easier
reductions remove noise from helper/ABI expansion.

1. Add/confirm diagnostics mapping fixed-slot prologue slots and `dig`/`bury`
   usage to source live ranges.
2. Reduce long-lived values:
   - Sink/delay argument decoding and helper computations.
   - Rematerialize constants/cheap slices.
   - Avoid holding values across shared fail/branch blocks.
3. Improve SSA/destructuring/slot allocation:
   - Avoid fixed stack-frame reservation in `main` when reference uses stack
     scheduling.
   - Prefer `uncover`/`cover`/`swap` patterns where cheaper.
   - Canonicalize branch polarity/layout to reduce `bz`+`b` and `bnz` deltas.
4. Measure against `akita_social`, `dao`, `guild`, `subscriptions`,
   `staking_pool`, consensus, `revenue_manager_plugin`, `guild_plugin`
   (wide-op regression), and `inference_network`.
5. If a generic Puya destructuring/slot-allocation issue is found, prefer minimal
   upstreamable change with submodule pin recorded; otherwise keep in
   `rustc_codegen_puya`.

### Phase 5 — Residual triage and regression protection

1. Re-run all 34 target contracts; list any still ≥ +100 B with remaining causes.
2. For each remaining contract, decide: further codegen/SDK fix vs documented
   intentional port/reference divergence.
3. Regenerate `BENCHMARKS.md` intentionally after all artifact-affecting changes;
   inspect snapshot/benchmark diffs and commit only validated improvements.
4. Verify:
   - 445/445 `algod` compile clean.
   - All ARC-56 comparators/validators pass.
   - No regression on negative-delta Akita contracts or xGov/RETI/Puya tables.
   - `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
     and `cargo +nightly-2026-12-27 test --offline` pass.
5. Close plan by updating `BENCHMARKS.md` and summarizing per-category savings
   and residual outliers.

---

## 6. Dependencies, Parallelism & Blockers

### 6.1 Workstream dependency / parallelism map

| Workstream | Depends on | Blocks | Can run in parallel with | Ownership / coordination notes | Primary files/areas |
|---|---|---|---|---|---|
| **Phase 0** Baseline, diagnostics, invariants | none | all phases | read-only source/reference investigation; individual diagnostic implementation lanes | Single owner for artifact rebuild/verification; diagnostics can be split into read-only scripts vs backend map inspector | measurement commands, `target/test-out/puya_parity/**`, `BENCHMARKS.md` (read-only), analysis scripts |
| **1A** Port/SDK `#[inline(always)]` audit (C2) | Phase 0 | removes IR noise for Phase 2/4; enables accurate measurement of 1B/2B | 1B only within disjoint `common.rs` groups; 1C (SDK codecs); 3B (select lowering) | `tests/puya_parity/akita_*/common.rs` is shared across contracts in a group: assign **whole group directories** to one lane, do not edit same `common.rs` concurrently | `tests/puya_parity/akita_*/common.rs`, contract `src/lib.rs`, `crates/cargo-puya/src/main.rs` (later) |
| **1B** Multi-return getter/helper refactor (C3) | Phase 0 | part of final target; reduces stack noise for Phase 4 | 1C, 3B, and 1A in disjoint contract groups; 2C in disjoint contract groups | Same-group `common.rs` ownership as 1A; sequence 1A→1B per group or combine into one group lane | `tests/puya_parity/akita_*/common.rs`, `crates/puya-sdk/src/{storage,types}.rs` (if API helper changes) |
| **1C** Bool/u8 codec corrections (C4/C10 micro) | Phase 0 | no hard block; improves 2B/2A measurements | 1A, 1B, 3B, read-only design/decomposition lanes | `crates/puya-sdk/src/arc4.rs` is shared with 2B: freeze 1C before 2B edits to `arc4.rs`, or serialize both through one SDK owner | `crates/puya-sdk/src/arc4.rs` |
| **1D** Error-string/literal pooling diagnostics & proposal (C9 partial) | Phase 0 | enables 3C implementation | 1A/1B/1C/3B | Avoid editing backend/macro hot files until 2A/3A ownership is assigned; can be read-only design first | `crates/puya-sdk/src/**`, macro assert lowering, `crates/rustc_codegen_puya/src/puya_backend/gap.rs` |
| **2A** Raw ABI decode/pass-through + encode(decode) elimination (C4) | Phase 0; **B2 semantic decision gate**; ideally 1A/1B port shape settled | final target; part of consensus/plugin reductions | 1C, 3B, port-group 2C lanes; backend 2A can run parallel with macro lane if files disjoint | Macro route/arg decode (`contract.rs`) conflicts with 2B/3A; backend raw-value lowering conflicts with C1/3C: assign one macro lane + one backend lane | `crates/puya-macros/src/contract.rs`, `crates/rustc_codegen_puya/src/puya_backend/{lower,builder}.rs` |
| **2B** ARC-4 codec/validation specialization + validator dedup (C5) | Phase 0; **B2 semantic decision gate**; 1C for `arc4.rs` | final target; consensus/dao/guild/nfd/gate contracts | backend validation/ICF lane parallel with port group 2C/1B; macro `contract.rs` edits serialize with 2A/3A | `crates/puya-macros/src/contract.rs` (`arc4_struct` codec), `crates/puya-sdk/src/{arc4,arrays}.rs`, backend `gap/pipeline/aggregate_cleanup` |
| **2C** Box/storage field-level access (C6) | Phase 0; port group source frozen after 1A/1B for that group | box-heavy final target | 2A/2B backend/macro lanes; other contract groups | Disjoint contract groups can be parallelized; coordinate same-group `common.rs`/`src/lib.rs` with 1A/1B; SDK `storage.rs` single owner | `crates/puya-sdk/src/storage.rs`, `tests/puya_parity/akita_*/**` |
| **3A** Router/trait-dispatch specialization (C7) | Phase 0; 2B macro codec edits frozen or same macro owner | small contract deltas (`merkle_*`, `poll`, `sunset`, `dao_types`) | 3B, port-group/backend lanes if macro ownership serialized | **Macro hotspot:** `crates/puya-macros/src/contract.rs`; do not edit concurrently with 2A/2B; one macro owner sequences 2B → 3A → remaining 2A macro changes | `crates/puya-macros/src/contract.rs`, backend router lowering |
| **3B** Cost-aware diamond/select lowering (C8) | Phase 0 | `dao`/`guild`/`staking_pool` select deltas | 1A/1B/1C/1D, read-only diagnostics; coordinate later with Phase 4 | `diamond_select.rs` can start early; phase 4 stack/branch work also touches `lower/pipeline`: assign backend ownership or freeze 3B before Phase 4 integration | `crates/rustc_codegen_puya/src/puya_backend/diamond_select.rs`, tests |
| **3C** Fail-block shape + constant/error pooling (C9) | Phase 0; 1D analysis; ideally after 2A/3A codegen shapes settle | constant/error byte deltas | 3B, port-group lanes; serialize backend edits with Phase 4 | Shared backend/macro files with 2A/C1: one backend owner for `pipeline/lower/gap`, or sequence after 2A | `crates/rustc_codegen_puya/src/puya_backend/{lower,pipeline,gap}.rs`, assert/error lowering |
| **Phase 4** Stack scheduling, live ranges, frame slots (C1) | Phase 0 diagnostics; **after Phase 2/3 IR-shape changes land** (2A/2B/3A/3B/3C) | final aggregate target; residual <100 B goal | Read-only live-range diagnostics/prototypes can start early; final implementation should own backend files exclusively | **Backend hotspot:** `lower.rs`, `builder.rs`, `pipeline.rs`, `aggregate_cleanup.rs`; serialize integration with 2A/2B/3B/3C backend lanes; one backend owner during integration | `crates/rustc_codegen_puya/src/puya_backend/{lower,builder,pipeline,aggregate_cleanup}.rs`; `puya/` only if minimal upstreamable change required |
| **Phase 5** Residual triage, full verification, benchmark refresh | all prior phases | plan closure | per-contract read-only residual triage can run in parallel with final build lane; documentation vs build | Single writer/owner for `BENCHMARKS.md` and artifact rebuild/algod verification; no parallel artifact builds deleting `target/test-out` | `BENCHMARKS.md`, `tests/snapshots/**` (only if intentional), parity scripts |

### 6.2 Blockers and decision gates

- **B1 — Baseline/measurement availability (blocking Phase 0 and final acceptance).**
  Authoritative sizes come from `algod /v2/teal/compile`; offline map sizes can
  guide iteration, but final `BENCHMARKS.md` refresh requires a reachable `algod`
  instance (LocalNet/TestNet). If LocalNet is unavailable, continue offline
  analysis/patch work but defer the authoritative benchmark update rather than
  reporting stale artifacts.
- **B2 — Semantic decision gate on strict vs lazy ARC-4 decoding (blocks 2A/2B).**
  Reference Puya-TS is lazy/less strict in places (`decodeArc4` field
  extraction, box/array passes, `merkle_*_gate` payload handling). Changing Rust
  from eager `arc4::decode` to unchecked/lazy decode changes malformed-input and
  trapping behavior. Before accepting 2A/2B, decide and document per affected
  contract/type whether reference behavior is the intended protocol contract,
  whether validation must be preserved, and add/adjust parity/validation tests.
  Do not merge size reductions that alter required trap semantics.
- **B3 — Shared-file serialization hotspots.** Parallel lanes must not edit these
  same files concurrently:
  - `crates/puya-macros/src/contract.rs` — router, trait dispatch, `arc4_struct`
    codec attrs (2A/2B/3A).
  - `crates/puya-sdk/src/arc4.rs` — bool/u8 codecs and tuple/struct validation
    (1C/2B).
  - `crates/puya-sdk/src/arrays.rs` — dynamic validators/helpers (2B).
  - `crates/puya-sdk/src/storage.rs` — box/storage APIs (2C).
  - `crates/rustc_codegen_puya/src/puya_backend/{lower,builder,pipeline,gap,diamond_select,aggregate_cleanup}.rs`
    — backend pipeline/lowering/IR shape (2A/2B/3B/3C/Phase 4).
  - `tests/puya_parity/akita_*/common.rs` — shared by all contracts in that
    group; assign by whole group directory.
  - `BENCHMARKS.md`, `tests/puya_parity/manifest.tsv`, shared snapshots — single
    writer; treat manifest as read-only unless a task explicitly requires it.
- **B4 — Build/target-dir and backend-fingerprint contention.** Tests load
  `target/debug/librustc_codegen_puya.so`; backend edits require rebuild and
  fingerprint invalidation. Parallel lanes should use disjoint
  `CARGO_TARGET_DIR`s for contract compilation if needed, but final integration
  must rebuild the shared backend and run one authoritative full test/parity
  pass. Do not run concurrent `compare.py`/`BENCHMARKS.md` writers against a
  target directory being rewritten.
- **B5 — Vendored `puya/` submodule boundary (potential Phase 4 blocker).**
  Prefer keeping all changes in `rustc_codegen_puya`/SDK/ports. If Phase 4
  genuinely needs a generic slot/destructure/inlining fix in `puya/`, it must
  be minimal/upstreamable, leave the submodule clean, and record the new pinned
  commit in completion notes/AGENTS as required. If submodule changes are not
  acceptable, Phase 4 is limited to `rustc_codegen_puya`-side workarounds.
- **B6 — Regression/verification gate (blocks any phase merge).** Before
  accepting a phase: ARC-56 compare/validate pass, `puya_parity` full suite and
  opcode-budget/stack-depth checks pass, `validation_errors`/ARC-56 tests pass,
  no negative-delta Akita contract regresses unexpectedly, `cargo clippy` and
  `cargo test` clean. `BENCHMARKS.md`/snapshot changes are intentional and
  reviewed only after artifact rebuilds.
- **B7 — SDK/macro dependency contract.** Keep `puya-sdk` and `puya-macros`
  free of external `crates.io` dependencies so `cargo-puya build --offline`
  continues to work for all contract fixtures.

### 6.3 Suggested parallel execution waves

1. **Wave 0 — Baseline & diagnostics (serial bootstrap).** Phase 0 baseline,
   artifact rebuild/algod verification, and diagnostic tooling skeleton. Run
   read-only investigations (B2 semantic matrix, per-contract cause validation,
   C8 select sites, C9 literal pooling audit) in parallel with this lane.
2. **Wave 1 — Low-risk parallel lanes by disjoint ownership.**
   - **Lane A/port groups:** 1A inline attribute audit + 1B multi-return getter
     refactor, split by disjoint contract groups (each lane owns whole
     `akita_*` group directories/common files).
   - **Lane B/SDK:** 1C bool/u8 codec corrections in `crates/puya-sdk/src/arc4.rs`.
   - **Lane C/backend:** 3B cost-aware select lowering in
     `diamond_select.rs`/tests (freeze before Phase 4).
   - **Lane D/analysis:** B2 semantic decision matrix and 2A/2B protocol/size
     design notes (read-only; no shared-file edits).
3. **Wave 2 — ABI/ARC-4/box lanes with file owners.**
   - **Macro lane (single owner, serial):** 2B `arc4_struct` codec attrs → 3A
     router/trait dispatch → any 2A macro route-arg changes in
     `crates/puya-macros/src/contract.rs`.
   - **SDK lane (single owner, serial):** 2B validation/codec helpers in
     `arc4.rs`/`arrays.rs` (after 1C) and 2C `storage.rs` helpers if needed.
   - **Backend lane (single owner):** 2A raw ABI/lowering and 2B post-inline
     ICF ordering in `lower.rs`/`gap.rs`/`pipeline.rs`; coordinate with macro
     lane on IR contract.
   - **Port lanes (parallel by contract group):** 2C box field-level migrations
     and targeted multi-return/box port changes, disjoint from other groups.
   - **C9 lane:** 3C fail-block/error/constant pool changes after 1D audit;
     serialize backend edits with the backend lane.
4. **Wave 3 — Stack scheduling/liveness integration (serial backend owner).**
   After Phase 2/3 IR-shape changes are frozen, run Phase 4 as one integrated
   backend workstream (with read-only diagnostics/prototypes from earlier
   lanes). Residual port-only fixes in disjoint group files may run in parallel.
5. **Wave 4 — Full verification and benchmark refresh (serial final lane).**
   Rebuild artifacts, run full parity/algod/ARC-56/clippy/tests, triage
   remaining ≥ +100 B contracts (read-only per-contract analysis can run in
   parallel), then one owner regenerates and reviews `BENCHMARKS.md`.

---

## 7. Files Likely to Change

- **Codegen backend**
  - `crates/rustc_codegen_puya/src/puya_backend/{lower.rs,builder.rs,pipeline.rs,gap.rs,diamond_select.rs,aggregate_cleanup.rs,struct_box_fusion.rs}`
- **Macros/router**
  - `crates/puya-macros/src/contract.rs` (router emission, `#[arc4_struct]`
    codec inline/outline, trait dispatch)
- **SDK**
  - `crates/puya-sdk/src/{arc4.rs,arrays.rs,storage.rs,types.rs,abi_txn.rs}`
  - Keep `puya-sdk`/`puya-macros` free of external dependencies.
- **Cargo/build flags**
  - `crates/cargo-puya/src/main.rs` (MIR inline flags/thresholds if revisited)
- **Parity fixtures/port helpers**
  - `tests/puya_parity/akita_*/common.rs`
  - `tests/puya_parity/akita_*/<contract>/src/lib.rs`
- **Reference/submodule**
  - Avoid `puya/` changes unless a generic upstreamable fix is necessary; record
    any new pinned commit in the completion notes/AGENTS content as required.

---

## 8. Risks and Constraints

- **Semantic parity:** Changing `decode` → unchecked/lazy decode must match the
  intended protocol behavior and reference trapping semantics; verify with
  existing parity/validation tests and `algod` dryrun if needed.
- **ABI/ARC-56 stability:** Router/helper changes must not alter selectors,
  method ordering semantics, storage keys, schema totals, or ARC-56 output; run
  `arc56_compare.py`/`arc56_validate.py` and `arc56_conformance` tests.
- **Snapshot/benchmark churn:** Only update `BENCHMARKS.md`/snapshots
  intentionally and inspect diffs; do not accept unintended semantic drift.
- **Stack-depth limits:** Eliminating frame slots can change max stack depth;
  verify no contract exceeds AVM stack/resource limits (codegen validation and
  tests must catch this).
- **Large-program opcode budgets:** Inlining changes must not push large
  deployment/action paths over opcode budgets (check `puya_parity` opcode-budget
  checks and `tests/localnet` verification when opcodes change).
- **Submodule hygiene:** Keep `puya/` clean; generic backend changes should be
  upstreamable and minimal, with pin updated if needed.
