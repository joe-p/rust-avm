# Typed inner transactions, C2C call clients & inner-group builders

This document describes the typed inner-transaction and contract-to-contract (C2C) ABI surface
in `puya-sdk` / `puya-macros` (Phases 1–4 of the ABI ergonomics plan). All builders are
`no_std`, dependency-free `Copy` values with `#[inline(always)]` forwarding methods; they lower
directly to `itxn_begin` / `itxn_next` / `itxn_field` / `itxn_submit` without runtime closures
or arrays.

Imports live under `puya_sdk::arc4::*` (re-exported from `puya_sdk::abi_txn::*`); `Arc4Create`
and `compile_contract!` are also re-exported at the crate root / `puya_sdk::compiled`.

```rust
use puya_sdk::arc4::{
    AbiCall, AbiGroup, AbiPayment, AbiAssetTransfer, InnerTxnFee, TypedAbiCall,
};
use puya_sdk::{Address, AppId, AssetId, OnCompletion};
```

## 1. Typed inner-transaction builders (`AbiTxnSpec`)

Every single inner transaction is a typed builder implementing `AbiTxnSpec`:

```rust
pub trait AbiTxnSpec: Sized {
    fn emit_inner(self, first: bool);
    fn submit(self);                         // itxn_begin + fields + itxn_submit
    fn begin_group(self) -> AbiTxnGroupBuilder<1>;        // itxn_begin, returns staged group
    fn begin_counted_group(self) -> AbiTxnGroupBuilder<1, true>;
}
```

Constructors start fee-pooled (`InnerTxnFee::Pooled` → `itxn_field Fee 0`); optional fields
emit no ops when unset. The canonical field order is documented on each builder and is stable
(always `TypeEnum`, never the aliasing `Type` field).

| Builder | Constructor / required fields | Optional fields / methods |
| --- | --- | --- |
| `AbiPayment` | `new(receiver, amount)` / `pooled(receiver, amount)` / `with_min_fee` | `.fee`, `.exact_fee`, `.sender`, `.close_remainder_to`, `.note`, `.lease`, `.rekey_to` |
| `AbiAssetTransfer` | `new(asset, receiver, amount)` / `pooled` / `with_min_fee` | `.fee`, `.exact_fee`, `.sender`, `.asset_sender`, `.asset_close_to`, `.note`, `.lease`, `.rekey_to` |
| `AbiAssetConfig` | `new()` / `Default` (asset creation; set `.config_asset` to reconfigure/delete) | `.total`, `.decimals`, `.default_frozen`, `.unit_name`, `.name`, `.url`, `.metadata_hash`, `.manager`, `.reserve`, `.freeze`, `.clawback`, `.fee`, `.exact_fee`, `.sender`, `.note`, `.lease`, `.rekey_to`, `.submit_created_asset()` |
| `AbiAssetFreeze` | `new(asset, account, frozen)` | `.asset`, `.account`, `.frozen`, `.fee`, `.exact_fee`, `.sender`, `.note`, `.lease`, `.rekey_to` |
| `AbiKeyRegistration` | `new()` / `Default` (fields emitted only when set) | `.vote_pk`, `.selection_pk`, `.vote_first`, `.vote_last`, `.vote_key_dilution`, `.nonparticipation`, `.state_proof_pk`, `.fee`, `.exact_fee`, `.sender`, `.note`, `.lease`, `.rekey_to` |
| `AbiApplicationCall` | `new(app_id)`, `create()`, `create_with_pages(approval_pages, clear_pages)`, `update/delete/opt_in/close_out/clear_state(app_id)` | `.application_id`, `.on_completion`, `.approval_program`, `.approval_program_pages`, `.clear_state_program`, `.clear_state_program_pages`, `.extra_program_pages`, `.global_uints`, `.global_bytes`, `.local_uints`, `.local_bytes`, `.schema(gu, gb, lu, lb)`, `.accounts`, `.assets`, `.applications`, `.reject_version`, `.sender`, `.rekey_to`, `.note`, `.lease`, `.fee`, `.exact_fee`, `.submit`, `.submit_receipt`, `.submit_created` |

All six builders also expose `.submit()`, `.begin_group()` and `.begin_counted_group()`.

