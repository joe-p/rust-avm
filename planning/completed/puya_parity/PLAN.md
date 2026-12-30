# Puya Feature, Example & Test Parity Plan (`tests/puya_parity`)

## 1. Objective & Scope

Achieve full feature and behavioral parity between `rust-avm` (`rustc_codegen_avm` MIR → TEAL v11+) and the Algorand Puya compiler test & example suite in [`tests/references/puya`](../../../tests/references/puya), implemented incrementally in **7 phases (Phases A–G)**.

- **Total Puya contract surface analyzed:** **141 directories** (`13` top-level `examples/`, `24` `examples/devportal/`, `95` feature `test_cases/`, `1` `test_cases/regression_tests/` containing `47` files, `8` `test_cases_awst/`) plus **7 inline onchain contracts** (`148` distinct contract targets), backed by **114** LocalNet onchain test suites.
- **Continuous comparison from Phase A onward:** Starting in **Phase A**, build and maintain an automated comparison script/test comparing assembled bytecode size (`/v2/teal/compile`), TEAL instruction count, and LocalNet execution opcode budget for every contract in `tests/puya_parity/` against `tests/references/puya/**/out_O2/*.teal`. Every subsequent phase (B–G) extends this suite so bytecode size, opcode count, and runtime budget parity are tracked continuously rather than deferred to the end.

---

## 2. Repository Layout & Engineering Conventions

### 2.1 Directory Structure (`tests/puya_parity/`)

Mirror Puya's hierarchy under `tests/puya_parity/` so every Rust contract has an obvious 1-to-1 correspondence with its Puya counterpart:

```text
tests/puya_parity/
├── examples/              # 13 top-level showcase contracts (merkle, calculator, amm, auction, voting, ...)
├── devportal/             # 24 official DevPortal guide contracts
├── test_cases/            # 95 feature & compiler test contracts
│   └── regression_tests/  # 47 targeted optimizer/codegen regression contracts
├── test_cases_awst/       # 8 backend/IR edge-case contracts
└── onchain_inline/        # 7 contracts that live inline in tests/references/puya/tests/onchain/
```

### 2.2 Fast Build & Workspace Policy
- **Single-file fixtures by default:** Where a Puya test case is a single contract/module, store it as a standalone `#![no_std]` `.rs` file (or folder of `.rs` files) compiled by a dedicated Cargo integration test (`crates/cargo-avm/tests/puya_parity.rs`) using a shared `CARGO_TARGET_DIR` (`target/avm-puya-parity-target`) so `core`, `compiler_builtins`, and `avm-sdk` compile once and each parity contract compiles in ~50 ms.
- **Multi-crate / multi-module cases:** Contracts requiring multiple files or child contracts (`typed_abi_call`, `compile`, `circular_dependency`, `marketplace_demo`, etc.) live as self-contained crates under `tests/puya_parity/...` with their own `[workspace]` table and are listed in root `Cargo.toml`'s `workspace.exclude` (or compiled via the parity harness outside the root workspace) so host `cargo clippy` / `cargo test` remain fast and host-only.
- **Zero external crates in SDK/macros:** `avm-sdk` and `avm-macros` remain strictly free of external `crates.io` dependencies so every parity build works with `cargo-avm build --offline`.
- **Clean crate boundary (migration note):** The former `avm-teal-ir` crate stayed independent of `rustc_private`; it was removed in Phase 5 of the Puya IR migration (`planning/completed/puya_ir/PLAN.md`). The current backend lowers MIR to Puya IR and delegates optimization/codegen to the vendored `puya-*` crates.

### 2.3 Idiomatic Rust Translation & Benchmark Fidelity Policy
- **Python-specific mechanics → Idiomatic Rust:** Python class inheritance and C3 MRO (`inheritance`, `diamond_mro`, `simplish`, `everything`, `circular_dependency`) translate to idiomatic Rust traits, default trait methods, struct composition, generics, and multi-module crates rather than emulating Python MRO.
- **Faithful 1-to-1 contract scoping:** Match each Rust fixture to the exact single Puya `Contract` paired in `tests/puya_parity/manifest.tsv` (never bundle multiple Python contract classes behind `Txn.num_app_args` branches when comparing against a single `out_O2/*.teal`), and port all methods of shared abstract base classes (e.g. `IterationTestBase`) so size comparisons stay apples-to-apples.
- **Match Puya's inlining annotations:** Do **not** add artificial `#[inline(never)]` to Rust parity helpers unless the Puya Python source explicitly uses `@subroutine(inline=False)` or recursion; `rustc_codegen_avm` faithfully respects `#[inline(never)]` via Puya IR subroutine inline hints (`inline = Some(false)`), which would otherwise inflate benchmark deltas.
- **Align `manifest.tsv` `required_ops` to `out_O2`:** Assert on runtime or side-effecting ops that survive Puya `O2`, not constant expressions that both Puya `O2` and `rust-avm`'s SCCP fold away.
- **Out-of-scope Puya internals (skipped):** Puya/Python-only host tests (`test_mypy_behaviour.py`, `test_puyapy_ls.py`, `test_puya_service.py`, `test_pytypes.py`, `test_cattrs.py`, `test_ts_code_gen.py`, `test_stableset.py`, `test_graph_algorithms.py`) and Python-typing-only diagnostics in `tests/test_expected_output/*.test` that Rust's type/borrow checker already enforces natively.
- **Applicable diagnostics & unit tests:** AVM-specific compile-time rejections from `tests/test_expected_output/*.test` (invalid ARC-4 types, invalid scratch slot reservations, invalid box/storage keys, invalid itxn fields, invalid logged error prefixes, statically failing ops) map to `crates/cargo-avm/tests/validation_errors.rs`, `crates/rustc_codegen_avm/src/puya_backend/validation.rs`, and `avm-sdk` unit tests.

