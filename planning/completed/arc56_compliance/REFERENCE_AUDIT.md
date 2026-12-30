# ARC-56 Reference Audit (Akita-sc & xGov-beta-sc)

This audit inspects the reference `.arc56.json` artifacts under `tests/references/akita-sc`
and `tests/references/xgov-beta-sc`, the `akita`/`xgov` entries in
`tests/puya_parity/manifest.tsv`, and the corresponding Rust port sources under
`tests/puya_parity/akita_*` and `tests/puya_parity/xgov/`.

Audit data below is over the **98 manifest-resolved contract artifacts** (`93` Akita +
`5` xGov) unless explicitly noted. It can be reproduced without compiling contracts with:

```bash
python3 tests/puya_parity/arc56_compare.py --report
python3 tests/puya_parity/arc56_compare.py --report --json
```

## 1. Manifest → reference resolution

- `tests/puya_parity/manifest.tsv` has **100** `akita`/`xgov` entries: `95` Akita + `5` xGov.
- Replacing the manifest approval TEAL suffix `.approval.teal` with `.arc56.json`
  resolves **98/98 contract references**: `93` Akita + `5` xGov.
- **Two Akita passkey entries are LogicSigs, not app contracts:**
  - `akita_ed25519_passkey` → `.../artifacts/arc58/keys/Ed25519Passkey.teal`
  - `akita_secp256r1_passkey` → `.../artifacts/arc58/keys/Secp256r1Passkey.teal`
  There are only `.teal` and `.puya.map` artifacts in `artifacts/arc58/keys/`; no
  `.arc56.json` reference exists for either. `arc56_compare.py` reports them as
  skipped LogicSig/no-reference cases (rather than failing reference resolution), and
  reports any missing `.approval.teal`-derived reference as an error.
- Self-check (`compare_docs(ref, ref)`): 98/98 references pass with zero diffs.

## 2. Contract-level metadata

- **`arcs`:** all `98/98` manifest references (and all `170` Akita/xGov reference
  artifacts) use **`[22, 28]`**. There is no `4` or `56` (ARC-4/ARC-56 are implicit).
- **`name`:** plain contract names (e.g. `AbstractedAccount`, `XGovRegistry`).
- **Top-level key set:** every reference has
  `arcs, bareActions, byteCode, compilerInfo, events, methods, name, networks, source,
  sourceInfo, state, structs, templateVariables`; `desc` is optional and present on
  `40/98` contracts (`38` Akita, `2` xGov). No reference has top-level
  `recommendations` or `scratchVariables`.
- **`networks`:** always `{}` in all references (build/deployment-specific; ignored by
  the comparator along with `byteCode`, `source`, `sourceInfo`, `compilerInfo`).
- **`bareActions`:** always has `create` and `call` arrays:
  - `83/98`: `{"create": [], "call": []}`
  - `15/98`: `{"create": ["NoOp"], "call": []}`
- **`events`:** always a top-level array; `93/98` contracts have `[]`, four have five
  events, one (`XGovRegistry`) has six events (26 contract events total). All 26
  top-level events are referenced by at least one method.
- **`templateVariables`:** always present at top level, even when empty (`{}` for
  `95/98` contracts). No reference entries include a `value` field. Observed entries:
  - `SunsetContract`: `"SUNSET_CALLER": {"type": "address"}`
  - `WalletFactorySunsetContract`: `"SUNSET_CALLER": {"type": "address"}`
  - `XGovRegistry`: `"entropy": {"type": "AVMBytes"}`
  Port sources already declare `template_var::<Address>("SUNSET_CALLER")` (in
  `tests/puya_parity/akita_marketplace/common.rs`) and
  `template_var::<Bytes>("entropy")` (in `xgov_registry`), but current lowering
  collapses both to AVM slot types, so `SUNSET_CALLER` currently loses `address`.

## 3. Methods and events

### Method object shape

Every reference method has keys
`actions, args, events, name, readonly, recommendations, returns`, plus optional
`desc` (`511/1402` methods have `desc`).

- **`readonly`:** always present; `False` 1129, `True` 273.
- **`actions`:** always `{ "create": [...], "call": [...] }`:
  - `call: ["NoOp"], create: []` — 1279
  - `call: [], create: ["NoOp"]` — 83
  - `call: ["UpdateApplication"], create: []` — 27
  - `call: ["DeleteApplication"], create: []` — 13
