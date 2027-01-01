# Akita Reference Triage — Implementation Notes

## Implementation summary (Bundles A–F)

- **Bundle A (RC-001):** both manual inner-call fixtures now pack ABI args 14+
  into the ARC-4 tail tuple at `ApplicationArgs[15]` (Marketplace Listing.create and
  RaffleFactory Raffle.create emit 16 ApplicationArgs). Also fixed the unmasked
  RaffleFactory `deleteRaffle` missing `OnCompletion = DeleteApplication`.
  Marketplace (24/24), Raffle (37/37), and Marketplace/Raffle plugin specs pass.
- **Bundle B (RC-002):** concrete standard routers dispatch explicit default-
  `OnCompletion` selectors first, then invoke shared contract-trait dispatch once
  before the default `OnCompletion` assert/abort, so trait-provided
  `UpdateApplication`/`DeleteApplication` routes are reachable. Snapshot
  `counter_arc4_approval.snap` updated intentionally; DAO upgrade/update/migration/
  sunset/update-resume/inference-dao targeted specs pass.
- **Bundle C (RC-003/004/005/007/008/010/015):** Meta reads the 8-byte revision
  prefix via `read_at`, CollectibleVariations fixes the three writer-set 32-byte
  slices and the `asset`-typed `get_asset_config` selector, Inference MBR updated,
  RafflePlugin gated ALGO group order fixed, Staking pays
  `CallerApplicationAddress`, and create-time `GlobalState` initial values were
  added for AbstractedAccount/Raffle/CollectibleVariations (Meta/StakingPool/
  SubscriptionGate already had equivalents). See each bundle validation report.
- **Bundle D (RC-011/012/013):** see details below; AuctionPlugin ≤4096 B, Guild
  ≤14040 B, FixedSigner requires 14 carriers (11741 opcodes).
- **Bundle E (RC-016/018):** ARC-56 emits `compilerInfo` matching the pinned
  reference compiler and doc-comment-derived state key/map `desc`; Meta fixture
  docs added; `counter_arc4_arc56.snap` updated intentionally. `sourceInfo` not
  emitted (no consumer requires it; documented decision).
- **Bundle F (RC-006/009/017/019):** explicit Fail/err optimizer preservation,
  strict ARC-4 decoder policy documented, workdir harness patches for static TEAL
  parsers and stale test input, and valid workdir git metadata; see details below.

## Bundle F harness work (RC-009, RC-017, RC-019)

## RC-009 — ARC-4 fixed-struct decode strictness policy

**Decision:** keep `Arc4Codec::arc4_decode` strict about fixed-struct payload length
(`len == encoded_size`). We do **not** weaken SDK runtime decoding to mirror the
reference Puya-TS decoder's accidental leniency.

The reference test `smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts:206`
passes a stale 48-byte `encodeAbi('(uint64,address,uint64)', ...)` value where
`SubscriptionConsensusConfig` is the 16-byte struct `(uint64,uint64)` (also defined
by the reference contract source and `guilds/tests/test-helpers.ts`
`subscriptionConfig`). The reference contract decoded it only because its
generated decoder validates the outer dynamic header and reads the first 16 bytes
without a fixed-size length check. The puya-rs decoder rejects the malformed
payload with an assertion (`len == 16`), which is the correct strict ABI behavior.

The workdir copy of the reference test is therefore patched to pass the correct
16-byte `(uint64,uint64)` encoding (`[1n, 1n]`). No compiler/SDK runtime decode
behavior is changed.

## Harness patch mechanism (RC-009, RC-017, RC-019)

`tests/puya_parity/run_akita_reference_tests.py` keeps `tests/references/akita-sc`
read-only and applies durable harness fixes to the throwaway workdir on every
`ensure_workdir()` call:

- `tests/puya_parity/reference_harness_patches.py` contains explicit, exact-text,
  idempotent patches for the copied reference test files (RC-017 route/parser/label
  adaptations and the RC-009 stale input fix). Applying them twice is a no-op.
- `ensure_workdir_git()` (re)creates minimal git metadata in the workdir and copies
  the reference repo's tracked-file index, so `git ls-files '*.ts'` in
  `projects/akita-plugin` resolves the reference repo's tracked TS files (RC-019).

### RC-017 genesis hash constant fix

The initial harness pass found that `tests/puya_parity/akita_social_core/common.rs`
declared `MAINNET_GENESIS_HASH` with two wrong bytes (`0x53, 0xa9` instead of
`0x56, 0x8e` at offsets 13-14), emitting
`pushbytes 0xc061c4d8fc1dbdded2d7604be453a93f6d041987ac37bde4b620b5ab39248adf`.
The constant is now fixed to the canonical 32-byte MainNet genesis hash decoded from
the reference `MainNetGenesisHash` base64
`wGHE2Pwdvd7S12BL5FaOP20EGYesN73ktiC1qzkkit8=`:
`c061c4d8fc1dbdded2d7604be4568e3f6d041987ac37bde4b620b5ab39248adf`.
The `legacy-abi.test.ts` workdir patch is tightened to require either the reference
base64 push or exactly that canonical 64-hex-digit `0x` constant after
`global GenesisHash`; it no longer accepts arbitrary 32-byte hex.

## RC-006 — preserve explicit `err`/`Fail` branches in optimizer