### 2.4 Verification Bar for Every Phase
Before closing any phase:
1. `cargo +nightly-2026-12-27 build`
2. `cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings`
3. `cargo +nightly-2026-12-27 test --offline` (including parity compile tests and `rustc_codegen_avm` Puya IR/gap/validation unit tests)
4. Verify emitted `.teal` compiles cleanly via `algod` (`tests/localnet/verify_teal.sh` / `/v2/teal/compile`) and passes LocalNet execution checks matching Puya's `tests/onchain/` where LocalNet is available.
5. Run the automated Puya vs. `rust-avm` comparison harness across all contracts ported so far, recording assembled bytecode size (`/v2/teal/compile`), TEAL instruction count, and LocalNet execution opcode budget against `tests/references/puya/**/out_O2/*.teal`.

---

## 3. Phased Implementation Roadmap

### Phase A: Core Contracts, Primitives & Control Flow
**Categories covered:** Cat 1 (Basics, Constants & Literals), Cat 2 (Scalars, `BigUInt`, `Bytes`, `FixedBytes` & `String`), Cat 3 (Control Flow, Loops & Subroutines) + early showcase `examples/merkle`.

#### Compiler / SDK / Macro Deliverables
- **`avm-sdk` & `rustc_codegen_avm` primitives:**
  - Complete `UInt512` (`BigUInt`) operations: `b+`, `b-`, `b*`, `b/`, `b%`, `b&`, `b|`, `b^`, `b~`, comparisons, `from_u64`, `from_bytes`, `to_bytes`, `u64` ↔ `UInt512` upcasts, and `BigUInt` overflow/length checks.
  - Complete `Bytes` operations: slicing/substrings (`extract`/`extract3`/`substring`/`substring3`), indexing (`getbyte`/`setbyte`), `getbit`/`setbit`, bitwise ops (`b&`, `b|`, `b^`, `b~`), `concat`, `len`, `bzero`, `from_hex`/`from_base32`/`from_base64`, non-UTF-8 byte literals.
  - Add `FixedBytes<const N: usize>` (fixed-length byte arrays backed by AVM `bytes` with compile-time/runtime length guarantees, bitwise ops, concat, indexing, slicing).
  - Complete `AvmString` (`String`) operations: concat, equality, slicing/byte conversion, UTF-8 literal helpers.
  - Add `size_of::<T>()` helper for fixed AVM/ARC-4 types and zero-cost reinterpret/checked byte-length validation (`Address::from_bytes` 32 B check, etc.).
  - Support unary ops (`!`, bitwise NOT `~`, `b~`) and sub-64-bit integer widening/narrowing without `debug_assert!` `u128` traps.
- **`rustc_codegen_avm` Puya IR lowering / gap passes:**
  - Ensure `log` accepts arbitrary `Bytes`/numeric/string conversions cleanly; discarded expression side effects are preserved without leaving dead values on the stack.
  - Support `u64` ranges, `enumerate`, `contains`, nested loops, recursion/reentrancy, `#[inline(always)]`/`#[inline(never)]`, and parameter reassignment.
  - Port early constant-folding soundness guardrails (`statically_failing_ops` + numeric/bit/extract/replace/shift OOB regression guards).
- **Parity & comparison harness (built in Phase A, expanded in Phases B–G):**
  - Create `crates/cargo-avm/tests/puya_parity.rs` with shared `CARGO_TARGET_DIR` (`target/avm-puya-parity-target`) and cache invalidation.
  - Build an automated comparison script/test comparing assembled bytecode size (`/v2/teal/compile`), TEAL instruction count, and LocalNet execution opcode budget for every contract in `tests/puya_parity/` against `tests/references/puya/**/out_O2/*.teal`, emitting a rolling markdown benchmark report.