- **`recommendations`:** present on **all 1402/1402** methods and always `{}` (zero
  non-empty recommendations in Akita/xGov references).
- **Method `events`:** always present as an array, including `[]` when none:
  `1360` methods have `0`, `40` have `1`, one has `2`, one has `3`. Method event
  entries use the same object shape as top-level event definitions, and duplicate
  event definitions match the top-level definition exactly.
- **`defaultValue`:** **0 occurrences** in Akita/xGov references (all 3475 method
  args). ARC-56 supports it and the comparator still diffs it when present; the
  existing `devportal_abimethod_options`/`arc_56` fixtures cover it separately.
- **`desc`:** optional prose: methods `511/1402`, args `329/3475`, returns `37/1402`,
  events `11/26`, event args `2/128`. Struct fields have no `desc`.

### `type` and `struct` rendering

- `Method.args[].type`, `Method.returns.type`, and `Event.args[].type` are always
  **expanded canonical ABI types**; bare struct names never appear in `type`.
- Named structs use a separate optional top-level **`"struct"`** field:
  - method args: `132` occurrences (`130` Akita + `2` xGov)
  - method returns: `126` occurrences (`122` Akita + `4` xGov)
  - event args: `0` occurrences (but the field is still supported by the spec and
    comparator)
- Only the **top-level** named struct gets `"struct"`. Nested structs inside tuples,
  arrays, or struct fields are recursively expanded in `type` without a nested struct
  marker. Examples from references:
  - `EscrowConfig` → `{"type": "(string,uint64)", "struct": "EscrowConfig"}`
  - `ProposalDetails` →
    `"(uint8,byte[36],(uint64,uint64,uint64),address,uint64,uint64,uint64,(uint8,byte[])[])"`
  - `GuildBaseConfig` → deep nested tuple expression with no nested struct names
  - `ViewPayWallValue` →
    `((uint8,uint64,uint64)[],(uint8,uint64,uint64)[])` (arrays of expanded struct tuples)
- `returns` has `{"type": "void"}` for no return; otherwise `type`, optional `struct`,
  optional `desc`.
- `args[]` objects use `name`, `type`, optional `struct`, optional `desc` (and
  optional `defaultValue` in the spec). `name` and `type` are present in every
  reference arg; `struct` appears only with named-struct args.
- Event definitions use `name`, `args`, optional `desc`; event args use `type`,
  `name`, optional `desc`/`struct`.

## 4. `structs` table

- `structs` is a JSON object mapping struct name → ordered array of
  `{"name": ..., "type": ...}` fields. All 1213 struct field entries in the 98
  manifest references (1669 across all 170 artifacts) are `name`/`type` strings (no
  nested `StructField[]` arrays observed).
- Field `type` is an ABI type string, or a direct **struct name** when the field type
  is a named struct (`54/1213` fields in manifest references are direct struct-name
  references). Examples:
  - `StakingPool.StakingPoolState.stakeKey` → `{"name": "stakeKey", "type": "RootKey"}`
  - `Guild.GuildProposalSettingsConfig.upgradeApp` → `"type": "GuildProposalSettings"`
  - `AkitaDAO.Object752A5B25.upgradeApp` → `"type": "ProposalSettings"`
- Arrays/tuples in struct fields are expanded canonically, e.g.
  `byte[][]`, `uint64[3]`, `(uint8,uint64,uint64)[]`,
  `(uint64,uint8,uint64,uint64,uint64,bool)[]`.
- Struct names are per-contract plain identifiers; there are **no** `::` or dotted
  names in Akita/xGov reference artifacts. Name disambiguation examples actually seen:
  - Compiler-generated anonymous TS object names: `Object752A5B25` (`AkitaDAO`),
    `ObjectC3416591` (`StakingPool`), `Object75E64AB9`, `ObjectA68503ED`,
    `ObjectA760343E`, `ObjectEEB10897` (`FixedSignerGuildConsensus`).
  - Cross-module disambiguation in Rust fixture tests uses `sub::StructTwo`, but that
    convention is not present in the Akita/xGov references.