- `InnerTxnFee`: `Pooled` (`Fee 0`), `Exact(u64)`, `InnerTxnFee::min_fee()` (runtime
  `Global.min_txn_fee`), and `From<u64>` (`0` maps to `Pooled`, nonzero to `Exact`). Fees are
  never implicitly added to the outer transaction/group credit; use `Exact`/`min_fee()` only
  when the app account must pay that inner fee explicitly.
- Program pages: `.approval_program_pages(...)` / `.clear_state_program_pages(...)` accept one
  `Bytes`, an `AbiProgramPages`, or a 1–4 `Bytes` tuple (`IntoAbiProgramPages`). The most recent
  program vs pages setter wins; builders never emit both aliasing fields. `AbiApplicationCall`
  and `Arc4Create` share the same `AbiAppCallFields` / `AbiTxnSpec` implementation.
- Resource lists: `.accounts(...)` / `.assets(...)` / `.applications(...)` accept a single
  reference or a 1–8 tuple (`IntoAbiRefList`, fixed allocation-free `AbiRefList`).
- Page-size helpers: `extra_program_pages_for_program_lengths(approval_len, clear_len)` and
  `extra_program_pages_for_total_bytes(total)` use AVM's 2048-byte page accounting
  (`ceil(total / 2048) - 1`, clamped to 0).

## 2. `AbiCall` — typed inner ARC-4 application calls

```rust
let ret: MyStruct = AbiCall::new(app_id, selector!("do_it(pay,uint64)(uint64,address)"))
    .args((42u64,))
    .txns((AbiPayment::new(receiver, 10_000).sender(sender),))
    .sender(sender)
    .rekey_to(rekey_to)
    .on_completion(OnCompletion::NoOp)
    .extra_program_pages(1)
    .schema(1, 0, 0, 0)
    .note(note)
    .accounts((account_a, account_b))
    .assets((asset_a,))
    .applications((other_app,))
    .fee(InnerTxnFee::Pooled)
    .submit_ret();
```

- Constructor: `AbiCall::new(app_id, selector)` accepts `&[u8; 4]`, `[u8; 4]`, or an
  already-encoded selector `Bytes` (via `IntoAbiSelector`), so both `selector!()` and
  runtime/generated selectors from `method_selector` use the same constructor.
- Arguments: `.args(tuple)` uses `AbiCallArgs` (`()` and 1–16 `Arc4Codec` tuples).
  `AbiPackedTailArgs::new(head, tail)` emits a head tuple followed by one packed ARC-4 tuple.
- Accompanying transactions: `.txns(tuple)` uses `AbiTxnGroup` (`()` or 1–16
  `AbiTxnSpec` tuples) emitted before the application call in tuple order. The resulting group
  is `1 + group_len` transactions with the app call last.
- Application-call fields (all optional/no-op when unset): `.sender`, `.rekey_to`,
  `.on_completion` (+ `.on_update()`, `.on_delete()`, `.on_opt_in()`, `.on_close_out()`,
  `.on_clear_state()`), `.approval_program` / `.approval_program_pages`,
  `.clear_state_program` / `.clear_state_program_pages`, `.extra_program_pages`,
  `.global_uints` / `.global_bytes` / `.local_uints` / `.local_bytes` / `.schema(...)`,
  `.note`, `.lease`, `.accounts`, `.assets`, `.applications`, `.reject_version`.
- Fees: `.fee(InnerTxnFee)`, `.exact_fee(u64)`.
- Submission: `.submit()`, `.submit_ret::<R>()`, `.submit_receipt()`,
  `.submit_ret_receipt::<R>() -> (R, AbiCallReceipt)`.
- `AbiCall::with_group(group)` attaches the call to an already-staged `AbiGroup` (equivalent to
  `group.call(call)`).

`AbiCallReceipt` metadata:

```rust
pub struct AbiCallReceipt {
    pub app_call_group_index: u64, // app call is last in group: prefix_len
    pub group_size: u64,           // app_call_group_index + 1
}
```

Methods: `created_application_id()`, `created_asset_id()` (terminal `itxn`),
`created_application_id_at(index)` / `created_asset_id_at(index)` (`gitxn <index>` with
compile-time index), `last_log()` / `last_log_at(index)` (terminal `itxn` / `gitxn`),
`return_value::<R>()`, and `return_value_at::<R>(index)`. Receipts from `AbiCall` /
`TypedAbiCall` `.submit_receipt()` / `.submit_ret_receipt()` carry exact indices because
`AbiTxnGroup::LEN` is known; grouped receipts require a counted `AbiGroup` (see §4).