#### Contracts to Port (`tests/puya_parity/`)
- [x] **Examples (4):** `examples/hello_world`, `examples/hello_world_arc4`, `examples/calculator`, `examples/merkle`
- [x] **DevPortal (1):** `devportal/control_flow`
- [x] **Test cases — Basics (10):** `simple`, `less_simple`, `koopman`, `mylib`, `constants` (`address_constant`, `byte_constants`, `non_utf8`), `module_consts`, `literals`, `log`, `unassigned_expression`, `size_of`
- [x] **Test cases — Primitives (12):** `unary`, `boolean_binary_ops`, `numeric_upcasts`, `biguint_binary_ops`, `bytes_ops`, `bytes_backed_ops`, `fixed_bytes_ops`, `string_ops`, `stubs` (`biguint`, `bytes`, `string`, `uint64`), `reinterpret_cast`, `augmented_assignment`, `chained_assignment`
- [x] **Test cases — Control Flow (12):** `conditional_execution`, `conditional_expressions`, `match`, `nested_loops`, `loop_else`, `iteration` (`iterate_indexable`, `iterate_tuple`, `iterate_urange`), `enumeration`, `contains`, `callsub`, `with_reentrancy`, `inlining`, `control_op_simplification`
- [x] **AWST (1):** `test_cases_awst/static_bytes`
- [x] **Inline onchain (4):** `test_ignored_value`, `test_biguint_from_to_bytes`, `test_bytes_validation`, `test_subroutine_parameter_overwrite`
- [x] **Incremental regressions (21):** `bool_only`, `bytes_slice_negative_start`, `conditional_expression_order`, `never_returns`, `numeric_encode_round_trips`, `uint64_overflow_fold`, `uint64_triple_overflow_fold`, `biguint_const_divzero`, `biguint_opt`, `biguint_triple_overflow_fold`, `large_biguint`, `concat_fold_overflow`, `extract_fold_oob`, `replace_fold_oob`, `getbit_fold_oob_bytes`, `getbit_fold_oob_uint64`, `setbit_fold_oob_uint64`, `shift_fold_oob`, `div_identity_fold_uint64`, `div_identity_fold_biguint`, `xor_identity_fold_biguint`

---

### Phase B: Tuples, Native Structs & Arrays
**Categories covered:** Cat 4 (Tuples, Native Structs & Arrays — value & mutable semantics) + showcase `examples/tictactoe`.

#### Compiler / SDK / Macro Deliverables
- **Tuples & nested aggregates (`rustc_codegen_avm`):**
  - Full SROA + packed-bytes lowering for arbitrary nested tuples and structs (including empty tuples `()`, single-element tuples `(T,)`, structs containing arrays/tuples/dynamic `Bytes`/`String`).
  - Lexicographical tuple comparisons (`==`, `!=`, `<`, `<=`, `>`, `>=`) with short-circuit evaluation order.
  - Struct disambiguation across modules (canonical paths rather than bare type names).
- **Native Arrays (`avm-sdk` + `rustc_codegen_avm`):**
  - `FixedArray<T, const N: usize>` (static-size native array supporting fixed and dynamic elements).
  - `Array<T>` / `AvmVec<T>` (mutable dynamic-length array with `push`/`pop`/`extend`/index get & set/slice/iteration/copy).
  - `ImmutableArray<T>` (value-semantic array with `append`/`pop`/concat/bit-packed `bool` elements).
  - Reference-like mutable passing (`&mut Array<T>`, `&mut Struct`) via copy-in/copy-out lowering across subroutines, including nested field & element mutations (`s.arr[i] = v`, `s.inner.x = v`).

#### Contracts to Port (`tests/puya_parity/`)
- [x] **Examples (1):** `examples/tictactoe`
- [x] **Test cases (5):** `tuple_support` (`nested_tuples`, `tuple_comparisons`, `tuple_storage`, `tuple_support`), `named_tuples`, `struct_by_name`, `array` (`immutable`, `immutable_init`, `static_size`, `uint64`, `unused_opt_allowed`), `mutable_native_types` (`case1_with_tups`, `case2_with_immutable_struct`, `case3_with_mutable_struct`, `contract`, `fixed_array_dynamic_elements`; ABI/itxn sub-files completed in Phases C & F)
- [x] **AWST (2):** `test_cases_awst/native_array`, `test_cases_awst/serialized_references`
- [x] **Inline onchain (1):** `test_tuple_element_mutation`
- [x] **Incremental regressions (3):** `tuple_slice_end`, `return_param_rebind`, `slot_allocation_inlining`

---

### Phase C: Full ARC-4 ABI, ARC-56 Metadata & ARC-28 Events
**Categories covered:** Cat 5 (ARC-4 Types, Encoding, Routing, Validation & ARC-56) and Cat 9 (ARC-28 Events).

