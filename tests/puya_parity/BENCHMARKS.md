# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 340
- **Contracts with Puya `out_O2` baseline:** 296
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 340/340 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 84447 B | 101655 B | -17208 (-16.9%) |
| Total Approval TEAL Ops | 44394 | 49338 | -4944 (-10.0%) |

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
| `basics_less_simple` | basics | 72 B | 72 B | 0 (0.0%) | 38 | 41 | -3 (-7.3%) | OK |
| `basics_koopman` | basics | 5 B | 5 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_mylib` | basics | 279 B | — | — | 141 | — | — | OK |
| `basics_constants_address` | basics | 53 B | 43 B | +10 (+23.3%) | 14 | 7 | +7 (+100.0%) | OK |
| `basics_constants_bytes` | basics | 72 B | 72 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `basics_constants_non_utf8` | basics | 8 B | — | — | 4 | — | — | OK |
| `basics_module_consts` | basics | 46 B | 46 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `basics_literals` | basics | 4 B | 80 B | -76 (-95.0%) | 2 | 45 | -43 (-95.6%) | OK |
| `basics_log` | basics | 107 B | 115 B | -8 (-7.0%) | 72 | 62 | +10 (+16.1%) | OK |
| `basics_unassigned_expression` | basics | 53 B | 53 B | 0 (0.0%) | 19 | 19 | 0 (0.0%) | OK |
| `basics_size_of` | basics | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `primitives_unary` | primitives | 4 B | 53 B | -49 (-92.5%) | 2 | 21 | -19 (-90.5%) | OK |
| `primitives_boolean_binary_ops` | primitives | 108 B | 238 B | -130 (-54.6%) | 52 | 127 | -75 (-59.1%) | OK |
| `primitives_numeric_upcasts` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_backed_ops` | primitives | 40 B | 106 B | -66 (-62.3%) | 16 | 55 | -39 (-70.9%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 133 B | 801 B | -668 (-83.4%) | 58 | 353 | -295 (-83.6%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 125 B | 264 B | -139 (-52.7%) | 65 | 141 | -76 (-53.9%) | OK |
| `primitives_string_ops` | primitives | 4 B | 141 B | -137 (-97.2%) | 2 | 49 | -47 (-95.9%) | OK |
| `primitives_stubs_biguint` | primitives | 18 B | 18 B | 0 (0.0%) | 9 | 8 | +1 (+12.5%) | OK |
| `primitives_stubs_bytes` | primitives | 49 B | 49 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `primitives_stubs_string` | primitives | 18 B | 154 B | -136 (-88.3%) | 8 | 48 | -40 (-83.3%) | OK |
| `primitives_stubs_uint64` | primitives | 12 B | 15 B | -3 (-20.0%) | 7 | 10 | -3 (-30.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 55 B | 60 B | -5 (-8.3%) | 22 | 25 | -3 (-12.0%) | OK |
| `primitives_augmented_assignment` | primitives | 210 B | 214 B | -4 (-1.9%) | 107 | 125 | -18 (-14.4%) | OK |
| `primitives_chained_assignment` | primitives | 54 B | 52 B | +2 (+3.8%) | 15 | 13 | +2 (+15.4%) | OK |
| `cf_conditional_execution` | control_flow | 110 B | 224 B | -114 (-50.9%) | 62 | 152 | -90 (-59.2%) | OK |
| `cf_conditional_expressions` | control_flow | 52 B | 53 B | -1 (-1.9%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_match_contract` | control_flow | 346 B | 418 B | -72 (-17.2%) | 94 | 81 | +13 (+16.0%) | OK |
| `cf_match_counter` | control_flow | 35 B | 39 B | -4 (-10.3%) | 17 | 20 | -3 (-15.0%) | OK |
| `cf_nested_loops` | control_flow | 192 B | 184 B | +8 (+4.3%) | 112 | 116 | -4 (-3.4%) | OK |
| `cf_loop_else` | control_flow | 144 B | 148 B | -4 (-2.7%) | 48 | 51 | -3 (-5.9%) | OK |
| `cf_iteration_indexable` | control_flow | 421 B | 587 B | -166 (-28.3%) | 148 | 251 | -103 (-41.0%) | OK |
| `cf_iteration_tuple` | control_flow | 343 B | 407 B | -64 (-15.7%) | 86 | 110 | -24 (-21.8%) | OK |
| `cf_iteration_urange` | control_flow | 575 B | 721 B | -146 (-20.2%) | 261 | 338 | -77 (-22.8%) | OK |
| `cf_enumeration` | control_flow | 166 B | 353 B | -187 (-53.0%) | 92 | 179 | -87 (-48.6%) | OK |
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
| `reg_bytes_slice_negative_start` | regression | 39 B | 36 B | +3 (+8.3%) | 24 | 24 | 0 (0.0%) | OK |
| `reg_conditional_expression_order` | regression | 20 B | 17 B | +3 (+17.6%) | 11 | 10 | +1 (+10.0%) | OK |
| `reg_never_returns_inlining` | regression | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `reg_never_returns_fstack` | regression | 109 B | 112 B | -3 (-2.7%) | 54 | 52 | +2 (+3.8%) | OK |
| `reg_numeric_encode_round_trips` | regression | 379 B | 317 B | +62 (+19.6%) | 207 | 186 | +21 (+11.3%) | OK |
| `reg_uint64_overflow_fold` | regression | 2 B | 19 B | -17 (-89.5%) | 1 | 5 | -4 (-80.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 26 B | 23 B | +3 (+13.0%) | 11 | 9 | +2 (+22.2%) | OK |
| `reg_biguint_const_divzero` | regression | 15 B | 15 B | 0 (0.0%) | 10 | 7 | +3 (+42.9%) | OK |
| `reg_biguint_opt` | regression | 105 B | 101 B | +4 (+4.0%) | 52 | 48 | +4 (+8.3%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 46 B | 128 B | -82 (-64.1%) | 32 | 22 | +10 (+45.5%) | OK |
| `reg_large_biguint` | regression | 18 B | 77 B | -59 (-76.6%) | 13 | 6 | +7 (+116.7%) | OK |
| `reg_concat_fold_overflow` | regression | 45 B | 5026 B | -4981 (-99.1%) | 29 | 17 | +12 (+70.6%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 17 B | 18 B | -1 (-5.6%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_div_identity_fold_uint64` | regression | 33 B | 30 B | +3 (+10.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `reg_div_identity_fold_biguint` | regression | 33 B | 33 B | 0 (0.0%) | 20 | 17 | +3 (+17.6%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 32 B | 33 B | -1 (-3.0%) | 18 | 18 | 0 (0.0%) | OK |
| `examples_tictactoe` | examples | 646 B | 557 B | +89 (+16.0%) | 352 | 319 | +33 (+10.3%) | OK |
| `tuples_support` | tuples | 206 B | 247 B | -41 (-16.6%) | 76 | 91 | -15 (-16.5%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | 20 | 20 | 0 (0.0%) | OK |
| `tuples_nested` | tuples | 1656 B | 1391 B | +265 (+19.1%) | 926 | 766 | +160 (+20.9%) | OK |
| `tuples_storage` | tuples | 359 B | 420 B | -61 (-14.5%) | 206 | 237 | -31 (-13.1%) | OK |
| `tuples_named` | tuples | 313 B | 333 B | -20 (-6.0%) | 189 | 181 | +8 (+4.4%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `arrays_immutable` | arrays | 4549 B | 4235 B | +314 (+7.4%) | 2684 | 2598 | +86 (+3.3%) | OK |
| `arrays_immutable_init` | arrays | 60 B | 244 B | -184 (-75.4%) | 19 | 157 | -138 (-87.9%) | OK |
| `arrays_static_size` | arrays | 1608 B | 1206 B | +402 (+33.3%) | 1013 | 794 | +219 (+27.6%) | OK |
| `arrays_uint64` | arrays | 1345 B | 1619 B | -274 (-16.9%) | 816 | 1070 | -254 (-23.7%) | OK |
| `arrays_unused_opt_allowed` | arrays | 175 B | 230 B | -55 (-23.9%) | 101 | 129 | -28 (-21.7%) | OK |
| `mutable_native_case1` | arrays | 809 B | 814 B | -5 (-0.6%) | 501 | 514 | -13 (-2.5%) | OK |
| `mutable_native_case2` | arrays | 809 B | 742 B | +67 (+9.0%) | 501 | 465 | +36 (+7.7%) | OK |
| `mutable_native_case3` | arrays | 768 B | 657 B | +111 (+16.9%) | 488 | 420 | +68 (+16.2%) | OK |
| `mutable_native_contract` | arrays | 1300 B | 1011 B | +289 (+28.6%) | 768 | 602 | +166 (+27.6%) | OK |
| `mutable_native_fixed_dyn` | arrays | 375 B | 308 B | +67 (+21.8%) | 231 | 192 | +39 (+20.3%) | OK |
| `awst_native_array` | awst | 90 B | 93 B | -3 (-3.2%) | 23 | 25 | -2 (-8.0%) | OK |
| `awst_serialized_references` | awst | 133 B | 107 B | +26 (+24.3%) | 84 | 65 | +19 (+29.2%) | OK |
| `onchain_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_tuple_slice_end` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_return_param_rebind` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_slot_allocation_inlining` | regression | 91 B | 146 B | -55 (-37.7%) | 52 | 67 | -15 (-22.4%) | OK |
| `examples_arc_28` | examples | 147 B | 146 B | +1 (+0.7%) | 83 | 82 | +1 (+1.2%) | OK |
| `devportal_abimethod_options` | devportal | 433 B | — | — | 217 | — | — | OK |
| `devportal_arc4_types` | devportal | 1589 B | — | — | 966 | — | — | OK |
| `devportal_contract_options_name` | devportal | 49 B | — | — | 21 | — | — | OK |
| `devportal_contract_options_state` | devportal | 87 B | — | — | 42 | — | — | OK |
| `devportal_contract_options_scratch` | devportal | 81 B | — | — | 44 | — | — | OK |
| `devportal_contract_options_avm12` | devportal | 47 B | — | — | 25 | — | — | OK |
| `devportal_events` | devportal | 210 B | — | — | 110 | — | — | OK |
| `abi_routing_contract` | arc4 | 1485 B | 1838 B | -353 (-19.2%) | 912 | 1153 | -241 (-20.9%) | OK |
| `abi_routing_custom_approval` | arc4 | 137 B | 223 B | -86 (-38.6%) | 59 | 55 | +4 (+7.3%) | OK |
| `abi_routing_custom_approval2` | arc4 | 10 B | 11 B | -1 (-9.1%) | 7 | 6 | +1 (+16.7%) | OK |
| `abi_routing_custom_approval3` | arc4 | 2 B | 2 B | 0 (0.0%) | 1 | 1 | 0 (0.0%) | OK |
| `abi_routing_minimal` | arc4 | 32 B | 29 B | +3 (+10.3%) | 15 | 14 | +1 (+7.1%) | OK |
| `arc4_contract` | arc4 | 58 B | 60 B | -2 (-3.3%) | 33 | 32 | +1 (+3.1%) | OK |
| `arc4_signature_one` | arc4 | 68 B | 71 B | -3 (-4.2%) | 27 | 23 | +4 (+17.4%) | OK |
| `arc4_signature_two` | arc4 | 302 B | 272 B | +30 (+11.0%) | 174 | 147 | +27 (+18.4%) | OK |
| `arc4_types_address` | arc4 | 21 B | 14 B | +7 (+50.0%) | 14 | 9 | +5 (+55.6%) | OK |
| `arc4_types_array` | arc4 | 367 B | 465 B | -98 (-21.1%) | 206 | 237 | -31 (-13.1%) | OK |
| `arc4_types_bool` | arc4 | 104 B | 130 B | -26 (-20.0%) | 62 | 80 | -18 (-22.5%) | OK |
| `arc4_types_bool_eval` | arc4 | 16 B | 10 B | +6 (+60.0%) | 10 | 6 | +4 (+66.7%) | OK |
| `arc4_types_dynamic_bytes` | arc4 | 108 B | 145 B | -37 (-25.5%) | 66 | 76 | -10 (-13.2%) | OK |
| `arc4_types_dynamic_string_array` | arc4 | 70 B | 70 B | 0 (0.0%) | 21 | 21 | 0 (0.0%) | OK |
| `arc4_types_mutable_params` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_types_mutable_params2` | arc4 | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `arc4_types_mutation` | arc4 | 649 B | 1055 B | -406 (-38.5%) | 384 | 462 | -78 (-16.9%) | OK |
| `arc4_types_numeric` | arc4 | 96 B | 257 B | -161 (-62.6%) | 67 | 32 | +35 (+109.4%) | OK |
| `arc4_types_reference_types` | arc4 | 21 B | 29 B | -8 (-27.6%) | 14 | 16 | -2 (-12.5%) | OK |
| `arc4_types_string` | arc4 | 29 B | 31 B | -2 (-6.5%) | 12 | 11 | +1 (+9.1%) | OK |
| `arc4_types_structs` | arc4 | 27 B | 43 B | -16 (-37.2%) | 6 | 14 | -8 (-57.1%) | OK |
| `arc4_types_structs2` | arc4 | 8 B | 8 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `arc4_types_tuples` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_types_uint_overflow` | arc4 | 170 B | 174 B | -4 (-2.3%) | 92 | 88 | +4 (+4.5%) | OK |
| `arc4_dynamic_arrays` | arc4 | 872 B | 1064 B | -192 (-18.0%) | 322 | 443 | -121 (-27.3%) | OK |
| `arc4_encode_decode` | arc4 | 9 B | 4 B | +5 (+125.0%) | 6 | 2 | +4 (+200.0%) | OK |
| `arc4_conversions` | arc4 | 497 B | 2382 B | -1885 (-79.1%) | 282 | 894 | -612 (-68.5%) | OK |
| `arc4_conversions_check` | arc4 | 449 B | 625 B | -176 (-28.2%) | 272 | 386 | -114 (-29.5%) | OK |
| `arc4_conversions_reference` | arc4 | 293 B | 294 B | -1 (-0.3%) | 140 | 134 | +6 (+4.5%) | OK |
| `arc4_numeric_comparisons` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_validation` | arc4 | 884 B | 1220 B | -336 (-27.5%) | 439 | 700 | -261 (-37.3%) | OK |
| `arc_56` | arc4 | 895 B | 869 B | +26 (+3.0%) | 500 | 492 | +8 (+1.6%) | OK |
| `avm_types_in_abi` | arc4 | 317 B | 336 B | -19 (-5.7%) | 203 | 209 | -6 (-2.9%) | OK |
| `awst_emit` | awst | 413 B | 361 B | +52 (+14.4%) | 228 | 199 | +29 (+14.6%) | OK |
| `onchain_arc4_copy_in_state` | onchain_inline | 49 B | — | — | 25 | — | — | OK |
| `onchain_arc4_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_router_override_non_noop_oca` | regression | 87 B | 121 B | -34 (-28.1%) | 40 | 50 | -10 (-20.0%) | OK |
| `reg_jira_142` | regression | 46 B | 43 B | +3 (+7.0%) | 21 | 22 | -1 (-4.5%) | OK |
| `examples_global_state` | examples | 405 B | 365 B | +40 (+11.0%) | 158 | 124 | +34 (+27.4%) | OK |
| `examples_local_state` | examples | 250 B | 240 B | +10 (+4.2%) | 102 | 82 | +20 (+24.4%) | OK |
| `examples_local_state_with_offsets` | examples | 210 B | 250 B | -40 (-16.0%) | 69 | 89 | -20 (-22.5%) | OK |
| `examples_struct_in_box` | examples | 224 B | 152 B | +72 (+47.4%) | 135 | 91 | +44 (+48.4%) | OK |
| `examples_box_storage` | examples | 3579 B | 3292 B | +287 (+8.7%) | 2173 | 2051 | +122 (+5.9%) | OK |
| `devportal_global_state` | devportal | 789 B | — | — | 348 | — | — | OK |
| `devportal_global_state_map` | devportal | 350 B | — | — | 216 | — | — | OK |
| `devportal_local_state` | devportal | 1011 B | — | — | 622 | — | — | OK |
| `devportal_local_state_map` | devportal | 462 B | — | — | 289 | — | — | OK |
| `devportal_box_storage` | devportal | 1603 B | — | — | 879 | — | — | OK |
| `storage_global_map_account_struct` | storage | 363 B | 296 B | +67 (+22.6%) | 201 | 159 | +42 (+26.4%) | OK |
| `storage_global_map_bytes` | storage | 337 B | 393 B | -56 (-14.2%) | 172 | 231 | -59 (-25.5%) | OK |
| `storage_global_map_uint64` | storage | 295 B | 287 B | +8 (+2.8%) | 180 | 172 | +8 (+4.7%) | OK |
| `storage_local_map_account_struct` | storage | 445 B | 364 B | +81 (+22.3%) | 258 | 204 | +54 (+26.5%) | OK |
| `storage_local_map_bytes` | storage | 438 B | 462 B | -24 (-5.2%) | 242 | 276 | -34 (-12.3%) | OK |
| `storage_local_map_uint64` | storage | 411 B | 356 B | +55 (+15.4%) | 261 | 217 | +44 (+20.3%) | OK |
| `storage_state_totals` | storage | 16 B | 13 B | +3 (+23.1%) | 11 | 9 | +2 (+22.2%) | OK |
| `storage_state_proxies` | storage | 266 B | 240 B | +26 (+10.8%) | 123 | 108 | +15 (+13.9%) | OK |
| `storage_state_mutations` | storage | 718 B | 650 B | +68 (+10.5%) | 435 | 398 | +37 (+9.3%) | OK |
| `large_box_array_uint64` | large_box | 381 B | 372 B | +9 (+2.4%) | 250 | 234 | +16 (+6.8%) | OK |
| `large_box_dynamic_offset_first` | large_box | 644 B | 630 B | +14 (+2.2%) | 431 | 383 | +48 (+12.5%) | OK |
| `large_box_dynamic_offset_middle` | large_box | 690 B | 661 B | +29 (+4.4%) | 467 | 419 | +48 (+11.5%) | OK |
| `large_box_dynamic_offset_last` | large_box | 628 B | 618 B | +10 (+1.6%) | 426 | 384 | +42 (+10.9%) | OK |
| `large_box_nested` | large_box | 531 B | 533 B | -2 (-0.4%) | 357 | 330 | +27 (+8.2%) | OK |
| `large_box_nested_item` | large_box | 1910 B | 1393 B | +517 (+37.1%) | 1174 | 852 | +322 (+37.8%) | OK |
| `large_box_struct_array_bool` | large_box | 942 B | 890 B | +52 (+5.8%) | 616 | 573 | +43 (+7.5%) | OK |
| `large_box_struct_array_uint64` | large_box | 540 B | 535 B | +5 (+0.9%) | 360 | 334 | +26 (+7.8%) | OK |
| `large_box_struct_multiple_array_uint64` | large_box | 1149 B | 1156 B | -7 (-0.6%) | 759 | 764 | -5 (-0.7%) | OK |
| `reg_box_bool_array_append_read` | regression | 614 B | 776 B | -162 (-20.9%) | 394 | 527 | -133 (-25.2%) | OK |
| `reg_box_read_box_len_existence_check` | regression | 50 B | 52 B | -2 (-3.8%) | 27 | 25 | +2 (+8.0%) | OK |
| `reg_box_read_cache` | regression | 99 B | 97 B | +2 (+2.1%) | 60 | 57 | +3 (+5.3%) | OK |
| `reg_box_read_forwarding` | regression | 1186 B | 923 B | +263 (+28.5%) | 678 | 538 | +140 (+26.0%) | OK |
| `reg_itxn_box_optimization_barrier` | regression | 31 B | 33 B | -2 (-6.1%) | 22 | 21 | +1 (+4.8%) | OK |
| `devportal_crypto_ops` | devportal | 449 B | — | — | 216 | — | — | OK |
| `devportal_op_budget` | devportal | 378 B | — | — | 200 | — | — | OK |
| `devportal_logged_errors` | devportal | 339 B | — | — | 113 | — | — | OK |
| `devportal_reject_version` | devportal | 211 B | — | — | 121 | — | — | OK |
| `devportal_reference_account` | devportal | 80 B | — | — | 41 | — | — | OK |
| `devportal_reference_account_app` | devportal | 107 B | — | — | 53 | — | — | OK |
| `devportal_reference_account_asset` | devportal | 116 B | — | — | 65 | — | — | OK |
| `devportal_reference_app` | devportal | 144 B | — | — | 81 | — | — | OK |
| `devportal_reference_asset` | devportal | 84 B | — | — | 44 | — | — | OK |
| `devportal_reference_box` | devportal | 199 B | — | — | 109 | — | — | OK |
| `intrinsics_application` | intrinsics | 146 B | 139 B | +7 (+5.0%) | 81 | 74 | +7 (+9.5%) | OK |
| `intrinsics_asset` | intrinsics | 226 B | 220 B | +6 (+2.7%) | 134 | 128 | +6 (+4.7%) | OK |
| `intrinsics_transaction` | intrinsics | 658 B | 667 B | -9 (-1.3%) | 426 | 397 | +29 (+7.3%) | OK |
| `intrinsics_immediate_variants` | intrinsics | 152 B | 152 B | 0 (0.0%) | 81 | 82 | -1 (-1.2%) | OK |
| `intrinsics_optimizations` | intrinsics | 326 B | 358 B | -32 (-8.9%) | 88 | 109 | -21 (-19.3%) | OK |
| `intrinsics_overloaded` | intrinsics | 44 B | 17 B | +27 (+158.8%) | 29 | 7 | +22 (+314.3%) | OK |
| `intrinsics_edverify` | intrinsics | 22 B | 22 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `intrinsics_logged_errors` | intrinsics | 292 B | 301 B | -9 (-3.0%) | 86 | 96 | -10 (-10.4%) | OK |
| `intrinsics_scratch_slots` | intrinsics | 77 B | 77 B | 0 (0.0%) | 40 | 40 | 0 (0.0%) | OK |
| `intrinsics_scratch_slots_2` | intrinsics | 77 B | 77 B | 0 (0.0%) | 40 | 40 | 0 (0.0%) | OK |
| `intrinsics_scratch_slots_3` | intrinsics | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `intrinsics_avm_11` | intrinsics | 129 B | 109 B | +20 (+18.3%) | 86 | 68 | +18 (+26.5%) | OK |
| `intrinsics_avm_12` | intrinsics | 253 B | 250 B | +3 (+1.2%) | 84 | 83 | +1 (+1.2%) | OK |
| `intrinsics_avm_12_v0` | intrinsics | 43 B | 46 B | -3 (-6.5%) | 24 | 24 | 0 (0.0%) | OK |
| `intrinsics_avm_12_v1` | intrinsics | 43 B | 46 B | -3 (-6.5%) | 24 | 24 | 0 (0.0%) | OK |
| `intrinsics_avm_13` | intrinsics | 230 B | 229 B | +1 (+0.4%) | 133 | 134 | -1 (-0.7%) | OK |
| `reg_op_variant_replace` | regression | 4 B | 539 B | -535 (-99.3%) | 2 | 9 | -7 (-77.8%) | OK |
| `reg_op_variant_extract` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_op_variant_substring` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_op_variant_gaid` | regression | 6 B | 6 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gload_t` | regression | 7 B | 7 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gload_i` | regression | 8 B | 8 B | 0 (0.0%) | 4 | 3 | +1 (+33.3%) | OK |
| `reg_op_variant_txn_array` | regression | 13 B | 13 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn` | regression | 7 B | 7 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_group` | regression | 14 B | 14 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_index` | regression | 14 B | 14 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_scratch_store_order` | regression | 20 B | 20 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `reg_branch_to_proto` | regression | 163 B | 164 B | -1 (-0.6%) | 86 | 91 | -5 (-5.5%) | OK |
| `devportal_group_transactions` | devportal_f | 383 B | — | — | 233 | — | — | OK |
| `devportal_inner_transactions` | devportal_f | 791 B | — | — | 395 | — | — | OK |
| `devportal_arc4_client` | devportal_f | 227 B | — | — | 133 | — | — | OK |
| `devportal_lsig_with_args_escrow` | devportal_f | 44 B | — | — | 30 | — | — | OK |
| `devportal_lsig_with_args_voucher` | devportal_f | 77 B | — | — | 51 | — | — | OK |
| `devportal_lsig_with_args_mixed` | devportal_f | 83 B | — | — | 61 | — | — | OK |
| `devportal_lsig_with_args_unsafe` | devportal_f | 54 B | — | — | 31 | — | — | OK |
| `devportal_self_payment` | devportal_f | 97 B | — | — | 44 | — | — | OK |
| `devportal_subsidize_app_call` | devportal_f | 84 B | — | — | 57 | — | — | OK |
| `lsig_always_allow` | logicsig | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `lsig_dont_use_this` | logicsig | 70 B | 70 B | 0 (0.0%) | 27 | 27 | 0 (0.0%) | OK |
| `lsig_check_compiled_sig` | logicsig | 73 B | 76 B | -3 (-3.9%) | 23 | 23 | 0 (0.0%) | OK |
| `lsig_args_simple` | logicsig | 148 B | 149 B | -1 (-0.7%) | 108 | 102 | +6 (+5.9%) | OK |
| `lsig_args_complex` | logicsig | 1092 B | 858 B | +234 (+27.3%) | 744 | 616 | +128 (+20.8%) | OK |
| `lsig_args_complex_no_val` | logicsig | 941 B | 645 B | +296 (+45.9%) | 632 | 438 | +194 (+44.3%) | OK |
| `lsig_pre_approved_sale` | logicsig | 84 B | 113 B | -29 (-25.7%) | 54 | 56 | -2 (-3.6%) | OK |
| `deploy_template_variables` | deploy | 211 B | 162 B | +49 (+30.2%) | 123 | 75 | +48 (+64.0%) | OK |
| `deploy_debug` | deploy | 396 B | 344 B | +52 (+15.1%) | 227 | 202 | +25 (+12.4%) | OK |
| `autosalt_default_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_unsalted_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_salted_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_default_contract_v12` | autosalt | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_unsalted_contract_v12` | autosalt | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_salted_contract_v12` | autosalt | 35 B | 38 B | -3 (-7.9%) | 19 | 17 | +2 (+11.8%) | OK |
| `autosalt_default_sig` | autosalt | 7 B | 7 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `autosalt_no_salt_sig` | autosalt | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `autosalt_force_salt_sig` | autosalt | 7 B | 7 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `autosalt_default_sig_v12` | autosalt | 7 B | 7 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `autosalt_no_salt_sig_v12` | autosalt | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `autosalt_force_salt_sig_v12` | autosalt | 7 B | 7 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `group_side_effects_app_call` | txns_f | 53 B | 55 B | -2 (-3.6%) | 29 | 28 | +1 (+3.6%) | OK |
| `group_side_effects_expecting` | txns_f | 172 B | 176 B | -4 (-2.3%) | 107 | 107 | 0 (0.0%) | OK |
| `itxn_array_access` | txns_f | 181 B | 183 B | -2 (-1.1%) | 91 | 86 | +5 (+5.8%) | OK |
| `itxn_asset_transfer` | txns_f | 103 B | 107 B | -4 (-3.7%) | 55 | 55 | 0 (0.0%) | OK |
| `itxn_c2c_greeter` | txns_f | 292 B | 285 B | +7 (+2.5%) | 102 | 97 | +5 (+5.2%) | OK |
| `itxn_contract` | txns_f | 918 B | 1117 B | -199 (-17.8%) | 442 | 583 | -141 (-24.2%) | OK |
| `itxn_field_tuple_assignment` | txns_f | 511 B | 509 B | +2 (+0.4%) | 246 | 245 | +1 (+0.4%) | OK |
| `itxn_loop` | txns_f | 183 B | 175 B | +8 (+4.6%) | 87 | 86 | +1 (+1.2%) | OK |
| `itxn_named_tuple` | txns_f | 83 B | 142 B | -59 (-41.5%) | 38 | 81 | -43 (-53.1%) | OK |
| `itxn_assignment` | txns_f | 286 B | 328 B | -42 (-12.8%) | 152 | 177 | -25 (-14.1%) | OK |
| `dynamic_itxn_group` | txns_f | 649 B | 611 B | +38 (+6.2%) | 401 | 377 | +24 (+6.4%) | OK |
| `dynamic_itxn_verifier` | txns_f | 63 B | 62 B | +1 (+1.6%) | 35 | 33 | +2 (+6.1%) | OK |
| `typed_abi_call_logger` | c2c_f | 1425 B | 1430 B | -5 (-0.3%) | 865 | 878 | -13 (-1.5%) | OK |
| `typed_abi_call_greeter` | c2c_f | 3006 B | 5049 B | -2043 (-40.5%) | 1409 | 2806 | -1397 (-49.8%) | OK |
| `typed_abi_call_txn_contract` | c2c_f | 219 B | 242 B | -23 (-9.5%) | 125 | 152 | -27 (-17.8%) | OK |
| `typed_abi_call_txn_caller` | c2c_f | 350 B | 453 B | -103 (-22.7%) | 168 | 271 | -103 (-38.0%) | OK |
| `typed_itxn_abi_call_greeter` | c2c_f | 1076 B | 5199 B | -4123 (-79.3%) | 445 | 2814 | -2369 (-84.2%) | OK |
| `typed_itxn_abi_call_txn_caller` | c2c_f | 334 B | 419 B | -85 (-20.3%) | 161 | 249 | -88 (-35.3%) | OK |
| `mutable_call_me` | c2c_f | 718 B | 414 B | +304 (+73.4%) | 406 | 204 | +202 (+99.0%) | OK |
| `mutable_abi_call` | c2c_f | 1399 B | 1995 B | -596 (-29.9%) | 771 | 966 | -195 (-20.2%) | OK |
| `compile_always_approve_sig` | compile_f | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `compile_hello_base` | compile_f | 140 B | 132 B | +8 (+6.1%) | 73 | 62 | +11 (+17.7%) | OK |
| `compile_large_program` | compile_f | 68 B | 70 B | -2 (-2.9%) | 31 | 27 | +4 (+14.8%) | OK |
| `compile_hello` | compile_f | 167 B | 163 B | +4 (+2.5%) | 85 | 82 | +3 (+3.7%) | OK |
| `compile_hello_tmpl` | compile_f | 162 B | 146 B | +16 (+11.0%) | 83 | 69 | +14 (+20.3%) | OK |
| `compile_hello_prfx` | compile_f | 162 B | 146 B | +16 (+11.0%) | 83 | 69 | +14 (+20.3%) | OK |
| `compile_hello_other_constants` | compile_f | 239 B | 212 B | +27 (+12.7%) | 129 | 96 | +33 (+34.4%) | OK |
| `compile_factory` | compile_f | 1027 B | 2511 B | -1484 (-59.1%) | 446 | 827 | -381 (-46.1%) | OK |
| `awst_itxn_compose_hello` | txns_f | 272 B | 260 B | +12 (+4.6%) | 153 | 144 | +9 (+6.2%) | OK |
| `awst_itxn_compose_algo` | txns_f | 350 B | 635 B | -285 (-44.9%) | 199 | 210 | -11 (-5.2%) | OK |
| `reg_itxn_aliasing_fields` | regression | 92 B | 88 B | +4 (+4.5%) | 52 | 48 | +4 (+8.3%) | OK |
| `comp_inheritance_ggp` | composition | 40 B | 40 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `comp_inheritance_gp` | composition | 40 B | 40 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `comp_inheritance_parent` | composition | 71 B | 71 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `comp_inheritance_child` | composition | 70 B | 70 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `comp_diamond_gp` | composition | 72 B | 75 B | -3 (-4.0%) | 24 | 23 | +1 (+4.3%) | OK |
| `comp_diamond_base1` | composition | 104 B | 107 B | -3 (-2.8%) | 28 | 27 | +1 (+3.7%) | OK |
| `comp_diamond_base2` | composition | 104 B | 107 B | -3 (-2.8%) | 28 | 27 | +1 (+3.7%) | OK |
| `comp_diamond_derived` | composition | 172 B | 175 B | -3 (-1.7%) | 36 | 35 | +1 (+2.9%) | OK |
| `comp_circular_a` | composition | 215 B | 201 B | +14 (+7.0%) | 110 | 97 | +13 (+13.4%) | OK |
| `comp_circular_b` | composition | 215 B | 201 B | +14 (+7.0%) | 110 | 97 | +13 (+13.4%) | OK |
| `comp_circular_factory` | composition | 81 B | 510 B | -429 (-84.1%) | 36 | 53 | -17 (-32.1%) | OK |
| `comp_simplish` | composition | 612 B | 617 B | -5 (-0.8%) | 184 | 186 | -2 (-1.1%) | OK |
| `comp_everything` | composition | 334 B | 343 B | -9 (-2.6%) | 156 | 160 | -4 (-2.5%) | OK |
| `reg_wrong_import_location` | regression | 47 B | 53 B | -6 (-11.3%) | 25 | 21 | +4 (+19.0%) | OK |
| `examples_auction` | examples_g | 438 B | 420 B | +18 (+4.3%) | 247 | 232 | +15 (+6.5%) | OK |
| `examples_voting` | examples_g | 1522 B | 1397 B | +125 (+8.9%) | 704 | 644 | +60 (+9.3%) | OK |
| `examples_amm` | examples_g | 1089 B | 974 B | +115 (+11.8%) | 714 | 602 | +112 (+18.6%) | OK |
| `marketplace_imm_struct` | examples_g | 1203 B | 1196 B | +7 (+0.6%) | 720 | 772 | -52 (-6.7%) | OK |
| `marketplace_mut_struct` | examples_g | 1191 B | 1196 B | -5 (-0.4%) | 715 | 772 | -57 (-7.4%) | OK |
| `marketplace_tups` | examples_g | 1211 B | 1222 B | -11 (-0.9%) | 727 | 785 | -58 (-7.4%) | OK |
| `stress_ssa` | stress_g | 109 B | 142 B | -33 (-23.2%) | 66 | 84 | -18 (-21.4%) | OK |
| `stress_ssa2` | stress_g | 38 B | 34 B | +4 (+11.8%) | 21 | 19 | +2 (+10.5%) | OK |
| `stress_unssa` | stress_g | 202 B | 238 B | -36 (-15.1%) | 134 | 142 | -8 (-5.6%) | OK |
| `stress_unssa_no_inlining` | stress_g | 319 B | 319 B | 0 (0.0%) | 190 | 182 | +8 (+4.4%) | OK |
| `stress_undefined_phi_args` | stress_g | 48 B | 88 B | -40 (-45.5%) | 17 | 45 | -28 (-62.2%) | OK |
| `stress_sched_op_prefix` | stress_g | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `stress_sched_const_prefix` | stress_g | 16 B | 15 B | +1 (+6.7%) | 8 | 7 | +1 (+14.3%) | OK |
| `stress_sched_local_var` | stress_g | 16 B | 16 B | 0 (0.0%) | 8 | 8 | 0 (0.0%) | OK |
| `stress_sched_var_right` | stress_g | 17 B | 16 B | +1 (+6.2%) | 9 | 8 | +1 (+12.5%) | OK |
| `stress_sched_frame_mut` | stress_g | 16 B | 15 B | +1 (+6.7%) | 9 | 8 | +1 (+12.5%) | OK |
| `stress_sched_loop_mut` | stress_g | 42 B | 36 B | +6 (+16.7%) | 23 | 21 | +2 (+9.5%) | OK |
| `stress_sched_deep_shuffle` | stress_g | 39 B | 32 B | +7 (+21.9%) | 17 | 13 | +4 (+30.8%) | OK |
| `stress_sched_duped_local` | stress_g | 20 B | 18 B | +2 (+11.1%) | 13 | 11 | +2 (+18.2%) | OK |
| `stress_sched_int_local` | stress_g | 42 B | 44 B | -2 (-4.5%) | 27 | 25 | +2 (+8.0%) | OK |
| `stress_sched_scratch_shuffle` | stress_g | 17 B | 16 B | +1 (+6.2%) | 10 | 9 | +1 (+11.1%) | OK |
| `stress_sched_scratch_barrier` | stress_g | 22 B | 22 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `stress_sched_param_swap` | stress_g | 31 B | 33 B | -2 (-6.1%) | 18 | 18 | 0 (0.0%) | OK |
| `stress_sched_callsub_barrier` | stress_g | 31 B | 31 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `stress_brute_force_rotation` | stress_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `stress_too_many_permutations` | stress_g | 75 B | 65 B | +10 (+15.4%) | 47 | 37 | +10 (+27.0%) | OK |
| `stress_bug_load_store` | stress_g | 53 B | 45 B | +8 (+17.8%) | 26 | 23 | +3 (+13.0%) | OK |
| `stress_dup2_opt_bug` | stress_g | 23 B | 18 B | +5 (+27.8%) | 15 | 12 | +3 (+25.0%) | OK |
| `stress_statically_failing_ops` | stress_g | 4876 B | 4828 B | +48 (+1.0%) | 357 | 324 | +33 (+10.2%) | OK |
| `awst_logical_fold_non_bool` | stress_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `awst_logical_fold_or_identity` | stress_g | 24 B | 23 B | +1 (+4.3%) | 18 | 16 | +2 (+12.5%) | OK |
| `awst_ops_should_be_mutated` | stress_g | 70 B | 73 B | -3 (-4.1%) | 38 | 37 | +1 (+2.7%) | OK |
| `reg_inlined_constant_branch` | reg_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_inlined_constant_branch_loop` | reg_g | 43 B | 43 B | 0 (0.0%) | 23 | 23 | 0 (0.0%) | OK |
| `reg_leftover_branch` | reg_g | 578 B | 391 B | +187 (+47.8%) | 328 | 226 | +102 (+45.1%) | OK |
| `reg_teal_switch_inlining` | reg_g | 16 B | 13 B | +3 (+23.1%) | 7 | 5 | +2 (+40.0%) | OK |
| `reg_unobserved_write_stale_read` | reg_g | 29 B | 26 B | +3 (+11.5%) | 12 | 11 | +1 (+9.1%) | OK |
| `reg_issue_118` | reg_g | 86 B | 99 B | -13 (-13.1%) | 50 | 54 | -4 (-7.4%) | OK |
| `reg_issue_194` | reg_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_issue_434` | reg_g | 76 B | 76 B | 0 (0.0%) | 44 | 43 | +1 (+2.3%) | OK |
| `reg_issue_491_parent` | reg_g | 40 B | 37 B | +3 (+8.1%) | 15 | 14 | +1 (+7.1%) | OK |
| `reg_issue_491_orphan` | reg_g | 13 B | 13 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_issue_491_child` | reg_g | 40 B | 37 B | +3 (+8.1%) | 15 | 14 | +1 (+7.1%) | OK |
| `reg_jira_241` | reg_g | 54 B | 54 B | 0 (0.0%) | 24 | 24 | 0 (0.0%) | OK |
| `reg_jira_ak_752` | reg_g | 139 B | 102 B | +37 (+36.3%) | 79 | 57 | +22 (+38.6%) | OK |
