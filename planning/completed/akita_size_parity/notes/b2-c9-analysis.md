# Wave 0/1 read-only analysis: B2 semantic gate, C9 pooling, C7 router

Scope: read-only inspection of the Akita reference Puya-TS sources/artifacts, the Rust
parity ports, and the baseline artifacts under `target/test-out/puya_parity` (plus
read-only inspection of `crates/puya-macros/src/contract.rs`,
`crates/puya-sdk/src/**`, and `crates/rustc_codegen_puya/src/puya_backend/{pipeline,gap,lower,intrinsics}.rs`).
No builds, tests, or repository edits were made. Note: the working tree already has
concurrent WIP changes (e.g. bool codec, `diamond_select.rs`, several port/common.rs
files); all byte counts/opcode observations below are from the committed/pre-WIP
baseline artifacts unless explicitly stated. Re-measure after rebasing WIP changes.

---

## 1. B2 semantic decision matrix: strict vs lazy ARC-4 decoding

### Policy anchor (RC-009)

`planning/completed/akita_reference_triage/IMPLEMENTATION_NOTES.md` §RC-009 keeps
`Arc4Codec::arc4_decode` **strict about fixed-struct payload length** (`len == encoded_size`).
The reference Puya-TS decoder was accidentally lenient on a stale 48-byte payload for a
16-byte struct; the reference e2e input was patched instead of weakening Rust decoding.
The safe rule for 2A/2B is therefore:

- **Keep strict/canonical validation on externally supplied payloads** (caller `bytes`
  arguments, action/config payloads, cross-app global reads, ABI-return payloads).
- **Do not pool/pass unchecked malformed bytes into state or inner calls** unless the
  reference behavior is explicitly chosen and tested; do not silently weaken fixed-length
  or canonical-encoding checks.
- **Safe size optimizations** are: validate once with the same checks, then keep raw bytes
  (skip decode→re-encode when canonical), extract only needed fields with
  `decode_unchecked`/field offsets *after* validation, use raw forwarding for unchanged
  pass-through bytes, and use field-level box access for contract-owned storage.
- Note that Rust storage helpers are already **unchecked** on reads:
  `#[arc4_struct]` generates `StateValue::*_unchecked` and `Packable::from_bytes_unchecked`
  (`crates/puya-macros/src/contract.rs` codec generation; `crates/puya-sdk/src/storage.rs`
  `GlobalState`/`Box`/`BoxMap`/`BoxView` getters call `from_bytes_unchecked` /
  `arc4_decode_unchecked`; writes call `to_bytes`/`arc4_encode`). The B2 strictness delta is
  therefore mostly at **explicit `arc4::decode::<T>(bytes)` sites** and **ABI route argument
  decoding** (ABI typed args are strict in both reference routers and Rust).

### Decision matrix