## 3. Generated typed C2C clients (`#[puya_sdk::contract]` traits / explicit contract methods)

The proc macros never hash syntactic Rust type tokens. Each generated client resolves its
4-byte selector through the backend `arc4_method_selector` intrinsic from the method `DefId`
(so type aliases, `#[arc4_struct]` / `#[packed]` expansion, `#[method(name = "...")]` and
`#[method(abi = "...")]` overrides match the contract router and ARC-56 metadata).

### Contract trait clients

Declaring an ABI/contract trait with `#[puya_sdk::contract]` generates a companion module named
`__puya_client_<TraitName>` with the same visibility as the trait:

```rust
#[puya_sdk::contract]
pub trait NfdRegistry {
    #[method(name = "mintNfd")]
    fn mint_nfd(
        &self,
        payment: puya_sdk::gtxn::PaymentTxn,
        nfd_name: String,
        reserved_for: Address,
        link_on_mint: bool,
    ) -> u64;

    #[method(name = "getConstraints")]
    fn get_constraints(&self) -> Constraints;
}
```

Generated constructors have the signature:

```rust
// module __puya_client_NfdRegistry:
pub fn mint_nfd(
    app_id: puya_sdk::AppId,
    payment: puya_sdk::arc4::AbiPayment,
    nfd_name: String,
    reserved_for: Address,
    link_on_mint: bool,
) -> puya_sdk::arc4::TypedAbiCall<
        (String, Address, bool), // ABI value args
        (AbiPayment,),           // preceding txn args
        u64,                     // declared return type
    >;

pub fn get_constraints(
    app_id: puya_sdk::AppId,
) -> puya_sdk::arc4::TypedAbiCall<(), (), Constraints>;
```

Usage in a real call path:

```rust
use puya_sdk::arc4::{AbiPayment, InnerTxnFee};

let constraints: Constraints =
    crate::__puya_client_NfdRegistry::get_constraints(registry).submit_ret();

let minted: u64 = crate::__puya_client_NfdRegistry::mint_nfd(
    registry,
    AbiPayment::new(registry.address(), amount).sender(sender),
    nfd_name,
    reserved_for,
    link_on_mint,
)
.sender(sender)
.fee(InnerTxnFee::Pooled)
.submit_ret();

crate::__puya_client_NfdInstance::purchase(
    nfd_app,
    AbiPayment::new(nfd_app.address(), price).sender(sender),
)
.sender(sender)
.rekey_to(rekey_address(rekey_back, wallet))
.submit();
```

`#[contract] impl Contract` also generates inherent constructors
`Contract::__puya_call_<method>(app_id, ...) -> TypedAbiCall<...>` from the declared inherent
`#[method]` items. Use them from other contracts / modules as
`Contract::__puya_call_transfer(target, args...).submit_ret()`.

### `TypedAbiCall`

`TypedAbiCall<A, X, R>` wraps `AbiCall<A, X>` with the declared return type `R`:

- `.args(...)`, `.txns(...)`, `.fee`, `.exact_fee`, `.sender`, `.rekey_to`,
  `.on_completion`, `.on_update`/`.on_delete`, program/pages setters, schema setters, `.note`,
  `.lease`, `.accounts`/`.assets`/`.applications`, `.reject_version`, `.with_group`
- `.submit()`, `.submit_ret(self) -> R`, `.submit_receipt()`, `.submit_ret_receipt() -> (R, AbiCallReceipt)`
- `.into_inner()` to escape to the full `AbiCall` builder.

For unit (`()`) or never (`!`) methods `R` is `AbiVoid`. `AbiVoid` deliberately does not
implement `Arc4Codec`, so accidentally calling `.submit_ret()` on a void client is a compile
error; use `.submit()` or `.submit_receipt()` instead.

### Transaction-parameter C2C args & router ordering

Method parameters declared as `gtxn` transaction types are split out of ABI value arguments
and become preceding inner transactions, in declaration order:

| Rust parameter type on trait/contract method | Generated client parameter |
| --- | --- |
| `puya_sdk::gtxn::PaymentTxn` | `puya_sdk::arc4::AbiPayment` |
| `puya_sdk::gtxn::AssetTransferTxn` | `puya_sdk::arc4::AbiAssetTransfer` |
| `puya_sdk::gtxn::AssetConfigTxn` | `puya_sdk::arc4::AbiAssetConfig` |
| `puya_sdk::gtxn::AssetFreezeTxn` | `puya_sdk::arc4::AbiAssetFreeze` |
| `puya_sdk::gtxn::KeyRegTxn` | `puya_sdk::arc4::AbiKeyRegistration` |
| `puya_sdk::gtxn::AppCallTxn` | `puya_sdk::arc4::AbiApplicationCall` |
| `puya_sdk::gtxn::Transaction` / `AnyTxn` | generic `impl AbiTxnSpec` (hidden `__PuyaTxnN`) |

The generated client emits transaction params first, then the terminal application call, so
the target router's reverse-offset decoding (`group_index - remaining`) sees the first
declared txn at the earliest group index. Example:

```rust
#[method]
fn swap(&self, pay: PaymentTxn, axfer: AssetTransferTxn, value: u64) -> u64;

// Generated call; payment is group index 0, transfer 1, app call 2:
let result: u64 = __puya_client_Pool::swap(
    target,
    AbiPayment::new(pool_addr, 10).sender(sender),
    AbiAssetTransfer::new(asset, pool_addr, 5).sender(sender),
    value,
)
.sender(sender)
.submit_ret();
```

Sender/rekey/fee defaults: generated clients omit `Sender`/`RekeyTo` when `.sender()` /
`.rekey_to()` are not called (AVM defaults to the app account); `.fee` defaults to pooled
`Fee 0`. Call `.sender(...)`, `.rekey_to(...)`, `.fee(...)` / `.exact_fee(...)` as needed.

### Resource arguments, >15 args & cross-crate use

- `#[method(resource_encoding = "index")]` on a contract trait method classifies plain
  `Address` / `AssetId` / `AppId` parameters as foreign references. The generated constructor
  still accepts those Rust types, adds them to `.accounts` / `.assets` / `.applications` in
  argument order, and encodes static ABI indices (`1..` for account/application, `0..` for
  asset) in the args. At most 8 references per kind. `resource_encoding = "value"` (default)
  passes them as ordinary ABI values. Classification is syntactic on the declared Rust type
  (last `::` segment, no aliases/generics).
- Methods with `> 15` ABI value arguments are supported up to 26 args: the generated client
  emits the first 14 args individually and packs args `14..` into one ARC-4 tuple through
  `AbiPackedTailArgs`, matching the router's `ApplicationArgs[15]` packing. More than 15
  transaction params or 26 ABI args is a compile error with an actionable message.
- Traits declared `pub` in a shared `rlib` crate can be imported from other contract crates
  and their companion `__puya_client_<Trait>` module used directly; implement the trait for the
  local contract struct (or override methods) and the backend discovers it automatically for
  router/ARC-56 method and state composition—no trait-list attribute is required.
- Unsupported declarations (generic method-bearing contract traits, generic methods, `where`
  clauses, `async`/`unsafe`/`const`/`extern`/`default` methods, non-`&self` receivers, required
  non-`#[method]` trait helpers, `#[bare]`/`#[init]` inside traits) are rejected at compile
  time with explicit diagnostics. Supertraits are supported when defaultable; generated typed
  clients for traits with supertraits resolve selectors through `<dyn Trait as Trait>::method`
  (so transitive supertrait chains do not require marker impls), while traits without
  supertraits use a local marker impl.

## 4. Composable inner groups (`AbiGroup` / `AbiTxnGroupBuilder`)

`AbiTxnGroupBuilder<STATE, COUNTED>` (alias `AbiGroup<STATE, COUNTED>`) composes a staged
inner group and a terminal call without runtime arrays or closures. `STATE` is a compile-time
state (`empty`, `started`, `maybe_started` from conditional first txns) and `COUNTED` enables
exact group-count tracking for receipts.

