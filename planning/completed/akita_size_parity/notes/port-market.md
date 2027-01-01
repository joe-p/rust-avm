# Wave 1 port lane — market / small / auction_poll / marketplace groups

## Summary

- Owned target contracts (9): aggregate delta vs Puya-TS reference reduced from
  **+1,880 B to +113 B (-1,767 B, 94.0%)**.
- All 28 owned contracts measured: aggregate delta (including already-smaller
  contracts) went from **+1,792 B to -38 B (-1,830 B)**; no owned contract
  regressed (all changes ≤ 0 B).
- All 28 owned artifacts compile with `algod /v2/teal/compile`; ARC-56 semantic
  comparison passes 26/26 compared (2 LogicSig passkeys skipped/no reference),
  and ARC-56 validation passes 26/26 artifacts.
- Changes are port-file inlining/factoring only: removed `#[inline(always)]` from
  high-level helpers that the reference keeps as shared subroutines, and added an
  outlined `rekey_address_shared` used only by the three small-group contracts
  that call it multiple times. No protocol, selector, storage-key, or strict
  ARC-4 decode/validation behavior changed.

## Measurements (`algod` approval bytecode bytes)

Baseline was built with `target/debug/cargo-puya` and
`target/debug/librustc_codegen_puya.so` before edits; after values were rebuilt
from the same working tree after edits. Note that other agents concurrently
edited shared SDK/backend files (`crates/puya-sdk/src/arc4.rs`,
`crates/rustc_codegen_puya/src/puya_backend/diamond_select.rs`); contract builds
pick up the SDK path crate, so the tiny -2 B shifts on untouched
`akita_auction`/`akita_listing` come from that shared SDK change, not this lane.
Changes in the files owned by this lane are responsible for the rest.

| Contract | Baseline | After | Ref | Base delta | After delta | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_auction_plugin` | 4086 | 3744 | 3809 | +277 | -65 | -342 |
| `akita_marketplace_plugin` | 2929 | 2629 | 2650 | +279 | -21 | -300 |
| `akita_raffle_plugin` | 4444 | 4158 | 4300 | +144 | -142 | -286 |
| `akita_poll_plugin_contract` | 1245 | 1192 | 998 | +247 | +194 | -53 |
| `akita_arc58_dao_plugin` | 1736 | 1485 | 1547 | +189 | -62 | -251 |
| `akita_asa_manager_plugin` | 778 | 777 | 749 | +29 | +28 | -1 |
| `akita_dual_stake_plugin` | 642 | 607 | 620 | +22 | -13 | -35 |
| `akita_gate_plugin` | 539 | 539 | 481 | +58 | +58 | +0 |
| `akita_optin_plugin` | 296 | 296 | 288 | +8 | +8 | +0 |
| `akita_self_optin_plugin` | 452 | 443 | 428 | +24 | +15 | -9 |
| `akita_pay_plugin` | 2536 | 2532 | 2478 | +58 | +54 | -4 |
| `akita_test_close_out_plugin` | 243 | 243 | 245 | -2 | -2 | +0 |
| `akita_test_proxy_rekey_plugin` | 202 | 200 | 189 | +13 | +11 | -2 |
| `akita_welcome_plugin` | 1089 | 1081 | 1310 | -221 | -229 | -8 |
| `akita_sunset_plugin` | 654 | 580 | 522 | +132 | +58 | -74 |
| `akita_update_akita_dao_plugin` | 2960 | 2932 | 2809 | +151 | +123 | -28 |
| `akita_ed25519_passkey` | 111 | 111 | 108 | +3 | +3 | +0 |
| `akita_secp256r1_passkey` | 129 | 129 | 119 | +10 | +10 | +0 |
| `akita_auction` | 8518 | 8516 | 8521 | -3 | -5 | -2 |
| `akita_auction_factory` | 4787 | 4787 | 4867 | -80 | -80 | +0 |
| `akita_poll` | 2283 | 2283 | 2349 | -66 | -66 | +0 |
| `akita_poll_factory` | 4337 | 4337 | 4305 | +32 | +32 | +0 |
| `akita_listing` | 3248 | 3246 | 3326 | -78 | -80 | -2 |
| `akita_marketplace` | 6046 | 5613 | 5753 | +293 | -140 | -433 |
| `akita_meta` | 5262 | 5262 | 5209 | +53 | +53 | +0 |
| `akita_sunset_contract` | 864 | 864 | 696 | +168 | +168 | +0 |
| `akita_wallet_factory_sunset_contract` | 1162 | 1162 | 1112 | +50 | +50 | +0 |
| `akita_abstracted_account_update_stub` | 55 | 55 | 53 | +2 | +2 | +0 |

## Changes by group

### `tests/puya_parity/akita_arc58_plugins_market/common.rs`
- Removed `#[inline(always)]` from `get_controlled_spending_account`,
  `rekey_address`, `plugin_principal_of`, `gate_ctx_bytes`, `is_genuine_wallet`,
  `app_address_of`, `get_spending_account`, and `get_prize_box_owner` so Rust
  emits the shared subroutines used by the reference plugin contracts.
- Selector/intrinsic wrappers and inner-transaction emit helpers remain inline.

### `tests/puya_parity/akita_marketplace/common.rs`
- Removed `#[inline(always)]` from `principal_of`, `rewards_opt_in_cost`, and
  `assert_safe_asset_transfer` (reference keeps `principalOf`,
  `rewardsOptInCost`, and `assertSafeAssetTransfer` as subroutines).

### `tests/puya_parity/akita_arc58_plugins_small/common.rs`
- Removed `#[inline(always)]` from `get_controlled_spending_account`,
  `app_address`, `app_address_computed`, and `auth_addr_of`.
- Kept `rekey_address` inline for tiny single/few-call contracts, and added
  `rekey_address_shared` (outlined) used by contracts with several callsites.
- Updated `akita_sunset_plugin`, `akita_update_akita_dao_plugin`, and
  `akita_dual_stake_plugin` to call `rekey_address_shared`. This avoided
  regressions on `akita_asa_manager_plugin`/`akita_optin_plugin`/
  `akita_test_close_out_plugin` that occurred when outlining `rekey_address`
  globally.

## Validation

- Built all 28 owned contracts individually with disjoint
  `CARGO_TARGET_DIR=target/port-market-target` and
  `--out-dir target/port-market-out/<contract>`.
- `algod_compile` succeeded for every approval (and clear where present).
- `arc56_compare.py --emit-root target/port-market-out` over the four owned
  groups: 26 compared, 26 passed, 2 LogicSig passkeys skipped.
- `arc56_validate.py --emit-root target/port-market-out`: 26 valid artifacts.

## Residual / risks / blockers

- `akita_poll_plugin_contract` (+194 B), `akita_sunset_contract` (+168 B),
  `akita_update_akita_dao_plugin` (+123 B), and `akita_sunset_plugin` (+58 B)
  remain above reference due mostly to strict generic ARC-4 array/tuple
  validation/codec subroutines (C4/C5) and duplicated monomorphized
  `dyn_body_validate_elem` helpers; these require SDK/macro/backend changes
  outside this lane and were left strict per RC-009.
- `akita_update_akita_dao_plugin` also carries duplicate
  `dyn_body_validate_elem_72`/`_76` validators for `ProposalDetails` and
  `ProposalUpgradeApp`; deduplication requires post-inline ICF or specialized
  validators (C5).
- No remaining straightforward C10 port-only divergences were found without
  weakening validation or changing protocol behavior.
- Shared files were untouched; no commits made.