| Contract | Reference decode/validation paths | Rust baseline paths (strict vs lazy) | Malformed-input / trap behavior if made lazy | Recommendation |
|---|---|---|---|---|
| `akita_merkle_asset_gate` | `register`: asserts `args.len() >= 35`, stores raw `args` for `decodeArc4<MerkleAssetGateRegistryInfo>` (no tuple/string-header validation). `check`: asserts `args.len() >= 12`, lazy `decodeArc4<MerkleAssetGateCheckParams>(args)` extracts `asset`/slices `proof`; no exact `(uint64,byte[32][])` outer/proof length check. Reads registry box by `box_extract` field offsets; `getEntry` returns raw box bytes. | `register`: explicit `arc4::decode::<MerkleAssetGateRegistryInfo>(args)` in `gate/src/lib.rs` validates tuple tail pointer/string length, then `BoxMap::set` re-encodes. `check`: explicit `arc4::decode::<MerkleAssetGateCheckParams>(args)` validates tuple tail pointer and `len == 2 + 32*count` for proof, then re-encodes proof for inner call. `BoxMap::get` is unchecked field decode. `getEntry` re-encodes decoded box value. | Reference accepts overlong/malformed registry payloads at `register` and forwards malformed proof bytes to `Meta.verify`; Rust currently traps earlier at `arc4::decode`. Making Rust fully lazy would drop those checks. | Preserve strict caller validation (RC-009). Safe: after strict validation, store/forward raw `args` (canonical encode equals input) instead of decode→re-encode; keep field-level box extraction; `getEntry` can return raw box bytes after write-side validation. |
| `akita_merkle_address_gate` | Same shape as asset gate: `register` asserts min 35 and stores raw `args`. `check` asserts min 2 only; lazy `decodeArc4<Proof>(args)` and TEAL shows raw `args` forwarded as the proof argument to `Meta.verify` without proof array length/header validation. Box fields via `box_extract`; `getEntry` raw box bytes. | `register`: strict `arc4::decode<MerkleAddressGateRegistryInfo>` + re-encode. `check`: strict `arc4::decode<Proof>` validates `len == 2 + 32*count` and re-encodes proof. `registry.get` unchecked field decode; `getEntry` re-encode. | Reference accepts malformed proof headers/trailing bytes and relies on downstream `Meta.verify`; Rust traps at `check`. Malformed registry payloads accepted/stored by reference but rejected by Rust. | Preserve strict caller checks (RC-009). Replace decode→encode on `register`/`check` with strict validate-once + raw pass-through (saves `itob`/`concat`/extract overhead with identical accepted set); raw `getEntry`. |
| `akita_arc58_nfd_plugin` | `runningGrant` reads wallet app-global `current_plugin` and lazily `decodeArc4<PluginKey>` (`extract_uint64` at 0, `extract 8 32`, escrow length at 40 + `substring3`); no len>=42/tail-pointer==42/exact string-length check. `grant_info` ABI return `arc58_getPlugins` array is validated by generated reference code (outer array + per-element tail/length loop); `grant_info(...).useExecutionKey` reads field via `getbit`. Storage boxes/globals use lazy field extraction. | `running_grant` uses explicit `arc4::decode::<PluginKey>(value)` in `akita_arc58_plugins_nfd/common.rs`: asserts `len >= 42`, tail pointer at 40 == 42, and escrow length exactly consumes remaining bytes. `grant_info` uses `AbiCall::submit_ret::<DynamicArray<PluginInfo>>` (generated strict decode of returned array/struct; TEAL has `dyn_body_validate_elem` + `dyn_array_get`). Box/global getters for `AutoRenewal` etc use unchecked `Packable`. | Rust rejects overlong/odd-tail/mismatched-length `current_plugin` values that reference accepts by field extraction. Legitimate wallet writes canonical `PluginKey`; malformed value only from wrong/malicious wallet state. | Keep strict `PluginKey` validation by default (safer, preserves RC-009 policy). Safe optimization: validate once then extract fields and construct the `arc58_getPlugins` argument from raw `value` (canonical bytes) instead of re-encoding `plugin`/`caller`/`escrow`; keep strict ABI-return validation. If `PluginKey` is later judged trusted, document a deliberate `decode_unchecked` exception per type/contract. |
| `akita_subscription_guild_consensus`, `akita_fixed_signer_guild_consensus`, `akita_locked_token_guild_consensus` | `getGuildSettings`: cross-app global read returns raw bytes; `decodeArc4<GuildProposalSettings>` is lazy. `validateGuildSettings` concatenates 9 raw settings into an array (`0x0009` + 9 concatenations) and loops `settings[i]` as a 48-byte `extract3` slice; each `validateSettings` reads fields via `extract_uint64` offsets 8/16/24/32/40. No `len == 48` check before concatenation; extra bytes are ignored, short entries can mis-slice adjacent settings/trap later. Caller `bytes` `config`/`governanceConfig` and action `data` payloads use lazy `decodeArc4<...>` field extraction. ABI typed struct parameters (`requirements`, `GuildVote`, etc.) are strictly decoded by both reference and Rust routers. Box/global storage values are lazy field extraction in reference; Rust `BoxMap`/`GlobalState` access is unchecked. | Baseline Rust `read_guild_setting` did explicit `GuildProposalSettings::arc4_decode(encoded)` (assert `len == 48`), then pushed decoded/re-encoded structs into `Array<GuildProposalSettings>` and re-decoded each in `validate_guild_settings` (outlined 6-field codec: `arc4_validate`/`decode_unchecked`/`encode` called per item). Action/config `bytes` payloads (`validateConsensusAction`, `create`, `configurationMbr`, `configure`, `applyConsensusAction`) use explicit `arc4::decode::<...>` strict validation. Storage boxes/globals and ABI return structs use unchecked `Packable` decoders / generated typed decoding. | Reference accepts overlong global settings (>48 B) and ignores trailing bytes; short/total-malformed settings may not trap at the same point. Rust strict decode rejects overlong and short values immediately. Caller `bytes` action/config payloads with extra bytes are accepted by reference lazy extraction but rejected by Rust strict decode. No leniency difference found for typed ABI struct params (both strict at router). | Keep strict external caller-`bytes` validation (security: config/action payloads control consensus policy) and keep strict fixed 48-byte check for guild settings if RC-009 policy is applied uniformly. Safe optimization preserving exact checks: validate raw 48-byte slice once (`assert len == 48` or `arc4_validate`) then use `decode_unchecked`/field extraction; avoid decode→re-encode→Array push→re-decode (raw 9-setting concat as in reference, or 9 raw offsets). For contract-owned boxes, unchecked field access is already the design and can be kept. Document intentional overlong-rejection divergence and add malformed-input tests. |
| `akita_arc58_dao_types` | All 16 methods take typed ARC-4 struct ABI params. Reference router **strictly validates** tail pointers and final total length for each struct/dynamic array, then returns raw argument bytes (no re-encode). | Baseline Rust also strictly validates struct params in method bodies via `Arc4Codec::arc4_decode` (`arc4_validate` + `arc4_decode_unchecked`); 15/16 methods optimize to raw-arg validate + log, but `proposalExecutePluginShape` (6-field `ProposalExecutePlugin`, `outline_codec = n == 6`) emits outlined `arc4_validate_10` + `arc4_decode_unchecked_12` + `arc4_encode_39` and logs re-encoded bytes. | Making validation lazy/unchecked would accept malformed struct args that reference router **also rejects** → wrong parity and weaker safety. No reference leniency for typed ABI struct args; only decode→encode overhead differs. | **Preserve strict ABI validation.** Safe: remove decode→encode on `proposalExecutePluginShape` (validate raw arg, return raw arg) and specialize/remove unnecessary codec outline; malformed behavior stays identical. |
| `akita_arc58_dao` | Caller `bytes` proposal-action `data` payloads, `updateFields` `value`, and config/action structs are decoded lazily via `decodeArc4<ProposalX>`/`<AkitaAppList>` etc: field offsets/extracts without exact length checks; `updateField` for list/settings globals stores raw `value` directly (`app_global_put`) after a lazy decode that is not read (TEAL puts `dig 8` raw bytes). Cross-app/self globals/boxes read field-wise lazily. Typed ABI params are strict in both routers. | Baseline `akita_arc58_dao/src/lib.rs` explicitly `arc4::decode::<ProposalX>(data)` in execute/validate paths and `updateField` explicitly `arc4::decode::<AkitaAppList/.../ProposalSettings>(value)` before `.set`, meaning strict length/canonical validation and re-encode on write. `calc_percent`/`percentage_of` helpers use `logged_assert!(..., "errIpct"/"errIpoa")`, whereas reference uses plain `assert` (comment only). Storage boxes/globals use unchecked `Packable` getters/setters. | Reference accepts overlong/noncanonical `ProposalX.data` / `updateField.value` and stores raw bytes (later field reads may trap or silently ignore trailing bytes). Rust rejects overlong/noncanonical payloads at decode. For `errIpct`/`errIpoa`, Rust logs `ERR:...` + `err` where reference traps via `assert` with no log. | Keep strict validation for caller action payloads and `updateField` config (governance/security-critical; matches RC-009). Safe optimization: validate once then store raw bytes / forward raw; field-extract after validation; avoid decode/re-encode cycle for boxes/global writes. Align the two plain-assert helpers to `assert_msg!`/`assert` (see C9). |
| `akita_arc58_guild` | Same pattern: action `data` payloads, `governanceConfig`/config `bytes`, and proposal settings are `decodeArc4<GuildProposal...>` lazy field extraction; global/box state field-wise lazy; `GuildProposalSetSettings` etc extra bytes ignored. Typed ABI params strict in both. | Baseline `akita_arc58_guild/src/lib.rs` has many explicit `arc4::decode::<GuildProposal...>(data)` sites (validateAction, classSettings, execute, bootstrap, cost paths) with strict validation; config decode strict. Storage `BoxMap`/`GlobalState` protocol structs use unchecked `Packable` getters/setters; 6-field `GuildProposalSettings` codec outlined per element in consensus loops. | Reference accepts overlong action/config bytes and malformed tail headers if fields extract; Rust rejects. Storage malformed boxes: both field-extract unchecked on Rust `get` vs reference lazy; writes canonicalize in Rust. | Same: keep strict external `bytes` validation and 48-byte settings checks; optimize by validate-once/raw-forward/raw-store, specialized per-layout validation without rechecks, field-level box updates; keep unchecked field reads for contract-owned state. |
| `akita_staking_pool` | No general `decodeArc4` on storage; typed storage values are lazy field extraction in reference. `getFunder`/funder app-global field reads lazy; gate `GateArgs` from gate transaction app arg is lazily decoded/sliced in reference (`decodeArc4<GateArgs>` in gated flows); RNG `uint64[]` return from `pcg64Random(...).bytes` is `decodeArc4<uint64[]>` lazy in reference. | Baseline `akita_staking_pool/common.rs` uses `arc4::decode_unchecked` for app-list/fee/funder-like helpers, but `get_funder` does strict `arc4::decode::<FunderInfo>(bytes)` and `get_gate_args` does strict `arc4::decode::<GateArgs>(gate_txn.app_args(3))`. Storage `BoxMap`/`Box` struct getters use unchecked `Packable`; `pcg64_random` builds `DynamicArray<u64>` directly in Rust (no strict decode of RNG bytes). | Overlong/odd `funder` global or malformed `GateArgs` outer array/length headers: reference extracts only needed fields/lazy slices; Rust strict decode rejects. Storage malformed values: Rust `Packable::from_bytes_unchecked` field extraction matches reference lazy read roughly; writes canonicalize. | Keep strict ABI/entry validation. `funder` is contract-written app-global; can replace strict `arc4::decode<FunderInfo>` with explicit field extraction (`decode_unchecked`) after optional length check, matching reference (small win). `GateArgs` comes from gate txn validated by gate app ID/args; if strictness is required keep strict validate-once + extract, else document trusted-gate `decode_unchecked`; avoid decode→re-encode in inner calls/box writes. |
| `akita_subscriptions` | No `decodeArc4` calls in reference TS; all typed storages are lazy field extraction; ABI method params/returns are strictly validated by generated router/codecs in both reference and Rust. | Baseline Rust uses `#[arc4_struct]` generated `Packable`/`StateValue` (unchecked reads, canonical re-encode on writes) for `Service`/`SubscriptionInfo` etc; no explicit strict `arc4::decode` on storage; typed ABI params/returns use strict `arc4::decode` (same as reference router). Large deltas are whole-box decode/encode cycles (C6) and repeated array/inner-call re-encoding (C4), not strict-vs-lazy acceptance. | Switching storage reads to field-level unchecked/raw access does not change valid-state behavior; malformed contract-owned box bytes are already read via unchecked `Packable` field extraction (close to lazy reference); full-box `set` currently re-encodes/canonicalizes where reference may `box_replace` bytes. | No strictness blocker for C6/C5 on `akita_subscriptions`. Keep strict ABI argument/return decoding; migrate hot boxes to `BoxView`/`box_extract`/`box_replace` and raw pass-through for stored/returned dynamic fields; preserve write-side encoding. |

