# Wave 3 port lane — NFD / social residual triage

Scope: `akita_arc58_plugins_nfd/**`, `akita_arc58_plugins_social/**`,
`akita_social_core/**`, `akita_social_other/**` only. No shared files/crates edited.

Measurements were taken with an isolated contract target/out pair
(`target/port-nfd-social-w3-target` / `target/port-nfd-social-w3-out`) and an isolated
backend build (`target/port-nfd-social-w3-backend-build/debug/librustc_codegen_puya.so`)
because `crates/puya-macros/src/contract.rs` gained an intrinsic not yet present in the
shared `target/debug/librustc_codegen_puya.so` during this wave. The isolated backend was
built from the current shared source so contract builds could run without touching
`target/debug` binaries. Before/after pairs below are controlled against the same shared
source state.

## Results (algod approval bytes)

| Contract | Ref | Before | Before delta | After | After delta | Change |
|---|---:|---:|---:|---:|---:|---:|
| `akita_arc58_nfd_plugin` | 4042 | 4310 | +268 | 4161 | +119 | **-149** |
| `akita_hyper_swap_plugin` | 1314 | 1348 | +34 | 1337 | +23 | **-11** |
| `akita_inference_plugin` | 2672 | 2702 | +30 | 2694 | +22 | **-8** |

Guard contracts built with the same isolated backend (not edited in this wave; values
reflect concurrent shared macro/backend updates):
`akita_arc58_nfd_instance_mock` 703 (ref 722), `akita_arc58_nfd_registry_mock` 500 (ref 513),
`akita_haystack_router_plugin` 902 (ref 932), `akita_social_plugin` 6976 (ref 7915),
`akita_meta_plugin` 3916 (ref 4075), `akita_revenue_manager_plugin` 4898 (ref 5218),
`akita_social` 11343 (ref 11693), `akita_social_graph` 2596 (ref 2609),
`akita_social_impact` 3153 (ref 3146), `akita_social_moderation` 1569 (ref 1525),
`akita_hyper_swap` 4041 (ref 4056), `akita_inference_network` 6651 (ref 6894).
All clear programs remain 4 B.

## Changes kept

### `akita_arc58_plugins_nfd/common.rs`
- Added `RawAbiArg(Bytes)`: an `Arc4Codec` wrapper whose `arc4_encode` returns the bytes
  unchanged. Used to forward an already valid ABI-encoded outer `ApplicationArgs` slot
  verbatim to inner ABI calls instead of decoding native values and re-encoding them
  (`btoi`+`itob`, `getbit`+`setbit`, string/bytes `extract 2 0`+length re-prefix).
- Added `grant_info_raw(wallet, key_raw)`: builds the single-element
  `DynamicArray<PluginKey>` argument from canonical, strictly-validated `current_plugin`
  bytes (`0x00010002 + raw`) and still strictly validates the returned
  `DynamicArray<RawPluginInfo>` via `submit_ret`.
- Raw forwarding preserves outer ABI validation: ignored decoded parameters are consumed
  with `let _ = ...` in method bodies while the generated router still emits the original
  argument validation (`len == N`/array validators) before the method body. Verified in
  generated TEAL for u64, bool, string, bytes, and dynamic-array arguments.

### `akita_arc58_plugins_nfd/akita_arc58_nfd_plugin/src/lib.rs`
- Replaced generated typed-client calls with low-level `arc4::AbiCall` using compile-time
  `puya_sdk::selector!("...")` selectors (verified byte-identical selector set vs reference)
  and `RawAbiArg(tx::application_args(N))` for pass-through ABI arguments in:
  `mint` (nfdName/linkOnMint), `delete_fields`, `update_fields`, `link_nfd_address`,
  `unlink_nfd_address`, `set_address_primary_nfd`, `offer_for_sale`, `post_offer`,
  `update_hash`, `contract_lock`, `segment_lock`, `vault_opt_in_lock`, `vault_opt_in`,
  `vault_send`, `set_primary_address`. Address params (`reservedFor`, `address`) and decoded
  `appId` are passed typed where identity-encoded/reused to save duplicate `txna` loads.
- `running_grant` now validates `PluginKey` strictly with the same checks
  (`len >= 42`, escrow offset at 40 == 42, `escrow_len + 44 == len`), extracts only
  plugin/caller, and forwards raw canonical bytes to `grant_info_raw` instead of decoding
  the escrow substring and re-encoding the array.
- Kept `#[inline(never)]` on `standard_price_raises` (reference outlines it and calls it
  twice from inlined `renewalLimit`).

### `akita_arc58_plugins_nfd/akita_hyper_swap_plugin/src/lib.rs`
- Raw ABI pass-through forwarding via `RawAbiArg(tx::application_args(N))` for inner
  HyperSwap calls (`offer`, `accept`, `escrow`/`optIn`/`escrowAsa`, `disburse`, `cancel`,
  `withdraw`) where u64 args were previously decoded then re-encoded with `itob`.

### `akita_arc58_plugins_nfd/akita_inference_plugin/src/lib.rs`
- Raw ABI pass-through forwarding for inner InferenceNetwork calls (`open`, `openPooled`,
  `setSettings`, `setPaymentAsset`, `setProviderStatus`, `slash`), avoiding native
  decode/re-encode of u64/bool/struct arguments; outer validations remain.

## Residual analysis / blockers
- `akita_arc58_nfd_plugin` after changes: 4161 B vs 4042 B (+119 B), with **2268 instructions
  vs reference 2344 (-76)**. The remaining byte delta is dominated by C1 stack/frame
  scheduling and fixed-slot prologue (76 slots in `main`, `dig`/`bury`/`frame_dig` vs
  reference `cover`/`swap`/`uncover`), plus macro/router attributed bytes (~185 B) and the
  strict `PluginKey` validation required by RC-009. Re-encoding counts are now nearly
  aligned with reference (`itob` 15 vs 13, `btoi` 58 vs 57, `extract 6 2` 1 vs 2, `setbit`
  0 vs 0, `getbyte` 0 vs 0).
- `akita_inference_plugin` (+22 B) and `akita_hyper_swap_plugin` (+23 B) also have fewer
  instructions than reference; residual is stack scheduling/C1 and shared macro/router.
- No port-only C9 logged-vs-plain assert mismatches or remaining pass-through encode cycles
  identified; reference uses logged asserts matching ports in these groups.
- Shared-state note: the shared `crates/puya-macros/src/contract.rs` is mid-wave and
  introduced `__puya_contract_traits_have_non_default_oc` before the shared backend dylib
  was rebuilt; final integration should rebuild `target/debug/librustc_codegen_puya.so` and
  re-run the benchmark suite. Macro-lane router specialization may further reduce the C7
  attributed bytes on `akita_arc58_nfd_plugin`.

## Validation
- All 15 owned contracts compiled cleanly (approval/clear) through algod with the isolated
  backend/target/out dirs.
- `arc56_validate.py target/port-nfd-social-w3-out`: 15/15 valid.
- `arc56_compare.py --emit-root target/port-nfd-social-w3-out` on owned ids: all emitted
  artifacts semantically match reference (no diffs; missing only unrelated unbuilt
  `akita_social_*_gate` contracts).
- Method signatures/selectors/storage keys unchanged; strict ARC-4 validation preserved
  (including `PluginKey` strict checks and all outer ABI argument validations).
