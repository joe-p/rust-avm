# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 80
- **Contracts with Puya `out_O2` baseline:** 70
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 80/80 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 16627 B | 13101 B | +3526 (+26.9%) |
| Total Approval TEAL Ops | 5917 | 3642 | +2275 (+62.5%) |

## Per-Contract Comparison

| Contract ID | Category | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `examples_hello_world` | examples | 31 B | 18 B | +13 (+72.2%) | 12 | 6 | +6 (+100.0%) | OK |
| `examples_hello_world_arc4` | examples | 163 B | 82 B | +81 (+98.8%) | 88 | 40 | +48 (+120.0%) | OK |
| `examples_calculator` | examples | 278 B | 247 B | +31 (+12.6%) | 136 | 126 | +10 (+7.9%) | OK |
| `examples_merkle` | examples | 338 B | 159 B | +179 (+112.6%) | 189 | 90 | +99 (+110.0%) | OK |
| `devportal_control_flow_if_else` | devportal | 279 B | — | — | 110 | — | — | OK |
| `devportal_control_flow_for_loops` | devportal | 178 B | — | — | 101 | — | — | OK |
| `devportal_control_flow_match` | devportal | 217 B | — | — | 78 | — | — | OK |
| `devportal_control_flow_while` | devportal | 150 B | — | — | 80 | — | — | OK |
| `basics_simple` | basics | 11 B | 4 B | +7 (+175.0%) | 5 | 2 | +3 (+150.0%) | OK |
| `basics_less_simple` | basics | 100 B | 72 B | +28 (+38.9%) | 52 | 41 | +11 (+26.8%) | OK |
| `basics_koopman` | basics | 29 B | 5 B | +24 (+480.0%) | 15 | 2 | +13 (+650.0%) | OK |
| `basics_mylib` | basics | 367 B | — | — | 185 | — | — | OK |
| `basics_constants_address` | basics | 80 B | 43 B | +37 (+86.0%) | 28 | 7 | +21 (+300.0%) | OK |
| `basics_constants_bytes` | basics | 106 B | 72 B | +34 (+47.2%) | 29 | 7 | +22 (+314.3%) | OK |
| `basics_constants_non_utf8` | basics | 41 B | — | — | 23 | — | — | OK |
| `basics_module_consts` | basics | 65 B | 46 B | +19 (+41.3%) | 18 | 9 | +9 (+100.0%) | OK |
| `basics_literals` | basics | 199 B | 80 B | +119 (+148.8%) | 111 | 45 | +66 (+146.7%) | OK |
| `basics_log` | basics | 206 B | 115 B | +91 (+79.1%) | 125 | 62 | +63 (+101.6%) | OK |
| `basics_unassigned_expression` | basics | 141 B | 53 B | +88 (+166.0%) | 76 | 19 | +57 (+300.0%) | OK |
| `basics_size_of` | basics | 65 B | 35 B | +30 (+85.7%) | 34 | 17 | +17 (+100.0%) | OK |
| `primitives_unary` | primitives | 86 B | 53 B | +33 (+62.3%) | 40 | 21 | +19 (+90.5%) | OK |
| `primitives_boolean_binary_ops` | primitives | 343 B | 238 B | +105 (+44.1%) | 177 | 127 | +50 (+39.4%) | OK |
| `primitives_numeric_upcasts` | primitives | 90 B | 4 B | +86 (+2150.0%) | 57 | 2 | +55 (+2750.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 196 B | 4 B | +192 (+4800.0%) | 112 | 2 | +110 (+5500.0%) | OK |
| `primitives_bytes_ops` | primitives | 126 B | 4 B | +122 (+3050.0%) | 70 | 2 | +68 (+3400.0%) | OK |
| `primitives_bytes_backed_ops` | primitives | 271 B | 106 B | +165 (+155.7%) | 155 | 55 | +100 (+181.8%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 644 B | 801 B | -157 (-19.6%) | 338 | 353 | -15 (-4.2%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 252 B | 264 B | -12 (-4.5%) | 144 | 141 | +3 (+2.1%) | OK |
| `primitives_string_ops` | primitives | 172 B | 141 B | +31 (+22.0%) | 64 | 49 | +15 (+30.6%) | OK |
| `primitives_stubs_biguint` | primitives | 141 B | 18 B | +123 (+683.3%) | 86 | 8 | +78 (+975.0%) | OK |
| `primitives_stubs_bytes` | primitives | 426 B | 49 B | +377 (+769.4%) | 223 | 12 | +211 (+1758.3%) | OK |
| `primitives_stubs_string` | primitives | 327 B | 154 B | +173 (+112.3%) | 160 | 48 | +112 (+233.3%) | OK |
| `primitives_stubs_uint64` | primitives | 133 B | 15 B | +118 (+786.7%) | 81 | 10 | +71 (+710.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 139 B | 60 B | +79 (+131.7%) | 72 | 25 | +47 (+188.0%) | OK |
| `primitives_augmented_assignment` | primitives | 267 B | 214 B | +53 (+24.8%) | 135 | 125 | +10 (+8.0%) | OK |
| `primitives_chained_assignment` | primitives | 96 B | 52 B | +44 (+84.6%) | 37 | 13 | +24 (+184.6%) | OK |
| `cf_conditional_execution` | control_flow | 261 B | 224 B | +37 (+16.5%) | 135 | 152 | -17 (-11.2%) | OK |
| `cf_conditional_expressions` | control_flow | 164 B | 53 B | +111 (+209.4%) | 73 | 18 | +55 (+305.6%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 83 B | 4 B | +79 (+1975.0%) | 45 | 2 | +43 (+2150.0%) | OK |
| `cf_match_contract` | control_flow | 457 B | 418 B | +39 (+9.3%) | 156 | 81 | +75 (+92.6%) | OK |
| `cf_match_counter` | control_flow | 58 B | 39 B | +19 (+48.7%) | 28 | 20 | +8 (+40.0%) | OK |
| `cf_nested_loops` | control_flow | 232 B | 184 B | +48 (+26.1%) | 133 | 116 | +17 (+14.7%) | OK |
| `cf_loop_else` | control_flow | 303 B | 148 B | +155 (+104.7%) | 134 | 51 | +83 (+162.7%) | OK |
| `cf_iteration_indexable` | control_flow | 283 B | 587 B | -304 (-51.8%) | 124 | 251 | -127 (-50.6%) | OK |
| `cf_iteration_tuple` | control_flow | 211 B | 407 B | -196 (-48.2%) | 67 | 110 | -43 (-39.1%) | OK |
| `cf_iteration_urange` | control_flow | 160 B | 721 B | -561 (-77.8%) | 71 | 338 | -267 (-79.0%) | OK |
| `cf_enumeration` | control_flow | 376 B | 353 B | +23 (+6.5%) | 178 | 179 | -1 (-0.6%) | OK |
| `cf_contains` | control_flow | 180 B | 4 B | +176 (+4400.0%) | 96 | 2 | +94 (+4700.0%) | OK |
| `cf_callsub` | control_flow | 34 B | 16 B | +18 (+112.5%) | 19 | 11 | +8 (+72.7%) | OK |
| `cf_with_reentrancy` | control_flow | 239 B | 205 B | +34 (+16.6%) | 114 | 102 | +12 (+11.8%) | OK |
| `cf_inlining` | control_flow | 9 B | 2 B | +7 (+350.0%) | 4 | 1 | +3 (+300.0%) | OK |
| `cf_inlining_never_returns` | control_flow | 75 B | 36 B | +39 (+108.3%) | 37 | 18 | +19 (+105.6%) | OK |
| `cf_control_op_simplification` | control_flow | 30 B | 33 B | -3 (-9.1%) | 12 | 13 | -1 (-7.7%) | OK |
| `awst_static_bytes` | awst | 459 B | 210 B | +249 (+118.6%) | 245 | 113 | +132 (+116.8%) | OK |
| `onchain_ignored_value` | onchain_inline | 21 B | — | — | 10 | — | — | OK |
| `onchain_biguint_from_to_bytes` | onchain_inline | 37 B | — | — | 21 | — | — | OK |
| `onchain_bytes_validation` | onchain_inline | 43 B | — | — | 24 | — | — | OK |
| `onchain_subroutine_param_overwrite` | onchain_inline | 34 B | — | — | 17 | — | — | OK |
| `reg_bool_only` | regression | 274 B | 157 B | +117 (+74.5%) | 157 | 91 | +66 (+72.5%) | OK |
| `reg_bytes_slice_negative_start` | regression | 112 B | 36 B | +76 (+211.1%) | 61 | 24 | +37 (+154.2%) | OK |
| `reg_conditional_expression_order` | regression | 40 B | 17 B | +23 (+135.3%) | 20 | 10 | +10 (+100.0%) | OK |
| `reg_never_returns_inlining` | regression | 92 B | 36 B | +56 (+155.6%) | 46 | 18 | +28 (+155.6%) | OK |
| `reg_never_returns_fstack` | regression | 180 B | 112 B | +68 (+60.7%) | 89 | 52 | +37 (+71.2%) | OK |
| `reg_numeric_encode_round_trips` | regression | 891 B | 317 B | +574 (+181.1%) | 501 | 186 | +315 (+169.4%) | OK |
| `reg_uint64_overflow_fold` | regression | 93 B | 19 B | +74 (+389.5%) | 44 | 5 | +39 (+780.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 59 B | 23 B | +36 (+156.5%) | 29 | 9 | +20 (+222.2%) | OK |
| `reg_biguint_const_divzero` | regression | 34 B | 15 B | +19 (+126.7%) | 19 | 7 | +12 (+171.4%) | OK |
| `reg_biguint_opt` | regression | 176 B | 101 B | +75 (+74.3%) | 91 | 48 | +43 (+89.6%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 76 B | 128 B | -52 (-40.6%) | 48 | 22 | +26 (+118.2%) | OK |
| `reg_large_biguint` | regression | 49 B | 77 B | -28 (-36.4%) | 32 | 6 | +26 (+433.3%) | OK |
| `reg_concat_fold_overflow` | regression | 5066 B | 5026 B | +40 (+0.8%) | 38 | 17 | +21 (+123.5%) | OK |
| `reg_extract_fold_oob` | regression | 68 B | 15 B | +53 (+353.3%) | 43 | 7 | +36 (+514.3%) | OK |
| `reg_replace_fold_oob` | regression | 31 B | 18 B | +13 (+72.2%) | 15 | 9 | +6 (+66.7%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 19 B | 12 B | +7 (+58.3%) | 10 | 7 | +3 (+42.9%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 18 B | 11 B | +7 (+63.6%) | 10 | 6 | +4 (+66.7%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 29 B | 22 B | +7 (+31.8%) | 19 | 16 | +3 (+18.8%) | OK |
| `reg_shift_fold_oob` | regression | 31 B | 11 B | +20 (+181.8%) | 20 | 6 | +14 (+233.3%) | OK |
| `reg_div_identity_fold_uint64` | regression | 41 B | 30 B | +11 (+36.7%) | 22 | 17 | +5 (+29.4%) | OK |
| `reg_div_identity_fold_biguint` | regression | 60 B | 33 B | +27 (+81.8%) | 34 | 17 | +17 (+100.0%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 53 B | 33 B | +20 (+60.6%) | 29 | 18 | +11 (+61.1%) | OK |