### C4 bool/u8 semantic note (part of B2 gate)

Reference bool encoding is `0x80` true / `0x00` false and decode uses `getbit 0`; baseline
Rust bool decode uses `get_byte(0) != 0`. Both assert `len == 1`, but for malformed bytes
(`0x01`, `0x02`, …, `0x7f`) baseline Rust treats any nonzero byte as `true`, while
reference `getbit 0` treats only MSB-set bytes (`>= 0x80`) as true. The worktree WIP already
switches Rust to `get_bit(0)`; that aligns with reference valid encoding but **changes
malformed-bool behavior** (0x01 becomes false instead of true). This should be documented as
intentional alignment with reference/ARC-4 encoding; if malformed bool rejection is desired,
add an explicit value check (`byte == 0 || byte == 0x80`) rather than relying on nonzero.
u8 decode/encode is length-1 strict in both; pass-through elimination must preserve the
`len == 1` assertion at ABI boundaries.

### B2 gate outcome

- **Do not** broadly switch `Arc4Codec::arc4_decode` to lazy/unchecked SDK behavior.
- **Do** allow 2A/2B optimizations that (a) validate once with identical checks, (b)
  forward/store raw bytes when canonical validation proves `encode(decode(x)) == x`, and
  (c) use specialized/layout-aware strict validators instead of generic decode→re-encode.
- For contract-owned boxes/globals, unchecked field-level reads are already Rust's storage
  model and can be extended safely; external `bytes` payloads (proposal actions,
  consensus action/config payloads, merkle `args`, `PluginKey` from wallet state) should
  keep strict checks unless a per-type decision explicitly accepts the reference leniency.
- Add malformed-input parity tests for the few places where reference accepts overlong
  bytes and Rust intentionally rejects them (`merkle_*` register/check payloads, consensus
  settings/action payloads, DAO `updateField` values, NFD `PluginKey`, `FunderInfo`).

---

## 2. C9 error-string/constant pooling audit

### Method and aggregate result

Parsed all `pushbytes`/`pushbytess` literals and `bytecblock` entries in the 34 target
approval TEALs (baseline `target/test-out/puya_parity/<id>/<id>.approval.teal`) and the
matching reference artifacts (paths from `tests/puya_parity/manifest.tsv`). Literal lengths
are decoded payload bytes; `ERR:`/`AER:` literals are counted separately.

Aggregate across the 34 target contracts:

| Metric | Rust baseline | Puya-TS reference |
|---|---:|---:|
| Inline `pushbytes`/`pushbytess` literal bytes (all) | 11,588 | 10,587 |
| Inline `ERR:`/`AER:` literal bytes (occurrences) | 5,281 (480) | 3,917 (356) |
| `bytecblock` entries / literal bytes | 620 / 4,850 | 783 / 6,189 |
| Pooled `ERR:`/`AER:` entries / bytes | 117 / 1,287 | 237 / 2,607 |
| **Total ERR literal bytes (inline + pool)** | **6,568** | **6,524** |
| Duplicate ERR literal occurrences within a contract | **0** | **0** |
| Non-ERR inline / pool literal bytes | 6,307 / 3,563 | 6,670 / 3,582 |

Key finding: **the "inline error literal deltas" in the plan are mostly Rust's total inline
ERR payload bytes, not deltas against the reference.** Total ERR literal bytes are almost
equal (+44 B Rust, from 4 Rust-only logged codes). Rust moves ERR strings from pools into
single-use inline `pushbytes` because Rust's shared fail blocks reduce each error string to
one occurrence; reference duplicates inline error paths (`bytec` + `log` + `err` at every
site) and pools repeated codes. Pooling a **single-use** 11-byte literal in a `bytecblock`
costs about `+1..+2 B` (pool entry `varint+payload` plus `bytec` ref vs inline
`opcode+varint+payload`), before bytecblock block overhead. Therefore **blindly pooling
Rust's 480 single-use inline ERR literals would increase size by roughly 0.5–1 KB**, not
reduce it. Non-ERR inline literal bytes are already ~363 B smaller than reference.

### Per-target ERR literal table

Columns: `Rust inline ERR B/cnt`, `Ref inline ERR B/cnt`, `inline delta`,
`Rust pool ERR entries/B`, `Ref pool ERR entries/B`, `all ERR literal bytes Rust/Ref`,
`duplicate ERR literals` (all zero).

| Contract | Rust inline ERR | Ref inline ERR | Delta | Rust pool ERR | Ref pool ERR | All ERR Rust/Ref | Dups |
|---|---:|---:|---:|---:|---:|---:|---:|
| `akita_social` | 319/29 | 286/26 | +33 | 11/121 | 14/154 | 440/440 | 0 |
| `akita_arc58_dao` | 309/28 | 199/18 | +110 | 4/44 | 12/132 | 353/331 | 0 |
| `akita_arc58_guild` | 165/15 | 88/8 | +77 | 8/88 | 15/165 | 253/253 | 0 |
| `akita_subscriptions` | 319/29 | 286/26 | +33 | 19/209 | 22/242 | 528/528 | 0 |
| `akita_subscription_guild_consensus` | 88/8 | 66/6 | +22 | 8/88 | 10/110 | 176/176 | 0 |
| `akita_fixed_signer_guild_consensus` | 154/14 | 132/12 | +22 | 10/110 | 12/132 | 264/264 | 0 |
| `akita_arc58_nfd_plugin` | 110/10 | 44/4 | +66 | 0/0 | 6/66 | 110/110 | 0 |
| `akita_inference_plugin` | 99/9 | 66/6 | +33 | 1/11 | 4/44 | 110/110 | 0 |
| `akita_staking_pool` | 649/59 | 517/47 | +132 | 10/110 | 22/242 | 759/759 | 0 |
| `akita_locked_token_guild_consensus` | 143/13 | 77/7 | +66 | 3/33 | 9/99 | 176/176 | 0 |
| `akita_staking` | 341/31 | 154/14 | +187 | 0/0 | 17/187 | 341/341 | 0 |
| `akita_revenue_manager_plugin` | 429/39 | 264/24 | +165 | 2/22 | 17/187 | 451/451 | 0 |
| `akita_marketplace` | 187/17 | 198/18 | -11 | 13/143 | 11/121 | 330/319 | 0 |
| `akita_marketplace_plugin` | 110/10 | 66/6 | +44 | 0/0 | 4/44 | 110/110 | 0 |
| `akita_auction_plugin` | 99/9 | 66/6 | +33 | 1/11 | 4/44 | 110/110 | 0 |
| `akita_abstracted_account` | 429/39 | 407/37 | +22 | 7/77 | 9/99 | 506/506 | 0 |
| `akita_poll_plugin_contract` | 33/3 | 22/2 | +11 | 0/0 | 1/11 | 33/33 | 0 |
| `akita_raffle_factory` | 297/27 | 253/23 | +44 | 1/11 | 4/44 | 308/297 | 0 |
| `akita_meta_plugin` | 165/15 | 154/14 | +11 | 3/33 | 4/44 | 198/198 | 0 |
| `akita_rewards_plugin` | 22/2 | 22/2 | +0 | 1/11 | 1/11 | 33/33 | 0 |
| `akita_arc58_dao_plugin` | 22/2 | 22/2 | +0 | 0/0 | 0/0 | 22/22 | 0 |
| `akita_hyper_swap_plugin` | 22/2 | 22/2 | +0 | 0/0 | 0/0 | 22/22 | 0 |
| `akita_arc58_guild_factory` | 99/9 | 44/4 | +55 | 1/11 | 6/66 | 110/110 | 0 |
| `akita_sunset_contract` | 11/1 | 11/1 | +0 | 0/0 | 0/0 | 11/11 | 0 |
| `akita_arc58_dao_types` | 0/0 | 0/0 | +0 | 0/0 | 0/0 | 0/0 | 0 |
| `akita_update_akita_dao_plugin` | 11/1 | 11/1 | +0 | 4/44 | 4/44 | 55/55 | 0 |
| `akita_guild_plugin` | 11/1 | 11/1 | +0 | 2/22 | 2/22 | 33/33 | 0 |
| `akita_raffle_plugin` | 88/8 | 66/6 | +22 | 1/11 | 3/33 | 99/99 | 0 |
| `akita_merkle_asset_gate` | 22/2 | 11/1 | +11 | 1/11 | 2/22 | 33/33 | 0 |
| `akita_sunset_plugin` | 11/1 | 11/1 | +0 | 0/0 | 0/0 | 11/11 | 0 |
| `akita_staking_plugin` | 33/3 | 22/2 | +11 | 0/0 | 1/11 | 33/33 | 0 |
| `akita_merkle_address_gate` | 22/2 | 11/1 | +11 | 1/11 | 2/22 | 33/33 | 0 |
| `akita_inference_network` | 407/37 | 297/27 | +110 | 4/44 | 14/154 | 451/451 | 0 |
| `akita_staking_pool_plugin` | 55/5 | 11/1 | +44 | 1/11 | 5/55 | 66/66 | 0 |

