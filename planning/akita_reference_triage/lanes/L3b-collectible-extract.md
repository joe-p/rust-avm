# L3b-collectible-extract

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence snippets: `../EVIDENCE/L3b-collectible-extract/`. Scratch PC/map helpers:
`target/triage/l3ab/pc_calc.py`, `target/triage/l3ab/decode_map.py`.

## Summary

The 9 assigned blocks split into **two root causes**:

- **`RC-L3b-01` (blocks 21-27, 29):** port translation off-by-one in `check_writer_set`: Rust
  `Bytes::extract(1, 33)` uses `(start=1, length=33)` -> extraction [1..34) on a 33-byte
  writer-set value (`0x04 || root32`), trapping `extraction end 34 is beyond length: 33` at PC 5968.
  Puya-TS source `set.slice(1, 33)` is end-exclusive [1..33) = 32 bytes.
- **`RC-L3b-02` (block 28):** ARC-20 Smart ASA inner call uses the wrong 4-byte method selector
  (`0x2e9b9038` = `get_asset_config(uint64)(...)`) instead of the reference's `0xce2f05f3` =
  `get_asset_config(asset)(...)` because the port's ABI trait method is declared with `arg0: u64`
  (no `asset` resource type / `resource_encoding="index"` or `abi` override). The inner
  `MockSmartAsa` app has no route for that selector and executes `err` at pc 64.

No client-encoding or ARC-4 dynamic-tuple/array decoding bug was found; the client sends the exact
reference 33-byte writer-set encoding (`0x04 || 32-byte root`) and the contract's own ported
extract/selector declarations are wrong.

## Dossier RC-L3b-01 — writer-set meta branch extracts 33 bytes from a 33-byte set (off-by-one)

### ID / tests / blocks
| Block | Test (`smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts`) | Failure |
|---:|---|---|
| 21 | creator policy > only the creator sets an asset policy, and the writer sets are validated | AssertionError expected `/errCvBa/` got `extraction end 34 is beyond length: 33` (pc=5968) |
| 22 | Meta writer sets > a meta collectible set stores a registry-owned root and admits writers by proof | `extraction end 34 is beyond length: 33`, app=31627 pc=5968 |
| 23 | Meta writer sets > switching away from meta deletes the root and refunds its cost | same pc=5968 |
| 24 | Meta writer sets > a meta grant admits holder-scope writers by proof | same pc=5968 |
| 25 | Meta writer sets > a meta manager policy uses the manager policy box name | same pc=5968 |
| 26 | Meta writer sets > purge after destroy > anyone purges the boxes of a destroyed asset, refunding their owners | same pc=5968 |
| 27 | largest write > the largest value, written with a 24-level Meta proof, stays within budget and references | same pc=5968 |
| 29 | SDK > measures deposits, sends, decodes and cleans up | same pc=5968 |

Contract ID: `akita_collectible_variations`
(`target/test-out/puya_parity/akita_collectible_variations/akita_collectible_variations.{approval.teal,map}`).

### Minimal reproduction
```bash
PUYA_PARITY_FILTER=akita_collectible_variations \
  cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity

flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts \
  -t "only the creator sets an asset policy"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts \
  -t "a meta collectible set stores a registry-owned root"
```

### Observed failure / PC localization
- Exact error (blocks 22-27,29 and embedded in block 21):
  `logic eval error: extraction end 34 is beyond length: 33. Details: app=31627, pc=5968,
  opcodes=bz label201; frame_dig -1; extract 1 33`.
- PC 5968 = `extract 1 33` in `check_writer_set_53_block@20` (approval TEAL lines 3820-3831):
  ```
  check_writer_set_53_block@20:
      frame_dig 1
      pushint 4
      ==
      bz check_writer_set_53_block@24    ; pc 5964
      frame_dig -1                       ; pc 5966
      extract 1 33                       ; pc 5968  <-- trap: 1 + 33 = 34 > len 33
      pushint 32
      bzero
      !=
      bz check_writer_set_53_block@12
  ```
  Computed with `target/triage/l3ab/pc_calc.py`; matches baseline PC/opcodes exactly.
  Source-map rows: row 5965 -> `lib.rs:1013` (`if mode == CV_WRITER_SET_META`); row 5969 ->
  `crates/puya-sdk/src/types.rs:451` (`Bytes::extract` -> `bytes_extract3`); row 5975 ->
  `types.rs:610` (`Bytes::ne`).
- Port source `tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:
  1013-1017`:
  ```rust
  if mode == CV_WRITER_SET_META {
      logged_assert!(
          set.extract(1, 33) != Bytes::bzero(32),   // extract(start=1, len=33) -> 33 bytes needed
          "errCvBa"
      );
  }
  ```
- Actual input: writer-set `metaSet(root) = concat([4], root_32)` = **33 bytes** (mode byte +
  32-byte root). Client/test encoding is the expected stored encoding (reference
  `collectible-variations.e2e.spec.ts:89`: `metaSet = (root) => concat(new Uint8Array([4]), root)`).
  `writer_set_length(set)` returns 33 for mode 4, so length validation passes, then `extract(1,33)`
  requires [1..34) and traps.

