# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 220
- **Contracts with Puya `out_O2` baseline:** 185
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 220/220 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 50559 B | 59579 B | -9020 (-15.1%) |
| Total Approval TEAL Ops | 28657 | 29627 | -970 (-3.3%) |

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
| `cf_conditional_execution` | control_flow | 114 B | 224 B | -110 (-49.1%) | 66 | 152 | -86 (-56.6%) | OK |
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
| `reg_bytes_slice_negative_start` | regression | 84 B | 36 B | +48 (+133.3%) | 48 | 24 | +24 (+100.0%) | OK |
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
| `examples_tictactoe` | examples | 654 B | 557 B | +97 (+17.4%) | 360 | 319 | +41 (+12.9%) | OK |
| `tuples_support` | tuples | 206 B | 247 B | -41 (-16.6%) | 76 | 91 | -15 (-16.5%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | 20 | 20 | 0 (0.0%) | OK |
| `tuples_nested` | tuples | 1669 B | 1391 B | +278 (+20.0%) | 937 | 766 | +171 (+22.3%) | OK |
| `tuples_storage` | tuples | 359 B | 420 B | -61 (-14.5%) | 206 | 237 | -31 (-13.1%) | OK |
| `tuples_named` | tuples | 313 B | 333 B | -20 (-6.0%) | 189 | 181 | +8 (+4.4%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `arrays_immutable` | arrays | 4549 B | 4235 B | +314 (+7.4%) | 2685 | 2598 | +87 (+3.3%) | OK |
| `arrays_immutable_init` | arrays | 60 B | 244 B | -184 (-75.4%) | 19 | 157 | -138 (-87.9%) | OK |
| `arrays_static_size` | arrays | 1608 B | 1206 B | +402 (+33.3%) | 1013 | 794 | +219 (+27.6%) | OK |
| `arrays_uint64` | arrays | 1345 B | 1619 B | -274 (-16.9%) | 816 | 1070 | -254 (-23.7%) | OK |
| `arrays_unused_opt_allowed` | arrays | 175 B | 230 B | -55 (-23.9%) | 101 | 129 | -28 (-21.7%) | OK |
| `mutable_native_case1` | arrays | 809 B | 814 B | -5 (-0.6%) | 501 | 514 | -13 (-2.5%) | OK |
| `mutable_native_case2` | arrays | 809 B | 742 B | +67 (+9.0%) | 501 | 465 | +36 (+7.7%) | OK |
| `mutable_native_case3` | arrays | 768 B | 657 B | +111 (+16.9%) | 488 | 420 | +68 (+16.2%) | OK |
| `mutable_native_contract` | arrays | 1317 B | 1011 B | +306 (+30.3%) | 765 | 602 | +163 (+27.1%) | OK |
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
| `arc4_conversions` | arc4 | 524 B | 2382 B | -1858 (-78.0%) | 299 | 894 | -595 (-66.6%) | OK |
| `arc4_conversions_check` | arc4 | 449 B | 625 B | -176 (-28.2%) | 272 | 386 | -114 (-29.5%) | OK |
| `arc4_conversions_reference` | arc4 | 293 B | 294 B | -1 (-0.3%) | 140 | 134 | +6 (+4.5%) | OK |
| `arc4_numeric_comparisons` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_validation` | arc4 | 900 B | 1220 B | -320 (-26.2%) | 440 | 700 | -260 (-37.1%) | OK |
| `arc_56` | arc4 | 895 B | 879 B | +16 (+1.8%) | 500 | 492 | +8 (+1.6%) | OK |
| `avm_types_in_abi` | arc4 | 317 B | 336 B | -19 (-5.7%) | 203 | 209 | -6 (-2.9%) | OK |
| `awst_emit` | awst | 413 B | 361 B | +52 (+14.4%) | 228 | 199 | +29 (+14.6%) | OK |
| `onchain_arc4_copy_in_state` | onchain_inline | 49 B | — | — | 25 | — | — | OK |
| `onchain_arc4_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_router_override_non_noop_oca` | regression | 87 B | 121 B | -34 (-28.1%) | 40 | 50 | -10 (-20.0%) | OK |
| `reg_jira_142` | regression | 46 B | 43 B | +3 (+7.0%) | 21 | 22 | -1 (-4.5%) | OK |
| `examples_global_state` | examples | 454 B | 365 B | +89 (+24.4%) | 209 | 124 | +85 (+68.5%) | OK |
| `examples_local_state` | examples | 250 B | 240 B | +10 (+4.2%) | 102 | 82 | +20 (+24.4%) | OK |
| `examples_local_state_with_offsets` | examples | 210 B | 250 B | -40 (-16.0%) | 69 | 89 | -20 (-22.5%) | OK |
| `examples_struct_in_box` | examples | 224 B | 152 B | +72 (+47.4%) | 135 | 91 | +44 (+48.4%) | OK |
| `examples_box_storage` | examples | 3579 B | 3292 B | +287 (+8.7%) | 2173 | 2051 | +122 (+5.9%) | OK |
| `devportal_global_state` | devportal | 823 B | — | — | 387 | — | — | OK |
| `devportal_global_state_map` | devportal | 350 B | — | — | 216 | — | — | OK |
| `devportal_local_state` | devportal | 1011 B | — | — | 622 | — | — | OK |
| `devportal_local_state_map` | devportal | 462 B | — | — | 289 | — | — | OK |
| `devportal_box_storage` | devportal | 1603 B | — | — | 879 | — | — | OK |
| `storage_global_map_account_struct` | storage | 363 B | 296 B | +67 (+22.6%) | 201 | 159 | +42 (+26.4%) | OK |
| `storage_global_map_bytes` | storage | 337 B | 393 B | -56 (-14.2%) | 172 | 231 | -59 (-25.5%) | OK |
| `storage_global_map_uint64` | storage | 301 B | 287 B | +14 (+4.9%) | 185 | 172 | +13 (+7.6%) | OK |
| `storage_local_map_account_struct` | storage | 445 B | 364 B | +81 (+22.3%) | 258 | 204 | +54 (+26.5%) | OK |
| `storage_local_map_bytes` | storage | 438 B | 462 B | -24 (-5.2%) | 242 | 276 | -34 (-12.3%) | OK |
| `storage_local_map_uint64` | storage | 411 B | 356 B | +55 (+15.4%) | 261 | 217 | +44 (+20.3%) | OK |
| `storage_state_totals` | storage | 16 B | 13 B | +3 (+23.1%) | 11 | 9 | +2 (+22.2%) | OK |
| `storage_state_proxies` | storage | 266 B | 240 B | +26 (+10.8%) | 123 | 108 | +15 (+13.9%) | OK |
| `storage_state_mutations` | storage | 716 B | 650 B | +66 (+10.2%) | 445 | 398 | +47 (+11.8%) | OK |
| `large_box_array_uint64` | large_box | 381 B | 372 B | +9 (+2.4%) | 250 | 234 | +16 (+6.8%) | OK |
| `large_box_dynamic_offset_first` | large_box | 641 B | 630 B | +11 (+1.7%) | 424 | 383 | +41 (+10.7%) | OK |
| `large_box_dynamic_offset_middle` | large_box | 690 B | 661 B | +29 (+4.4%) | 467 | 419 | +48 (+11.5%) | OK |
| `large_box_dynamic_offset_last` | large_box | 624 B | 618 B | +6 (+1.0%) | 419 | 384 | +35 (+9.1%) | OK |
| `large_box_nested` | large_box | 531 B | 533 B | -2 (-0.4%) | 357 | 330 | +27 (+8.2%) | OK |
| `large_box_nested_item` | large_box | 1910 B | 1393 B | +517 (+37.1%) | 1174 | 852 | +322 (+37.8%) | OK |
| `large_box_struct_array_bool` | large_box | 942 B | 890 B | +52 (+5.8%) | 616 | 573 | +43 (+7.5%) | OK |
| `large_box_struct_array_uint64` | large_box | 540 B | 535 B | +5 (+0.9%) | 360 | 334 | +26 (+7.8%) | OK |
| `large_box_struct_multiple_array_uint64` | large_box | 1149 B | 1156 B | -7 (-0.6%) | 759 | 764 | -5 (-0.7%) | OK |
| `reg_box_bool_array_append_read` | regression | 614 B | 776 B | -162 (-20.9%) | 394 | 527 | -133 (-25.2%) | OK |
| `reg_box_read_box_len_existence_check` | regression | 50 B | 52 B | -2 (-3.8%) | 27 | 25 | +2 (+8.0%) | OK |
| `reg_box_read_cache` | regression | 99 B | 97 B | +2 (+2.1%) | 60 | 57 | +3 (+5.3%) | OK |
| `reg_box_read_forwarding` | regression | 1207 B | 923 B | +284 (+30.8%) | 667 | 538 | +129 (+24.0%) | OK |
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