- **Rust keyword field names are preserved verbatim in references:** `type` appears in
  14 field definitions (`13x uint8`, `1x uint64`, e.g. `AllowanceInfo`, `GuildVote`,
  `StakingPoolState`, `RootValue`), and `ref` appears in 4 (`byte[16]`, `byte[]`,
  `byte[32]`, e.g. `PostValue`, `ReactionListKey`, `ReactionsKey`, `VoteListKey`).
  Current Rust ports/fixtures sometimes expose `type_`; references require `type`.

## 5. State schema, keys, and maps

All references have `state = {schema, keys, maps}` with all three scopes present in
both `keys` and `maps` (`global`, `local`, `box`). Local keys/maps are empty in every
Akita/xGov reference; global maps are also empty. State metadata is in `box` maps and
`global`/`box` keys.

### `state.keys.global` / `.local` valueType rules

- `state.keys.global.keyType`:
  - **Akita: `AVMString` for all 481 keys.**
  - **xGov: `AVMBytes` for all 108 keys.**
  This tracks the source key literal type (TS strings vs Python `Final[bytes]`
  config constants), even though all observed key bytes are UTF-8 text. `local` is
  empty; `box` keys follow the same declared-key-literal type rule:
  - Akita `state.keys.box`: 15 keys, all `keyType: "AVMString"`.
  - xGov `state.keys.box`: 2 keys; `Proposal.metadata` (Python `Final[str] = "M"`) is
    `AVMString`, while `XGovRegistry.proposal_approval_program` (Python
    `Final[bytes] = b"pa"`) is `AVMBytes`.
- **Native raw global/local key value types (`valueType`):**
  - `u64`, `bool`, `AppId`, `AssetId` → **`AVMUint64`**
    (e.g. xGov `paused_registry: GlobalState<bool>` → `AVMUint64`; Akita `activated`,
    `allowLateSignups`, `akitaDAO`, `avatar` → `AVMUint64`).
  - `String` → **`AVMString`**
  - dynamic `Bytes` → **`AVMBytes`**
  - `Address` → **`address`** (ABI label, not `AVMBytes`)
  - `arc4::UInt8` / `Uint8`-size enums (e.g. `Poll.type`, `StakingPool.status/type`,
    `FixedSignerGuildConsensus.weightMode`, `AkitaDAO.state`) → **`uint8`**
  - `arc4::UInt128` (e.g. `Auction.bidTotal`) → **`uint128`**
  - Named ARC-4/packed structs → **struct name** (e.g. `EscrowConfig`,
    `ProposalSettings`, `GuildProposalSettings`, `FunderInfo`, `AkitaAppList`,
    `WalletFees`, `RootKey`)
  - Arrays/tuples → expanded ABI type (e.g.
    `((uint64,string),uint8,uint64)[]` for `AkitaDAO.revenueSplits`)
- **`FixedBytes` / `bytes<N>` differences (important):**
  - Akita TS `bytes<32>` / `bytes<0>` are native byte types and render as
    **`AVMBytes`** in storage metadata, not `byte[N]`:
    `AbstractedAccount.salt` → `AVMBytes`; `AbstractedAccount.executions` and
    `AkitaDAO.executions`/`bootstrapKeys` keyType → `AVMBytes`;
    `StakingPool.disbursements` map valueType → `AVMBytes`.
  - xGov Python `typ.Bytes32` (`StaticArray[Byte, 32]`) and `typ.Empty`
    (`StaticArray[Byte, 0]`) render as **`byte[32]`** / **`byte[0]`**:
    `Proposal/XGovRegistry.committee_id` → `byte[32]`, `Council.members` value →
    `byte[0]`.
  - Therefore the same Rust `FixedBytes<N>` port type cannot map uniformly: Akita
    `FixedBytes<32>`/`FixedBytes<0>` need `AVMBytes` while xGov `Bytes32`/`Empty`
    need `byte[32]`/`byte[0]`.

### `state.keys.box` valueType rules

Observed:
- `Box<Bytes>` / `BoxRef`-style raw byte boxes (factories `boxedContract`,
  `FixedSignerGuildConsensus.memberWeights`,
  `SubscriptionGuildConsensus.offeringWeights`, `Auction.weightTotals`,
  `Raffle.weightTotals`, `SubscriptionsPlugin.description`, xGov
  `XGovRegistry.proposal_approval_program`) → **`AVMBytes`**.