### Expected behavior (reference)
Reference `contract.algo.ts:867`:
`if (mode === WriterSetMeta) loggedAssert(set.slice(1, 33) !== op.bzero(32), errBadArgument)`.
In Puya-TS, `slice(start, end)` is end-exclusive, so `slice(1,33)` yields the 32-byte root and
`substring3` clamps to the actual 33-byte length (reference artifact lines 4828-4866). For block 21
the final bad input `metaSet(new Uint8Array(32))` has root `== bzero(32)` and must throw
`errCvBa`. For blocks 22-27/29 the non-zero root must pass validation and proceed to policy write
and Meta root sync. Also fix the two sibling occurrences in `sync_meta_root`:
- `lib.rs:1042` `after.extract(1, 33)` -> intended 32-byte root for `update_root` (reference
  `contract.algo.ts:902` `after.slice(1, 33).toFixed({ length: 32 })`).
- `lib.rs:1053` `after.extract(1, 33)` -> intended 32-byte root for `add_root` (reference
  `contract.algo.ts:915` same `slice(1, 33).toFixed({ length: 32 })`).
These two have the same off-by-one and would trap immediately after RC-L3b-01's first site is fixed.

### Comparison evidence
- Puya-rs TEAL `extract 1 33` (start+length semantics; `crates/puya-sdk/src/types.rs:450-452`
  documents `extract(self, start, len)` -> `bytes_extract3`) vs reference TEAL `substring3` with
  bounds 1 and 33 (end-exclusive) and `pushint 32; bzero`.
- Reference artifact lines 4828-4866 and source `contract.algo.ts:855-868` vs port source
  `lib.rs:997-1018` (evidence `../EVIDENCE/L3b-collectible-extract/reference_checkWriterSet_slice.txt`,
  `pc5968_extract_teal_map_source.txt`).
- Input encoding/ARC-4: not dynamic decoding/client issue; the 33-byte writer set is the ABI byte[]
  payload and the same encoding is used in TS reference tests.

### Attribution
- **Proposed RC ID:** `RC-L3b-01`
- **Owner component:** parity port fixture (`tests/puya_parity/akita_raffle_collectible/
  akita_collectible_variations/src/lib.rs`) translation of Puya-TS end-exclusive `slice(1,33)` to
  Rust `extract(start, len)`. Not a compiler/SDK runtime bug (SDK semantics are documented and
  correct; error message correctly reports length 33).
- **Root cause statement:** `extract(1, 33)` requests 33 bytes starting at offset 1 from a 33-byte
  value (needs 34 bytes), trapping `extraction end 34 is beyond length: 33`; same off-by-one exists
  at `lib.rs:1042` and `lib.rs:1053`.
- **Expected-vs-bug:** true parity defect (port source bug), not expected pin/harness issue.
- **Confidence:** high.
- **Cross-category links:** none outside L3b; blocks 22-27/29 all share PC 5968; block 21's outer
  AssertionError embeds this same trap instead of `/errCvBa/`.

### Candidate validation
1. **Static (done):** PC 5968 calculation + source map pin `lib.rs:1015`; reference artifact shows
   bounded `substring3` and `slice(1,33)` source.
2. **Throwaway patch experiment (not retained):** change all three `extract(1, 33)` sites to
   `extract(1, 32)` (or add an end-exclusive `slice` helper) in a scratch copy, rebuild
   `akita_collectible_variations`, and run the targeted meta-writer-set specs above. Expected:
   block 21's `metaSet(bzero32)` returns `errCvBa`, blocks 22-27/29 proceed past PC 5968 into
   Meta `add_root`/`update_root`/`delete_root`, with no extraction trap.
3. Also verify the 33-byte writer-set invariant continues to match `writer_set_length` (mode 4 =
   1 + 32 = 33); no encoding change needed.

## Dossier RC-L3b-02 — ARC-20 Smart ASA call uses `uint64` selector instead of `asset` selector

### ID / tests / blocks
| Block | Test | Failure |
|---:|---|---|
| 28 | `smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts` > ARC-20 Smart ASA creator > the controlling app names the creator | `inner tx 0 failed: logic eval error: err opcode executed. Details: app=31905, pc=64, opcodes=txna ApplicationArgs 0; match label2 label3 label4 label5; err; label1:. Details: app=31627, pc=4344, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit` |

Contract IDs: outer `akita_collectible_variations` (app=31627); inner reference mock `MockSmartAsa`
(app=31905, reference artifact under
`tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/mocks/collectible-variations/`).

### Minimal reproduction
```bash
PUYA_PARITY_FILTER=akita_collectible_variations \
  cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity

flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/collectible-variations/collectible-variations.e2e.spec.ts \
  -t "the controlling app names the creator"
```