### Concrete opportunities and where they are emitted

1. **Plain `assert` vs `logged_assert!` / `logged_err!` mismatch (real savings, small scope).**
   Reference uses plain `assert(cond, errCode)` (emits `assert // errCode` comment, no
   runtime log/literal) for helper guards where the port used `logged_assert!`/`logged_err!`:
   - `tests/puya_parity/akita_arc58_dao/common.rs`: `calc_percent` (`"errIpct"`) and
     `percentage_of` (`"errIpoa"`), matching reference `utils/functions.ts:274-283`.
   - `tests/puya_parity/akita_marketplace/common.rs`: `calc_percent_checked`
     (`logged_err!("errIpct")`) and `get_prize_box_owner` (`"errNapb"`), matching
     `utils/functions.ts:695-697` and `calcPercent`.
   - `tests/puya_parity/akita_raffle_collectible/common.rs`: `get_prize_box_owner`
     (`"errNapb"`), matching `utils/functions.ts:695-697`.
   These four Rust logged sites are the entire `Rust-only` ERR-code delta (extras: `errIpct`,
   `errIpoa` in DAO; `errNapb` in marketplace/raffle_factory). The reference emits plain
   `assert // err...` comments and **no** `ERR:` literal / `log` / shared fail block.
   Replacing them with `puya_sdk::assert_msg!(cond, "...")` / `assert` preserves valid-input
   behavior and changes only failure logging to match reference; expected ~10–25 B per site
   (literal + log + fail block/branch) ≈ **50–100 B aggregate** (plus avoiding a divergent
   failure surface). Recommended audit: grep ports for `logged_assert!`/`logged_err!` whose
   reference counterpart is plain `assert`.
   Emission path: `crates/puya-macros/src/contract.rs::expand_logged_assert` (around line
   4265) and `expand_logged_err` (around line 4343) expand to
   `puya_sdk::log(puya_sdk::Bytes::from_str("ERR:...")); puya_sdk::abort();`;
   `crates/puya-sdk/src/lib.rs` `assert`/`assert_msg`/`log`/`abort` wrap the intrinsics;
   `crates/rustc_codegen_puya/src/puya_backend/intrinsics.rs::lower_intrinsic` lowers
   `"log"` to `AVMOp::Log` and `"abort"` to `IrNodeKind::Fail { error_message: None,
   explicit: true }` (RC-006 preserves explicit `err`). Do **not** rewrite `logged_*` into
   `Fail.error_message`; `Fail.error_message` is a TEAL comment only, whereas logged asserts
   must emit runtime `log` + `err`.

2. **No intra-contract literal duplicates to dedup.** Every target contract has zero
   duplicate ERR literal occurrences and zero duplicate bytecblock entries in baseline TEAL;
   all non-ERR repeated inline literals are only empty strings/single bytes where pooling is
   break-even or worse under the TEAL cost model. Do not add a "pool all ERR strings" pass.

3. **Fail-block canonicalization hook (defensive, low immediate byte impact).**
   Rust's shared fail blocks arise from `Log(BytesConstant) + Fail(explicit:true)` blocks
   merged by Puya control-op simplification. If codegen/shape changes prevent merging
   (e.g. differing block layout/stack preservation), literals could duplicate. A small
   gap prepass in `crates/rustc_codegen_puya/src/puya_backend/gap.rs`, called from
   `run_gap_passes` (around line 724, before `fold_eq_chains_to_match`/ICF and before
   `pipeline.rs::run_pipeline` invokes `optimize_program_ir` at line ~393), can scan each
   subroutine for blocks whose only ops are `Log(BytesConstant(payload))` followed by
   `Fail { error_message: None, explicit: true }`, canonicalize one block per payload, and
   redirect predecessor branches (only when stack-neutral/block shape matches). It gives
   0 B immediate change on baseline (duplicates already merged) but makes sharing
   deterministic across future inlining/C7 changes; low priority unless regressions appear.

4. **Constant pool heuristic is already mathematically close to optimal.**
   `puya/crates/puya-teal/src/optimize/constant_block.rs::sort_and_filter_constants`
   pools a non-template constant only when `freq > 1` and
   `inline_usage_size * freq > const_usage_size * freq + encoded_size` (with 1-byte
   `intc_N`/`bytec_N` for indices <4 and 2-byte `intc`/`bytec` otherwise). That correctly
   leaves Rust's single-use inline error strings inline. Optional upstreamable improvement:
   the removal loop computes `const_usage_size` using the pre-removal `freq_idx`, so removing
   an earlier constant can shift a later constant into index <4 without re-evaluating the
   benefit; an iterative/final-index-aware selection could pick a better top-4 and save a few
   bytes on contracts with many repeated constants. This is a `puya/` submodule change
   (must stay minimal/upstreamable and pin commit) and is **not** a primary 34-target win.
   `crates/rustc_codegen_puya/src/puya_backend/pipeline.rs` does not perform TEAL constant
   pooling itself; it only orchestrates IR/aggregate/validation/MIR/TEAL/ussemble stages, so
   no new pooling step belongs in `pipeline.rs` beyond calling gap prepasses.

5. **Fail-block branch layout/spills are C1, not C9.** Shared fail blocks currently save
   `err`/`log` instructions (`err -488`, `log -471` baseline) but force `bz` branches and
   keep success-path values live across the branch (e.g. merkle `dup; pushbytes 35; >=;
   bz main_block@...`). Moving cold fail blocks out-of-line / choosing success fallthrough
   belongs to C1 (`lower.rs`/`builder.rs`/Puya destructuring), not literal pooling. The C9
   plan item should be reduced to plain-assert alignment + deterministic fail-block sharing;
   do not spend Phase 3C effort on string pooling alone.

---

## 3. C7 router shape inventory

### Reference vs Rust macro router snippets

**Merkle gates (`akita_merkle_asset_gate`, `akita_merkle_address_gate`)** — reference single
selector match including inherited base methods:

```teal
// reference MerkleAddressGate main
txn OnCompletion
!
assert
txn ApplicationID
bz main_create_NoOp@14
pushbytess 0x329f04ee 0x77bb79b9 0x6e03f50a 0xbbb8a2ac 0xb455b05e 0x90d4fa5d 0x33e92c94 0x854dede0
txna ApplicationArgs 0
match cost register check getRegistrationShape getCheckShape getEntry updateAkitaDAO main_opUp_route@12
err
main_opUp_route@12:
    intc_0 // 1
    return
main_create_NoOp@14:
    pushbytes 0xcd9ad67e
    txna ApplicationArgs 0
    match create
    err
```

Rust baseline (MerkleAssetGate; MerkleAddressGate analogous) has fixed frame slots, a
generic OC branch, split inherent vs trait dispatch (`updateAkitaDAO`/`opUp` in a second
`match`), and selector spills:

```teal
// Rust baseline
intc_0; dupn 2; pushbytes ""; dupn 5          // fixed slot prologue
txn OnCompletion
dup
!
bury 3
bnz main_block@44                              // generic OC/trait fallback
txn ApplicationID
bz main_block@6                                // create selector route
pushbytess <6 inherent selectors>              // missing updateAkitaDAO/opUp
txna ApplicationArgs 0
match ...
main_block@44:
    txna ApplicationArgs 0; bury 7
    txn OnCompletion; bz main_block@99
    ...
    pushbytess 0x33e92c94 0x854dede0           // second match for trait methods
    dig 8
    match main_block@102 main_block@108
    b main_block@98
```

Reference create route also only matches `create`; Rust's `main_block@6` compares create
selector with `==; bz` and branches into trait fallback on miss. The 206/198 B map
attribution to `#[puya_sdk::contract]` lines includes generated trait getters/default
methods (`AkitaBaseState`/`GateBase` in `akita_gates_a/common.rs`), not only router bytes.

**Poll plugin (`akita_poll_plugin_contract`)** — reference single match over 5 selectors
(3 explicit + 2 inherited `updateAkitaDAO`/`opUp`):

```teal
// reference PollPluginContract main
txn OnCompletion; !; assert
txn ApplicationID; bz main_create_NoOp@9
pushbytess 0x0dfdd9a1 0x23d3a2e1 0x9b709617 0x33e92c94 0x854dede0
txna ApplicationArgs 0
match new deleteBoxes vote updateAkitaDAO main_opUp_route@7
err
```

Rust baseline: `main` matches only `new/deleteBoxes/vote`, branches via `dup; !; swap;
bnz main_block@22`, saves `ApplicationArgs 0` with `bury 15`, then after `txn ApplicationID`
runs a second `pushbytess`/`dig 16; match` for `updateAkitaDAO`/`opUp` (and all the
generic default-create/OC/trait paths). Router/trait shape plus inlined
`get_controlled_spending_account`/`rekey_address` are the main +247 B contributors.

**Sunset contracts (`akita_sunset_contract`, `akita_sunset_plugin`)** — reference;
`SunsetContract` routes action-restricted `delete` before the common router and uses a
single match for the 5 default methods:

```teal
// reference SunsetContract
txn NumAppArgs
bz main___algots__.defaultCreate@14
pushbytes 0xab8b213a // delete selector
txna ApplicationArgs 0
match main_delete_route@3
main_switch_case_next@4:
txn OnCompletion; !; assert
txn ApplicationID; assert
pushbytess 0x98fd65a7 0x9625ead9 0xc7d81014 0x14167ee7 0xd9870f5d
txna ApplicationArgs 0
match deleteBoxes closeOut deleteAssets deleteEscrows reclaimWalletEscrows
err
main_delete_route@3:
txn OnCompletion; pushint 5; ==; txn ApplicationID; &&; assert; b delete
main___algots__.defaultCreate@14:
txn OnCompletion; !; txn ApplicationID; !; &&; return
```

`SunsetPlugin` reference has no create ABI and no traits:

```teal
// reference SunsetPlugin
txn NumAppArgs; bz main___algots__.defaultCreate@11
txn OnCompletion; !; assert
txn ApplicationID; assert
pushbytess 0x4ec4c099 0x9fd7f5a6 0xb51f8cda 0x4092f5ff
txna ApplicationArgs 0
match delete deleteBoxes closeOut deleteAssets
err
main___algots__.defaultCreate@11:
txn OnCompletion; !; txn ApplicationID; !; &&; return
```

Rust `SunsetPlugin` baseline: `intc_0; dupn 3; bytec_1 ""; dupn 12` prologue, then
`txn NumAppArgs; bz main_block@1`, `txn OnCompletion; dup; !; bury 11; bnz main_block@23`,
`txn ApplicationID; assert`, match; `main_block@23: dig 9; assert; err` (generic OC
fallback even though there are no traits). `SunsetContract` similarly uses
`pushbytes 0xab8b213a; ==; bz main_block@9` for the action route instead of `match`,
has `intc_0; dupn 4; bytec_0 ""; dupn 5` prologue, and splits the common router into
`main_block@9` OC branch + `dig 5; assert; err` fallback. Reference action route checks
`OnCompletion == 5 && ApplicationID != 0` in one assert; Rust does two `assert`s (same
opcode count but different branch layout).

**DAO types (`akita_arc58_dao_types`)** — reference router is already minimal and single
match:

```teal
// reference AkitaDAOTypes
txn NumAppArgs
bz main___algots__.defaultCreate@23
txn OnCompletion; !; assert
txn ApplicationID; assert
pushbytess <16 selectors>
txna ApplicationArgs 0
match proposalUpgradeAppShape ... proposalDeleteEscrowShape
err
main___algots__.defaultCreate@23:
txn OnCompletion; !; txn ApplicationID; !; &&; return
```

Rust baseline differs mainly by `pushbytes ""` prologue and generic OC wrapper:

```teal
// Rust baseline
intcblock 0 2 1 4
bytecblock 0x151f7c75
pushbytes ""
txn NumAppArgs
bz main_block@1
txn OnCompletion
dup
!
bury 2
bnz main_block@71
txn ApplicationID
assert
pushbytess <16 selectors>
txna ApplicationArgs 0
match ...
main_block@71:
    dup
    assert
    err
main_block@1:
    txn OnCompletion; !; txn ApplicationID; !; &; return
```

Router overhead here is modest (~10–25 B); the +152 B delta is dominated by generic/strict
struct validation and the 4 outlined codec helpers (`arc4_validate_10`,
`arc4_decode_unchecked_12`, `arc4_encode_39`, `static_array_validate_53`), especially
`proposalExecutePluginShape` re-encoding (6-field `outline_codec`).