- `Box<u64>` (`StakingPool.activeRounds`) → **`uint64`** (not `AVMUint64`).
- `state.keys.box` keys: `keyType` declared string/bytes as above; entry fields are
  `key` (base64), `keyType`, `valueType`, optional `desc`.

### `state.maps.box` keyType/valueType rules

Map key/value types are **not** the same as raw global key value types:

- `keyType`:
  - `u64` → **`uint64`** (62 occurrences)
  - `Address` → **`address`** (21)
  - dynamic `Bytes` → **`AVMBytes`** (14)
  - `String` → **`AVMString`** (5)
  - named structs → **struct name** (e.g. `PluginKey`, `SubscriptionKey`,
    `GuildVoteKey`, `AllowanceKey`, `WalletEscrowKey`, `ObjectA760343E`)
  - no `bool`/`FixedBytes` map keys observed in the manifest references.
- `valueType`:
  - `u64` → **`uint64`** (28 occurrences; note not `AVMUint64`)
  - `Address` → **`address`** (1)
  - `String` → **`AVMString`** (4)
  - dynamic `Bytes` → **`AVMBytes`** (14)
  - `FixedBytes<0>` from xGov Python `Empty` → **`byte[0]`** (1, `Council.members`)
  - named structs → **struct name** (e.g. `OperatorAndValue`, `GuildVote`,
    `RefundValue`, `EntryData`, `XGovSubscribeRequestBoxValue`)
  - arrays/tuples → expanded ABI type (e.g. `(address,bool)[]`,
    `(byte[32],uint64)[]`, `address[]`, `(uint64,uint64,uint64,uint64)[4]`,
    `((uint64,string),uint8,uint64)[]`)
- `state.maps.box` entries have `prefix` (base64), `keyType`, `valueType`, optional
  `desc`; no `key` field. Across the 141 manifest reference maps, prefixes are 1 byte
  for 121 maps, empty `""` for 19 Akita maps, and 2 bytes for 1 map
  (`XGovRegistry.request_unsubscribe_box` = `"ru"`).
- `state.keys` entries have `key` (base64), `keyType`, `valueType`, optional `desc`;
  no `prefix`.

## 6. Likely Phase 5 divergences

### Compiler-level (ARC-56 emitter / metadata capture)

1. **`arcs` hardcoded wrong:** current emitter always writes `[4, 22, 28, 56]`; all
    Akita/xGov references require `[22, 28]`.
2. **Method/event struct types not structured:** `ty_to_arc56()` returns a bare
   struct name for both `type` and (missing) `struct`. References require expanded
   canonical ABI `type` plus top-level optional `"struct"` (132 arg + 126 return
   occurrences). Nested structs must expand recursively (struct field table may
   still reference struct names directly).
3. **Storage type rendering is context-blind:** raw `state.keys.global/local` values
   need native labels (`AVMUint64` for u64/bool/AppId/AssetId, `AVMString`, `AVMBytes`,
   `address`), while map/box values use ABI-ish labels (`uint64`, `uint8`, structs,
   `byte[N]`, arrays). Current emitter reuses method `ty_to_arc56()` for all storage,
   emitting `uint64`/`string`/`byte[]`/`bool` in global keys.
4. **KeyType hardcoded to `AVMString`:** `write_storage_keys` always writes
   `"keyType": "AVMString"`; xGov global keys (108) and one xGov box key require
   `AVMBytes`; Akita keys and xGov `Proposal.metadata` require `AVMString`. KeyType
   must be driven by declared key literal type (string vs bytes), not hardcoded.
5. **`FixedBytes<N>` mapping conflict:** unconditional `byte[N]` cannot match both
   Akita TS `bytes<N>` → `AVMBytes` and xGov Python `StaticArray[Byte, N]` →
   `byte[N]`; needs port-level type/annotation context (or distinct Rust storage
   wrappers) plus emitter support.
6. **Template variable types collapse:** `template_vars.rs` emits only `AVMUint64` /
   `AVMBytes` based on TEAL slot type; references require `SUNSET_CALLER` → `address`
   and xGov `entropy` → `AVMBytes`; typed capture must preserve declared type.
7. **Empty `templateVariables`:** current emitter omits `templateVariables` when empty;
   all 98 references include it (`{}` when no vars). Comparator reports presence
   mismatch even for `{}`.