```rust
use puya_sdk::arc4::{AbiAssetTransfer, AbiGroup, AbiPayment};

// Static chain: emits the exact itxn_begin / itxn_next sequence.
let result: Receipt = AbiGroup::begin(AbiPayment::new(receiver, amount))
    .next(AbiAssetTransfer::new(asset, receiver, 1))
    .call(__puya_client_Peer::peer_record(target, value))
    .submit_ret();

// Constructors: begin(txn) / begin_counted(txn), new() / new_counted(),
// txn.begin_group() / txn.begin_counted_group(), AbiGroup::default().
let mut group = AbiPayment::new(receiver, amount).begin_counted_group();
if flag {
    group = group.next(AbiAssetTransfer::new(asset, receiver, 1));
}
let (ret, receipt) = group
    .call(__puya_client_Peer::peer_record(target, value))
    .submit_ret_receipt();
let created = receipt.created_application_id_at(0);

// Dynamic first transaction (`push_if` / `push_opt` on an empty group) inserts a
// runtime begin-vs-next decision only where needed.
let maybe = AbiGroup::new().push_if(flag, AbiPayment::new(receiver, 1));
let out = maybe.call(call).submit_ret();
```

Methods:

- Empty groups: `.counted()` (converts `AbiGroup<0, false>` to `<0, true>`), `.push(txn)` /
  `begin(txn)`, `.push_if(cond, txn)`, `.push_opt(Option<T>)`.
- Started groups: `.next(txn)` / `.push(txn)`, `.push_if(cond, txn)`, `.push_opt(Option<T>)`.
- Maybe-started groups: `.push(txn)` / `.next(txn)` (chooses begin/next at runtime),
  `.push_if`, `.push_opt`.
- Terminal: `.call(call)` returns a grouped submit wrapper; `IntoAbiGroupCall` is
  implemented for `AbiCall`, `TypedAbiCall`, and `Arc4Create`.
- Grouped wrappers: `.submit()`, `.submit_ret()` (typed call, inferred `R`),
  `.submit_receipt()` / `.submit_ret_receipt()` **only when `COUNTED = true`**; for
  `GroupedArc4Create` also `.submit_created()` / `.submit_created_ret()`.
- `.txn_count()` returns the tracked count; `is_started()` reflects state.
- Uncounted groups avoid count bookkeeping entirely; counted groups maintain an exact count
  and are required for receipt metadata or `gitxn`-indexed created-ID/log lookup.

## 5. Embedded child creation (`Arc4Create` / `compile_contract!`)

`Arc4Create<C, A, X>` (in `puya_sdk::compiled` / `puya_sdk::arc4` / crate root) builds a typed
creation call for a `compile_contract!` child descriptor, sharing `AbiCallArgs` /
`AbiTxnGroup` / `InnerTxnFee` / `AbiAppCallFields` with `AbiCall`:

```rust
let receipt = puya_sdk::arc4::Arc4Create::new(&child, selector!("create(string)void"))
    .args((title,))
    .txns((AbiPayment::new(child_addr, fee_to_pool),))
    .fee(InnerTxnFee::Pooled)
    .on_completion(OnCompletion::NoOp)
    .submit_ret_receipt::<u64>();
```

It emits page-sliced approval/clear programs (`ApprovalProgramPages` /
`ClearStateProgramPages`), `ExtraProgramPages`, schema totals, selector + args, optional
preceding txns, and supports `.global_uints` / `.global_bytes` / `.local_uints` /
`.local_bytes` / `.schema` / `.extra_program_pages` overrides, `.sender`, `.rekey_to`,
`.note`, `.lease`, `.accounts`/`.assets`/`.applications`, `.reject_version`, and
`.with_group(group)`. See `crates/puya-sdk/COMPILED_CONTRACTS.md` for the embedding pipeline
and template variables.

## 6. Puya-TS `abiCall` / `itxnCompose` mapping