### Common concrete differences (Rust macro vs reference)

1. **Fixed slot prologue** (`intc_0; dupn N; pushbytes/bytec ""; dupn M`) on every simple
   contract vs zero prologue in reference (C1; also driven by long-lived router args).
2. **Generic OC wrapper** in `emit_grouped_abi_dispatch`:
   `let __puya_default_oc = on_completion(); if cond { dispatch inherent } trait_dispatch;
   assert(cond); abort` compiles to `dup; !; bury; bnz fallback ... dig; assert; err`,
   adding a branch, slot spill, and separate fallback block. Reference emits
   `txn OnCompletion; !; assert` once before selector dispatch. This wrapper exists to keep
   trait-contributed non-default OC routes reachable (Bundle B RC-002) even when no such
   routes exist.
3. **Split inherent vs trait selector matches**: contract router matches only inherent
   methods, then calls `__puya_contract_traits_dispatch` (`emit_standard_trait_dispatch_check`)
   which backend lowers via `lower_contract_traits_dispatch` to `callsub`/branch calls to
   each trait's `__puya_contract_trait_dispatch`; this emits a second `pushbytess`/`match`
   and `ApplicationArgs 0` load/bury for inherited methods (`updateAkitaDAO`/`opUp` in
   merkle/poll, etc.). Reference merges all methods into one selector list/match.
4. **Trait dispatcher re-checks common guards** (`emit_interface_abi_dispatch` in
   `crates/puya-macros/src/contract.rs` around line 3685): it emits its own OC/create
   `Assert`/`assert(application_id != 0)` even when the caller contract router already
   checked them, adding redundant `txn OnCompletion` / `txn ApplicationID` ops in the
   inlined trait block.
5. **Repeated `ApplicationArgs 0` loads/stores**: generic router stores selector via
   `txna ApplicationArgs 0; bury N` across branches and reloads via `dig` for trait match
   instead of keeping one selector register or reference-style two clean loads.
6. **Action-restricted route shape**: non-default OC methods use `if sel == expr` chains
   (`pushbytes; ==; bz`) rather than reference `pushbytes; txna; match` and some paths
   duplicate OC/appID asserts; only material on `sunset_*`/update plugins.
7. **Return-postlude centralization**: Rust routes branch to one shared `intc 1; return`
   block (`b main_block@50`); reference returns inline. This is often slightly smaller in
   Rust, not an overhead by itself, but contributes branch layout noise.

### Proposed minimal reference-style router fast path (`crates/puya-macros/src/contract.rs`)

Relevant functions: `generate_router` (~line 3990), `emit_router_body` (~3872),
`emit_grouped_abi_dispatch` (~3612), `emit_oc_group_dispatch` (~3433),
`emit_bucket_dispatch` (~3373), `emit_interface_abi_dispatch` (~3685),
`emit_standard_trait_dispatch_check` (~3333), `expand_contract_trait` (~1703, calls
`emit_interface_abi_dispatch` at ~2178).

Minimal, staged proposal:

1. **Macro pure fast path for simple contract shapes.** Add a
   `fn is_reference_style_router(abi_methods, bare_methods) -> bool` predicate:
   `bare_methods` empty for approval; all methods have default `NoOp` `on_completions`
   (no `allow_actions`/non-default groups); create modes are only `Require`/`Disallow`
   (no `Allow`/mixed special cases); no non-ABI bare fallback. In `emit_grouped_abi_dispatch`
   / `emit_router_body`, emit the reference shape:
   - `puya_sdk::tx::num_app_args()` default-create guard only when no create-require ABI
     (or reference `ApplicationID` create branch when a create-require method exists);
   - one `puya_sdk::assert(on_completion == NoOp)` (no `let __puya_default_oc` + branch);
   - load `application_id` once: `if app_id == 0 { create-bucket selector chain/match } else
     { call-bucket selector chain/match; on miss: trait fallback; abort }`;
   - emit selector chains as a `match`-friendly equality chain (existing gap pass
     `fold_eq_chains_to_match` turns single-predecessor 4-byte `EqBytes` chains into TEAL
     `match`), without saving `ApplicationArgs 0` into a frame slot.
   This removes `dup/! bury/bnz`, the OC fallback block, and repeated `txna/bury/dig` for
   contracts like `sunset_plugin`, `dao_types`, and no-trait paths. **Guardrail:** the
   fast path must not be used when discovered implemented traits have non-default OC routes
   (otherwise RC-002 non-default trait routes break). Since the proc macro cannot see
   `impl Trait for Contract` sibling items, add a compile-time const intrinsic (below) or
   keep the generic path until that metadata exists.
2. **Expose trait-router metadata as const intrinsics (small backend companion if needed).**
   In `crates/rustc_codegen_puya/src/contract_traits.rs::ContractTraits`, add
   `has_non_default_oc` (and optionally `has_only_disallow` / `all_methods_default_noop`)
   derived from `TraitMethodEntry.attr.on_completions` and `create_mode` (already collected
   by `discover_contract_traits`; `has_create` at ~line 438 is the template). Lower new
   hidden intrinsic in `crates/rustc_codegen_puya/src/puya_backend/lower.rs` next to
   `contract_traits_has_create` (~line 991) and declare in
   `crates/puya-sdk/src/intrinsics.rs` (~line 2744 next to
   `__puya_contract_traits_dispatch`). Macro emits
   `if !puya_sdk::intrinsics::__puya_contract_traits_have_non_default_oc::<Contract>() { fast path } else { generic path }`;
   backend returns a constant bool, MIR optimizer constant-folds the dead branch (same
   pattern as `__puya_contract_traits_have_create` used in `emit_router_body`). This lets
   merkle/poll keep trait methods while asserting OC before dispatch and dropping the
   generic OC wrapper.