**Root cause:** `puya-ir` optimizer `simplify_control_ops`'s `is_fail_err_block`
matched any empty block terminating in `IrNodeKind::Fail`, so a conditional branch
to an explicit `Fail` block (e.g. the router fallback generated from
`puya_sdk::abort()`) was rewritten into an `Assert` node. That changed the runtime
failure surface from `err` to `assert failed`, while functional rejection behavior
was unchanged.

**Fix:** `is_fail_err_block` now only matches `IrNodeKind::Fail { explicit: false, .. }`.
Explicit `Fail` blocks (`explicit: true`, including `puya_sdk::abort()` and
`logged_assert!`/`logged_err!`; the logged variants also already carry a `log` op so
they were never matched) keep their branch and emit the `err` opcode. Implicit fail
branches still fold into asserts as before. Added unit tests in
`crates/puya-ir/src/optimize/control_op_simplification.rs` covering both cases.

**Pinned `puya/` submodule commit:** `14cc646b37a36b45747b06c8a6266dd1802476a6`
(previously `6df5bfb6bb882af8c318eddce767589d20f6e5e4`).

## Bundle D — codegen size/opcode reductions (RC-011, RC-012, RC-013)

**Changes:**

- `crates/puya-macros/src/contract.rs`: for `#[arc4_struct]` types with exactly six
  fields, emit `#[inline(never)]` on the generated `arc4_encode`,
  `arc4_decode_unchecked`, and `arc4_validate` methods instead of `#[inline(always)]`.
  This keeps Rust MIR from cloning the generated ARC-4 head/tail codec into every
  call site while retaining inline codecs for smaller structs (call-frame overhead)
  and larger/complex structs (outlining those adds runtime call overhead that pushes
  large deployment/action paths past opcode budgets, e.g. `AkitaDAO.create`).
- `crates/puya-sdk/src/arrays.rs`: removed redundant explicit bounds assertions from
  fixed-element `FixedArray::get` / `Array::get` (and `Immutable*` delegates): the
  underlying `arc4_array_extract_bridge` lowers to `extract3`, which already traps on
  out-of-bounds indexes. Static-element `Array::get` now trims the 2-byte length header
  once and uses a new `arc4_array_body_extract_bridge` over the body, avoiding a
  per-access header-offset add.
- `crates/puya-sdk/src/intrinsics.rs` +
  `crates/rustc_codegen_puya/src/puya_backend/intrinsics.rs`: added
  `arc4_array_body_extract_bridge<A>`, lowered as an `ExtractValue` over the array
  encoding with `length_header: false` (body-only `extract3`).

**Measured results (approval bytes; baseline before Bundle D → after):**

| Contract | Before | After | Target / note |
|---|---:|---:|---|
| `akita_auction_plugin` | 4086 | 4086 | ≤4096 (RC-011 passes) |
| `akita_arc58_guild` | 14615 | 14021 | ≤14040 clears read budget (blocks 109/112); ≤14182 clears one-group push (blocks 124/125) |
| `akita_arc58_guild_factory` | 2590 | 2590 | unchanged |
| `akita_fixed_signer_guild_consensus` | 6319 | 6259 | `addMembers(16)` `appBudgetConsumed` 14076/14072 → **11741**; required opcode carriers 18 → **14** (1+14=15 ≤ 16) |
| `akita_arc58_dao` | 12885 | 12887 | still >12288 (7 pages, RC-014 pin remains; not updated) |

The FixedSigner opcode reduction came primarily from removing the per-iteration
`Array<FixedSignerMember>::get` bounds assertion plus using the body-only static
array extraction (the `validate_member_batch` O(n²) loop runs three times per
`addMembers(16)` action). The 6-field codec outlining is responsible for the Guild
size drop (notably the repeated inline `GuildProposalSettings` codec call sites).

**Validation:**

- Full `cargo +nightly-2026-12-27 test --offline` passed (including all snapshot
  tests; no new snapshot changes from this bundle; 445 parity contracts compiled,
  ARC-56 semantic comparison 98/98 passed).
- `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
  passed.
- Reference LocalNet specs passed:
  - `smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child"`
  - `smart_contracts/arc58/guilds/tests/audit-remediation.e2e.spec.ts -t "a committed self-upgrade still applies"`
  - `smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts -t "executes only the exact voted Guild update group"`
  - `smart_contracts/arc58/plugins/update-akita-dao/guild-factory-push.e2e.spec.ts` (both tests, including the one-group push)
  - `smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts` (all 256-member batches complete)
- Controlled `target/triage/l4/repro_111.ts` (same MockGuildConsensusHost call,
  swapping only FixedSigner approval): final `appBudgetConsumed = 11741`,
  `requiredCarrierCount = 14` (reference: 11291 / 14).
- `smart_contracts/arc58/plugins/update-akita-dao/rollout.e2e.spec.ts`: 11 passed,
  2 expected size-pin failures remain: (1) AkitaDAO `sponsoredMbrAfter` is
  3,692,500 vs pinned 3,592,500 because approval is 12,887 B (7 pages > 12,288 B
  threshold) vs reference 10,866 B; (2) the factory combined-group test pins
  `[14]` txns but now plans `[13]` atomically because `RaffleFactory` approval is
  3,997 B (2 upload chunks instead of 3 at 4,052 B). Frozen references/tests were
  not edited.
- No `puya/` submodule edits were made; `puya/` remains clean at the Bundle F
  `14cc646b3` commit.