#### Compiler / SDK / Macro Deliverables
- **Complete ARC-4 Type System (`avm-sdk` + `avm-macros`):**
  - Fixed-width ARC-4 integers `arc4::UInt<const BITS: usize>` (or `UInt8`..`UInt512` multiples of 8) and `arc4::UFixed<const BITS: usize, const M: usize>`, including cross-width numeric comparisons and overflow checks.
  - Bit-packed `arc4::Bool` inside ARC-4 structs, tuples, and static/dynamic arrays (`getbit`/`setbit` packing of consecutive booleans per ARC-4 spec).
  - Dynamic ARC-4 containers: `arc4::DynamicBytes`, `arc4::String`, `arc4::StaticArray<T, N>`, `arc4::DynamicArray<T>` (both static-element and dynamic-element head/tail offset tables), `arc4::Tuple<...>`, and `#[avm::arc4_struct]` supporting mixed static + dynamic fields with automatic head/tail offset encoding, decoding, and in-place field/element mutation.
  - Bidirectional `arc4_encode` / `arc4_decode` and native ↔ ARC-4 conversions.
  - Strict ABI input validation (exact byte lengths, valid bool values `0x00`/`0x80`, monotonic/in-bounds dynamic tail pointers, length prefix checks).
- **Routing & Contract Options (`avm-macros` + `rustc_codegen_avm`):**
  - Full `#[avm::method(...)]` attributes: `name = "..."`, `allow_actions = [...]`, `create = "allow" | "require" | "disallow"`, `readonly = true`, `default_args(...)` (preserving the Phase A+ hoisted `OnCompletion`/`ApplicationID` checks and `pushbytess` + `match` dispatch structure).
  - Full `#[avm::bare(...)]` attributes (`allow_actions`, `create`).
  - Full `#[avm::contract(...)]` options: `name = "..."`, `avm_version = 11|12|13`, custom `approval_program` override alongside generated ABI router.
  - Support native AVM types (`u64`, `bool`, `Bytes`, `String`, `UInt512`, `Address`, `AssetId`, `AppId`) directly in `#[avm::method]` signatures.
- **ARC-28 Events (`avm-macros` + `avm-sdk`):**
  - `#[avm::event]` / `avm::emit(event)` computing the 4-byte `SHA-512/256("Name(t1,t2)")` prefix at compile time and logging `prefix || arc4_encode(fields)` for both ARC-4 and native structs.
- **Complete ARC-56 JSON Emission (`rustc_codegen_avm/src/arc56.rs`):**
  - Emit full `structs`, `events`, `methods` (actions, readonly, default arguments, returns), `state` schema, `bareActions`, `sourceInfo`, and `scratchVariables`.

#### Contracts to Port (`tests/puya_parity/`)
- [x] **Examples (1):** `examples/arc_28`
- [x] **DevPortal (4):** `devportal/abimethod_options`, `devportal/arc4_types`, `devportal/contract_options`, `devportal/events`
- [x] **Test cases (11):** `abi_routing` (`contract`, `custom_approval`, `minimal`), `arc4_contract`, `arc4_signature`, `arc4_types` (all 16 files), `arc4_dynamic_arrays`, `arc4_encode_decode`, `arc4_conversions` (`contract`, `reference`), `arc4_numeric_comparisons`, `arc4_validation`, `arc_56`, `avm_types_in_abi`
- [x] **AWST (1):** `test_cases_awst/emit`
- [x] **Inline onchain (2):** `test_arc4_copy_in_state`, `test_arc4_tuple_element_mutation`
- [x] **Incremental regressions (2):** `router_override_non_noop_oca`, `jira_142`

---

### Phase D: Full On-Chain Storage & Large (>4 KB) Box Operations
**Categories covered:** Cat 6 (Global State, Local State & Box Storage).

#### Compiler / SDK / Macro Deliverables
- **Global & Local State (`avm-sdk` + `avm-macros`):**
  - `GlobalMap<K, V>` and `LocalMap<K, V>` with optional key prefixes, `get`, `maybe` (`get_ex`), `get_or`, `set`, `delete`, `contains`, `length`.
  - Explicit `state_totals` contract option (`global_uints`, `global_bytes`, `local_uints`, `local_bytes`) reflected in ARC-56 state schema.
  - Storage proxies (`&GlobalState<T>`, `&LocalState<T>`, `&Box<T>`, `&BoxMap<K, V>`, `&GlobalMap<K, V>`, `&LocalMap<K, V>`) passable into subroutines and returning computed keys/accounts.
  - Support storing any ARC-4 or native struct/tuple/array in GlobalState, LocalState, and Box storage.
- **Box Storage & Large Box (>4 KB) Operations (`avm-sdk` + `rustc_codegen_avm`):**
  - Single-key `Box<T>` and low-level `BoxRef` (`create`, `resize`, `splice`, `extract`, `replace`, `get`, `put`, `delete`, `maybe`, `length`).
  - **In-place >4 KB Box mutation:** Direct field and array-element reads/writes/appends on nested structs & arrays stored in boxes exceeding the 4096-byte AVM stack limit using `box_extract`, `box_replace`, `box_splice`, and `box_resize` (updating ARC-4 dynamic tail offsets in-place when dynamic fields resize).
- **Box optimizer awareness (`puya_backend/gap.rs` / Puya optimizer):**
  - Sound box-read caching / forwarding with mutation & `itxn_submit` optimization barriers.