8. **Method structural fields:** current emitter omits `recommendations` (references:
   all 1402 methods have `{}`) and omits method `events` when empty (references:
   every method has `"events": []`; 1360 empty). Comparator flags both.
9. **Keyword field names:** current Rust fields often use `type_` (or need raw
   identifier/rename support); references preserve `"type"` (14 field occurrences) and
   `"ref"` (4 occurrences). Selector expansion is unaffected, but client-visible
   struct field names differ.
10. **`desc` emission:** current emitter always writes `desc: ""` on contract/method/
    args/returns; references often omit `desc` (optional prose). Comparator ignores
    `desc` by default (`--strict-desc` to compare), so this is not a blocker.
11. **Unsolicited/optional fields:** current emitter's `scratchVariables` appears only
    when configured (none in Akita/xGov refs); `networks`/`source`/`byteCode`/
    `sourceInfo`/`compilerInfo` remain ignored build-specific fields.
12. **`bool`/`u8` nuance:** `arc4::UInt8`/enums already render as `uint8`, which
    matches references for those fields; `bool` must render as `AVMUint64` for raw
    global/local storage (and likely `bool`/ABI where box/map uses ABI), not `bool`
    in global keys. `u64` must be `AVMUint64` in global/local keys but `uint64` in
    box keys/map values.

### Port-level / metadata-annotation gaps to reconcile

1. **xGov byte keys need representation:** current `#[state(key = "...")]` only
   supports string keys and emits `AVMString`. xGov ports need a way to declare byte
   keys (or an explicit keyType annotation) for all xGov global keys and
   `XGovRegistry.proposal_approval_program` (`AVMBytes`), while
   `Proposal.metadata` stays `AVMString`. All 108 xGov global keys currently share
   the Akita string-key path and will diff until this is expressed.
2. **Akita vs xGov `FixedBytes` port types:** ports such as
   `akita_abstracted_account` (`salt: GlobalState<FixedBytes<32>>`),
   `akita_arc58_dao` (`executions`/`bootstrapKeys` keyed by `FixedBytes<32>`), and
   `akita_staking_pool` (`disbursements` value `FixedBytes<0>`) use the same Rust
   `FixedBytes` alias as xGov `Bytes32`/`Empty`. To match references, Akita raw-byte
   cases should emit `AVMBytes` (e.g. via `Bytes`/annotation), while xGov keeps
   `byte[32]`/`byte[0]`.
3. **`SUNSET_CALLER` port declaration is already typed** (`template_var::<Address>`
   in `akita_marketplace/common.rs`), so once Phase 3 captures declared types it
   should match `address` without a port change.
4. **State key/prefix names and method/event ordering** need to be checked once
   metadata rendering is fixed; current ports declare explicit keys/prefixes, but the
   comparator will surface any remaining port-level name/prefix/schema/action/readonly
   drifts across all 98 contracts.
5. **`type_` fields across Akita ports/tests** (e.g. `StakingPoolState`, staking
   fixtures) should be migrated to `r#type` or an explicit rename attribute once
   Phase 4 support lands; `ref` fields likewise need raw/renamed identifier support
   where Rust keywords or `ref` naming collide.

## 7. Comparator usage

`tests/puya_parity/arc56_compare.py` implements the semantic 1:1 diff:

```bash
# Reference audit (no contract compilation)
python3 tests/puya_parity/arc56_compare.py --report
python3 tests/puya_parity/arc56_compare.py --report --json
python3 tests/puya_parity/arc56_compare.py --report --filter xgov

# Compare emitted artifacts (default root target/test-out/puya_parity/<id>/<crate>.arc56.json)
python3 tests/puya_parity/arc56_compare.py
python3 tests/puya_parity/arc56_compare.py --emit-root target/test-out/puya_parity
python3 tests/puya_parity/arc56_compare.py --emit-dir /path/to/one/case/dir --filter xgov_council
python3 tests/puya_parity/arc56_compare.py --filter akita_staking_pool,xgov_council --summary
python3 tests/puya_parity/arc56_compare.py --filter xgov_registry --json
```

It reports per-case/per-field diffs, summary counts by field category, missing
emitted artifacts (non-zero exit), missing references (non-zero exit for contract
entries), and ignores only build-specific fields plus JSON key order, with optional
`--strict-desc` to include `desc` prose.