3. **Merge inherent + trait selector lists (optional backend gap pass / macro follow-up).**
   To match reference's single `match` for inherited methods, either:
   - Backend `gap.rs::fold_eq_chains_to_match` extension: detect a selector `Switch` whose
     miss/default block tail-calls a trait dispatch `Switch` on the **same selector
     register** (the backend inlined trait dispatch has selector var passed through
     `__puya_contract_traits_dispatch`; `emit_standard_trait_dispatch_check` currently
     passes `tx::app_arg(0)` again — change it to take a `DispatchSelector::Var` so the
     selector value is reused), and splice the fallback switch cases into the outer switch
     when the fallback only checks the same selector and otherwise falls through to the same
     OC assert/abort. This yields one `pushbytess`/`match` with all methods.
   - Or macro/router code emits `__puya_contract_traits_dispatch::<Contract>(self,
     __puya_selector)` with a hoisted `__puya_selector` and lets backend combine; no
     contract-trait source changes required beyond `emit_interface_abi_dispatch` omitting
     duplicate default-group OC/create checks when invoked from a fast-path contract (for
     traits known to be all default NoOp, checked via metadata).
4. **Trait dispatcher cleanup (`emit_interface_abi_dispatch`).** For a trait whose
   methods are all default `NoOp` and `Disallow` create, emit no own
   `txn OnCompletion`/`txn ApplicationID` guard (the contract router fast path already
   asserts both); still return `false` on selector miss. Gate with the same metadata so
   non-default OC traits retain checks.
5. **Expected impact:** router-only savings on the six small contracts:
   - `akita_sunset_plugin` (+132 B): ~15–30 B from removing OC branch/prologue/slot spills;
   - `akita_arc58_dao_types` (+152 B): ~15–30 B router (rest is C5 codec helpers);
   - `akita_sunset_contract` (+168 B): ~20–40 B;
   - `akita_merkle_address_gate` / `akita_merkle_asset_gate` (+124 / +134 B):
     ~25–50 B from merging trait selectors/removing second match + OC branch;
   - `akita_poll_plugin_contract` (+247 B): ~40–80 B;
   - Broad across 34 contracts, router/OC/selector cleanup should remove ~0.5–1.5 KB
     aggregate plus make C1 stack/spill gains easier; `#[puya_sdk::contract]` map
     attribution also includes trait getters/bodies, so don't expect all attributed bytes
     to disappear from router changes alone.

---

## 4. Prioritized next-wave recommendations and expected byte impact

1. **C7 router fast path + trait metadata const (Wave 3A, macro+backend).**
   Implement `is_reference_style_router` / single-OC-assert/single-selector shape in
   `crates/puya-macros/src/contract.rs::{emit_grouped_abi_dispatch, emit_router_body,
   emit_interface_abi_dispatch}` with const trait metadata
   (`contract_traits.rs` + `lower.rs` + `intrinsics.rs`) and selector reuse; extend
   `gap.rs::fold_eq_chains_to_match` to merge adjacent same-selector trait fallback match.
   Expected: **30–80 B each** on the six small router contracts (bringing them near
   parity when combined with C5/C4), plus **~0.5–1.5 KB** aggregate across the 34 targets
   and fewer live values/spills (helps C1). Highest risk is preserving RC-002 non-default
   trait OC routes and explicit-create semantics; gate fast path on trait metadata.

2. **B2-safe C5/C4/C2 optimization (Wave 2A/2B; blocked on B2 gate now resolved above).**
   Keep strict caller validation, but:
   - validate once and forward/store raw bytes when canonical validation proves
     `encode(decode(x)) == x` (merkle register/check proof, NFD `PluginKey`/`PluginArg`,
     DAO/guild action payloads, consensus config/action payloads, `updateField.value`);
   - replace generic decode→re-encode→re-decode in consensus `read_guild_settings` with
     strict `len==48`/`arc4_validate` + raw concat/`extract3` or `decode_unchecked` fields
     (fixes 9× codec loop in each consensus contract);
   - specialize validators/layout offsets and remove 6-field blanket `outline_codec`
     (`contract.rs` line ~625) so single-use codecs inline and `proposalExecutePluginShape`
     raw-forwards; dedup identical validators post-inline (or canonicalize `dyn_body_validate_elem`);
   - migrate hot `akita_subscriptions`/`staking_pool`/`dao`/`guild` box writes/reads to
     field-level `BoxView`/`box_extract`/`box_replace` (C6) and raw dynamic field updates;
   - finish pass-through raw ABI forwarding / encode(decode) elimination (C4).
   Expected: **dao/guild 200–500 B each**, **consensus contracts 80–250 B each**,
   **subscriptions 150–300 B**, **staking_pool 150–300 B**, **nfd plugin 80–180 B**,
   **merkle gates 30–60 B each**; largest aggregate contribution toward the 50% target
   (~4–6 KB). Must add malformed-input tests documenting intentional strict-vs-reference
   overlong rejection.

3. **C9 plain-assert alignment (tiny, low risk; can land with 1A/C10).**
   Change the four port `logged_assert!`/`logged_err!` sites listed in §2 to
   `assert`/`assert_msg!` matching reference plain asserts, and audit other Akita ports
   for the same `assert` vs `loggedAssert` mismatch. Add deterministic fail-block merging
   prepass in `gap.rs::run_gap_passes` only as a regression guard; **do not** pool
   single-use error strings or change `sort_and_filter_constants` as a primary task.
   Expected: **~50–100 B** from the four confirmed sites (plus any additional plain-assert
   mismatches found in other contracts, bounded by usually <150 B), and zero risk of
   regressing constant bytes.

4. **C4 bool/u8 codec + pass-through (Wave 1C; already WIP in worktree).**
   Keep `getbit`-based bool encode/decode (reference-aligned) and remove bool/u8
   decode→encode around pass-through args/logs; document malformed non-0x00/0x80 bool
   behavior. Expected modest **10–30 B** on small contracts, larger on bool/u8-heavy
   plugins; mostly unblocks C4 raw pass-through.

5. **C7/C5 residual for `dao_types` and sunset/poll small contracts.**
   After router/specialized-validator work, re-measure those five contracts; if still
   ≥ +100 B, inspect `arc4_validate` duplicate checks vs reference single final-length assert
   and `dynamic_array_read_dynamic_element` inlining (C2). Expected combined reduction
   **~80–150 B** on each small contract, aiming near parity as Phase 0 goal.

6. **Do not prioritize:** broad error-string pooling; `bytecblock` expansion; moving
   `logged_*` into `Fail.error_message`; or weakening SDK `arc4_decode` globally. Evidence
   above shows those are neutral/negative or violate RC-009 and Bundle B invariants.
