# Frontend Parity Benchmarks: `rust-avm` (Rust → MIR) vs. Puya `O2` (Python → AWST)

- **Comparison scope:** frontends targeting the shared Puya IR optimizer/backend — Rust → MIR (`rust-avm`) vs. Python → AWST (Puya `O2`)
- **Contracts tracked:** 350
- **Contracts with Puya `out_O2` baseline:** 296
- **Contracts with another baseline (listed separately):** 7
- **Size source:** `algod /v2/teal/compile` (http://localhost:4001)
- **Algod verification:** 350/350 compiled cleanly

## Aggregate Summary (Paired Contracts)

| Metric | `rust-avm` | Puya `O2` | Delta |
|---|---:|---:|---:|
| Total Approval Bytecode | 85491 B | 101655 B | -16164 (-15.9%) |
| Total Approval TEAL Ops | 45127 | 49338 | -4211 (-8.5%) |

## Per-Contract Comparison

| Contract ID | Category | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `examples_hello_world` | examples | 18 B | 18 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `examples_hello_world_arc4` | examples | 79 B | 82 B | -3 (-3.7%) | 40 | 40 | 0 (0.0%) | OK |
| `examples_calculator` | examples | 229 B | 247 B | -18 (-7.3%) | 114 | 126 | -12 (-9.5%) | OK |
| `examples_merkle` | examples | 165 B | 159 B | +6 (+3.8%) | 98 | 90 | +8 (+8.9%) | OK |
| `devportal_control_flow_if_else` | devportal | 207 B | — | — | 72 | — | — | OK |
| `devportal_control_flow_for_loops` | devportal | 110 B | — | — | 67 | — | — | OK |
| `devportal_control_flow_match` | devportal | 176 B | — | — | 52 | — | — | OK |
| `devportal_control_flow_while` | devportal | 90 B | — | — | 51 | — | — | OK |
| `basics_simple` | basics | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_less_simple` | basics | 72 B | 72 B | 0 (0.0%) | 41 | 41 | 0 (0.0%) | OK |
| `basics_koopman` | basics | 5 B | 5 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `basics_mylib` | basics | 269 B | — | — | 138 | — | — | OK |
| `basics_constants_address` | basics | 43 B | 43 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `basics_constants_bytes` | basics | 72 B | 72 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `basics_constants_non_utf8` | basics | 8 B | — | — | 4 | — | — | OK |
| `basics_module_consts` | basics | 46 B | 46 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `basics_literals` | basics | 73 B | 80 B | -7 (-8.8%) | 37 | 45 | -8 (-17.8%) | OK |
| `basics_log` | basics | 124 B | 115 B | +9 (+7.8%) | 72 | 62 | +10 (+16.1%) | OK |
| `basics_unassigned_expression` | basics | 53 B | 53 B | 0 (0.0%) | 19 | 19 | 0 (0.0%) | OK |
| `basics_size_of` | basics | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `primitives_unary` | primitives | 4 B | 53 B | -49 (-92.5%) | 2 | 21 | -19 (-90.5%) | OK |
| `primitives_boolean_binary_ops` | primitives | 95 B | 238 B | -143 (-60.1%) | 46 | 127 | -81 (-63.8%) | OK |
| `primitives_numeric_upcasts` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_ops` | primitives | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `primitives_bytes_backed_ops` | primitives | 61 B | 106 B | -45 (-42.5%) | 32 | 55 | -23 (-41.8%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 197 B | 801 B | -604 (-75.4%) | 83 | 353 | -270 (-76.5%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 122 B | 264 B | -142 (-53.8%) | 67 | 141 | -74 (-52.5%) | OK |
| `primitives_string_ops` | primitives | 128 B | 141 B | -13 (-9.2%) | 40 | 49 | -9 (-18.4%) | OK |
| `primitives_stubs_biguint` | primitives | 69 B | 18 B | +51 (+283.3%) | 39 | 8 | +31 (+387.5%) | OK |
| `primitives_stubs_bytes` | primitives | 49 B | 49 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `primitives_stubs_string` | primitives | 103 B | 154 B | -51 (-33.1%) | 47 | 48 | -1 (-2.1%) | OK |
| `primitives_stubs_uint64` | primitives | 12 B | 15 B | -3 (-20.0%) | 6 | 10 | -4 (-40.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 60 B | 60 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `primitives_augmented_assignment` | primitives | 177 B | 214 B | -37 (-17.3%) | 92 | 125 | -33 (-26.4%) | OK |
| `primitives_chained_assignment` | primitives | 51 B | 52 B | -1 (-1.9%) | 13 | 13 | 0 (0.0%) | OK |
| `cf_conditional_execution` | control_flow | 129 B | 224 B | -95 (-42.4%) | 78 | 152 | -74 (-48.7%) | OK |
| `cf_conditional_expressions` | control_flow | 53 B | 53 B | 0 (0.0%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_match_contract` | control_flow | 333 B | 418 B | -85 (-20.3%) | 78 | 81 | -3 (-3.7%) | OK |
| `cf_match_counter` | control_flow | 36 B | 39 B | -3 (-7.7%) | 17 | 20 | -3 (-15.0%) | OK |
| `cf_nested_loops` | control_flow | 179 B | 184 B | -5 (-2.7%) | 114 | 116 | -2 (-1.7%) | OK |
| `cf_loop_else` | control_flow | 202 B | 148 B | +54 (+36.5%) | 82 | 51 | +31 (+60.8%) | OK |
| `cf_iteration_indexable` | control_flow | 482 B | 587 B | -105 (-17.9%) | 176 | 251 | -75 (-29.9%) | OK |
| `cf_iteration_tuple` | control_flow | 343 B | 407 B | -64 (-15.7%) | 86 | 110 | -24 (-21.8%) | OK |
| `cf_iteration_urange` | control_flow | 657 B | 721 B | -64 (-8.9%) | 296 | 338 | -42 (-12.4%) | OK |
| `cf_enumeration` | control_flow | 183 B | 353 B | -170 (-48.2%) | 101 | 179 | -78 (-43.6%) | OK |
| `cf_contains` | control_flow | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `cf_callsub` | control_flow | 16 B | 16 B | 0 (0.0%) | 11 | 11 | 0 (0.0%) | OK |
| `cf_with_reentrancy` | control_flow | 208 B | 205 B | +3 (+1.5%) | 100 | 102 | -2 (-2.0%) | OK |
| `cf_inlining` | control_flow | 2 B | 2 B | 0 (0.0%) | 1 | 1 | 0 (0.0%) | OK |
| `cf_inlining_never_returns` | control_flow | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `cf_control_op_simplification` | control_flow | 23 B | 33 B | -10 (-30.3%) | 8 | 13 | -5 (-38.5%) | OK |
| `awst_static_bytes` | awst | 254 B | 210 B | +44 (+21.0%) | 111 | 113 | -2 (-1.8%) | OK |
| `onchain_ignored_value` | onchain_inline | 11 B | — | — | 6 | — | — | OK |
| `onchain_biguint_from_to_bytes` | onchain_inline | 18 B | — | — | 12 | — | — | OK |
| `onchain_bytes_validation` | onchain_inline | 28 B | — | — | 16 | — | — | OK |
| `onchain_subroutine_param_overwrite` | onchain_inline | 27 B | — | — | 14 | — | — | OK |
| `reg_bool_only` | regression | 160 B | 157 B | +3 (+1.9%) | 93 | 91 | +2 (+2.2%) | OK |
| `reg_bytes_slice_negative_start` | regression | 37 B | 36 B | +1 (+2.8%) | 24 | 24 | 0 (0.0%) | OK |
| `reg_conditional_expression_order` | regression | 17 B | 17 B | 0 (0.0%) | 10 | 10 | 0 (0.0%) | OK |
| `reg_never_returns_inlining` | regression | 33 B | 36 B | -3 (-8.3%) | 18 | 18 | 0 (0.0%) | OK |
| `reg_never_returns_fstack` | regression | 101 B | 112 B | -11 (-9.8%) | 50 | 52 | -2 (-3.8%) | OK |
| `reg_numeric_encode_round_trips` | regression | 487 B | 317 B | +170 (+53.6%) | 293 | 186 | +107 (+57.5%) | OK |
| `reg_uint64_overflow_fold` | regression | 7 B | 19 B | -12 (-63.2%) | 4 | 5 | -1 (-20.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 23 B | 23 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_biguint_const_divzero` | regression | 15 B | 15 B | 0 (0.0%) | 10 | 7 | +3 (+42.9%) | OK |
| `reg_biguint_opt` | regression | 107 B | 101 B | +6 (+5.9%) | 51 | 48 | +3 (+6.2%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 128 B | 128 B | 0 (0.0%) | 22 | 22 | 0 (0.0%) | OK |
| `reg_large_biguint` | regression | 77 B | 77 B | 0 (0.0%) | 8 | 6 | +2 (+33.3%) | OK |
| `reg_concat_fold_overflow` | regression | 47 B | 5026 B | -4979 (-99.1%) | 28 | 17 | +11 (+64.7%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 18 B | 18 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `reg_div_identity_fold_uint64` | regression | 35 B | 30 B | +5 (+16.7%) | 21 | 17 | +4 (+23.5%) | OK |
| `reg_div_identity_fold_biguint` | regression | 32 B | 33 B | -1 (-3.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 33 B | 33 B | 0 (0.0%) | 18 | 18 | 0 (0.0%) | OK |
| `examples_tictactoe` | examples | 532 B | 557 B | -25 (-4.5%) | 316 | 319 | -3 (-0.9%) | OK |
| `tuples_support` | tuples | 191 B | 247 B | -56 (-22.7%) | 58 | 91 | -33 (-36.3%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | 20 | 20 | 0 (0.0%) | OK |
| `tuples_nested` | tuples | 1356 B | 1391 B | -35 (-2.5%) | 800 | 766 | +34 (+4.4%) | OK |
| `tuples_storage` | tuples | 354 B | 420 B | -66 (-15.7%) | 205 | 237 | -32 (-13.5%) | OK |
| `tuples_named` | tuples | 331 B | 333 B | -2 (-0.6%) | 182 | 181 | +1 (+0.6%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `arrays_immutable` | arrays | 4372 B | 4235 B | +137 (+3.2%) | 2680 | 2598 | +82 (+3.2%) | OK |
| `arrays_immutable_init` | arrays | 64 B | 244 B | -180 (-73.8%) | 22 | 157 | -135 (-86.0%) | OK |
| `arrays_static_size` | arrays | 1470 B | 1206 B | +264 (+21.9%) | 905 | 794 | +111 (+14.0%) | OK |
| `arrays_uint64` | arrays | 1574 B | 1619 B | -45 (-2.8%) | 886 | 1070 | -184 (-17.2%) | OK |
| `arrays_unused_opt_allowed` | arrays | 246 B | 230 B | +16 (+7.0%) | 148 | 129 | +19 (+14.7%) | OK |
| `mutable_native_case1` | arrays | 765 B | 814 B | -49 (-6.0%) | 494 | 514 | -20 (-3.9%) | OK |
| `mutable_native_case2` | arrays | 765 B | 742 B | +23 (+3.1%) | 494 | 465 | +29 (+6.2%) | OK |
| `mutable_native_case3` | arrays | 741 B | 657 B | +84 (+12.8%) | 477 | 420 | +57 (+13.6%) | OK |
| `mutable_native_contract` | arrays | 1143 B | 1011 B | +132 (+13.1%) | 653 | 602 | +51 (+8.5%) | OK |
| `mutable_native_fixed_dyn` | arrays | 321 B | 308 B | +13 (+4.2%) | 197 | 192 | +5 (+2.6%) | OK |
| `awst_native_array` | awst | 434 B | 93 B | +341 (+366.7%) | 208 | 25 | +183 (+732.0%) | OK |
| `awst_serialized_references` | awst | 103 B | 107 B | -4 (-3.7%) | 69 | 65 | +4 (+6.2%) | OK |
| `onchain_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_tuple_slice_end` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_return_param_rebind` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_slot_allocation_inlining` | regression | 90 B | 146 B | -56 (-38.4%) | 51 | 67 | -16 (-23.9%) | OK |
| `examples_arc_28` | examples | 146 B | 146 B | 0 (0.0%) | 82 | 82 | 0 (0.0%) | OK |
| `devportal_abimethod_options` | devportal | 429 B | — | — | 198 | — | — | OK |
| `devportal_arc4_types` | devportal | 1415 B | — | — | 857 | — | — | OK |
| `devportal_contract_options_name` | devportal | 49 B | — | — | 21 | — | — | OK |
| `devportal_contract_options_state` | devportal | 82 B | — | — | 38 | — | — | OK |
| `devportal_contract_options_scratch` | devportal | 79 B | — | — | 43 | — | — | OK |
| `devportal_contract_options_avm12` | devportal | 46 B | — | — | 24 | — | — | OK |
| `devportal_events` | devportal | 218 B | — | — | 111 | — | — | OK |
| `abi_routing_contract` | arc4 | 1487 B | 1838 B | -351 (-19.1%) | 901 | 1153 | -252 (-21.9%) | OK |
| `abi_routing_custom_approval` | arc4 | 125 B | 223 B | -98 (-43.9%) | 54 | 55 | -1 (-1.8%) | OK |
| `abi_routing_custom_approval2` | arc4 | 11 B | 11 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `abi_routing_custom_approval3` | arc4 | 2 B | 2 B | 0 (0.0%) | 1 | 1 | 0 (0.0%) | OK |
| `abi_routing_minimal` | arc4 | 29 B | 29 B | 0 (0.0%) | 14 | 14 | 0 (0.0%) | OK |
| `arc4_contract` | arc4 | 57 B | 60 B | -3 (-5.0%) | 32 | 32 | 0 (0.0%) | OK |
| `arc4_signature_one` | arc4 | 71 B | 71 B | 0 (0.0%) | 23 | 23 | 0 (0.0%) | OK |
| `arc4_signature_two` | arc4 | 277 B | 272 B | +5 (+1.8%) | 152 | 147 | +5 (+3.4%) | OK |
| `arc4_types_address` | arc4 | 16 B | 14 B | +2 (+14.3%) | 10 | 9 | +1 (+11.1%) | OK |
| `arc4_types_array` | arc4 | 476 B | 465 B | +11 (+2.4%) | 228 | 237 | -9 (-3.8%) | OK |
| `arc4_types_bool` | arc4 | 100 B | 130 B | -30 (-23.1%) | 65 | 80 | -15 (-18.8%) | OK |
| `arc4_types_bool_eval` | arc4 | 10 B | 10 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `arc4_types_dynamic_bytes` | arc4 | 128 B | 145 B | -17 (-11.7%) | 73 | 76 | -3 (-3.9%) | OK |
| `arc4_types_dynamic_string_array` | arc4 | 70 B | 70 B | 0 (0.0%) | 21 | 21 | 0 (0.0%) | OK |
| `arc4_types_mutable_params` | arc4 | 67 B | 4 B | +63 (+1575.0%) | 51 | 2 | +49 (+2450.0%) | OK |
| `arc4_types_mutable_params2` | arc4 | 35 B | 35 B | 0 (0.0%) | 19 | 17 | +2 (+11.8%) | OK |
| `arc4_types_mutation` | arc4 | 1199 B | 1055 B | +144 (+13.6%) | 701 | 462 | +239 (+51.7%) | OK |
| `arc4_types_numeric` | arc4 | 88 B | 257 B | -169 (-65.8%) | 61 | 32 | +29 (+90.6%) | OK |
| `arc4_types_reference_types` | arc4 | 14 B | 29 B | -15 (-51.7%) | 9 | 16 | -7 (-43.8%) | OK |
| `arc4_types_string` | arc4 | 31 B | 31 B | 0 (0.0%) | 12 | 11 | +1 (+9.1%) | OK |
| `arc4_types_structs` | arc4 | 27 B | 43 B | -16 (-37.2%) | 6 | 14 | -8 (-57.1%) | OK |
| `arc4_types_structs2` | arc4 | 8 B | 8 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `arc4_types_tuples` | arc4 | 20 B | 4 B | +16 (+400.0%) | 10 | 2 | +8 (+400.0%) | OK |
| `arc4_types_uint_overflow` | arc4 | 151 B | 174 B | -23 (-13.2%) | 74 | 88 | -14 (-15.9%) | OK |
| `arc4_dynamic_arrays` | arc4 | 1093 B | 1064 B | +29 (+2.7%) | 475 | 443 | +32 (+7.2%) | OK |
| `arc4_encode_decode` | arc4 | 19 B | 4 B | +15 (+375.0%) | 10 | 2 | +8 (+400.0%) | OK |
| `arc4_conversions` | arc4 | 466 B | 2382 B | -1916 (-80.4%) | 281 | 894 | -613 (-68.6%) | OK |
| `arc4_conversions_check` | arc4 | 428 B | 625 B | -197 (-31.5%) | 254 | 386 | -132 (-34.2%) | OK |
| `arc4_conversions_reference` | arc4 | 300 B | 294 B | +6 (+2.0%) | 144 | 134 | +10 (+7.5%) | OK |
| `arc4_numeric_comparisons` | arc4 | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `arc4_validation` | arc4 | 1008 B | 1220 B | -212 (-17.4%) | 509 | 700 | -191 (-27.3%) | OK |
| `arc_56` | arc4 | 905 B | 869 B | +36 (+4.1%) | 532 | 492 | +40 (+8.1%) | OK |
| `avm_types_in_abi` | arc4 | 271 B | 336 B | -65 (-19.3%) | 166 | 209 | -43 (-20.6%) | OK |
| `awst_emit` | awst | 407 B | 361 B | +46 (+12.7%) | 224 | 199 | +25 (+12.6%) | OK |
| `onchain_arc4_copy_in_state` | onchain_inline | 46 B | — | — | 24 | — | — | OK |
| `onchain_arc4_tuple_element_mutation` | onchain_inline | 4 B | — | — | 2 | — | — | OK |
| `reg_router_override_non_noop_oca` | regression | 90 B | 121 B | -31 (-25.6%) | 41 | 50 | -9 (-18.0%) | OK |
| `reg_jira_142` | regression | 40 B | 43 B | -3 (-7.0%) | 22 | 22 | 0 (0.0%) | OK |
| `examples_global_state` | examples | 382 B | 365 B | +17 (+4.7%) | 136 | 124 | +12 (+9.7%) | OK |
| `examples_local_state` | examples | 247 B | 240 B | +7 (+2.9%) | 82 | 82 | 0 (0.0%) | OK |
| `examples_local_state_with_offsets` | examples | 242 B | 250 B | -8 (-3.2%) | 76 | 89 | -13 (-14.6%) | OK |
| `examples_struct_in_box` | examples | 253 B | 152 B | +101 (+66.4%) | 152 | 91 | +61 (+67.0%) | OK |
| `examples_box_storage` | examples | 3371 B | 3292 B | +79 (+2.4%) | 2042 | 2051 | -9 (-0.4%) | OK |
| `devportal_global_state` | devportal | 767 B | — | — | 327 | — | — | OK |
| `devportal_global_state_map` | devportal | 344 B | — | — | 213 | — | — | OK |
| `devportal_local_state` | devportal | 914 B | — | — | 552 | — | — | OK |
| `devportal_local_state_map` | devportal | 496 B | — | — | 303 | — | — | OK |
| `devportal_box_storage` | devportal | 1544 B | — | — | 837 | — | — | OK |
| `storage_global_map_account_struct` | storage | 371 B | 296 B | +75 (+25.3%) | 219 | 159 | +60 (+37.7%) | OK |
| `storage_global_map_bytes` | storage | 403 B | 393 B | +10 (+2.5%) | 240 | 231 | +9 (+3.9%) | OK |
| `storage_global_map_uint64` | storage | 287 B | 287 B | 0 (0.0%) | 172 | 172 | 0 (0.0%) | OK |
| `storage_local_map_account_struct` | storage | 469 B | 364 B | +105 (+28.8%) | 275 | 204 | +71 (+34.8%) | OK |
| `storage_local_map_bytes` | storage | 506 B | 462 B | +44 (+9.5%) | 298 | 276 | +22 (+8.0%) | OK |
| `storage_local_map_uint64` | storage | 390 B | 356 B | +34 (+9.6%) | 230 | 217 | +13 (+6.0%) | OK |
| `storage_state_totals` | storage | 16 B | 13 B | +3 (+23.1%) | 11 | 9 | +2 (+22.2%) | OK |
| `storage_state_proxies` | storage | 257 B | 240 B | +17 (+7.1%) | 113 | 108 | +5 (+4.6%) | OK |
| `storage_state_mutations` | storage | 781 B | 650 B | +131 (+20.2%) | 476 | 398 | +78 (+19.6%) | OK |
| `storage_box_api` | storage | 651 B | — | — | 422 | — | — | OK |
| `large_box_array_uint64` | large_box | 387 B | 372 B | +15 (+4.0%) | 245 | 234 | +11 (+4.7%) | OK |
| `large_box_dynamic_offset_first` | large_box | 625 B | 630 B | -5 (-0.8%) | 373 | 383 | -10 (-2.6%) | OK |
| `large_box_dynamic_offset_middle` | large_box | 651 B | 661 B | -10 (-1.5%) | 404 | 419 | -15 (-3.6%) | OK |
| `large_box_dynamic_offset_last` | large_box | 617 B | 618 B | -1 (-0.2%) | 380 | 384 | -4 (-1.0%) | OK |
| `large_box_nested` | large_box | 517 B | 533 B | -16 (-3.0%) | 317 | 330 | -13 (-3.9%) | OK |
| `large_box_nested_item` | large_box | 1333 B | 1393 B | -60 (-4.3%) | 820 | 852 | -32 (-3.8%) | OK |
| `large_box_struct_array_bool` | large_box | 885 B | 890 B | -5 (-0.6%) | 557 | 573 | -16 (-2.8%) | OK |
| `large_box_struct_array_uint64` | large_box | 530 B | 535 B | -5 (-0.9%) | 324 | 334 | -10 (-3.0%) | OK |
| `large_box_struct_multiple_array_uint64` | large_box | 1099 B | 1156 B | -57 (-4.9%) | 702 | 764 | -62 (-8.1%) | OK |
| `reg_box_bool_array_append_read` | regression | 742 B | 776 B | -34 (-4.4%) | 516 | 527 | -11 (-2.1%) | OK |
| `reg_box_read_box_len_existence_check` | regression | 49 B | 52 B | -3 (-5.8%) | 25 | 25 | 0 (0.0%) | OK |
| `reg_box_read_cache` | regression | 94 B | 97 B | -3 (-3.1%) | 57 | 57 | 0 (0.0%) | OK |
| `reg_box_read_forwarding` | regression | 941 B | 923 B | +18 (+2.0%) | 556 | 538 | +18 (+3.3%) | OK |
| `reg_itxn_box_optimization_barrier` | regression | 33 B | 33 B | 0 (0.0%) | 21 | 21 | 0 (0.0%) | OK |
| `devportal_crypto_ops` | devportal | 621 B | — | — | 388 | — | — | OK |
| `devportal_op_budget` | devportal | 382 B | — | — | 221 | — | — | OK |
| `devportal_logged_errors` | devportal | 334 B | — | — | 108 | — | — | OK |
| `devportal_reject_version` | devportal | 227 B | — | — | 136 | — | — | OK |
| `devportal_reference_account` | devportal | 78 B | — | — | 39 | — | — | OK |
| `devportal_reference_account_app` | devportal | 106 B | — | — | 52 | — | — | OK |
| `devportal_reference_account_asset` | devportal | 107 B | — | — | 58 | — | — | OK |
| `devportal_reference_app` | devportal | 147 B | — | — | 83 | — | — | OK |
| `devportal_reference_asset` | devportal | 83 B | — | — | 43 | — | — | OK |
| `devportal_reference_box` | devportal | 213 B | — | — | 107 | — | — | OK |
| `intrinsics_application` | intrinsics | 151 B | 139 B | +12 (+8.6%) | 82 | 74 | +8 (+10.8%) | OK |
| `intrinsics_asset` | intrinsics | 229 B | 220 B | +9 (+4.1%) | 133 | 128 | +5 (+3.9%) | OK |
| `intrinsics_transaction` | intrinsics | 661 B | 667 B | -6 (-0.9%) | 401 | 397 | +4 (+1.0%) | OK |
| `intrinsics_txn_schema_getters` | intrinsics | 781 B | — | — | 520 | — | — | OK |
| `intrinsics_immediate_variants` | intrinsics | 151 B | 152 B | -1 (-0.7%) | 82 | 82 | 0 (0.0%) | OK |
| `intrinsics_optimizations` | intrinsics | 358 B | 358 B | 0 (0.0%) | 109 | 109 | 0 (0.0%) | OK |
| `intrinsics_overloaded` | intrinsics | 17 B | 17 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `intrinsics_edverify` | intrinsics | 22 B | 22 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `intrinsics_logged_errors` | intrinsics | 298 B | 301 B | -3 (-1.0%) | 96 | 96 | 0 (0.0%) | OK |
| `intrinsics_scratch_slots` | intrinsics | 78 B | 77 B | +1 (+1.3%) | 40 | 40 | 0 (0.0%) | OK |
| `intrinsics_scratch_slots_2` | intrinsics | 78 B | 77 B | +1 (+1.3%) | 40 | 40 | 0 (0.0%) | OK |
| `intrinsics_scratch_slots_3` | intrinsics | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `intrinsics_avm_11` | intrinsics | 109 B | 109 B | 0 (0.0%) | 71 | 68 | +3 (+4.4%) | OK |
| `intrinsics_avm_12` | intrinsics | 250 B | 250 B | 0 (0.0%) | 83 | 83 | 0 (0.0%) | OK |
| `intrinsics_avm_12_v0` | intrinsics | 43 B | 46 B | -3 (-6.5%) | 24 | 24 | 0 (0.0%) | OK |
| `intrinsics_avm_12_v1` | intrinsics | 43 B | 46 B | -3 (-6.5%) | 24 | 24 | 0 (0.0%) | OK |
| `intrinsics_avm_13` | intrinsics | 220 B | 229 B | -9 (-3.9%) | 128 | 134 | -6 (-4.5%) | OK |
| `reg_op_variant_replace` | regression | 4 B | 539 B | -535 (-99.3%) | 2 | 9 | -7 (-77.8%) | OK |
| `reg_op_variant_extract` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_op_variant_substring` | regression | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_op_variant_gaid` | regression | 6 B | 6 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gload_t` | regression | 7 B | 7 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gload_i` | regression | 8 B | 8 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_txn_array` | regression | 13 B | 13 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn` | regression | 7 B | 7 B | 0 (0.0%) | 3 | 3 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_group` | regression | 14 B | 14 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_index` | regression | 14 B | 14 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `reg_scratch_store_order` | regression | 20 B | 20 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `reg_branch_to_proto` | regression | 161 B | 164 B | -3 (-1.8%) | 91 | 91 | 0 (0.0%) | OK |
| `devportal_group_transactions` | devportal_f | 406 B | — | — | 254 | — | — | OK |
| `devportal_inner_transactions` | devportal_f | 810 B | — | — | 420 | — | — | OK |
| `devportal_arc4_client` | devportal_f | 233 B | — | — | 142 | — | — | OK |
| `devportal_lsig_with_args_escrow` | devportal_f | 66 B | — | — | 35 | — | — | OK |
| `devportal_lsig_with_args_voucher` | devportal_f | 88 B | — | — | 50 | — | — | OK |
| `devportal_lsig_with_args_mixed` | devportal_f | 85 B | — | — | 62 | — | — | OK |
| `devportal_lsig_with_args_unsafe` | devportal_f | 70 B | — | — | 34 | — | — | OK |
| `devportal_self_payment` | devportal_f | 121 B | — | — | 48 | — | — | OK |
| `devportal_subsidize_app_call` | devportal_f | 115 B | — | — | 63 | — | — | OK |
| `lsig_always_allow` | logicsig | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `lsig_dont_use_this` | logicsig | 70 B | 70 B | 0 (0.0%) | 27 | 27 | 0 (0.0%) | OK |
| `lsig_check_compiled_sig` | logicsig | 73 B | 76 B | -3 (-3.9%) | 23 | 23 | 0 (0.0%) | OK |
| `lsig_args_simple` | logicsig | 137 B | 149 B | -12 (-8.1%) | 98 | 102 | -4 (-3.9%) | OK |
| `lsig_args_complex` | logicsig | 1058 B | 858 B | +200 (+23.3%) | 764 | 616 | +148 (+24.0%) | OK |
| `lsig_args_complex_no_val` | logicsig | 712 B | 645 B | +67 (+10.4%) | 480 | 438 | +42 (+9.6%) | OK |
| `lsig_pre_approved_sale` | logicsig | 105 B | 113 B | -8 (-7.1%) | 52 | 56 | -4 (-7.1%) | OK |
| `deploy_template_variables` | deploy | 177 B | 162 B | +15 (+9.3%) | 82 | 75 | +7 (+9.3%) | OK |
| `deploy_debug` | deploy | 359 B | 344 B | +15 (+4.4%) | 223 | 202 | +21 (+10.4%) | OK |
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
| `group_side_effects_app_call` | txns_f | 52 B | 55 B | -3 (-5.5%) | 28 | 28 | 0 (0.0%) | OK |
| `group_side_effects_expecting` | txns_f | 172 B | 176 B | -4 (-2.3%) | 105 | 107 | -2 (-1.9%) | OK |
| `itxn_array_access` | txns_f | 178 B | 183 B | -5 (-2.7%) | 86 | 86 | 0 (0.0%) | OK |
| `itxn_asset_transfer` | txns_f | 103 B | 107 B | -4 (-3.7%) | 55 | 55 | 0 (0.0%) | OK |
| `itxn_c2c_greeter` | txns_f | 285 B | 285 B | 0 (0.0%) | 97 | 97 | 0 (0.0%) | OK |
| `itxn_contract` | txns_f | 1087 B | 1117 B | -30 (-2.7%) | 564 | 583 | -19 (-3.3%) | OK |
| `itxn_field_tuple_assignment` | txns_f | 510 B | 509 B | +1 (+0.2%) | 245 | 245 | 0 (0.0%) | OK |
| `itxn_loop` | txns_f | 173 B | 175 B | -2 (-1.1%) | 92 | 86 | +6 (+7.0%) | OK |
| `itxn_named_tuple` | txns_f | 121 B | 142 B | -21 (-14.8%) | 63 | 81 | -18 (-22.2%) | OK |
| `itxn_assignment` | txns_f | 274 B | 328 B | -54 (-16.5%) | 140 | 177 | -37 (-20.9%) | OK |
| `dynamic_itxn_group` | txns_f | 445 B | 611 B | -166 (-27.2%) | 265 | 377 | -112 (-29.7%) | OK |
| `dynamic_itxn_verifier` | txns_f | 63 B | 62 B | +1 (+1.6%) | 36 | 33 | +3 (+9.1%) | OK |
| `typed_abi_call_logger` | c2c_f | 1335 B | 1430 B | -95 (-6.6%) | 841 | 878 | -37 (-4.2%) | OK |
| `typed_abi_call_greeter` | c2c_f | 3580 B | 5049 B | -1469 (-29.1%) | 1899 | 2806 | -907 (-32.3%) | OK |
| `typed_abi_call_txn_contract` | c2c_f | 239 B | 242 B | -3 (-1.2%) | 152 | 152 | 0 (0.0%) | OK |
| `typed_abi_call_txn_caller` | c2c_f | 491 B | 453 B | +38 (+8.4%) | 285 | 271 | +14 (+5.2%) | OK |
| `typed_itxn_abi_call_greeter` | c2c_f | 1317 B | 5199 B | -3882 (-74.7%) | 597 | 2814 | -2217 (-78.8%) | OK |
| `typed_itxn_abi_call_txn_caller` | c2c_f | 472 B | 419 B | +53 (+12.6%) | 272 | 249 | +23 (+9.2%) | OK |
| `mutable_call_me` | c2c_f | 503 B | 414 B | +89 (+21.5%) | 265 | 204 | +61 (+29.9%) | OK |
| `mutable_abi_call` | c2c_f | 1863 B | 1995 B | -132 (-6.6%) | 1078 | 966 | +112 (+11.6%) | OK |
| `compile_always_approve_sig` | compile_f | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `compile_hello_base` | compile_f | 131 B | 132 B | -1 (-0.8%) | 64 | 62 | +2 (+3.2%) | OK |
| `compile_large_program` | compile_f | 69 B | 70 B | -1 (-1.4%) | 32 | 27 | +5 (+18.5%) | OK |
| `compile_hello` | compile_f | 162 B | 163 B | -1 (-0.6%) | 81 | 82 | -1 (-1.2%) | OK |
| `compile_hello_tmpl` | compile_f | 153 B | 146 B | +7 (+4.8%) | 72 | 69 | +3 (+4.3%) | OK |
| `compile_hello_prfx` | compile_f | 153 B | 146 B | +7 (+4.8%) | 72 | 69 | +3 (+4.3%) | OK |
| `compile_hello_other_constants` | compile_f | 245 B | 212 B | +33 (+15.6%) | 117 | 96 | +21 (+21.9%) | OK |
| `compile_factory` | compile_f | 1476 B | 2511 B | -1035 (-41.2%) | 780 | 827 | -47 (-5.7%) | OK |
| `awst_itxn_compose_hello` | txns_f | 251 B | 260 B | -9 (-3.5%) | 141 | 144 | -3 (-2.1%) | OK |
| `awst_itxn_compose_algo` | txns_f | 327 B | 635 B | -308 (-48.5%) | 178 | 210 | -32 (-15.2%) | OK |
| `reg_itxn_aliasing_fields` | regression | 88 B | 88 B | 0 (0.0%) | 48 | 48 | 0 (0.0%) | OK |
| `comp_inheritance_ggp` | composition | 40 B | 40 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `comp_inheritance_gp` | composition | 40 B | 40 B | 0 (0.0%) | 4 | 4 | 0 (0.0%) | OK |
| `comp_inheritance_parent` | composition | 71 B | 71 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `comp_inheritance_child` | composition | 70 B | 70 B | 0 (0.0%) | 6 | 6 | 0 (0.0%) | OK |
| `comp_diamond_gp` | composition | 69 B | 75 B | -6 (-8.0%) | 22 | 23 | -1 (-4.3%) | OK |
| `comp_diamond_base1` | composition | 101 B | 107 B | -6 (-5.6%) | 26 | 27 | -1 (-3.7%) | OK |
| `comp_diamond_base2` | composition | 101 B | 107 B | -6 (-5.6%) | 26 | 27 | -1 (-3.7%) | OK |
| `comp_diamond_derived` | composition | 169 B | 175 B | -6 (-3.4%) | 34 | 35 | -1 (-2.9%) | OK |
| `comp_circular_a` | composition | 214 B | 201 B | +13 (+6.5%) | 107 | 97 | +10 (+10.3%) | OK |
| `comp_circular_b` | composition | 214 B | 201 B | +13 (+6.5%) | 107 | 97 | +10 (+10.3%) | OK |
| `comp_circular_factory` | composition | 84 B | 510 B | -426 (-83.5%) | 37 | 53 | -16 (-30.2%) | OK |
| `comp_simplish` | composition | 602 B | 617 B | -15 (-2.4%) | 178 | 186 | -8 (-4.3%) | OK |
| `comp_everything` | composition | 321 B | 343 B | -22 (-6.4%) | 144 | 160 | -16 (-10.0%) | OK |
| `reg_wrong_import_location` | regression | 50 B | 53 B | -3 (-5.7%) | 21 | 21 | 0 (0.0%) | OK |
| `examples_auction` | examples_g | 454 B | 420 B | +34 (+8.1%) | 253 | 232 | +21 (+9.1%) | OK |
| `examples_voting` | examples_g | 1471 B | 1397 B | +74 (+5.3%) | 692 | 644 | +48 (+7.5%) | OK |
| `examples_amm` | examples_g | 1008 B | 974 B | +34 (+3.5%) | 638 | 602 | +36 (+6.0%) | OK |
| `marketplace_imm_struct` | examples_g | 1098 B | 1196 B | -98 (-8.2%) | 716 | 772 | -56 (-7.3%) | OK |
| `marketplace_mut_struct` | examples_g | 1098 B | 1196 B | -98 (-8.2%) | 716 | 772 | -56 (-7.3%) | OK |
| `marketplace_tups` | examples_g | 1098 B | 1222 B | -124 (-10.1%) | 716 | 785 | -69 (-8.8%) | OK |
| `stress_ssa` | stress_g | 123 B | 142 B | -19 (-13.4%) | 76 | 84 | -8 (-9.5%) | OK |
| `stress_ssa2` | stress_g | 34 B | 34 B | 0 (0.0%) | 19 | 19 | 0 (0.0%) | OK |
| `stress_unssa` | stress_g | 197 B | 238 B | -41 (-17.2%) | 130 | 142 | -12 (-8.5%) | OK |
| `stress_unssa_no_inlining` | stress_g | 301 B | 319 B | -18 (-5.6%) | 177 | 182 | -5 (-2.7%) | OK |
| `stress_undefined_phi_args` | stress_g | 24 B | 88 B | -64 (-72.7%) | 12 | 45 | -33 (-73.3%) | OK |
| `stress_sched_op_prefix` | stress_g | 12 B | 12 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `stress_sched_const_prefix` | stress_g | 15 B | 15 B | 0 (0.0%) | 7 | 7 | 0 (0.0%) | OK |
| `stress_sched_local_var` | stress_g | 16 B | 16 B | 0 (0.0%) | 8 | 8 | 0 (0.0%) | OK |
| `stress_sched_var_right` | stress_g | 16 B | 16 B | 0 (0.0%) | 8 | 8 | 0 (0.0%) | OK |
| `stress_sched_frame_mut` | stress_g | 15 B | 15 B | 0 (0.0%) | 8 | 8 | 0 (0.0%) | OK |
| `stress_sched_loop_mut` | stress_g | 37 B | 36 B | +1 (+2.8%) | 20 | 21 | -1 (-4.8%) | OK |
| `stress_sched_deep_shuffle` | stress_g | 32 B | 32 B | 0 (0.0%) | 13 | 13 | 0 (0.0%) | OK |
| `stress_sched_duped_local` | stress_g | 18 B | 18 B | 0 (0.0%) | 11 | 11 | 0 (0.0%) | OK |
| `stress_sched_int_local` | stress_g | 44 B | 44 B | 0 (0.0%) | 25 | 25 | 0 (0.0%) | OK |
| `stress_sched_scratch_shuffle` | stress_g | 16 B | 16 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `stress_sched_scratch_barrier` | stress_g | 22 B | 22 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `stress_sched_param_swap` | stress_g | 35 B | 33 B | +2 (+6.1%) | 19 | 18 | +1 (+5.6%) | OK |
| `stress_sched_callsub_barrier` | stress_g | 31 B | 31 B | 0 (0.0%) | 16 | 16 | 0 (0.0%) | OK |
| `stress_brute_force_rotation` | stress_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `stress_too_many_permutations` | stress_g | 51 B | 65 B | -14 (-21.5%) | 31 | 37 | -6 (-16.2%) | OK |
| `stress_bug_load_store` | stress_g | 45 B | 45 B | 0 (0.0%) | 23 | 23 | 0 (0.0%) | OK |
| `stress_dup2_opt_bug` | stress_g | 18 B | 18 B | 0 (0.0%) | 12 | 12 | 0 (0.0%) | OK |
| `stress_statically_failing_ops` | stress_g | 4841 B | 4828 B | +13 (+0.3%) | 325 | 324 | +1 (+0.3%) | OK |
| `awst_logical_fold_non_bool` | stress_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `awst_logical_fold_or_identity` | stress_g | 15 B | 23 B | -8 (-34.8%) | 9 | 16 | -7 (-43.8%) | OK |
| `awst_ops_should_be_mutated` | stress_g | 70 B | 73 B | -3 (-4.1%) | 37 | 37 | 0 (0.0%) | OK |
| `reg_inlined_constant_branch` | reg_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_inlined_constant_branch_loop` | reg_g | 43 B | 43 B | 0 (0.0%) | 23 | 23 | 0 (0.0%) | OK |
| `reg_leftover_branch` | reg_g | 483 B | 391 B | +92 (+23.5%) | 283 | 226 | +57 (+25.2%) | OK |
| `reg_teal_switch_inlining` | reg_g | 15 B | 13 B | +2 (+15.4%) | 6 | 5 | +1 (+20.0%) | OK |
| `reg_unobserved_write_stale_read` | reg_g | 26 B | 26 B | 0 (0.0%) | 11 | 11 | 0 (0.0%) | OK |
| `reg_issue_118` | reg_g | 80 B | 99 B | -19 (-19.2%) | 43 | 54 | -11 (-20.4%) | OK |
| `reg_issue_194` | reg_g | 4 B | 4 B | 0 (0.0%) | 2 | 2 | 0 (0.0%) | OK |
| `reg_issue_434` | reg_g | 73 B | 76 B | -3 (-3.9%) | 43 | 43 | 0 (0.0%) | OK |
| `reg_issue_491_parent` | reg_g | 37 B | 37 B | 0 (0.0%) | 14 | 14 | 0 (0.0%) | OK |
| `reg_issue_491_orphan` | reg_g | 13 B | 13 B | 0 (0.0%) | 9 | 9 | 0 (0.0%) | OK |
| `reg_issue_491_child` | reg_g | 37 B | 37 B | 0 (0.0%) | 14 | 14 | 0 (0.0%) | OK |
| `reg_jira_241` | reg_g | 64 B | 54 B | +10 (+18.5%) | 32 | 24 | +8 (+33.3%) | OK |
| `reg_jira_ak_752` | reg_g | 120 B | 102 B | +18 (+17.6%) | 70 | 57 | +13 (+22.8%) | OK |
| `abi_call_ergonomics` | c2c_f | 940 B | — | — | 496 | — | — | OK |

## `reti` vs. TEALScript

The baseline of these contracts uses TEALScript, not Puya `O2`, so they aren't part of the tables above.

| Contract ID | Category | `rust-avm` Bytes | TEALScript Bytes | Byte Delta | `rust-avm` Ops | TEALScript Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `reti_staking_pool` | reti | 3947 B | 4573 B | -626 (-13.7%) | 2179 | 2417 | -238 (-9.8%) | OK |
| `reti_validator_registry` | reti | 5015 B | 6327 B | -1312 (-20.7%) | 2987 | 3625 | -638 (-17.6%) | OK |

## `xgov` vs. Puya (legacy AVM v10 artifacts)

The baseline of these contracts uses Puya (legacy AVM v10 artifacts), not Puya `O2`, so they aren't part of the tables above.

| Contract ID | Category | `rust-avm` Bytes | Puya (legacy AVM v10 artifacts) Bytes | Byte Delta | `rust-avm` Ops | Puya (legacy AVM v10 artifacts) Ops | Op Delta | `algod` |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `xgov_council` | xgov | 621 B | 620 B | +1 (+0.2%) | 352 | 351 | +1 (+0.3%) | OK |
| `xgov_proposal` | xgov | 4594 B | 4217 B | +377 (+8.9%) | 2359 | 2107 | +252 (+12.0%) | OK |
| `xgov_registry` | xgov | 10288 B | 5481 B | +4807 (+87.7%) | 3000 | 2765 | +235 (+8.5%) | OK |
| `xgov_registry_mock` | xgov | 8078 B | 7389 B | +689 (+9.3%) | 1398 | 1190 | +208 (+17.5%) | OK |
| `xgov_subscriber_app_mock` | xgov | 156 B | 157 B | -1 (-0.6%) | 81 | 81 | 0 (0.0%) | OK |