#### Contracts to Port (`tests/puya_parity/`)
- [x] **Examples (4):** `examples/global_state`, `examples/local_state` (`local_state_contract`, `local_state_with_offsets`), `examples/box_storage`, `examples/struct_in_box`
- [x] **DevPortal (3):** `devportal/global_state`, `devportal/local_state`, `devportal/box_storage`
- [x] **Test cases (6):** `global_map`, `local_map`, `state_totals`, `state_proxies`, `state_mutations`, `large_box_operations` (all 9 files)
- [x] **Incremental regressions (5):** `box_bool_array_append_read`, `box_read_box_len_existence_check`, `box_read_cache`, `box_read_forwarding`, `itxn_box_optimization_barrier`

---

### Phase E: AVM Intrinsics, Crypto, Ledger Queries, Resource References & AVM 11–13
**Categories covered:** Cat 7 (AVM Intrinsics, Crypto, Ledger Queries, Resource References & AVM Versions 11–13).

#### Compiler / SDK / Macro Deliverables
- **Full Ledger & Transaction Field Coverage (`avm-sdk` + `rustc_codegen_avm`):**
  - Complete `Account` (`balance`, `min_balance`, `auth_address`, `total_num_uint`, `total_num_byte_slice`, `total_extra_app_pages`, `total_apps_created`, `total_apps_opted_in`, `total_assets_created`, `total_assets`, `total_boxes`, `total_box_bytes`, `is_opted_in_app`, `is_opted_in_asset`, `asset_balance`, `asset_frozen`).
  - Complete `Asset` (`total`, `decimals`, `default_frozen`, `unit_name`, `name`, `url`, `metadata_hash`, `manager`, `reserve`, `freeze`, `clawback`, `creator`, `balance`, `frozen`).
  - Complete `Application` (`id`, `address`, `approval_program`, `clear_state_program`, `global_num_uint`, `global_num_byte_slice`, `local_num_uint`, `local_num_byte_slice`, `extra_program_pages`, `creator`, `version`).
  - Complete `Txn` / `GTxn` fields and array fields (`accounts`, `assets`, `applications`, `application_args`, `logs`, `approval_program_pages`, `clear_state_program_pages`), plus automatic immediate-vs-stack variant selection (`txna`/`txnas`, `gtxn`/`gtxns`, `gtxna`/`gtxnas`, `extract`/`extract3`, `replace2`/`replace3`, `substring`/`substring3`, `gaid`/`gaids`, `gload`/`gloads`).
- **Budget, Errors, Versioning & Scratch Slots:**
  - `ensure_budget(required_budget, fee_source)` op-up helper (spawning minimal noop inner app calls when `global OpcodeBudget < required`).
  - `logged_assert(cond, code, msg)` / `logged_err(...)` emitting `ERR:<code/msg>` logs before `err` (ARC-65 / Puya logged-error format).
  - `reject_version` (`txn RejectVersion` / contract version guards).
  - Scratch slot reservations (`#[avm::contract(scratch_slots = ...)]` + `scratch::load` / `scratch::store` with conflict checking against compiler-used scratch slots).
- **Crypto & AVM 11 / 12 / 13 Opcodes (`rustc_codegen_avm` + `avm-sdk`):**
  - All crypto ops (`sha256`, `sha512_256`, `sha3_256`, `keccak256`, `ed25519verify`, `ed25519verify_bare`, `ecdsa_verify`, `ecdsa_pk_decompress`, `ecdsa_pk_recover`, `vrf_verify`, `ec_add`, `ec_scalar_mul`, `ec_pairing_check`, `ec_multi_scalar_mul`, `ec_subgroup_check`, `ec_map_to`).
  - AVM 11: `online_stake`, `mimc`.
  - AVM 12: `falcon_verify`, `txn RejectVersion`, `app_params_get AppVersion`.
  - AVM 13: `sha512`, `poseidon2` (supported through the Puya IR/AVMOp mapping; verify emitted TEAL widths/source maps against `algod`).

#### Contracts to Port (`tests/puya_parity/`)
- [x] **DevPortal (10):** `devportal/crypto_ops`, `devportal/op_budget`, `devportal/logged_errors`, `devportal/reject_version`, `devportal/reference_account`, `devportal/reference_account_app`, `devportal/reference_account_asset`, `devportal/reference_app`, `devportal/reference_asset`, `devportal/reference_box`
- [x] **Test cases (10):** `application`, `asset`, `transaction`, `intrinsics` (`immediate_variants`, `optimizations`, `overloaded`), `edverify`, `logged_errors`, `scratch_slots`, `avm_11`, `avm_12`, `avm_13`
- [x] **Incremental regressions (3):** `op_variant_selection` (all 10 sub-contracts), `scratch_store_order`, `branch_to_proto`

---

### Phase F: Group Transactions, Inner Transactions, C2C ABI Calls, LogicSigs & Composition
**Categories covered:** Cat 8 (Group Txns, Inner Txns & C2C), Cat 10 (LogicSigs, Template Vars, Autosalt & Debug), Cat 11 (Composition & Multi-Module).

