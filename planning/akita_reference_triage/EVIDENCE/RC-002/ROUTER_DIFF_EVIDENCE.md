# L2 evidence: trait-provided UpdateApplication method rejected by concrete router NoOp guard

## 1. Failing PC is the concrete contract's default `OnCompletion == NoOp` assertion

All 12 target contracts fail at the same generated router statement. Algod compile
source-map decoding of the puya-rs approval TEAL (`/v2/teal/compile?sourcemap=true`)
maps each reported PC to the `assert` line immediately after `txn OnCompletion; !`;
the puya-rs `.approval.teal.map` maps that PC to `crates/puya-sdk/src/lib.rs:97:5`
(the SDK `assert` helper). Example `akita_auction_factory` (block 131 / 97, pc 218):

```
target/test-out/puya_parity/akita_auction_factory/akita_auction_factory.approval.teal
 12:     txn OnCompletion
 13:     !
 14:     assert      <-- pc 218 (map: crates/puya-sdk/src/lib.rs:97:5)
 15:     txn ApplicationID
 16:     bz main_block@1
 17:     pushbytess 0xb8c8628d ... (explicit methods only; no update selector)
```
PC 215 (`txn OnCompletion`) maps to `crates/puya-sdk/src/lib.rs:327:9`; pc 217 (`!`)
maps to `akita_auction_factory/src/lib.rs:43:1`; pc 218 maps to SDK `lib.rs:97:5`.
PC->TEAL-line and reference comparison for all 12 targets is in `pc_map.tsv`.

`akita_staking_pool` (blocks 9/13/14, pc 761 -> TEAL line 122) and `akita_auction`
(block 10, pc 1111 -> line 297) put this guard after an explicit `delete`;
`akita_social` (block 138, pc 484 -> line 24) and `akita_inference_network`
(block 30, pc 216 -> line 21) put it after the init branch. In every case it runs
before trait dispatch.

## 2. Why `update` is not covered by the concrete router

All 12 contracts define `update(string)void` with
`#[puya_sdk::method(..., allow_actions = ["UpdateApplication"])]` in a shared
`#[puya_sdk::contract]` **trait**, not in the concrete `#[puya_sdk::contract] impl`:

- `AkitaBase` (`akita_staking_pool/common.rs:1625`, `akita_raffle_collectible/common.rs:1946`,
  `akita_staking/common.rs:709`, `akita_social_other/common.rs:1265`,
  `akita_social_core/common.rs:1444`, `akita_staking_pool/common.rs:1625`)
- `FeeGeneratorBase` (`akita_auction_poll/common.rs:1693`,
  `akita_marketplace/common.rs:1526`, `akita_subscriptions/common.rs:1194`)

Their concrete `#[puya_sdk::contract] impl` declares explicit methods (e.g. `create`,
`newAuction`, `delete`), so `puya-macros` generates a concrete router whose default
`NoOp` group emits `txn OnCompletion; !; assert` via `emit_grouped_abi_dispatch`
(`crates/puya-macros/src/contract.rs:3563` / `emit_router_body` line ~3910),
and only after that guard (and explicit selector misses) calls
`__puya_contract_traits_dispatch`. The trait dispatch subroutine already contains
correct UpdateApplication routing (for `akita_staking_pool` at line 5347; for
`akita_auction_factory` at line 803):

```
__puya_contract_trait_dispatch_1:
    proto 1 1
    ...
    frame_dig -1
    pushbytes 0xea9180dd          // selector('update(string)void')
    ==
    bz __puya_contract_trait_dispatch_1_block@6
    txn ApplicationID
    bz __puya_contract_trait_dispatch_1_block@3
    txn OnCompletion
    pushint 4                     // UpdateApplication
    ==
    assert
```
It is unreachable for `UpdateApplication` because the outer router's default
`NoOp` assert has already trapped. Explicit non-default-OC methods are routed by
`emit_grouped_abi_dispatch` before that assert (e.g. `akita_staking_pool` routes
`delete(address)` at lines 13-22 with `txn OnCompletion; pushint 5; ==; assert`),
confirming the macro mechanism works for concrete methods and misses only trait
methods.

Counterexample proving explicit update route works: `akita_abstracted_account`
declares `#[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]`
inside `impl AkitaAbstractedAccount` (`tests/puya_parity/akita_arc58_account/
akita_abstracted_account/src/lib.rs:898`); its approval TEAL has `pushbytes
0xea9180dd` at line 14 and `txn OnCompletion; pushint 4; ==; assert` at lines
17-20 before the NoOp guard at line 69 (`txn OnCompletion; !; assert`).
`akita_arc58_guild` similarly routes explicit `update` at line 33 before the
guard at lines 262-264 (`main_block@10: txn OnCompletion; !; assert`).

## 3. Reference Puya-TS routers route update before the fallthrough NoOp guard

Representative `AuctionFactory` reference
(`tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/auction/
AuctionFactory.approval.teal`):

```
 16:     pushbytes 0xea9180dd // method "update(string)void"
 17:     txna ApplicationArgs 0
 18:     match main_update_route@4      // control-flow branch before guard
 ...
 29:     txn OnCompletion
 30:     !
 31:     assert
 ...
 69: main_update_route@4:
 70:     // smart_contracts/utils/base-contracts/upgradeable.ts:35
 71:     // @abimethod({ allowActions: ['UpdateApplication'] })
 72:     txn OnCompletion
 73:     pushint 4 // UpdateApplication
 74:     ==
 75:     txn ApplicationID
 76:     &&
 77:     assert
 78:     b update
```
For every target contract the reference has the same control-flow shape: a
selector `match` including `main_update_route@...` (control-flow line in
`pc_map.tsv`) precedes fallthrough `txn OnCompletion; !; assert`; the update route
asserts `OnCompletion == 4` and branches to `update`. Puya-rs instead has the
update selector only inside a `__puya_contract_trait_dispatch_*` subroutine after
the guard line (`pc_map.tsv` last columns).

ARC-56 metadata is already correct for all 12 contracts: both reference and
puya-rs ARC-56 report `methods[update].actions.call = ["UpdateApplication"]`
(verified programmatically for all 12; insertion order differs only in unrelated
methods). The defect is TEAL router ordering, not metadata or ABI encoding.

## 4. The inner transaction is correctly UpdateApplication

Outer app in all 18 failures has pc 2526 `intc_0; itxn_field Fee; itxn_submit`.
That is `akita_update_akita_dao_plugin` approval TEAL line 1510 (pc 2526 maps to
`crates/puya-sdk/src/lib.rs:992:9`); `push_update` in the port sets
`itxn::field_on_completion(OnCompletion::UpdateApplication)` at
`tests/puya_parity/akita_arc58_plugins_small/akita_update_akita_dao_plugin/src/lib.rs:359`
and `:378`. Reference TS `smart_contracts/arc58/plugins/update-akita-dao/contract.algo.ts:210`
and `:228` likewise sets `onCompletion: OnCompleteAction.UpdateApplication` with
`args: [this.childContractVersion.value]` for `update(string)`. The inner call is
therefore intended to be UpdateApplication; the target router wrongly rejects it.
