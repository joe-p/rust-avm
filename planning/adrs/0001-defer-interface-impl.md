# ADR-0001: Defer `#[avm_sdk::interface_impl]` and keep explicit interface composition

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related:**
  - [`../completed/inheritance_ergonomics/PLAN.md`](../completed/inheritance_ergonomics/PLAN.md)
  - [`../completed/abi_ergonomics/PLAN.md`](../completed/abi_ergonomics/PLAN.md)
  - [`../completed/arc56_compliance/PLAN.md`](../completed/arc56_compliance/PLAN.md)

## Context

The current interface composition mechanism consists of:

- `#[avm_sdk::interface]` on a trait: attaches ARC-4 method metadata, preserves default method
  bodies, and generates the hidden `__avm_interface_dispatch` / `__AVM_INTERFACE_HAS_CREATE`
  items.
- `#[avm_sdk::contract(interfaces = [Trait, ...])]` on the contract inherent `impl`: generates
  approval dispatch that routes explicit contract methods first and then calls each listed
  interface's hidden dispatcher, in list order.
- A normal `impl Trait for Contract { ... }` (or `interface_stub_impl!(Trait for Contract)` for an
  all-default trait impl) to supply the method bodies.

A proposed alternative is `#[avm_sdk::interface_impl]` on the trait impl block:

```rust
#[avm_sdk::interface_impl]
impl XGovRegistryInterface for XgovRegistryMock {
    // ...
}
```

This would remove the need to repeat the trait in `interfaces = [...]` and could replace
`interface_stub_impl!` in new code.

However, the contract proc macro cannot see sibling trait impl blocks, so making
`#[interface_impl]` functional requires the backend (`tcx`) to discover registered interface
impls and lower dispatch hooks (including create-mode/bare-create handling), plus align ARC-56
metadata collection with the same registration source. That touches the proc-macro/backend
boundary and introduces risk to existing router bytecode and metadata.

Usage is currently small:

- One parity contract uses a shared interface trait (`xgov_registry_mock` via
  `XGovRegistryInterface`) plus `tests/fixtures/interface_stubs.rs` as focused coverage; the
  proposed `interface_impl` macro is not used.
- The 95-contract Akita port did not use interface traits at all; base-class behavior was
  flattened into contracts/common modules because the missing piece there is storage-aware base
  composition, not interface dispatch.

The existing mechanism already gives deterministic ordering, explicit overrides, create-mode
behavior, ARC-56 interface metadata, and compile-time method checking. The functional benefit of
`#[interface_impl]` over the current explicit list is primarily removing one repeated trait name
per composition.

## Decision

**Defer implementing `#[avm_sdk::interface_impl]`.** Keep the existing interface model:

- Trait definitions use `#[avm_sdk::interface]` with `#[method(...)]` declarations.
- Contracts expose interfaces via
  `#[avm_sdk::contract(interfaces = [Trait, ...])]`.
- Trait implementations remain normal Rust `impl Trait for Contract` blocks, with
  `interface_stub_impl!` remaining available for empty/default impls.

This decision is a prioritization/deferral, not a rejection of the design. The
`#[interface_impl]` approach remains a candidate for a future implementation when the reopen
trigger conditions below are met.

## Consequences

### Positive

- Avoids introducing a new proc-macro/backend dispatch hook and lowers risk to existing approval
  router generation and bytecode output.
- Keeps current parity contracts and benchmarks unchanged without a migration period.
- Focuses near-term implementation effort on higher-impact work:
  - ARC-56 compliance fixes,
  - C2C / inner-transaction builder ergonomics,
  - `contract_state` / `#[flatten]` inheritance ergonomics.
- Existing interface traits with default bodies and explicit overrides remain fully usable.

### Negative

- Contract authors must repeat the trait name in `interfaces = [...]` and in the trait impl.
- A local `impl #[interface] trait for Contract` block that is not listed in `interfaces = [...]`
  is not routed by the approval program. Current ARC-56 metadata scanning may still include local
  interface trait impls, creating a possible metadata/runtime mismatch. This must be documented
  and guarded by tests/checks.
- No automatic discovery of interface impls (including future auto-registration or cross-crate
  interface impl ergonomics) until the backend hook is implemented.

### Mitigations for the known wart

- Document that every ABI interface trait implemented for a contract must appear in
  `#[contract(interfaces = [...])]`, and add an explicit test/check for unlisted interface impls
  where practical.
- Optionally emit/check contract interface-list metadata in the backend/ARC-56 path so metadata
  and runtime routing use the same source of truth without adopting `#[interface_impl]` yet.
- Note that `impl Trait for Contract {}` can be used directly for all-default impls;
  `interface_stub_impl!` can remain as a compatibility convenience.

## Alternatives Considered

1. **Implement `#[interface_impl]` now via backend discovery/hook.**
   - Rejected for now: medium-to-high implementation/risk cost for small current usage; not
     required to get interface traits or `contract_state` inheritance working.
2. **Move the full approval router generation into the backend.**
   - Larger architectural change than `interface_impl`; could unify ARC-56/runtime discovery and
     remove `interfaces = [...]` long-term, but would require reimplementing or restructuring
     method arg decoding/return logging/routing semantics and revalidating all contracts.
   - Remains a possible future direction; `#[interface_impl]` can be revisited as part of it.
3. **Make public methods ABI by default.**
   - Rejected: helps inherent contract methods only, does not solve proc-macro visibility of
     sibling trait impl blocks, and would require opt-outs for public helpers and trait helper
     methods (all trait methods are public).

## Revisit Triggers

Revisit this decision and implement `#[interface_impl]` when any of the following becomes true:

- Interface trait usage grows materially, especially if `contract_state` + stateful base traits
  make interface composition common across many contracts.
- Routing is moved into the backend for another reason (metadata unification, router
  simplification, or dynamic/auto-registered interfaces), making discovery/hook work cheap.
- We need automatic/cross-crate interface impl discovery or must guarantee router/ARC-56
  consistency by construction.