#### Compiler / SDK / Macro Deliverables
- **Group Transactions (`avm-sdk` + `avm-macros`):**
  - Typed `gtxn::PaymentTransaction`, `gtxn::AssetTransferTransaction`, `gtxn::AssetConfigTransaction`, `gtxn::AssetFreezeTransaction`, `gtxn::ApplicationCallTransaction`, `gtxn::KeyRegistrationTransaction`, `gtxn::Transaction` as first-class `#[avm::method]` parameters (decoded from preceding group indices per ARC-4 transaction-argument spec, with `TypeEnum` assertions).
  - Cross-transaction group reads (`gaid`/`gaids`, `gload`/`gloads`, `gloadss`).
- **Inner Transactions & Typed C2C (`avm-sdk` + `avm-macros`):**
  - Typed builders & result handles for all 6 inner transaction types (`itxn::Payment`, `itxn::AssetConfig`, `itxn::AssetTransfer`, `itxn::AssetFreeze`, `itxn::ApplicationCall`, `itxn::KeyRegistration`), supporting `submit()`, grouped `submit_txns(...)`, and dynamic `itxn_next` composition across branches/loops (`itxn_compose`).
  - Typed C2C ABI call helpers/macros (`arc4::abi_call` / `itxn::abi_call`) encoding method selector + args (including accompanying inner txn args), submitting inner app calls, and decoding `itxn LastLog` return values.
  - Factory / `compile_contract` pattern: embedding compiled child approval/clear bytecode (with optional template-variable substitution) into a parent factory contract via `cargo-avm` / build-time artifact inclusion.
- **Logic Signatures & Deployment Features (`avm-macros` + `rustc_codegen_avm` + `cargo-avm`):**
  - `#[avm::logicsig]` entrypoint emitting a standalone `.teal` program (no approval/clear split) with typed `arg`/`args` decoding & ARC-4 validation.
  - `template_var::<T>("NAME")` lowering to TEAL `int TMPL_NAME` / `byte TMPL_NAME` and ARC-56 `templateVariables` metadata.
  - AVM v13 autosalting option (`autosalt = true|false`).
  - Debug source-map parity check (`test_cases/debug`).
- **Composition & Multi-Module Patterns:**
  - Idiomatic Rust trait/module/composition equivalents for `inheritance`, `diamond_mro`, `circular_dependency`, `simplish`, `everything`.

#### Contracts to Port (`tests/puya_parity/`)
- [x] **DevPortal (6):** `devportal/group_transactions`, `devportal/inner_transactions`, `devportal/arc4_client`, `devportal/lsig_with_args`, `devportal/self_payment`, `devportal/subsidize_app_call`
- [x] **Test cases — Txns & C2C (9):** `group_side_effects`, `inner_transactions` (8 files), `inner_transactions_assignment`, `dynamic_itxn_group`, `typed_abi_call`, `typed_abi_call_txn`, `typed_itxn_abi_call`, `typed_itxn_abi_call_txn`, `compile` (`apps`, `factory`) + remaining `mutable_native_types/{abi_call,itxn_abi_call}`
- [x] **Test cases — LogicSigs & Deploy (4):** `logic_signature` (5 files), `template_variables`, `autosalt`, `debug`
- [x] **Test cases — Composition (5):** `inheritance`, `diamond_mro` (trait composition), `circular_dependency`, `simplish`, `everything`
- [x] **AWST (1):** `test_cases_awst/itxn_compose`
- [x] **Incremental regressions (3 files):** `itxn_aliasing_fields`, `wrong_import_location`, `wrong_import_location__sub`

---

### Phase G: Compiler Stress, Remaining Regressions & Real-World End-to-End Applications
**Categories covered:** Cat 12 (Remaining Optimizer/Stack-Scheduling Stress & Regressions) and Cat 13 (Full Real-World Applications).