| Puya-TS / AVM pattern | Rust `puya-sdk` equivalent |
| --- | --- |
| `abiCall<typeof C.prototype.m>({ appId, args: [a, b], fee })` | `__puya_client_C::m(app_id, a, b).fee(...).submit()` or `.submit_ret()` |
| `contractABI` / selector constant + manual arg push | generated `__puya_client_Trait::m(...)` / `Contract::__puya_call_m(...)` |
| `abiCall` return value | `.submit_ret()` / `.submit_ret_receipt()` with declared `R` |
| `itxnCompose.begin(pay)` | `AbiPayment::new(...).begin_group()` or `AbiGroup::begin(AbiPayment::new(...))` |
| `.next(axfer)` | `.next(AbiAssetTransfer::new(...))` |
| `.next(abiCall)` / terminal app call | `.call(__puya_client_Trait::m(...))` / `.call(AbiCall::new(...))` |
| `itxnCompose` conditional txn | `.push_if(cond, txn)` or `if cond { group = group.next(txn); }` |
| dynamic list of txns (loop) | loop reassigning `group = group.next(txn)` (no runtime array) |
| `fee: 0` (fee pooling) | `InnerTxnFee::Pooled` (default) |
| `fee: Global.minTxnFee` | `InnerTxnFee::min_fee()` |
| `fee: <literal>` | `.exact_fee(n)` / `InnerTxnFee::Exact(n)` |
| txn params `pay` / `axfer` / `acfg` / `afrz` / `keyreg` / `appl` / `txn` | `PaymentTxn`→`AbiPayment`, `AssetTransferTxn`→`AbiAssetTransfer`, `AssetConfigTxn`→`AbiAssetConfig`, `AssetFreezeTxn`→`AbiAssetFreeze`, `KeyRegTxn`→`AbiKeyRegistration`, `AppCallTxn`→`AbiApplicationCall`, `Transaction`→any `AbiTxnSpec` |
| `txn.sender` / `rekeyTo` / `note` / `fee` fields | `.sender(...)`, `.rekey_to(...)`, `.note(...)`, `.fee(...)` |
| `approvalProgramPages` / `clearStateProgramPages` / schema creation fields | `.approval_program_pages(...)`, `.clear_state_program_pages(...)`, `.schema(...)`, `.extra_program_pages(...)` |
| `gtxn`/`gitxn` created IDs & logs after submit | `AbiCallReceipt::{created_application_id_at, created_asset_id_at, last_log_at, return_value_at}` |

Router ordering rule: if a target method declares `(pay, axfer, uint64)`, pass the payment
first, then the transfer, then the value to the generated client; it emits that exact
preceding-txn order and appends the application call last.

## 7. Limitations & compatibility notes

- **Lease cannot be emitted**: the bundled Puya `itxn_field` immediate enum has no `Lease`
  field (the AVM does not expose it as an inner field), so `.lease(...)` stores the value for
  API uniformity but emits no opcode.
- **Caps**: at most 15 transaction parameters and 26 ABI arguments per generated client (14
  head args + up to 12 packed-tail args); `AbiTxnGroup` tuples cover 0..=16 transactions
  (including the app call, an AVM inner group holds at most 16 transactions); resource lists
  hold at most 8 refs per kind (`Accounts`, `Assets`, `Applications`).
- **`default_args` metadata is not synthesized** by generated clients: the router/ARC-56
  metadata records defaults, but callers still pass explicit values for every declared ABI
  argument.
- **`resource_encoding` is syntactic**: it classifies plain `Address` / `AssetId` / `AppId`
  type tokens (after stripping whitespace/qualification); type aliases or generic wrappers are
  treated as ABI values.
- **Dynamic `gitxn` indices**: `created_*_at(index)` / `last_log_at(index)` / `return_value_at(index)`
  require compile-time constant `0..=255` group indices. Use the terminal helpers
  (`created_application_id`, `created_asset_id`, `last_log`, `return_value`) when the group
  index is only known at runtime. Receipt metadata requires a counted `AbiGroup`.
- **Uncounted groups** do not track exact transaction counts (zero runtime bookkeeping); use
  `.counted()` / `new_counted()` / `begin_counted()` when a receipt is needed.
- **No runtime arrays/closures** survive in emitted TEAL; static groups resolve
  `itxn_begin` vs `itxn_next` at compile time, and conditional/loop staging uses plain
  counters/booleans.
- **Generated typed-client constraints**: plain non-generic method-bearing contract traits
  with `&self`/`&mut self` methods; defaultable supertraits are allowed (supertrait traits use
  `<dyn Trait as Trait>::method` selector resolution and must remain object-safe); no `where`
  clauses, generic methods, or qualifiers (`async`/`unsafe`/`const`/`extern`/`default`); every
  required trait item must be a `#[method]` or `#[state]` declaration. `#[method]` `name` /
  `abi` overrides are honored by selector resolution.
- **Void methods**: unit/never returns map to `AbiVoid`; `.submit_ret()` on them is a compile
  error.
- **Contract trait ARC-56 metadata**: contract traits contribute `#[state]` getters and
  `#[method]` ABI methods when implemented for the concrete contract struct (backend discovery
  handles trait impls automatically); generated call-only client modules do not alter a caller
  contract's ARC-56 methods/events.
