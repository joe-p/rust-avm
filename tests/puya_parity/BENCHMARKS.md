# Puya Parity Benchmarks (`rust-avm` vs. Puya `O2`)

- **Contracts tracked:** 149
- **Contracts with Puya `out_O2` baseline:** 129
- **Size source:** `algod /v2/teal/compile` (https://testnet-api.algonode.cloud)
- **Algod verification:** 149/149 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 36433 B | 40036 B | -3603 (-9.0%) |
| Total Approval TEAL Ops | 17264 | 18506 | -1242 (-6.7%) |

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
| `reg_concat_fold_overflow` | regression | 5043 B | 5026 B | +17 (+0.3%) | 27 | 17 | +10 (+58.8%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 17 B | 18 B | -1 (-5.6%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | 7 | 6 | +1 (+16.7%) | OK |
| `reg_div_identity_fold_uint64` | regression | 33 B | 30 B | +3 (+10.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `reg_div_identity_fold_biguint` | regression | 33 B | 33 B | 0 (0.0%) | 20 | 17 | +3 (+17.6%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 32 B | 33 B | -1 (-3.0%) | 18 | 18 | 0 (0.0%) | OK |
| `examples_tictactoe` | examples | 664 B | 557 B | +107 (+19.2%) | 363 | 319 | +44 (+13.8%) | OK |
| `tuples_support` | tuples | 206 B | 247 B | -41 (-16.6%) | 76 | 91 | -15 (-16.5%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | 20 | 20 | 0 (0.0%) | OK |
| `tuples_nested` | tuples | 1708 B | 1391 B | +317 (+22.8%) | 951 | 766 | +185 (+24.2%) | OK |
| `tuples_storage` | tuples | 360 B | 420 B | -60 (-14.3%) | 208 | 237 | -29 (-12.2%) | OK |
| `tuples_named` | tuples | 321 B | 333 B | -12 (-3.6%) | 195 | 181 | +14 (+7.7%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `arrays_immutable` | arrays | 4849 B | 4235 B | +614 (+14.5%) | 2846 | 2598 | +248 (+9.5%) | OK |
| `arrays_immutable_init` | arrays | 60 B | 244 B | -184 (-75.4%) | 19 | 157 | -138 (-87.9%) | OK |
| `arrays_static_size` | arrays | 1632 B | 1206 B | +426 (+35.3%) | 1030 | 794 | +236 (+29.7%) | OK |
| `arrays_uint64` | arrays | 1350 B | 1619 B | -269 (-16.6%) | 822 | 1070 | -248 (-23.2%) | OK |
| `arrays_unused_opt_allowed` | arrays | 201 B | 230 B | -29 (-12.6%) | 111 | 129 | -18 (-14.0%) | OK |
| `mutable_native_case1` | arrays | 817 B | 814 B | +3 (+0.4%) | 504 | 514 | -10 (-1.9%) | OK |
| `mutable_native_case2` | arrays | 817 B | 742 B | +75 (+10.1%) | 504 | 465 | +39 (+8.4%) | OK |
| `mutable_native_case3` | arrays | 783 B | 657 B | +126 (+19.2%) | 484 | 420 | +64 (+15.2%) | OK |
| `mutable_native_contract` | arrays | 1346 B | 1011 B | +335 (+33.1%) | 774 | 602 | +172 (+28.6%) | OK |
| `mutable_native_fixed_dyn` | arrays | 386 B | 308 B | +78 (+25.3%) | 237 | 192 | +45 (+23.4%) | OK |
| `awst_native_array` | awst | 90 B | 93 B | -3 (-3.2%) | 23 | 25 | -2 (-8.0%) | OK |
| `awst_serialized_references` | awst | 133 B | 107 B | +26 (+24.3%) | 84 | 65 | +19 (+29.2%) | OK |
| `onchain_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_tuple_slice_end` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_return_param_rebind` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_slot_allocation_inlining` | regression | 93 B | 146 B | -53 (-36.3%) | 53 | 67 | -14 (-20.9%) | OK |
| `examples_arc_28` | examples | 164 B | 146 B | +18 (+12.3%) | 92 | 82 | +10 (+12.2%) | OK |
| `devportal_abimethod_options` | devportal | 433 B | — | — | 217 | — | — | OK |
| `devportal_arc4_types` | devportal | 1628 B | — | — | 981 | — | — | OK |
| `devportal_contract_options_name` | devportal | 49 B | — | — | 21 | — | — | OK |
| `devportal_contract_options_state` | devportal | 87 B | — | — | 42 | — | — | OK |
| `devportal_contract_options_scratch` | devportal | 81 B | — | — | 44 | — | — | OK |
| `devportal_contract_options_avm12` | devportal | 47 B | — | — | 25 | — | — | OK |
| `devportal_events` | devportal | 225 B | — | — | 121 | — | — | OK |
| `abi_routing_contract` | arc4 | 1491 B | 1838 B | -347 (-18.9%) | 916 | 1153 | -237 (-20.6%) | OK |
| `abi_routing_custom_approval` | arc4 | 137 B | 223 B | -86 (-38.6%) | 59 | 55 | +4 (+7.3%) | OK |
| `abi_routing_custom_approval2` | arc4 | 16 B | 11 B | +5 (+45.5%) | 9 | 6 | +3 (+50.0%) | OK |
| `abi_routing_custom_approval3` | arc4 | 4 B | 2 B | +2 (+100.0%) | 2 | 1 | +1 (+100.0%) | OK |
| `abi_routing_minimal` | arc4 | 32 B | 29 B | +3 (+10.3%) | 15 | 14 | +1 (+7.1%) | OK |
| `arc4_contract` | arc4 | 58 B | 60 B | -2 (-3.3%) | 33 | 32 | +1 (+3.1%) | OK |
| `arc4_signature_one` | arc4 | 351 B | 71 B | +280 (+394.4%) | 210 | 23 | +187 (+813.0%) | OK |
| `arc4_signature_two` | arc4 | 336 B | 272 B | +64 (+23.5%) | 207 | 147 | +60 (+40.8%) | OK |
| `arc4_types_address` | arc4 | 21 B | 14 B | +7 (+50.0%) | 14 | 9 | +5 (+55.6%) | OK |
| `arc4_types_array` | arc4 | 395 B | 465 B | -70 (-15.1%) | 225 | 237 | -12 (-5.1%) | OK |
| `arc4_types_bool` | arc4 | 120 B | 130 B | -10 (-7.7%) | 74 | 80 | -6 (-7.5%) | OK |
| `arc4_types_bool_eval` | arc4 | 16 B | 10 B | +6 (+60.0%) | 10 | 6 | +4 (+66.7%) | OK |
| `arc4_types_dynamic_bytes` | arc4 | 108 B | 145 B | -37 (-25.5%) | 66 | 76 | -10 (-13.2%) | OK |
| `arc4_types_dynamic_string_array` | arc4 | 70 B | 70 B | 0 (0.0%) | 21 | 21 | 0 (0.0%) | OK |
| `arc4_types_mutable_params` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_types_mutable_params2` | arc4 | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `arc4_types_mutation` | arc4 | 657 B | 1055 B | -398 (-37.7%) | 390 | 462 | -72 (-15.6%) | OK |
| `arc4_types_numeric` | arc4 | 102 B | 257 B | -155 (-60.3%) | 67 | 32 | +35 (+109.4%) | OK |
| `arc4_types_reference_types` | arc4 | 53 B | 29 B | +24 (+82.8%) | 14 | 16 | -2 (-12.5%) | OK |
| `arc4_types_string` | arc4 | 29 B | 31 B | -2 (-6.5%) | 12 | 11 | +1 (+9.1%) | OK |
| `arc4_types_structs` | arc4 | 27 B | 43 B | -16 (-37.2%) | 6 | 14 | -8 (-57.1%) | OK |
| `arc4_types_structs2` | arc4 | 8 B | 8 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `arc4_types_tuples` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_types_uint_overflow` | arc4 | 170 B | 174 B | -4 (-2.3%) | 92 | 88 | +4 (+4.5%) | OK |
| `arc4_dynamic_arrays` | arc4 | 885 B | 1064 B | -179 (-16.8%) | 324 | 443 | -119 (-26.9%) | OK |
| `arc4_encode_decode` | arc4 | 9 B | 4 B | +5 (+125.0%) | 6 | 2 | +4 (+200.0%) | OK |
| `arc4_conversions` | arc4 | 681 B | 2382 B | -1701 (-71.4%) | 370 | 894 | -524 (-58.6%) | OK |
| `arc4_conversions_check` | arc4 | 449 B | 625 B | -176 (-28.2%) | 272 | 386 | -114 (-29.5%) | OK |
| `arc4_conversions_reference` | arc4 | 293 B | 294 B | -1 (-0.3%) | 140 | 134 | +6 (+4.5%) | OK |
| `arc4_numeric_comparisons` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_validation` | arc4 | 900 B | 1220 B | -320 (-26.2%) | 440 | 700 | -260 (-37.1%) | OK |
| `arc_56` | arc4 | 908 B | 879 B | +29 (+3.3%) | 509 | 492 | +17 (+3.5%) | OK |
| `avm_types_in_abi` | arc4 | 325 B | 336 B | -11 (-3.3%) | 209 | 209 | 0 (0.0%) | OK |
| `awst_emit` | awst | 525 B | 361 B | +164 (+45.4%) | 296 | 199 | +97 (+48.7%) | OK |
| `onchain_arc4_copy_in_state` | onchain_inline | 49 B | — | — | 25 | — | — | OK |
| `onchain_arc4_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_router_override_non_noop_oca` | regression | 93 B | 121 B | -28 (-23.1%) | 44 | 50 | -6 (-12.0%) | OK |
| `reg_jira_142` | regression | 46 B | 43 B | +3 (+7.0%) | 21 | 22 | -1 (-4.5%) | OK |