#### Compiler / Optimizer Deliverables
- Harden the MIR → Puya IR lowering and gap passes against all Puya SSA/phi-web, deep stack-permutation, load/store aliasing, and branch-elimination stress cases (Puya's optimizer now owns stack scheduling/aliasing passes).
- Close remaining Phase A+ per-contract size gaps surfaced by the benchmark report:
  - Cross-block / loop-carried evaluation-stack scheduling (`examples_merkle`, `cf_nested_loops`, `cf_loop_else`).
  - `select`-based clamped slicing and constant-arg inlining through `FrameDig` (`primitives_stubs_bytes`, `reg_bytes_slice_negative_start`).
  - Deeper `UInt512` / `Arc4UInt128` round-trip folding (`reg_numeric_encode_round_trips`, `primitives_stubs_biguint`).
  - Reused-literal `itob` + `concat` folding into `bytecblock` (`basics_log`).
- Ensure `statically_failing_ops` and remaining `tests/test_expected_output/*.test` AVM-specific validation cases have matching compile-fail tests in `crates/cargo-avm/tests/validation_errors.rs`.
- Complete all remaining real-world showcase contracts and verify full end-to-end flows on LocalNet.

#### Contracts to Port (`tests/puya_parity/`)
- [x] **Real-World Showcase Examples (4):**
  - `examples/auction` (116L — timed auction, payments, refunds, ASA transfer)
  - `examples/voting` (255L — boxes, Ed25519 verification, dynamic arrays, bitpacking, timestamps)
  - `examples/amm` (365L — Constant Product AMM: `BigUInt`/`sqrt`, ASA creation/opt-in/transfer inner txns, group txns)
  - `test_cases/marketplace_demo` (3 variants: immutable struct, mutable struct, tuples — `BoxMap`, payments, ASA transfers)
- [x] **Compiler/Optimizer Stress (10):** `ssa`, `ssa2`, `unssa` (`contract`, `no_inlining`), `undefined_phi_args`, `stack_scheduling` (13 sub-contracts), `stress_tests` (`brute_force_rotation_search`), `too_many_permutations`, `bug_load_store_load_store`, `dup2_optimization_bug`, `statically_failing_ops`
- [x] **AWST Optimizer Edge Cases (3):** `logical_fold_non_bool`, `logical_fold_or_identity`, `ops_should_be_mutated`
- [x] **Remaining Regressions (10):** `inlined_constant_branch`, `leftover_branch`, `teal_switch_inlining`, `unobserved_write_stale_read`, `issue_118`, `issue_194`, `issue_434`, `issue_491`, `jira_241`, `jira_ak_752` (completing all 47 files in `regression_tests/`)

---

## 4. Continuous Comparison & Benchmarking Harness (Phases A–G)

Introduced in **Phase A** and updated incrementally at the end of every phase:
- **Automated comparison script/test:** Compares every contract in `tests/puya_parity/` against its corresponding `tests/references/puya/**/out_O2/*.teal` artifact on three metrics:
  1. **Assembled bytecode size** (bytes returned by `algod` `/v2/teal/compile` for approval and clear programs).
  2. **TEAL instruction count** (non-comment, non-label executable ops).
  3. **LocalNet execution opcode budget** (live execution / dryrun opcode cost for matching onchain test invocations).
- **Rolling benchmark report:** `tests/puya_parity/compare.py` generates/updates the on-demand markdown report (`BENCHMARKS.md` at the repository root) summarizing per-contract deltas (`rust-avm` vs. Puya `O2`) so optimization opportunities in `puya_backend/gap.rs`, the Puya optimizer, and `rustc_codegen_avm` lowering stay visible.
- **Phase A+ milestone (80 tracked, 70 paired, 80/80 `algod` OK):** **12,865 B** vs. Puya `O2` **13,101 B** (**-1.8%**), **3,643** vs. **3,642** TEAL ops (**+0.0%**).
- **Phase B milestone (103 tracked, 92 paired, 103/103 `algod` OK):** **33,987 B** vs. Puya `O2` **27,577 B** (**+23.2%**), **15,907** vs. **12,383** TEAL ops (**+28.5%**); optimized down to **-9.0%** overall after Phase B Waves 1–4.
- **Phase C milestone (149 tracked, 129 paired, 149/149 `algod` OK):** **36,167 B** vs. Puya `O2` **40,036 B** (**-9.7%**), **17,085** vs. **18,506** TEAL ops (**-7.7%**). Highlights: `arc4_validation` 900 B vs. 1,220 B (-26.2%), `arc4_dynamic_arrays` 885 B vs. 1,064 B (-16.8%), `abi_routing_contract` 1,491 B vs. 1,838 B (-18.9%), `arc4_types_mutation` 657 B vs. 1,055 B (-37.7%), `arc4_signature_one` 68 B vs. 71 B (-4.2%), `avm_types_in_abi` 325 B vs. 336 B (-3.3%), `reg_router_override_non_noop_oca` 93 B vs. 121 B (-23.1%), and exact 0.0% size parity on `arc4_types_dynamic_string_array` (70 B), `arc4_types_mutable_params2` (35 B), `arc4_types_structs2` (8 B), `arc4_types_tuples` (4 B), and `arc4_numeric_comparisons` (4 B). Remaining Phase C optimization headroom (`awst_emit`, `arc4_signature_two`, `arc4_types_reference_types`) is tracked in [`PHASE_C_OPTIMIZATION_PLAN.md`](PHASE_C_OPTIMIZATION_PLAN.md).
- **Phase D milestone (182 tracked, 157 paired, 182/182 `algod` OK):** **47,546 B** vs. Puya `O2` **56,065 B** (**-15.2%**), **27,150** vs. **28,158** TEAL ops (**-3.6%**). Highlights: `reg_box_bool_array_append_read` 614 B vs. 776 B (-20.9%), `examples_local_state_with_offsets` 210 B vs. 250 B (-16.0%), `storage_global_map_bytes` 337 B vs. 393 B (-14.2%), `reg_itxn_box_optimization_barrier` 31 B vs. 33 B (-6.1%), `storage_local_map_bytes` 438 B vs. 462 B (-5.2%), `reg_box_read_box_len_existence_check` 50 B vs. 52 B (-3.8%), `large_box_struct_multiple_array_uint64` 1,149 B vs. 1,156 B (-0.6%), and `large_box_nested` 531 B vs. 533 B (-0.4%), with all remaining large-box contracts within +0.9%–+5.8% of Puya `O2` (except `large_box_nested_item` +37.1% and `reg_box_read_forwarding` +30.8% where full-struct dynamic-element box fallbacks leave straightforward optimization headroom).
- **Phase E milestone (220 tracked, 185 paired, 220/220 `algod` OK):** **50,559 B** vs. Puya `O2` **59,579 B** (**-15.1%**), **28,657** vs. **29,627** TEAL ops (**-3.3%**). Highlights: `reg_op_variant_replace` 4 B vs. 539 B (-99.3%), `intrinsics_optimizations` 326 B vs. 358 B (-8.9%), `intrinsics_avm_12_v0` / `intrinsics_avm_12_v1` 43 B vs. 46 B (-6.5%), `intrinsics_logged_errors` 292 B vs. 301 B (-3.0%), `intrinsics_transaction` 658 B vs. 667 B (-1.3%), `reg_branch_to_proto` 163 B vs. 164 B (-0.6%), `intrinsics_avm_13` 230 B vs. 229 B (+0.4%), and exact 0.0% byte parity on `intrinsics_immediate_variants` (152 B), `intrinsics_edverify` (22 B), `intrinsics_scratch_slots` / `intrinsics_scratch_slots_2` (77 B), `intrinsics_scratch_slots_3` (4 B), `reg_scratch_store_order` (20 B), and all 9 remaining `op_variant_selection` contracts (4 B–14 B).
- **Phase F milestone (295 tracked, 251 paired, 295/295 `algod` OK):** **70,718 B** vs. Puya `O2` **88,164 B** (**-19.8%**), **38,959** vs. **43,959** TEAL ops (**-11.4%**). Highlights: `lsig_pre_approved_sale` 84 B vs. 113 B (-25.7%), `itxn_contract` 924 B vs. 1,117 B (-17.3%), `itxn_assignment` 286 B vs. 328 B (-12.8%), `typed_abi_call_txn_caller` 350 B vs. 453 B (-22.7%), `typed_itxn_abi_call_txn_caller` 334 B vs. 419 B (-20.3%), `typed_abi_call_logger` 1,425 B vs. 1,430 B (-0.3%), `comp_simplish` 612 B vs. 617 B (-0.8%), `comp_everything` 334 B vs. 343 B (-2.6%), `reg_wrong_import_location` 47 B vs. 53 B (-11.3%), `comp_diamond_{gp,base1,base2,derived}` all -3 B smaller than Puya `O2`, and exact 0.0% byte parity on `lsig_always_allow` (4 B), `lsig_dont_use_this` (70 B), `compile_always_approve_sig` (4 B), all 4 `inheritance` contracts (40 B / 40 B / 71 B / 70 B), and 11/12 `autosalt` v12/v13 contracts & LogicSigs (including real `algod` 4 B → 7 B on-curve off-salting).
- **Phase G final milestone (340 tracked, 296 paired, 340/340 `algod` OK):** **84,447 B** vs. Puya `O2` **101,655 B** (**-16.9%**), **44,394** vs. **49,338** TEAL ops (**-10.0%**). Highlights: `marketplace_tups` 1,211 B vs. 1,222 B (-0.9%, -58 ops), `marketplace_mut_struct` 1,191 B vs. 1,196 B (-0.4%, -57 ops), `marketplace_imm_struct` 1,203 B vs. 1,196 B (+0.6%, -52 ops), `stress_undefined_phi_args` 48 B vs. 88 B (-45.5%), `stress_ssa` 109 B vs. 142 B (-23.2%), `stress_unssa` 202 B vs. 238 B (-15.1%), `reg_issue_118` 86 B vs. 99 B (-13.1%), `awst_ops_should_be_mutated` 70 B vs. 73 B (-4.1%), `reg_bytes_slice_negative_start` cut from 84 B to 39 B (-53.6%, exact 24-op parity), `examples_global_state` cut from 454 B to 405 B (-49 B via global-state CSE/DSE), and exact 0.0% byte parity on `stress_unssa_no_inlining` (319 B), `stress_brute_force_rotation` (4 B), `stress_sched_{op_prefix,local_var,scratch_barrier,callsub_barrier}`, `awst_logical_fold_non_bool` (4 B), `reg_inlined_constant_branch` (4 B), `reg_inlined_constant_branch_loop` (43 B), `reg_issue_194` (4 B), `reg_issue_434` (76 B), `reg_issue_491_orphan` (13 B), and `reg_jira_241` (54 B).
