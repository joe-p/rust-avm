# Frontend Parity Benchmarks: `rust-avm` (Rust → MIR) vs. Puya `O2` (Python → AWST)

- **Comparison scope:** frontends targeting the shared Puya IR optimizer/backend — Rust → MIR (`rust-avm`) vs. Python → AWST (Puya `O2`)
- **Contracts tracked:** 445
- **Contracts with Puya `out_O2` baseline:** 296
- **Contracts with another baseline (listed separately):** 102
- **Size source:** `algod /v2/teal/compile` (http://localhost:4001)
- **Algod verification:** 445/445 compiled cleanly

## `akita` vs. Puya-TS (@algorandfoundation/puya-ts 1.3.1)

The baseline of these contracts uses Puya-TS (@algorandfoundation/puya-ts 1.3.1), not Puya `O2`, so they are listed separately from the Puya `O2` table below.

| Contract ID | Category | Puya-TS (@algorandfoundation/puya-ts 1.3.1) Bytes | `rust-avm` Bytes | Byte Delta | `algod` |
|---|---|---:|---:|---:|---|
| `akita_social` | akita | 11693 B | 15215 B | +3522 (+30.1%) | OK |
| `akita_arc58_dao` | akita | 10866 B | 12875 B | +2009 (+18.5%) | OK |
| `akita_arc58_guild` | akita | 12958 B | 14604 B | +1646 (+12.7%) | OK |
| `akita_subscriptions` | akita | 10818 B | 11845 B | +1027 (+9.5%) | OK |
| `akita_subscription_guild_consensus` | akita | 4687 B | 5509 B | +822 (+17.5%) | OK |
| `akita_fixed_signer_guild_consensus` | akita | 5523 B | 6334 B | +811 (+14.7%) | OK |
| `akita_arc58_nfd_plugin` | akita | 4042 B | 4709 B | +667 (+16.5%) | OK |
| `akita_inference_plugin` | akita | 2672 B | 3290 B | +618 (+23.1%) | OK |
| `akita_staking_pool` | akita | 13472 B | 14088 B | +616 (+4.6%) | OK |
| `akita_locked_token_guild_consensus` | akita | 3282 B | 3831 B | +549 (+16.7%) | OK |
| `akita_staking` | akita | 7302 B | 7741 B | +439 (+6.0%) | OK |
| `akita_revenue_manager_plugin` | akita | 5218 B | 5568 B | +350 (+6.7%) | OK |
| `akita_marketplace` | akita | 5753 B | 6081 B | +328 (+5.7%) | OK |
| `akita_marketplace_plugin` | akita | 2650 B | 2969 B | +319 (+12.0%) | OK |
| `akita_abstracted_account` | akita | 8923 B | 9213 B | +290 (+3.3%) | OK |
| `akita_auction_plugin` | akita | 3809 B | 4099 B | +290 (+7.6%) | OK |
| `akita_poll_plugin_contract` | akita | 998 B | 1258 B | +260 (+26.1%) | OK |
| `akita_rewards_plugin` | akita | 2580 B | 2822 B | +242 (+9.4%) | OK |
| `akita_raffle_factory` | akita | 3751 B | 3982 B | +231 (+6.2%) | OK |
| `akita_meta_plugin` | akita | 4075 B | 4305 B | +230 (+5.6%) | OK |
| `akita_arc58_guild_factory` | akita | 2421 B | 2602 B | +181 (+7.5%) | OK |
| `akita_arc58_dao_plugin` | akita | 1547 B | 1727 B | +180 (+11.6%) | OK |
| `akita_hyper_swap_plugin` | akita | 1314 B | 1489 B | +175 (+13.3%) | OK |
| `akita_sunset_contract` | akita | 696 B | 869 B | +173 (+24.9%) | OK |
| `akita_staking_plugin` | akita | 1852 B | 2016 B | +164 (+8.9%) | OK |
| `akita_merkle_asset_gate` | akita | 769 B | 918 B | +149 (+19.4%) | OK |
| `akita_inference_network` | akita | 6894 B | 7039 B | +145 (+2.1%) | OK |
| `akita_update_akita_dao_plugin` | akita | 2809 B | 2951 B | +142 (+5.1%) | OK |
| `akita_merkle_address_gate` | akita | 696 B | 836 B | +140 (+20.1%) | OK |
| `akita_sunset_plugin` | akita | 522 B | 646 B | +124 (+23.8%) | OK |
| `akita_raffle_plugin` | akita | 4300 B | 4421 B | +121 (+2.8%) | OK |
| `akita_prize_box_factory` | akita | 2150 B | 2270 B | +120 (+5.6%) | OK |
| `akita_poll_factory` | akita | 4305 B | 4405 B | +100 (+2.3%) | OK |
| `akita_guild_consensus_factory` | akita | 1399 B | 1496 B | +97 (+6.9%) | OK |
| `akita_social_moderation` | akita | 1525 B | 1620 B | +95 (+6.2%) | OK |
| `akita_subscriptions_plugin` | akita | 4794 B | 4886 B | +92 (+1.9%) | OK |
| `akita_moderator_activity_gate` | akita | 801 B | 877 B | +76 (+9.5%) | OK |
| `akita_social_activity_gate` | akita | 756 B | 831 B | +75 (+9.9%) | OK |
| `akita_akita_referrer_gate` | akita | 803 B | 877 B | +74 (+9.2%) | OK |
| `akita_poll_gate` | akita | 572 B | 646 B | +74 (+12.9%) | OK |
| `akita_social_plugin` | akita | 7915 B | 7989 B | +74 (+0.9%) | OK |
| `akita_subscription_gate` | akita | 1599 B | 1669 B | +70 (+4.4%) | OK |
| `akita_governance_participation_gate` | akita | 791 B | 860 B | +69 (+8.7%) | OK |
| `akita_social_follower_index_gate` | akita | 739 B | 808 B | +69 (+9.3%) | OK |
| `akita_asset_gate` | akita | 712 B | 779 B | +67 (+9.4%) | OK |
| `akita_guild_plugin` | akita | 5564 B | 5626 B | +62 (+1.1%) | OK |
| `akita_social_follower_count_gate` | akita | 736 B | 797 B | +61 (+8.3%) | OK |
| `akita_social_moderator_gate` | akita | 718 B | 778 B | +60 (+8.4%) | OK |
| `akita_social_impact_gate` | akita | 670 B | 728 B | +58 (+8.7%) | OK |
| `akita_hyper_swap` | akita | 4056 B | 4114 B | +58 (+1.4%) | OK |
| `akita_wallet_factory_sunset_contract` | akita | 1112 B | 1167 B | +55 (+4.9%) | OK |
| `akita_abstracted_account_mbr` | akita | 312 B | 366 B | +54 (+17.3%) | OK |
| `akita_gate_plugin` | akita | 481 B | 531 B | +50 (+10.4%) | OK |
| `akita_nfd_gate` | akita | 702 B | 748 B | +46 (+6.6%) | OK |
| `akita_meta` | akita | 5209 B | 5255 B | +46 (+0.9%) | OK |
| `akita_social_impact` | akita | 3146 B | 3186 B | +40 (+1.3%) | OK |
| `akita_staking_amount_gate` | akita | 982 B | 1014 B | +32 (+3.3%) | OK |
| `akita_pay_plugin` | akita | 2478 B | 2509 B | +31 (+1.3%) | OK |
| `akita_arc58_dao_types` | akita | 962 B | 988 B | +26 (+2.7%) | OK |
| `akita_asa_manager_plugin` | akita | 749 B | 775 B | +26 (+3.5%) | OK |
| `akita_subscription_streak_gate` | akita | 1840 B | 1862 B | +22 (+1.2%) | OK |
| `akita_auction` | akita | 8521 B | 8539 B | +18 (+0.2%) | OK |
| `akita_dual_stake_plugin` | akita | 620 B | 634 B | +14 (+2.3%) | OK |
| `akita_self_optin_plugin` | akita | 428 B | 441 B | +13 (+3.0%) | OK |
| `akita_secp256r1_passkey` | akita | 119 B | 129 B | +10 (+8.4%) | OK |
| `akita_arc58_agent_revoker` | akita | 115 B | 122 B | +7 (+6.1%) | OK |
| `akita_test_proxy_rekey_plugin` | akita | 189 B | 193 B | +4 (+2.1%) | OK |
| `akita_ed25519_passkey` | akita | 108 B | 111 B | +3 (+2.8%) | OK |
| `akita_staking_power_gate` | akita | 862 B | 860 B | -2 (-0.2%) | OK |
| `akita_social_graph` | akita | 2609 B | 2607 B | -2 (-0.1%) | OK |
| `akita_prize_box` | akita | 595 B | 593 B | -2 (-0.3%) | OK |
| `akita_optin_plugin` | akita | 288 B | 284 B | -4 (-1.4%) | OK |
| `akita_abstracted_account_update_stub` | akita | 53 B | 48 B | -5 (-9.4%) | OK |
| `akita_arc58_agent_probe_plugin` | akita | 291 B | 285 B | -6 (-2.1%) | OK |
| `akita_escrow` | akita | 185 B | 177 B | -8 (-4.3%) | OK |
| `akita_test_close_out_plugin` | akita | 245 B | 234 B | -11 (-4.5%) | OK |
| `akita_arc58_nfd_registry_mock` | akita | 513 B | 500 B | -13 (-2.5%) | OK |
| `akita_nfd_root_gate` | akita | 936 B | 921 B | -15 (-1.6%) | OK |
| `akita_escrow_factory` | akita | 1416 B | 1401 B | -15 (-1.1%) | OK |
| `akita_arc58_nfd_instance_mock` | akita | 722 B | 705 B | -17 (-2.4%) | OK |
| `akita_staking_pool_plugin` | akita | 2698 B | 2679 B | -19 (-0.7%) | OK |
| `akita_abstracted_account_factory` | akita | 3618 B | 3598 B | -20 (-0.6%) | OK |
| `akita_abstracted_account_balance_reader` | akita | 283 B | 255 B | -28 (-9.9%) | OK |
| `akita_arc58_social_claim` | akita | 2697 B | 2667 B | -30 (-1.1%) | OK |
| `akita_poll` | akita | 2349 B | 2317 B | -32 (-1.4%) | OK |
| `akita_haystack_router_plugin` | akita | 932 B | 897 B | -35 (-3.8%) | OK |
| `akita_auction_factory` | akita | 4867 B | 4830 B | -37 (-0.8%) | OK |
| `akita_arc58_dao_proposal_validator` | akita | 4073 B | 4016 B | -57 (-1.4%) | OK |
| `akita_listing` | akita | 3326 B | 3249 B | -77 (-2.3%) | OK |
| `akita_rewards` | akita | 5243 B | 5127 B | -116 (-2.2%) | OK |
| `akita_staking_pool_factory` | akita | 3972 B | 3769 B | -203 (-5.1%) | OK |
| `akita_gate` | akita | 3320 B | 3104 B | -216 (-6.5%) | OK |
| `akita_welcome_plugin` | akita | 1310 B | 1081 B | -229 (-17.5%) | OK |
| `akita_raffle` | akita | 8151 B | 7813 B | -338 (-4.1%) | OK |
| `akita_collectible_variations` | akita | 8022 B | 6664 B | -1358 (-16.9%) | OK |

## `xgov` vs. Puya (legacy AVM v10 artifacts)

The baseline of these contracts uses Puya (legacy AVM v10 artifacts), not Puya `O2`, so they are listed separately from the Puya `O2` table below.

| Contract ID | Category | Puya (legacy AVM v10 artifacts) Bytes | `rust-avm` Bytes | Byte Delta | `algod` |
|---|---|---:|---:|---:|---|
| `xgov_subscriber_app_mock` | xgov | 157 B | 156 B | -1 (-0.6%) | OK |
| `xgov_council` | xgov | 620 B | 611 B | -9 (-1.5%) | OK |
| `xgov_proposal` | xgov | 4217 B | 4162 B | -55 (-1.3%) | OK |
| `xgov_registry` | xgov | 5481 B | 5297 B | -184 (-3.4%) | OK |
| `xgov_registry_mock` | xgov | 7389 B | 7147 B | -242 (-3.3%) | OK |

## `reti` vs. TEALScript

The baseline of these contracts uses TEALScript, not Puya `O2`, so they are listed separately from the Puya `O2` table below.

| Contract ID | Category | TEALScript Bytes | `rust-avm` Bytes | Byte Delta | `algod` |
|---|---|---:|---:|---:|---|
| `reti_staking_pool` | reti | 4573 B | 3947 B | -626 (-13.7%) | OK |
| `reti_validator_registry` | reti | 6327 B | 5015 B | -1312 (-20.7%) | OK |

## Per-Contract Comparison

| Contract ID | Category | Puya `O2` Bytes | `rust-avm` Bytes | Byte Delta | `algod` |
|---|---|---:|---:|---:|---|
| `awst_native_array` | awst | 93 B | 434 B | +341 (+366.7%) | OK |
| `arrays_static_size` | arrays | 1206 B | 1470 B | +264 (+21.9%) | OK |
| `lsig_args_complex` | logicsig | 858 B | 1058 B | +200 (+23.3%) | OK |
| `reg_numeric_encode_round_trips` | regression | 317 B | 487 B | +170 (+53.6%) | OK |
| `arc4_types_mutation` | arc4 | 1055 B | 1199 B | +144 (+13.6%) | OK |
| `arrays_immutable` | arrays | 4235 B | 4372 B | +137 (+3.2%) | OK |
| `mutable_native_contract` | arrays | 1011 B | 1143 B | +132 (+13.1%) | OK |
| `storage_state_mutations` | storage | 650 B | 781 B | +131 (+20.2%) | OK |
| `examples_struct_in_box` | examples | 152 B | 253 B | +101 (+66.4%) | OK |
| `reg_leftover_branch` | reg_g | 391 B | 483 B | +92 (+23.5%) | OK |
| `mutable_native_case3` | arrays | 657 B | 741 B | +84 (+12.8%) | OK |
| `storage_local_map_account_struct` | storage | 364 B | 445 B | +81 (+22.3%) | OK |
| `examples_box_storage` | examples | 3292 B | 3371 B | +79 (+2.4%) | OK |
| `storage_global_map_account_struct` | storage | 296 B | 371 B | +75 (+25.3%) | OK |
| `lsig_args_complex_no_val` | logicsig | 645 B | 712 B | +67 (+10.4%) | OK |
| `arc4_types_mutable_params` | arc4 | 4 B | 67 B | +63 (+1575.0%) | OK |
| `mutable_call_me` | c2c_f | 414 B | 472 B | +58 (+14.0%) | OK |
| `cf_loop_else` | control_flow | 148 B | 202 B | +54 (+36.5%) | OK |
| `typed_itxn_abi_call_txn_caller` | c2c_f | 419 B | 472 B | +53 (+12.6%) | OK |
| `primitives_stubs_biguint` | primitives | 18 B | 69 B | +51 (+283.3%) | OK |
| `awst_emit` | awst | 361 B | 407 B | +46 (+12.7%) | OK |
| `awst_static_bytes` | awst | 210 B | 254 B | +44 (+21.0%) | OK |
| `typed_abi_call_txn_caller` | c2c_f | 453 B | 491 B | +38 (+8.4%) | OK |
| `examples_voting` | examples_g | 1397 B | 1433 B | +36 (+2.6%) | OK |
| `arc4_dynamic_arrays` | arc4 | 1064 B | 1093 B | +29 (+2.7%) | OK |
| `mutable_native_case2` | arrays | 742 B | 765 B | +23 (+3.1%) | OK |
| `examples_amm` | examples_g | 974 B | 997 B | +23 (+2.4%) | OK |
| `reg_box_read_forwarding` | regression | 923 B | 941 B | +18 (+2.0%) | OK |
| `reg_jira_ak_752` | reg_g | 102 B | 120 B | +18 (+17.6%) | OK |
| `arrays_unused_opt_allowed` | arrays | 230 B | 246 B | +16 (+7.0%) | OK |
| `arc4_types_tuples` | arc4 | 4 B | 20 B | +16 (+400.0%) | OK |
| `arc_56` | arc4 | 869 B | 885 B | +16 (+1.8%) | OK |
| `arc4_encode_decode` | arc4 | 4 B | 19 B | +15 (+375.0%) | OK |
| `large_box_array_uint64` | large_box | 372 B | 387 B | +15 (+4.0%) | OK |
| `deploy_template_variables` | deploy | 162 B | 177 B | +15 (+9.3%) | OK |
| `deploy_debug` | deploy | 344 B | 359 B | +15 (+4.4%) | OK |
| `mutable_native_fixed_dyn` | arrays | 308 B | 321 B | +13 (+4.2%) | OK |
| `comp_circular_a` | composition | 201 B | 214 B | +13 (+6.5%) | OK |
| `comp_circular_b` | composition | 201 B | 214 B | +13 (+6.5%) | OK |
| `stress_statically_failing_ops` | stress_g | 4828 B | 4841 B | +13 (+0.3%) | OK |
| `intrinsics_application` | intrinsics | 139 B | 151 B | +12 (+8.6%) | OK |
| `arc4_types_array` | arc4 | 465 B | 476 B | +11 (+2.4%) | OK |
| `storage_local_map_uint64` | storage | 356 B | 366 B | +10 (+2.8%) | OK |
| `reg_jira_241` | reg_g | 54 B | 64 B | +10 (+18.5%) | OK |
| `basics_log` | basics | 115 B | 124 B | +9 (+7.8%) | OK |
| `storage_state_proxies` | storage | 240 B | 249 B | +9 (+3.8%) | OK |
| `intrinsics_asset` | intrinsics | 220 B | 229 B | +9 (+4.1%) | OK |
| `examples_auction` | examples_g | 420 B | 427 B | +7 (+1.7%) | OK |
| `examples_merkle` | examples | 159 B | 165 B | +6 (+3.8%) | OK |
| `reg_biguint_opt` | regression | 101 B | 107 B | +6 (+5.9%) | OK |
| `arc4_conversions_reference` | arc4 | 294 B | 300 B | +6 (+2.0%) | OK |
| `storage_local_map_bytes` | storage | 462 B | 468 B | +6 (+1.3%) | OK |
| `reg_div_identity_fold_uint64` | regression | 30 B | 35 B | +5 (+16.7%) | OK |
| `arc4_signature_two` | arc4 | 272 B | 277 B | +5 (+1.8%) | OK |
| `examples_global_state` | examples | 365 B | 369 B | +4 (+1.1%) | OK |
| `compile_large_program` | compile_f | 70 B | 74 B | +4 (+5.7%) | OK |
| `cf_with_reentrancy` | control_flow | 205 B | 208 B | +3 (+1.5%) | OK |
| `reg_bool_only` | regression | 157 B | 160 B | +3 (+1.9%) | OK |
| `storage_state_totals` | storage | 13 B | 16 B | +3 (+23.1%) | OK |
| `arc4_types_address` | arc4 | 14 B | 16 B | +2 (+14.3%) | OK |
| `stress_sched_param_swap` | stress_g | 33 B | 35 B | +2 (+6.1%) | OK |
| `reg_teal_switch_inlining` | reg_g | 13 B | 15 B | +2 (+15.4%) | OK |
| `reg_bytes_slice_negative_start` | regression | 36 B | 37 B | +1 (+2.8%) | OK |
| `examples_local_state_with_offsets` | examples | 250 B | 251 B | +1 (+0.4%) | OK |
| `intrinsics_scratch_slots` | intrinsics | 77 B | 78 B | +1 (+1.3%) | OK |
| `intrinsics_scratch_slots_2` | intrinsics | 77 B | 78 B | +1 (+1.3%) | OK |
| `itxn_field_tuple_assignment` | txns_f | 509 B | 510 B | +1 (+0.2%) | OK |
| `dynamic_itxn_verifier` | txns_f | 62 B | 63 B | +1 (+1.6%) | OK |
| `stress_sched_loop_mut` | stress_g | 36 B | 37 B | +1 (+2.8%) | OK |
| `examples_hello_world` | examples | 18 B | 18 B | 0 (0.0%) | OK |
| `basics_simple` | basics | 4 B | 4 B | 0 (0.0%) | OK |
| `basics_less_simple` | basics | 72 B | 72 B | 0 (0.0%) | OK |
| `basics_koopman` | basics | 5 B | 5 B | 0 (0.0%) | OK |
| `basics_constants_address` | basics | 43 B | 43 B | 0 (0.0%) | OK |
| `basics_constants_bytes` | basics | 72 B | 72 B | 0 (0.0%) | OK |
| `basics_module_consts` | basics | 46 B | 46 B | 0 (0.0%) | OK |
| `basics_unassigned_expression` | basics | 53 B | 53 B | 0 (0.0%) | OK |
| `basics_size_of` | basics | 35 B | 35 B | 0 (0.0%) | OK |
| `primitives_numeric_upcasts` | primitives | 4 B | 4 B | 0 (0.0%) | OK |
| `primitives_biguint_binary_ops` | primitives | 4 B | 4 B | 0 (0.0%) | OK |
| `primitives_bytes_ops` | primitives | 4 B | 4 B | 0 (0.0%) | OK |
| `primitives_stubs_bytes` | primitives | 49 B | 49 B | 0 (0.0%) | OK |
| `primitives_reinterpret_cast` | primitives | 60 B | 60 B | 0 (0.0%) | OK |
| `cf_conditional_expressions` | control_flow | 53 B | 53 B | 0 (0.0%) | OK |
| `cf_conditional_expressions_literals` | control_flow | 4 B | 4 B | 0 (0.0%) | OK |
| `cf_contains` | control_flow | 4 B | 4 B | 0 (0.0%) | OK |
| `cf_callsub` | control_flow | 16 B | 16 B | 0 (0.0%) | OK |
| `cf_inlining` | control_flow | 2 B | 2 B | 0 (0.0%) | OK |
| `reg_conditional_expression_order` | regression | 17 B | 17 B | 0 (0.0%) | OK |
| `reg_uint64_triple_overflow_fold` | regression | 23 B | 23 B | 0 (0.0%) | OK |
| `reg_biguint_const_divzero` | regression | 15 B | 15 B | 0 (0.0%) | OK |
| `reg_biguint_triple_overflow_fold` | regression | 128 B | 128 B | 0 (0.0%) | OK |
| `reg_large_biguint` | regression | 77 B | 77 B | 0 (0.0%) | OK |
| `reg_extract_fold_oob` | regression | 15 B | 15 B | 0 (0.0%) | OK |
| `reg_replace_fold_oob` | regression | 18 B | 18 B | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_bytes` | regression | 12 B | 12 B | 0 (0.0%) | OK |
| `reg_getbit_fold_oob_uint64` | regression | 11 B | 11 B | 0 (0.0%) | OK |
| `reg_setbit_fold_oob_uint64` | regression | 22 B | 22 B | 0 (0.0%) | OK |
| `reg_shift_fold_oob` | regression | 11 B | 11 B | 0 (0.0%) | OK |
| `reg_xor_identity_fold_biguint` | regression | 33 B | 33 B | 0 (0.0%) | OK |
| `tuples_comparisons` | tuples | 28 B | 28 B | 0 (0.0%) | OK |
| `tuples_struct_by_name` | tuples | 80 B | 80 B | 0 (0.0%) | OK |
| `reg_tuple_slice_end` | regression | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_return_param_rebind` | regression | 4 B | 4 B | 0 (0.0%) | OK |
| `examples_arc_28` | examples | 146 B | 146 B | 0 (0.0%) | OK |
| `abi_routing_custom_approval2` | arc4 | 11 B | 11 B | 0 (0.0%) | OK |
| `abi_routing_custom_approval3` | arc4 | 2 B | 2 B | 0 (0.0%) | OK |
| `abi_routing_minimal` | arc4 | 29 B | 29 B | 0 (0.0%) | OK |
| `arc4_signature_one` | arc4 | 71 B | 71 B | 0 (0.0%) | OK |
| `arc4_types_bool_eval` | arc4 | 10 B | 10 B | 0 (0.0%) | OK |
| `arc4_types_dynamic_string_array` | arc4 | 70 B | 70 B | 0 (0.0%) | OK |
| `arc4_types_mutable_params2` | arc4 | 35 B | 35 B | 0 (0.0%) | OK |
| `arc4_types_string` | arc4 | 31 B | 31 B | 0 (0.0%) | OK |
| `arc4_types_structs2` | arc4 | 8 B | 8 B | 0 (0.0%) | OK |
| `arc4_numeric_comparisons` | arc4 | 4 B | 4 B | 0 (0.0%) | OK |
| `examples_local_state` | examples | 240 B | 240 B | 0 (0.0%) | OK |
| `storage_global_map_uint64` | storage | 287 B | 287 B | 0 (0.0%) | OK |
| `reg_itxn_box_optimization_barrier` | regression | 33 B | 33 B | 0 (0.0%) | OK |
| `intrinsics_optimizations` | intrinsics | 358 B | 358 B | 0 (0.0%) | OK |
| `intrinsics_overloaded` | intrinsics | 17 B | 17 B | 0 (0.0%) | OK |
| `intrinsics_edverify` | intrinsics | 22 B | 22 B | 0 (0.0%) | OK |
| `intrinsics_scratch_slots_3` | intrinsics | 4 B | 4 B | 0 (0.0%) | OK |
| `intrinsics_avm_11` | intrinsics | 109 B | 109 B | 0 (0.0%) | OK |
| `intrinsics_avm_12` | intrinsics | 250 B | 250 B | 0 (0.0%) | OK |
| `reg_op_variant_extract` | regression | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_op_variant_substring` | regression | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_op_variant_gaid` | regression | 6 B | 6 B | 0 (0.0%) | OK |
| `reg_op_variant_gload_t` | regression | 7 B | 7 B | 0 (0.0%) | OK |
| `reg_op_variant_gload_i` | regression | 8 B | 8 B | 0 (0.0%) | OK |
| `reg_op_variant_txn_array` | regression | 13 B | 13 B | 0 (0.0%) | OK |
| `reg_op_variant_gtxn` | regression | 7 B | 7 B | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_group` | regression | 14 B | 14 B | 0 (0.0%) | OK |
| `reg_op_variant_gtxn_array_index` | regression | 14 B | 14 B | 0 (0.0%) | OK |
| `reg_scratch_store_order` | regression | 20 B | 20 B | 0 (0.0%) | OK |
| `lsig_always_allow` | logicsig | 4 B | 4 B | 0 (0.0%) | OK |
| `lsig_dont_use_this` | logicsig | 70 B | 70 B | 0 (0.0%) | OK |
| `autosalt_default_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | OK |
| `autosalt_unsalted_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | OK |
| `autosalt_salted_contract` | autosalt | 34 B | 34 B | 0 (0.0%) | OK |
| `autosalt_default_contract_v12` | autosalt | 35 B | 35 B | 0 (0.0%) | OK |
| `autosalt_unsalted_contract_v12` | autosalt | 35 B | 35 B | 0 (0.0%) | OK |
| `autosalt_default_sig` | autosalt | 7 B | 7 B | 0 (0.0%) | OK |
| `autosalt_no_salt_sig` | autosalt | 4 B | 4 B | 0 (0.0%) | OK |
| `autosalt_force_salt_sig` | autosalt | 7 B | 7 B | 0 (0.0%) | OK |
| `autosalt_default_sig_v12` | autosalt | 7 B | 7 B | 0 (0.0%) | OK |
| `autosalt_no_salt_sig_v12` | autosalt | 4 B | 4 B | 0 (0.0%) | OK |
| `autosalt_force_salt_sig_v12` | autosalt | 7 B | 7 B | 0 (0.0%) | OK |
| `itxn_c2c_greeter` | txns_f | 285 B | 285 B | 0 (0.0%) | OK |
| `compile_always_approve_sig` | compile_f | 4 B | 4 B | 0 (0.0%) | OK |
| `compile_hello_tmpl` | compile_f | 146 B | 146 B | 0 (0.0%) | OK |
| `compile_hello_prfx` | compile_f | 146 B | 146 B | 0 (0.0%) | OK |
| `reg_itxn_aliasing_fields` | regression | 88 B | 88 B | 0 (0.0%) | OK |
| `comp_inheritance_ggp` | composition | 40 B | 40 B | 0 (0.0%) | OK |
| `comp_inheritance_gp` | composition | 40 B | 40 B | 0 (0.0%) | OK |
| `comp_inheritance_parent` | composition | 71 B | 71 B | 0 (0.0%) | OK |
| `comp_inheritance_child` | composition | 70 B | 70 B | 0 (0.0%) | OK |
| `stress_ssa2` | stress_g | 34 B | 34 B | 0 (0.0%) | OK |
| `stress_sched_op_prefix` | stress_g | 12 B | 12 B | 0 (0.0%) | OK |
| `stress_sched_const_prefix` | stress_g | 15 B | 15 B | 0 (0.0%) | OK |
| `stress_sched_local_var` | stress_g | 16 B | 16 B | 0 (0.0%) | OK |
| `stress_sched_var_right` | stress_g | 16 B | 16 B | 0 (0.0%) | OK |
| `stress_sched_frame_mut` | stress_g | 15 B | 15 B | 0 (0.0%) | OK |
| `stress_sched_deep_shuffle` | stress_g | 32 B | 32 B | 0 (0.0%) | OK |
| `stress_sched_duped_local` | stress_g | 18 B | 18 B | 0 (0.0%) | OK |
| `stress_sched_int_local` | stress_g | 44 B | 44 B | 0 (0.0%) | OK |
| `stress_sched_scratch_shuffle` | stress_g | 16 B | 16 B | 0 (0.0%) | OK |
| `stress_sched_scratch_barrier` | stress_g | 22 B | 22 B | 0 (0.0%) | OK |
| `stress_sched_callsub_barrier` | stress_g | 31 B | 31 B | 0 (0.0%) | OK |
| `stress_brute_force_rotation` | stress_g | 4 B | 4 B | 0 (0.0%) | OK |
| `stress_bug_load_store` | stress_g | 45 B | 45 B | 0 (0.0%) | OK |
| `stress_dup2_opt_bug` | stress_g | 18 B | 18 B | 0 (0.0%) | OK |
| `awst_logical_fold_non_bool` | stress_g | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_inlined_constant_branch` | reg_g | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_inlined_constant_branch_loop` | reg_g | 43 B | 43 B | 0 (0.0%) | OK |
| `reg_unobserved_write_stale_read` | reg_g | 26 B | 26 B | 0 (0.0%) | OK |
| `reg_issue_194` | reg_g | 4 B | 4 B | 0 (0.0%) | OK |
| `reg_issue_491_parent` | reg_g | 37 B | 37 B | 0 (0.0%) | OK |
| `reg_issue_491_orphan` | reg_g | 13 B | 13 B | 0 (0.0%) | OK |
| `reg_issue_491_child` | reg_g | 37 B | 37 B | 0 (0.0%) | OK |
| `primitives_chained_assignment` | primitives | 52 B | 51 B | -1 (-1.9%) | OK |
| `reg_div_identity_fold_biguint` | regression | 33 B | 32 B | -1 (-3.0%) | OK |
| `large_box_dynamic_offset_last` | large_box | 618 B | 617 B | -1 (-0.2%) | OK |
| `intrinsics_immediate_variants` | intrinsics | 152 B | 151 B | -1 (-0.7%) | OK |
| `tuples_named` | tuples | 333 B | 331 B | -2 (-0.6%) | OK |
| `itxn_loop` | txns_f | 175 B | 173 B | -2 (-1.1%) | OK |
| `compile_hello_other_constants` | compile_f | 212 B | 210 B | -2 (-0.9%) | OK |
| `examples_hello_world_arc4` | examples | 82 B | 79 B | -3 (-3.7%) | OK |
| `primitives_stubs_uint64` | primitives | 15 B | 12 B | -3 (-20.0%) | OK |
| `cf_match_counter` | control_flow | 39 B | 36 B | -3 (-7.7%) | OK |
| `cf_inlining_never_returns` | control_flow | 36 B | 33 B | -3 (-8.3%) | OK |
| `reg_never_returns_inlining` | regression | 36 B | 33 B | -3 (-8.3%) | OK |
| `arc4_contract` | arc4 | 60 B | 57 B | -3 (-5.0%) | OK |
| `reg_jira_142` | regression | 43 B | 40 B | -3 (-7.0%) | OK |
| `reg_box_read_box_len_existence_check` | regression | 52 B | 49 B | -3 (-5.8%) | OK |
| `reg_box_read_cache` | regression | 97 B | 94 B | -3 (-3.1%) | OK |
| `intrinsics_logged_errors` | intrinsics | 301 B | 298 B | -3 (-1.0%) | OK |
| `intrinsics_avm_12_v0` | intrinsics | 46 B | 43 B | -3 (-6.5%) | OK |
| `intrinsics_avm_12_v1` | intrinsics | 46 B | 43 B | -3 (-6.5%) | OK |
| `reg_branch_to_proto` | regression | 164 B | 161 B | -3 (-1.8%) | OK |
| `lsig_check_compiled_sig` | logicsig | 76 B | 73 B | -3 (-3.9%) | OK |
| `autosalt_salted_contract_v12` | autosalt | 38 B | 35 B | -3 (-7.9%) | OK |
| `group_side_effects_app_call` | txns_f | 55 B | 52 B | -3 (-5.5%) | OK |
| `typed_abi_call_txn_contract` | c2c_f | 242 B | 239 B | -3 (-1.2%) | OK |
| `compile_hello_base` | compile_f | 132 B | 129 B | -3 (-2.3%) | OK |
| `reg_wrong_import_location` | regression | 53 B | 50 B | -3 (-5.7%) | OK |
| `awst_ops_should_be_mutated` | stress_g | 73 B | 70 B | -3 (-4.1%) | OK |
| `reg_issue_434` | reg_g | 76 B | 73 B | -3 (-3.9%) | OK |
| `awst_serialized_references` | awst | 107 B | 103 B | -4 (-3.7%) | OK |
| `storage_global_map_bytes` | storage | 393 B | 389 B | -4 (-1.0%) | OK |
| `group_side_effects_expecting` | txns_f | 176 B | 172 B | -4 (-2.3%) | OK |
| `itxn_asset_transfer` | txns_f | 107 B | 103 B | -4 (-3.7%) | OK |
| `cf_nested_loops` | control_flow | 184 B | 179 B | -5 (-2.7%) | OK |
| `large_box_dynamic_offset_first` | large_box | 630 B | 625 B | -5 (-0.8%) | OK |
| `large_box_struct_array_bool` | large_box | 890 B | 885 B | -5 (-0.6%) | OK |
| `large_box_struct_array_uint64` | large_box | 535 B | 530 B | -5 (-0.9%) | OK |
| `itxn_array_access` | txns_f | 183 B | 178 B | -5 (-2.7%) | OK |
| `intrinsics_transaction` | intrinsics | 667 B | 661 B | -6 (-0.9%) | OK |
| `comp_diamond_gp` | composition | 75 B | 69 B | -6 (-8.0%) | OK |
| `comp_diamond_base1` | composition | 107 B | 101 B | -6 (-5.6%) | OK |
| `comp_diamond_base2` | composition | 107 B | 101 B | -6 (-5.6%) | OK |
| `comp_diamond_derived` | composition | 175 B | 169 B | -6 (-3.4%) | OK |
| `basics_literals` | basics | 80 B | 73 B | -7 (-8.8%) | OK |
| `awst_itxn_compose_hello` | txns_f | 260 B | 253 B | -7 (-2.7%) | OK |
| `lsig_pre_approved_sale` | logicsig | 113 B | 105 B | -8 (-7.1%) | OK |
| `compile_hello` | compile_f | 163 B | 155 B | -8 (-4.9%) | OK |
| `awst_logical_fold_or_identity` | stress_g | 23 B | 15 B | -8 (-34.8%) | OK |
| `intrinsics_avm_13` | intrinsics | 229 B | 220 B | -9 (-3.9%) | OK |
| `cf_control_op_simplification` | control_flow | 33 B | 23 B | -10 (-30.3%) | OK |
| `large_box_dynamic_offset_middle` | large_box | 661 B | 651 B | -10 (-1.5%) | OK |
| `reg_never_returns_fstack` | regression | 112 B | 101 B | -11 (-9.8%) | OK |
| `reg_uint64_overflow_fold` | regression | 19 B | 7 B | -12 (-63.2%) | OK |
| `lsig_args_simple` | logicsig | 149 B | 137 B | -12 (-8.1%) | OK |
| `comp_everything` | composition | 343 B | 331 B | -12 (-3.5%) | OK |
| `primitives_string_ops` | primitives | 141 B | 128 B | -13 (-9.2%) | OK |
| `stress_too_many_permutations` | stress_g | 65 B | 51 B | -14 (-21.5%) | OK |
| `arc4_types_reference_types` | arc4 | 29 B | 14 B | -15 (-51.7%) | OK |
| `comp_simplish` | composition | 617 B | 602 B | -15 (-2.4%) | OK |
| `arc4_types_structs` | arc4 | 43 B | 27 B | -16 (-37.2%) | OK |
| `large_box_nested` | large_box | 533 B | 517 B | -16 (-3.0%) | OK |
| `arc4_types_dynamic_bytes` | arc4 | 145 B | 128 B | -17 (-11.7%) | OK |
| `examples_calculator` | examples | 247 B | 229 B | -18 (-7.3%) | OK |
| `stress_unssa_no_inlining` | stress_g | 319 B | 301 B | -18 (-5.6%) | OK |
| `stress_ssa` | stress_g | 142 B | 123 B | -19 (-13.4%) | OK |
| `reg_issue_118` | reg_g | 99 B | 80 B | -19 (-19.2%) | OK |
| `itxn_named_tuple` | txns_f | 142 B | 121 B | -21 (-14.8%) | OK |
| `arc4_types_uint_overflow` | arc4 | 174 B | 151 B | -23 (-13.2%) | OK |
| `examples_tictactoe` | examples | 557 B | 532 B | -25 (-4.5%) | OK |
| `arc4_types_bool` | arc4 | 130 B | 100 B | -30 (-23.1%) | OK |
| `itxn_contract` | txns_f | 1117 B | 1087 B | -30 (-2.7%) | OK |
| `reg_router_override_non_noop_oca` | regression | 121 B | 90 B | -31 (-25.6%) | OK |
| `reg_box_bool_array_append_read` | regression | 776 B | 742 B | -34 (-4.4%) | OK |
| `tuples_nested` | tuples | 1391 B | 1356 B | -35 (-2.5%) | OK |
| `primitives_augmented_assignment` | primitives | 214 B | 177 B | -37 (-17.3%) | OK |
| `stress_unssa` | stress_g | 238 B | 197 B | -41 (-17.2%) | OK |
| `primitives_bytes_backed_ops` | primitives | 106 B | 61 B | -45 (-42.5%) | OK |
| `arrays_uint64` | arrays | 1619 B | 1574 B | -45 (-2.8%) | OK |
| `primitives_unary` | primitives | 53 B | 4 B | -49 (-92.5%) | OK |
| `mutable_native_case1` | arrays | 814 B | 765 B | -49 (-6.0%) | OK |
| `primitives_stubs_string` | primitives | 154 B | 103 B | -51 (-33.1%) | OK |
| `itxn_assignment` | txns_f | 328 B | 274 B | -54 (-16.5%) | OK |
| `tuples_support` | tuples | 247 B | 191 B | -56 (-22.7%) | OK |
| `reg_slot_allocation_inlining` | regression | 146 B | 90 B | -56 (-38.4%) | OK |
| `large_box_struct_multiple_array_uint64` | large_box | 1156 B | 1099 B | -57 (-4.9%) | OK |
| `large_box_nested_item` | large_box | 1393 B | 1333 B | -60 (-4.3%) | OK |
| `cf_iteration_tuple` | control_flow | 407 B | 343 B | -64 (-15.7%) | OK |
| `cf_iteration_urange` | control_flow | 721 B | 657 B | -64 (-8.9%) | OK |
| `stress_undefined_phi_args` | stress_g | 88 B | 24 B | -64 (-72.7%) | OK |
| `avm_types_in_abi` | arc4 | 336 B | 271 B | -65 (-19.3%) | OK |
| `tuples_storage` | tuples | 420 B | 351 B | -69 (-16.4%) | OK |
| `cf_match_contract` | control_flow | 418 B | 333 B | -85 (-20.3%) | OK |
| `cf_conditional_execution` | control_flow | 224 B | 129 B | -95 (-42.4%) | OK |
| `typed_abi_call_logger` | c2c_f | 1430 B | 1335 B | -95 (-6.6%) | OK |
| `abi_routing_custom_approval` | arc4 | 223 B | 125 B | -98 (-43.9%) | OK |
| `marketplace_imm_struct` | examples_g | 1196 B | 1098 B | -98 (-8.2%) | OK |
| `marketplace_mut_struct` | examples_g | 1196 B | 1098 B | -98 (-8.2%) | OK |
| `cf_iteration_indexable` | control_flow | 587 B | 482 B | -105 (-17.9%) | OK |
| `marketplace_tups` | examples_g | 1222 B | 1098 B | -124 (-10.1%) | OK |
| `mutable_abi_call` | c2c_f | 1995 B | 1863 B | -132 (-6.6%) | OK |
| `primitives_fixed_bytes_abi` | primitives | 264 B | 122 B | -142 (-53.8%) | OK |
| `primitives_boolean_binary_ops` | primitives | 238 B | 95 B | -143 (-60.1%) | OK |
| `dynamic_itxn_group` | txns_f | 611 B | 445 B | -166 (-27.2%) | OK |
| `arc4_types_numeric` | arc4 | 257 B | 88 B | -169 (-65.8%) | OK |
| `cf_enumeration` | control_flow | 353 B | 183 B | -170 (-48.2%) | OK |
| `arrays_immutable_init` | arrays | 244 B | 64 B | -180 (-73.8%) | OK |
| `arc4_conversions_check` | arc4 | 625 B | 421 B | -204 (-32.6%) | OK |
| `arc4_validation` | arc4 | 1220 B | 1008 B | -212 (-17.4%) | OK |
| `awst_itxn_compose_algo` | txns_f | 635 B | 327 B | -308 (-48.5%) | OK |
| `abi_routing_contract` | arc4 | 1838 B | 1461 B | -377 (-20.5%) | OK |
| `comp_circular_factory` | composition | 510 B | 84 B | -426 (-83.5%) | OK |
| `reg_op_variant_replace` | regression | 539 B | 4 B | -535 (-99.3%) | OK |
| `primitives_fixed_bytes_ops` | primitives | 801 B | 197 B | -604 (-75.4%) | OK |
| `compile_factory` | compile_f | 2511 B | 1476 B | -1035 (-41.2%) | OK |
| `typed_abi_call_greeter` | c2c_f | 5049 B | 3580 B | -1469 (-29.1%) | OK |
| `arc4_conversions` | arc4 | 2382 B | 466 B | -1916 (-80.4%) | OK |
| `typed_itxn_abi_call_greeter` | c2c_f | 5199 B | 1317 B | -3882 (-74.7%) | OK |
| `reg_concat_fold_overflow` | regression | 5026 B | 47 B | -4979 (-99.1%) | OK |
| `devportal_box_storage` | devportal | — | 1544 B | — | OK |
| `devportal_arc4_types` | devportal | — | 1415 B | — | OK |
| `abi_call_ergonomics` | c2c_f | — | 940 B | — | OK |
| `devportal_local_state` | devportal | — | 856 B | — | OK |
| `devportal_inner_transactions` | devportal_f | — | 810 B | — | OK |
| `intrinsics_txn_schema_getters` | intrinsics | — | 781 B | — | OK |
| `devportal_global_state` | devportal | — | 751 B | — | OK |
| `storage_box_api` | storage | — | 651 B | — | OK |
| `devportal_crypto_ops` | devportal | — | 621 B | — | OK |
| `devportal_local_state_map` | devportal | — | 477 B | — | OK |
| `devportal_abimethod_options` | devportal | — | 436 B | — | OK |
| `devportal_group_transactions` | devportal_f | — | 406 B | — | OK |
| `devportal_op_budget` | devportal | — | 382 B | — | OK |
| `devportal_global_state_map` | devportal | — | 344 B | — | OK |
| `devportal_logged_errors` | devportal | — | 334 B | — | OK |
| `basics_mylib` | basics | — | 269 B | — | OK |
| `devportal_arc4_client` | devportal_f | — | 233 B | — | OK |
| `devportal_reject_version` | devportal | — | 227 B | — | OK |
| `devportal_events` | devportal | — | 218 B | — | OK |
| `devportal_reference_box` | devportal | — | 213 B | — | OK |
| `devportal_control_flow_if_else` | devportal | — | 207 B | — | OK |
| `devportal_control_flow_match` | devportal | — | 176 B | — | OK |
| `devportal_reference_app` | devportal | — | 147 B | — | OK |
| `devportal_self_payment` | devportal_f | — | 121 B | — | OK |
| `devportal_subsidize_app_call` | devportal_f | — | 115 B | — | OK |
| `devportal_control_flow_for_loops` | devportal | — | 110 B | — | OK |
| `devportal_reference_account_asset` | devportal | — | 107 B | — | OK |
| `devportal_reference_account_app` | devportal | — | 106 B | — | OK |
| `devportal_control_flow_while` | devportal | — | 90 B | — | OK |
| `devportal_lsig_with_args_voucher` | devportal_f | — | 88 B | — | OK |
| `devportal_lsig_with_args_mixed` | devportal_f | — | 85 B | — | OK |
| `devportal_reference_asset` | devportal | — | 83 B | — | OK |
| `devportal_contract_options_state` | devportal | — | 82 B | — | OK |
| `devportal_contract_options_scratch` | devportal | — | 79 B | — | OK |
| `devportal_reference_account` | devportal | — | 78 B | — | OK |
| `devportal_lsig_with_args_unsafe` | devportal_f | — | 70 B | — | OK |
| `devportal_lsig_with_args_escrow` | devportal_f | — | 66 B | — | OK |
| `devportal_contract_options_name` | devportal | — | 49 B | — | OK |
| `devportal_contract_options_avm12` | devportal | — | 46 B | — | OK |
| `onchain_arc4_copy_in_state` | onchain_inline | — | 46 B | — | OK |
| `onchain_bytes_validation` | onchain_inline | — | 28 B | — | OK |
| `onchain_subroutine_param_overwrite` | onchain_inline | — | 27 B | — | OK |
| `onchain_biguint_from_to_bytes` | onchain_inline | — | 18 B | — | OK |
| `onchain_ignored_value` | onchain_inline | — | 11 B | — | OK |
| `basics_constants_non_utf8` | basics | — | 8 B | — | OK |
| `onchain_tuple_element_mutation` | onchain_inline | — | 4 B | — | OK |
| `onchain_arc4_tuple_element_mutation` | onchain_inline | — | 4 B | — | OK |
