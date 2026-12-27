# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 103
- **Contracts with Puya `out_O2` baseline:** 92
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 103/103 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 26364 B | 27577 B | -1213 (-4.4%) |
| Total Approval TEAL Ops | 11782 | 12383 | -601 (-4.9%) |

## Per-Contract Comparison

| Contract ID | Category | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `examples_hello_world` | examples | 18 B | 18 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `examples_hello_world_arc4` | examples | 81 B | 82 B | -1 (-1.2%) | 43 | 40 | +3 (+7.5%) | OK |
| `examples_calculator` | examples | 225 B | 247 B | -22 (-8.9%) | 110 | 126 | -16 (-12.7%) | OK |
| `examples_merkle` | examples | 158 B | 159 B | -1 (-0.6%) | 94 | 90 | +4 (+4.4%) | OK |
| `devportal_control_flow_if_else` | devportal | 212 B | — | — | 75 | — | — | OK |
| `devportal_control_flow_for_loops` | devportal | 115 B | — | — | 70 | — | — | OK |
| `devportal_control_flow_match` | devportal | 176 B | — | — | 52 | — | — | OK |
| `devportal_control_flow_while` | devportal | 103 B | — | — | 59 | — | — | OK |
| `basics_simple` | basics | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_less_simple` | basics | 68 B | 72 B | -4 (-5.6%) | 36 | 41 | -5 (-12.2%) | OK |
| `basics_koopman` | basics | 5 B | 5 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_mylib` | basics | 279 B | — | — | 141 | — | — | OK |
| `basics_constants_address` | basics | 53 B | 43 B | +10 (+23.3%) | 14 | 7 | +7 (+100.0%) | OK |
| `basics_constants_bytes` | basics | 72 B | 72 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `basics_constants_non_utf8` | basics | 8 B | — | — | 4 | — | — | OK |
| `basics_module_consts` | basics | 46 B | 46 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `basics_literals` | basics | 4 B | 80 B | -76 (-95.0%) | 2 | 45 | -43 (-95.6%) | OK |
| `basics_log` | basics | 126 B | 115 B | +11 (+9.6%) | 89 | 62 | +27 (+43.5%) | OK |
| `basics_unassigned_expression` | basics | 53 B | 53 B | 0 (0.0%) | 19 | 19 | 0 (0.0%) | OK |
| `basics_size_of` | basics | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `primitives_unary` | primitives | 4 B | 53 B | -49 (-92.5%) | 2 | 21 | -19 (-90.5%) | OK |
| `primitives_boolean_binary_ops` | primitives | 108 B | 238 B | -130 (-54.6%) | 52 | 127 | -75 (-59.1%) | OK |
| `primitives_numeric_upcasts` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_backed_ops` | primitives | 45 B | 106 B | -61 (-57.5%) | 19 | 55 | -36 (-65.5%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 148 B | 801 B | -653 (-81.5%) | 70 | 353 | -283 (-80.2%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 125 B | 264 B | -139 (-52.7%) | 65 | 141 | -76 (-53.9%) | OK |
| `primitives_string_ops` | primitives | 4 B | 141 B | -137 (-97.2%) | 2 | 49 | -47 (-95.9%) | OK |
| `primitives_stubs_biguint` | primitives | 18 B | 18 B | 0 (0.0%) | 9 | 8 | +1 (+12.5%) | OK |
| `primitives_stubs_bytes` | primitives | 49 B | 49 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `primitives_stubs_string` | primitives | 18 B | 154 B | -136 (-88.3%) | 8 | 48 | -40 (-83.3%) | OK |
| `primitives_stubs_uint64` | primitives | 12 B | 15 B | -3 (-20.0%) | 7 | 10 | -3 (-30.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 55 B | 60 B | -5 (-8.3%) | 22 | 25 | -3 (-12.0%) | OK |
| `primitives_augmented_assignment` | primitives | 214 B | 214 B | 0 (0.0%) | 106 | 125 | -19 (-15.2%) | OK |
| `primitives_chained_assignment` | primitives | 54 B | 52 B | +2 (+3.8%) | 15 | 13 | +2 (+15.4%) | OK |
| `cf_conditional_execution` | control_flow | 114 B | 224 B | -110 (-49.1%) | 66 | 152 | -86 (-56.6%) | OK |
| `cf_conditional_expressions` | control_flow | 52 B | 53 B | -1 (-1.9%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_match_contract` | control_flow | 346 B | 418 B | -72 (-17.2%) | 94 | 81 | +13 (+16.0%) | OK |
| `cf_match_counter` | control_flow | 40 B | 39 B | +1 (+2.6%) | 19 | 20 | -1 (-5.0%) | OK |
| `cf_nested_loops` | control_flow | 194 B | 184 B | +10 (+5.4%) | 123 | 116 | +7 (+6.0%) | OK |
| `cf_loop_else` | control_flow | 144 B | 148 B | -4 (-2.7%) | 48 | 51 | -3 (-5.9%) | OK |
| `cf_iteration_indexable` | control_flow | 421 B | 587 B | -166 (-28.3%) | 148 | 251 | -103 (-41.0%) | OK |
| `cf_iteration_tuple` | control_flow | 343 B | 407 B | -64 (-15.7%) | 86 | 110 | -24 (-21.8%) | OK |
| `cf_iteration_urange` | control_flow | 575 B | 721 B | -146 (-20.2%) | 261 | 338 | -77 (-22.8%) | OK |
| `cf_enumeration` | control_flow | 169 B | 353 B | -184 (-52.1%) | 94 | 179 | -85 (-47.5%) | OK |
| `cf_contains` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_callsub` | control_flow | 16 B | 16 B | 0 (0.0%) | 11 | 11 | 0 (0.0%) | OK |
| `cf_with_reentrancy` | control_flow | 205 B | 205 B | 0 (0.0%) | 98 | 102 | -4 (-3.9%) | OK |
| `cf_inlining` | control_flow | 2 B | 2 B | 0 (0.0%) | 1 | 1 | 0 (0.0%) | OK |
| `cf_inlining_never_returns` | control_flow | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_control_op_simplification` | control_flow | 23 B | 33 B | -10 (-30.3%) | 9 | 13 | -4 (-30.8%) | OK |
| `awst_static_bytes` | awst | 247 B | 210 B | +37 (+17.6%) | 117 | 113 | +4 (+3.5%) | OK |
| `onchain_ignored_value` | onchain_inline | 14 B | — | — | 7 | — | — | OK |
| `onchain_biguint_from_to_bytes` | onchain_inline | 18 B | — | — | 12 | — | — | OK |
| `onchain_bytes_validation` | onchain_inline | 6 B | — | — | 4 | — | — | OK |
| `onchain_subroutine_param_overwrite` | onchain_inline | 27 B | — | — | 14 | — | — | OK |
| `reg_bool_only` | regression | 164 B | 157 B | +7 (+4.5%) | 92 | 91 | +1 (+1.1%) | OK |
| `reg_bytes_slice_negative_start` | regression | 84 B | 36 B | +48 (+133.3%) | 48 | 24 | +24 (+100.0%) | OK |
| `reg_conditional_expression_order` | regression | 20 B | 17 B | +3 (+17.6%) | 11 | 10 | +1 (+10.0%) | OK |
| `reg_never_returns_inlining` | regression | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `reg_never_returns_fstack` | regression | 109 B | 112 B | -3 (-2.7%) | 54 | 52 | +2 (+3.8%) | OK |
| `reg_numeric_encode_round_trips` | regression | 418 B | 317 B | +101 (+31.9%) | 237 | 186 | +51 (+27.4%) | OK |
| `reg_uint64_overflow_fold` | regression | 2 B | 19 B | -17 (-89.5%) | 1 | 5 | -4 (-80.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 26 B | 23 B | +3 (+13.0%) | 11 | 9 | +2 (+22.2%) | OK |
| `reg_biguint_const_divzero` | regression | 15 B | 15 B | 0 (0.0%) | 10 | 7 | +3 (+42.9%) | OK |
| `reg_biguint_opt` | regression | 105 B | 101 B | +4 (+4.0%) | 52 | 48 | +4 (+8.3%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 46 B | 128 B | -82 (-64.1%) | 32 | 22 | +10 (+45.5%) | OK |
| `reg_large_biguint` | regression | 18 B | 77 B | -59 (-76.6%) | 13 | 6 | +7 (+116.7%) | OK |
| `reg_concat_fold_overflow` | regression | 5043 B | 5026 B | +17 (+0.3%) | 27 | 17 | +10 (+58.8%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 17 B | 18 B | -1 (-5.6%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_div_identity_fold_uint64` | regression | 33 B | 30 B | +3 (+10.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `reg_div_identity_fold_biguint` | regression | 33 B | 33 B | 0 (0.0%) | 20 | 17 | +3 (+17.6%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 35 B | 33 B | +2 (+6.1%) | 20 | 18 | +2 (+11.1%) | OK |
| `examples_tictactoe` | examples | 664 B | 557 B | +107 (+19.2%) | 363 | 319 | +44 (+13.8%) | OK |
| `tuples_support` | tuples | 206 B | 247 B | -41 (-16.6%) | 76 | 91 | -15 (-16.5%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | 20 | 20 | 0 (0.0%) | OK |
| `tuples_nested` | tuples | 1604 B | 1391 B | +213 (+15.3%) | 858 | 766 | +92 (+12.0%) | OK |
| `tuples_storage` | tuples | 331 B | 420 B | -89 (-21.2%) | 184 | 237 | -53 (-22.4%) | OK |
| `tuples_named` | tuples | 328 B | 333 B | -5 (-1.5%) | 200 | 181 | +19 (+10.5%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `arrays_immutable` | arrays | 4563 B | 4235 B | +328 (+7.7%) | 2729 | 2598 | +131 (+5.0%) | OK |
| `arrays_immutable_init` | arrays | 60 B | 244 B | -184 (-75.4%) | 19 | 157 | -138 (-87.9%) | OK |
| `arrays_static_size` | arrays | 1664 B | 1206 B | +458 (+38.0%) | 1042 | 794 | +248 (+31.2%) | OK |
| `arrays_uint64` | arrays | 1037 B | 1619 B | -582 (-35.9%) | 637 | 1070 | -433 (-40.5%) | OK |
| `arrays_unused_opt_allowed` | arrays | 201 B | 230 B | -29 (-12.6%) | 111 | 129 | -18 (-14.0%) | OK |
| `mutable_native_case1` | arrays | 835 B | 814 B | +21 (+2.6%) | 520 | 514 | +6 (+1.2%) | OK |
| `mutable_native_case2` | arrays | 835 B | 742 B | +93 (+12.5%) | 520 | 465 | +55 (+11.8%) | OK |
| `mutable_native_case3` | arrays | 792 B | 657 B | +135 (+20.5%) | 491 | 420 | +71 (+16.9%) | OK |
| `mutable_native_contract` | arrays | 1404 B | 1011 B | +393 (+38.9%) | 804 | 602 | +202 (+33.6%) | OK |
| `mutable_native_fixed_dyn` | arrays | 403 B | 308 B | +95 (+30.8%) | 250 | 192 | +58 (+30.2%) | OK |
| `awst_native_array` | awst | 90 B | 93 B | -3 (-3.2%) | 23 | 25 | -2 (-8.0%) | OK |
| `awst_serialized_references` | awst | 129 B | 107 B | +22 (+20.6%) | 80 | 65 | +15 (+23.1%) | OK |
| `onchain_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_tuple_slice_end` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_return_param_rebind` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_slot_allocation_inlining` | regression | 84 B | 146 B | -62 (-42.5%) | 46 | 67 | -21 (-31.3%) | OK |