### Observed failure / PC localization
- Outer failure at PC 4344 = `itxn_submit` in `resolve_creator_36` (approval TEAL lines 2694-2723,
  computed with `pc_calc.py`; source map row 2722 -> `lib.rs:248` in `resolve_creator`; preceding
  selector argument is at line 2716):
  ```
  itxn_begin
  pushint 6
  itxn_field TypeEnum
  frame_dig -7
  itxn_field ApplicationID
  pushbytes 0x2e9b9038          ; <-- wrong selector get_asset_config(uint64)(...)
  itxn_field ApplicationArgs
  bytec_0 // 0x00
  itxn_field ApplicationArgs
  frame_dig -8
  itxn_field Assets
  intc_0 // 0
  itxn_field Fee
  itxn_submit                   ; pc 4344
  ```
- Inner app 31905 (`MockSmartAsa`) approval router at pc 64 executes `txna ApplicationArgs 0;
  match ...; err`: `0x2e9b9038` matches none of its routes (`mint`, `setCreator`, `transfer`,
  `get_asset_config`). Its reference ARC-56 lists method `get_asset_config` arg type `asset`
  (return 11-tuple); router selector is `0xce2f05f3`.
- Port source `tests/puya_parity/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:
  1427-1429`:
  ```rust
  #[puya_sdk::method(name = "get_asset_config")]
  fn get_asset_config(&self, arg0: u64) -> (u64, u32, bool, ...);
  ```
  Using `u64` without `resource_encoding="index"` renders canonical ABI signature
  `get_asset_config(uint64)(...)`, whose SHA-512/256 first 4 bytes = `2e9b9038`.
  Reference constant `Arc20GetAssetConfig` =
  `get_asset_config(asset)(uint64,uint32,bool,string,string,string,byte[],address,address,address,address)`
  whose selector = `ce2f05f3`.
  The call site (lib.rs:688) uses `method_selector(<Marker as Trait>::get_asset_config)`, so the
  selector is derived from the wrong Rust signature.

### Expected behavior (reference)
Reference `contract.algo.ts:677-684` constructs the same inner application call with
`appArgs: [methodSelector(Arc20GetAssetConfig), Bytes.fromHex('00')]`; reference artifact
`CollectibleVariations.approval.teal:3503-3525` emits
`pushbytes 0xce2f05f3 // method "get_asset_config(asset)(...)"` then the one-byte `0x00` index and
`assets: [asset]`. The mock's `getAssetConfig` returns the creator address at tuple position
offset 25 in the wrapped return log, which the outer contract validates and uses as policy creator.

### Comparison evidence
- Puya-rs selector `0x2e9b9038` vs reference `0xce2f05f3`; SHA-512/256 verification shows exact
  signatures (`uint64` vs `asset`) produce those values (evidence
  `../EVIDENCE/L3b-collectible-extract/block28_selector_and_err.txt`).
- ABI mapping in `crates/rustc_codegen_puya/src/arc56.rs:1432-1435,1955-1956`: `AssetId` renders
  `asset` only when `resource_encoding="index"` is set; `u64` always renders `uint64`.
  `#[method(resource_encoding = "index")]` and `abi = "..."` overrides are supported by
  `puya-macros` (`contract.rs:1405-1435`), so this is a port declaration choice rather than a
  compiler defect.
- No client encoding issue: selector and single-byte index arg match reference shape except the
  selector value.

### Attribution
- **Proposed RC ID:** `RC-L3b-02`
- **Owner component:** parity port fixture ABI declaration (`tests/puya_parity/
  akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1427-1429`).
- **Root cause statement:** trait method declared as `u64` (without resource encoding/abi override)
  makes `method_selector` hash `get_asset_config(uint64)(...)` instead of
  `get_asset_config(asset)(...)`; inner call traps `err` on the reference `MockSmartAsa` router.
- **Expected-vs-bug:** true parity defect (port ABI declaration bug), not expected pin/harness issue.
- **Confidence:** high.
- **Cross-category links:** independent of RC-L3b-01; block 28 is the only L3b block using
  `controllingApp`/resolveCreator. Shares no root cause with L3a (Meta box_get).

### Candidate validation
1. **Static (done):** selector hash computation + reference `MockSmartAsa` route/method
   signature + exact PC 4344 / inner pc 64.
2. **Throwaway patch experiment (not retained):** in a scratch copy, add either
   `#[puya_sdk::method(name = "get_asset_config", abi = "get_asset_config(asset)(uint64,uint32,bool,string,string,string,byte[],address,address,address,address)")]`
   or `resource_encoding = "index"` with `arg0: puya_sdk::AssetId` to the trait method, rebuild
   `akita_collectible_variations`, and inspect TEAL selector becomes `0xce2f05f3`; re-run the
   targeted spec. Expected: inner call routes to `MockSmartAsa.getAssetConfig` and block 28 passes
   `setAssetPolicy` with `controllingApp=smart.appId`, then the remaining assertions
   (`errNotCreator` for bob, `errBadSmartAsa` for a non-clawback app, `setCreator` rotation)
   exercise the intended creator resolution.
