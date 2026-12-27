# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 80
- **Contracts with Puya `out_O2` baseline:** 70
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 80/80 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 12865 B | 13101 B | -236 (-1.8%) |
| Total Approval TEAL Ops | 3643 | 3642 | +1 (+0.0%) |

## Per-Contract Comparison

| Contract ID | Category | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `examples_hello_world` | examples | 18 B | 18 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `examples_hello_world_arc4` | examples | 81 B | 82 B | -1 (-1.2%) | 43 | 40 | +3 (+7.5%) | OK |
| `examples_calculator` | examples | 252 B | 247 B | +5 (+2.0%) | 122 | 126 | -4 (-3.2%) | OK |
| `examples_merkle` | examples | 220 B | 159 B | +61 (+38.4%) | 126 | 90 | +36 (+40.0%) | OK |
| `devportal_control_flow_if_else` | devportal | 228 B | — | — | 77 | — | — | OK |
| `devportal_control_flow_for_loops` | devportal | 150 B | — | — | 85 | — | — | OK |
| `devportal_control_flow_match` | devportal | 203 B | — | — | 65 | — | — | OK |
| `devportal_control_flow_while` | devportal | 122 B | — | — | 66 | — | — | OK |
| `basics_simple` | basics | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_less_simple` | basics | 100 B | 72 B | +28 (+38.9%) | 52 | 41 | +11 (+26.8%) | OK |
| `basics_koopman` | basics | 5 B | 5 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_mylib` | basics | 331 B | — | — | 166 | — | — | OK |
| `basics_constants_address` | basics | 53 B | 43 B | +10 (+23.3%) | 14 | 7 | +7 (+100.0%) | OK |
| `basics_constants_bytes` | basics | 72 B | 72 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `basics_constants_non_utf8` | basics | 8 B | — | — | 4 | — | — | OK |
| `basics_module_consts` | basics | 46 B | 46 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `basics_literals` | basics | 82 B | 80 B | +2 (+2.5%) | 44 | 45 | -1 (-2.2%) | OK |
| `basics_log` | basics | 166 B | 115 B | +51 (+44.3%) | 109 | 62 | +47 (+75.8%) | OK |
| `basics_unassigned_expression` | basics | 53 B | 53 B | 0 (0.0%) | 19 | 19 | 0 (0.0%) | OK |
| `basics_size_of` | basics | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `primitives_unary` | primitives | 4 B | 53 B | -49 (-92.5%) | 2 | 21 | -19 (-90.5%) | OK |
| `primitives_boolean_binary_ops` | primitives | 143 B | 238 B | -95 (-39.9%) | 67 | 127 | -60 (-47.2%) | OK |
| `primitives_numeric_upcasts` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_backed_ops` | primitives | 60 B | 106 B | -46 (-43.4%) | 25 | 55 | -30 (-54.5%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 240 B | 801 B | -561 (-70.0%) | 117 | 353 | -236 (-66.9%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 138 B | 264 B | -126 (-47.7%) | 76 | 141 | -65 (-46.1%) | OK |
| `primitives_string_ops` | primitives | 135 B | 141 B | -6 (-4.3%) | 44 | 49 | -5 (-10.2%) | OK |
| `primitives_stubs_biguint` | primitives | 94 B | 18 B | +76 (+422.2%) | 55 | 8 | +47 (+587.5%) | OK |
| `primitives_stubs_bytes` | primitives | 461 B | 49 B | +412 (+840.8%) | 241 | 12 | +229 (+1908.3%) | OK |
| `primitives_stubs_string` | primitives | 120 B | 154 B | -34 (-22.1%) | 56 | 48 | +8 (+16.7%) | OK |
| `primitives_stubs_uint64` | primitives | 12 B | 15 B | -3 (-20.0%) | 7 | 10 | -3 (-30.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 55 B | 60 B | -5 (-8.3%) | 22 | 25 | -3 (-12.0%) | OK |
| `primitives_augmented_assignment` | primitives | 232 B | 214 B | +18 (+8.4%) | 116 | 125 | -9 (-7.2%) | OK |
| `primitives_chained_assignment` | primitives | 73 B | 52 B | +21 (+40.4%) | 24 | 13 | +11 (+84.6%) | OK |
| `cf_conditional_execution` | control_flow | 159 B | 224 B | -65 (-29.0%) | 88 | 152 | -64 (-42.1%) | OK |
| `cf_conditional_expressions` | control_flow | 70 B | 53 B | +17 (+32.1%) | 30 | 18 | +12 (+66.7%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 63 B | 4 B | +59 (+1475.0%) | 36 | 2 | +34 (+1700.0%) | OK |
| `cf_match_contract` | control_flow | 375 B | 418 B | -43 (-10.3%) | 104 | 81 | +23 (+28.4%) | OK |
| `cf_match_counter` | control_flow | 54 B | 39 B | +15 (+38.5%) | 26 | 20 | +6 (+30.0%) | OK |
| `cf_nested_loops` | control_flow | 219 B | 184 B | +35 (+19.0%) | 123 | 116 | +7 (+6.0%) | OK |
| `cf_loop_else` | control_flow | 175 B | 148 B | +27 (+18.2%) | 61 | 51 | +10 (+19.6%) | OK |
| `cf_iteration_indexable` | control_flow | 508 B | 587 B | -79 (-13.5%) | 183 | 251 | -68 (-27.1%) | OK |
| `cf_iteration_tuple` | control_flow | 343 B | 407 B | -64 (-15.7%) | 86 | 110 | -24 (-21.8%) | OK |
| `cf_iteration_urange` | control_flow | 695 B | 721 B | -26 (-3.6%) | 299 | 338 | -39 (-11.5%) | OK |
| `cf_enumeration` | control_flow | 215 B | 353 B | -138 (-39.1%) | 115 | 179 | -64 (-35.8%) | OK |
| `cf_contains` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_callsub` | control_flow | 16 B | 16 B | 0 (0.0%) | 11 | 11 | 0 (0.0%) | OK |
| `cf_with_reentrancy` | control_flow | 216 B | 205 B | +11 (+5.4%) | 104 | 102 | +2 (+2.0%) | OK |
| `cf_inlining` | control_flow | 2 B | 2 B | 0 (0.0%) | 1 | 1 | 0 (0.0%) | OK |
| `cf_inlining_never_returns` | control_flow | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_control_op_simplification` | control_flow | 23 B | 33 B | -10 (-30.3%) | 9 | 13 | -4 (-30.8%) | OK |
| `awst_static_bytes` | awst | 270 B | 210 B | +60 (+28.6%) | 126 | 113 | +13 (+11.5%) | OK |
| `onchain_ignored_value` | onchain_inline | 14 B | — | — | 7 | — | — | OK |
| `onchain_biguint_from_to_bytes` | onchain_inline | 18 B | — | — | 12 | — | — | OK |
| `onchain_bytes_validation` | onchain_inline | 5 B | — | — | 3 | — | — | OK |
| `onchain_subroutine_param_overwrite` | onchain_inline | 27 B | — | — | 14 | — | — | OK |
| `reg_bool_only` | regression | 162 B | 157 B | +5 (+3.2%) | 86 | 91 | -5 (-5.5%) | OK |
| `reg_bytes_slice_negative_start` | regression | 95 B | 36 B | +59 (+163.9%) | 52 | 24 | +28 (+116.7%) | OK |
| `reg_conditional_expression_order` | regression | 34 B | 17 B | +17 (+100.0%) | 17 | 10 | +7 (+70.0%) | OK |
| `reg_never_returns_inlining` | regression | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `reg_never_returns_fstack` | regression | 125 B | 112 B | +13 (+11.6%) | 61 | 52 | +9 (+17.3%) | OK |
| `reg_numeric_encode_round_trips` | regression | 526 B | 317 B | +209 (+65.9%) | 283 | 186 | +97 (+52.2%) | OK |
| `reg_uint64_overflow_fold` | regression | 2 B | 19 B | -17 (-89.5%) | 1 | 5 | -4 (-80.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 26 B | 23 B | +3 (+13.0%) | 11 | 9 | +2 (+22.2%) | OK |
| `reg_biguint_const_divzero` | regression | 15 B | 15 B | 0 (0.0%) | 10 | 7 | +3 (+42.9%) | OK |
| `reg_biguint_opt` | regression | 125 B | 101 B | +24 (+23.8%) | 57 | 48 | +9 (+18.8%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 41 B | 128 B | -87 (-68.0%) | 29 | 22 | +7 (+31.8%) | OK |
| `reg_large_biguint` | regression | 18 B | 77 B | -59 (-76.6%) | 13 | 6 | +7 (+116.7%) | OK |
| `reg_concat_fold_overflow` | regression | 5066 B | 5026 B | +40 (+0.8%) | 38 | 17 | +21 (+123.5%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 17 B | 18 B | -1 (-5.6%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_div_identity_fold_uint64` | regression | 34 B | 30 B | +4 (+13.3%) | 19 | 17 | +2 (+11.8%) | OK |
| `reg_div_identity_fold_biguint` | regression | 34 B | 33 B | +1 (+3.0%) | 20 | 17 | +3 (+17.6%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 35 B | 33 B | +2 (+6.1%) | 21 | 18 | +3 (+16.7%) | OK |
