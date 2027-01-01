# Wave 2 follow-up — port ownership (`akita_arc58_plugins_market`, `akita_arc58_plugins_small`, `akita_auction_poll`, `akita_marketplace`)

## Summary

- **C9 plain-assert alignment applied**: switched logged error paths to plain
  `assert_msg` where the reference uses plain `assert` (comment-only message):
  - `akita_marketplace/common.rs`: `calc_percent_checked` (`errIpct`),
    `get_prize_box_owner` (`errNapb`), `create_instant_disbursement`
    (`errNcca`).
  - `akita_auction_poll/common.rs`: `calc_percent` (`errIpct`),
    `get_prize_box_owner` (`errNapb`), `create_instant_disbursement`
    (`errNcca`).
  - Audited owned contract/common sources and reference `utils/functions.ts`,
    `utils/principal.ts`, `base-contracts/*`, `arc58/plugins/*`,
    `marketplace|meta|sunset|auction|poll`: remaining `loggedAssert`/`loggedErr`
    usages match the reference style (base fee-generator `getEscrow` uses
    `loggedAssert` for `errNesc`; `meta.collectTypeFees` uses `loggedAssert`;
    gate helpers use `loggedAssert(errFgte)`). No other logged-vs-plain
    mismatches found.
- **Port-only raw pass-through after router validation**:
  - `akita_poll_plugin_contract.new`: pass validated outer
    `ApplicationArgs[3..=8]` directly to the `PollFactory.new` inner call
    instead of re-encoding `type`/`endTime`/`maxSelected`/`question`/`options`/
    `gateID` from decoded values. Strict router validation of every argument
    (uint8/uint64/bool/string/string[] length + element validation) remains
    emitted.
  - `akita_update_akita_dao_plugin.updateAkitaDaoAppIDForApp` and
    `updateRevocation`: pass validated outer `ApplicationArgs[4]` / `[3]`
    directly to the inner call instead of decoding to `u64` and re-encoding
    with `itob`. Strict `len == 8` validation remains emitted.
- **No regressions** from this lane's edits under a fixed shared-crate state;
  all 28 owned contracts compile with `algod`; ARC-56 compare 26/26 passed
  (2 LogicSig passkeys skipped/no reference) and validation 26/26 passed.

## Measurements (`algod` approval bytecode)

Because other agents concurrently edited shared `crates/puya-sdk` and
`crates/puya-macros`/backend sources during this lane, two views are included:

- **Wave2 start** = fresh build at the start of this follow-up.
- **Final** = final artifacts in `target/port-market-w2-isolated-after`.
- **Our change** = isolated before/after rebuild under the same final shared
  crate state (restoring only this lane's Wave2 edits, rebuilding, reapplying).
  Shared-crate drift alone shifted several untouched contracts (e.g.
  `akita_sunset_contract` +21, `akita_pay_plugin` -29,
  `akita_auction_plugin`/`akita_marketplace_plugin`/`akita_asa_manager_plugin`
  +11 each); those are not from this lane's files.

| Contract | Wave2 start | Final | Ref | Final delta | Our wave2 change |
|---|---:|---:|---:|---:|---:|
| `akita_auction_plugin` | 3733 | 3744 | 3809 | -65 | +0 |
| `akita_marketplace_plugin` | 2618 | 2629 | 2650 | -21 | +0 |
| `akita_raffle_plugin` | 4158 | 4158 | 4300 | -142 | +0 |
| `akita_poll_plugin_contract` | 1194 | 1172 | 998 | +174 | -20 |
| `akita_arc58_dao_plugin` | 1485 | 1485 | 1547 | -62 | +0 |
| `akita_asa_manager_plugin` | 766 | 777 | 749 | +28 | +0 |
| `akita_dual_stake_plugin` | 607 | 607 | 620 | -13 | +0 |
| `akita_gate_plugin` | 535 | 539 | 481 | +58 | +0 |
| `akita_optin_plugin` | 296 | 296 | 288 | +8 | +0 |
| `akita_self_optin_plugin` | 443 | 443 | 428 | +15 | +0 |
| `akita_pay_plugin` | 2561 | 2532 | 2478 | +54 | +0 |
| `akita_test_close_out_plugin` | 243 | 243 | 245 | -2 | +0 |
| `akita_test_proxy_rekey_plugin` | 200 | 200 | 189 | +11 | +0 |
| `akita_welcome_plugin` | 1081 | 1081 | 1310 | -229 | +0 |
| `akita_sunset_plugin` | 588 | 580 | 522 | +58 | +0 |
| `akita_update_akita_dao_plugin` | 2934 | 2927 | 2809 | +118 | -5 |
| `akita_ed25519_passkey` | 111 | 111 | 108 | +3 | +0 |
| `akita_secp256r1_passkey` | 129 | 129 | 119 | +10 | +0 |
| `akita_auction` | 8516 | 8499 | 8521 | -22 | -17 |
| `akita_auction_factory` | 4787 | 4769 | 4867 | -98 | -18 |
| `akita_poll` | 2274 | 2283 | 2349 | -66 | +0 |
| `akita_poll_factory` | 4322 | 4337 | 4305 | +32 | +0 |
| `akita_listing` | 3246 | 3210 | 3326 | -116 | -36 |
| `akita_marketplace` | 5613 | 5594 | 5753 | -159 | -19 |
| `akita_meta` | 5261 | 5262 | 5209 | +53 | +0 |
| `akita_sunset_contract` | 843 | 864 | 696 | +168 | +0 |
| `akita_wallet_factory_sunset_contract` | 1162 | 1162 | 1112 | +50 | +0 |
| `akita_abstracted_account_update_stub` | 55 | 55 | 53 | +2 | +0 |

Residual target sum (`poll_plugin_contract`, `sunset_contract`,
`update_akita_dao_plugin`, `sunset_plugin`): **+518 B final** (Wave2 start
+534 B; isolated lane effect -25 B). Our lane changes sum **-115 B** across all
owned contracts (`poll -20`, `update -5`, `auction -17`, `auction_factory -18`,
`listing -36`, `marketplace -19`).

## Files changed in Wave 2 (owned only)

- `tests/puya_parity/akita_marketplace/common.rs` — C9 plain-assert alignment.
- `tests/puya_parity/akita_auction_poll/common.rs` — C9 plain-assert alignment.
- `tests/puya_parity/akita_arc58_plugins_market/akita_poll_plugin_contract/src/lib.rs` — raw pass-through `new` args.
- `tests/puya_parity/akita_arc58_plugins_small/akita_update_akita_dao_plugin/src/lib.rs` — raw pass-through `updateAkitaDaoAppIDForApp` / `updateRevocation`.
- `planning/todo/akita_size_parity/notes/port-market-wave2.md` — this report.

No shared files, macro/SDK/backend files, manifest, snapshots, or commits.

## Remaining port-only investigation / blockers

- **`akita_poll_plugin_contract` (+174 B)**: remaining excess is generic strict
  ARC-4 array validation (`dyn_body_validate_elem` for `string[]`/`bytes[]`,
  `static_array_validate` for arrays) emitted via router/SDK macro codegen,
  duplicate monomorphized dynamic validators, router eager arg decoding, and
  ABI `u64` return decode→encode (`btoi`/`itob`) in the router. `new` raw arg
  pass-through is applied; no other pass-through args are re-encoded
  (`deleteBoxes` addresses and `vote` votes/gate args are already raw array
  bytes). Fixing the rest needs SDK/macro/backend changes (C4/C5/C7).
- **`akita_sunset_contract` (+168 B)**: port source maps directly to the
  reference (no extra checks/globals). Excess comes from generic strict
  validation of `bytes[]` and `(string,uint64,uint64,bool)[]` (inlined
  `dyn_body_validate_elem` loops with heavy frame/stack ops), generic
  `static_array_validate` / `dyn_array_get` helpers, and C1 stack scheduling
  (13-slot prologue vs 0 reference). Reference compiles each ABI method as a
  subroutine with lazy array decoding. `#[inline(never)]` on methods was tested
  and worsened +11 B (reverted). Blocker: SDK array codec / macro router / C1.
- **`akita_update_akita_dao_plugin` (+118 B)**: largest remaining delta is
  strict `arc4::decode::<ProposalUpgradeApp>` validation (tuple tail + dynamic
  `byte[32][]` length check) where reference lazily extracts fields; RC-009
  forbids weakening strict decode. Other deltas are generic ARC-4 tuple/codec
  and stack/frame scheduling. Raw arg pass-through applied (-5 B). Blocker:
  C5/RC-009 strict codec + C1.
- **`akita_sunset_plugin` (+58 B)**: remaining difference is generic strict
  array validation helpers and shared-helper frame/prologue shape vs reference
  inline method subroutines. Tested `#[inline(always)]` on `call_sunset` (+11 B
  worse) and `#[inline(never)]` on methods (+20 B worse); both reverted. No
  pass-through re-encoding remains (array and `Address` encodes are raw).
  Blocker: SDK array validation / macro router method outlining (C5/C7/C1).
- No whole-box field-access issue exists in these four contracts: the only box
  user (`update_akita_dao_plugin`) already uses `BoxRef` field-level
  `box_len`/`box_extract`/`box_replace`/`box_create`/`box_resize`/`box_del`;
  sunset/poll contracts have no whole-struct box reads.

---

## Wave 4 follow-up — sunset_contract / poll / sunset_plugin residual

Consistent snapshot backend used for all builds/measurements:
`/tmp/backend-wave4.so` (`sha256 18820c691fb064947457f4d3633fde69fe8748ad5cce782efbce9ad4482fb2d4`,
matching `target/debug/librustc_codegen_puya.so` at start of this wave).
Isolated target/out dirs: `target/port-market-w4-before` and
`target/port-market-w4-after`, shared `CARGO_TARGET_DIR=target/port-market-target`.

### Changes kept (measured wins, no guard regressions)

- `tests/puya_parity/akita_marketplace/common.rs`
  - Rewrote `sunset_auth` to re-read `tx::sender()` for the two comparisons
    (removed local spill/frame_dig; matches reference auth shape).
  - Cached `let n = <array>.len()` in `box_delete_all`,
    `itxn_asset_close_outs`, `itxn_delete_assets`, `itxn_delete_escrows`,
    `itxn_reclaim_wallet_escrows` loops (avoid repeated `extract_uint16` per
    iteration).
  - Added `#[inline(never)]` to `box_delete_all`,
    `itxn_asset_close_outs`, `itxn_delete_assets`, `itxn_delete_escrows`;
    left `itxn_reclaim_wallet_escrows` inlined. Best of 32 outlining subsets
    (mask 15) for `akita_sunset_contract`.
  - Moved `sunset_auth()` into `box_delete_all` (best of 32 auth-placement
    subsets); removed the now-duplicate explicit auth calls in
    `akita_sunset_contract::delete_boxes` and
    `akita_wallet_factory_sunset_contract::delete_boxes`.
- `tests/puya_parity/akita_arc58_plugins_market/akita_poll_plugin_contract/src/lib.rs`
  - Factored the duplicated `AppId(pollAppID).creator() == factory.address()`
    `logged_assert!(..., "errNplf")` from `deleteBoxes` and `vote` into an
    outlined `assert_poll_creator` helper method.
- `tests/puya_parity/akita_arc58_plugins_small/akita_sunset_plugin/src/lib.rs`
  - Refactored `call_sunset` to take `wallet` + `rekeyBack` instead of already
    computed `sender`/`rekeyTo`, computing
    `get_controlled_spending_account` and `rekey_address_shared` inside the
    helper. Removes per-method stack shuffling for all four methods.
- `tests/puya_parity/akita_marketplace/akita_sunset_contract/src/lib.rs` and
  `.../akita_wallet_factory_sunset_contract/src/lib.rs`: removed explicit auth
  call now performed inside `box_delete_all`.

### Measurements (`algod` approval bytecode)

| Contract | Wave4 before | Wave4 after | Ref | Before Δ | After Δ | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_sunset_contract` | 848 | 812 | 696 | +152 | +116 | -36 |
| `akita_poll_plugin_contract` | 1041 | 1014 | 998 | +43 | +16 | -27 |
| `akita_sunset_plugin` | 566 | 497 | 522 | +44 | -25 | -69 |
| `akita_update_akita_dao_plugin` | 2829 | 2829 | 2809 | +20 | +20 | +0 |
| `akita_wallet_factory_sunset_contract` (guard) | 1149 | 1131 | 1112 | +37 | +19 | -18 |

All other 23 owned contracts unchanged (before/after identical under the fixed
snapshot). No owned contract regressed.

Validation: all 28 owned artifacts compile with `algod`; ARC-56 semantic
comparison 26/26 compared passed (2 LogicSig passkeys skipped/no reference);
ARC-56 validation 26/26 valid.

### Rejected experiments (reverted)

- `validate_encoding = "unsafe_disabled"` + port-side strict validators for
  `deleteBoxes`/`reclaimWalletEscrows` (preserving strict checks): variants
  measured 821/839/863 B vs best 812; Rust inline/custom loops generated more
  stack/frame code than SDK shared helpers.
- Manual raw-array extraction loops for `box_delete_all` (+37), reclaim
  (+15), fixed-array helpers (+5 each), or combined (+15) all worsened size.
- `#[inline(never)]` / `#[inline(always)]` on `sunset_contract` ABI methods:
  before/after current backend `inline(never)` = 869 B (+21), `inline(always)` =
  813 B (no gain over default).
- Alternative `sunset_auth` forms (`logged_assert!`, explicit inline attrs) had
  no size gain over the re-read form.

### Remaining blockers

- `akita_sunset_contract` (+116 B): generic strict ARC-4 validation helpers
  (`dyn_body_validate_byte_seq` 68 instr, `dyn_body_validate_elem` 83 instr)
  vs reference inline validation loops (~29/40 instr), plus
  `static_array_validate`/`dyn_array_get` shared helpers, macro/router attr
  bytes, C1 prologue (8 slots vs 0) and stack/frame scheduling; reference
  keeps ABI methods as subroutines with lazy-ish inline validation. Further
  reduction needs SDK array codec/macro router/backend C1 work.
- `akita_poll_plugin_contract` (+16 B): generic `static_array_validate` /
  `dyn_body_validate_byte_seq` helpers, macro router decoder/prologue and
  error string pooling; duplicate creator assertion factored.
- `akita_sunset_plugin` is now 25 B smaller than reference; residual is only
  generic validation helper/prologue shape.
