# L3a-meta-box

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence snippets: `../EVIDENCE/L3a-meta-box/`. Scratch PC/map helpers: `target/triage/l3ab/pc_calc.py`,
`target/triage/l3ab/decode_map.py`.

## Summary

All 11 assigned blocks (6, 7, 52-59, and 121) are the **same single root cause**:
`RC-L3a-01` — Meta's `currentRecordRevision` performs a whole-box `box_get` on the `m` record
box through `BoxMap::get`, which traps on any record box > 4096 bytes. Reference Puya-TS lowers
`this.records(id).value.revision` to a partial `box_extract 0 8`. There is **no** key/prefix/length
mismatch: the reported lengths (4106, 15012, 16343, 16345, 16355, 16357, 16360, 16373) are exactly
12-byte record header + record data length, i.e. valid AVM boxes > 4096 B (AVM allows boxes up to
32768 B, but `box_get` materialises a stack byte-array limited to 4096 B).

## Dossier RC-L3a-01 — Meta record revision read uses full `box_get` on >4 KB box

### ID / tests / blocks
All assigned blocks, all failing in `akita_meta` approval program at **pc=4038**:

| Block | Spec / test | App / error | Box length reported |
|---:|---|---|---:|
| 6 | `tests/meta-audit.e2e.spec.ts` > ALG-03: response loss after an atomic write leaves a published value and no draft | app=118934 pc=4038 `box_get` | 16360 |
| 7 | `tests/meta-audit.e2e.spec.ts` > ALG-03: an invalid deposit rolls back the entire write | app=118934 pc=4038 `box_get` | 16355 |
| 52 | `smart_contracts/meta/records.e2e.spec.ts` > contract write utilities preserve ownership, exact deposits, refunds and revisions | app=61079 pc=4038; outer assertion expected `/errMrev/` got `box_get` failure (inner tx 1 app=61081 pc=435) | 4106 |
| 53 | `records.e2e.spec.ts` > another contract writes a multipart ARC-4 record through the shared utility | app=61079 pc=4038; outer inner-tx-0 caller app=61081 pc=1252 | 15012 |
| 54 | `records.e2e.spec.ts` > stores payload lengths 4094/0/0/0 ... | app=61079 pc=4038 | 4106 |
| 55 | `records.e2e.spec.ts` > stores payload lengths 0/4094/0/0 ... | app=61079 pc=4038 | 4106 |
| 56 | `records.e2e.spec.ts` > stores payload lengths 0/0/4094/0 ... | app=61079 pc=4038 | 4106 |
| 57 | `records.e2e.spec.ts` > fills complete argument budget with a 1-byte key and refunds its storage | app=61079 pc=4038; outer expected `/errMrsl/` got `box_get produced a too big (16373)` | 16373 |
| 58 | `records.e2e.spec.ts` > fills complete argument budget with a 31-byte key and refunds its storage | app=61079 pc=4038; outer expected `/errMrsl/` got `box_get produced a too big (16343)` | 16343 |
| 59 | `records.e2e.spec.ts` > rejects oversized values on-chain, and permits maximum-size replacement then shrinking | app=61079 pc=4038 | 16357 |
| 121 | `smart_contracts/arc58/plugins/meta/meta.e2e.spec.ts` > MetaPlugin per-wallet grant policies (LocalNet) > ALG-03: atomic wallet publication handles response failure | Meta app=40241 pc=4038; outer app=40249 pc=1768 `itxn_submit` | 16345 |

Contract ID: `akita_meta` (`target/test-out/puya_parity/akita_meta/akita_meta.{approval.teal,map}`).
Note: block id 121 is the CAUSE_MATRIX/lane id; in `AKITA_TEST_FAILS.txt` the raw report marker for
this MetaPlugin test is `[119/138]`.

### Minimal reproduction
```bash
# Compile only the Meta parity artifact (writes target/test-out/puya_parity/akita_meta/)
PUYA_PARITY_FILTER=akita_meta \
  cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity

# Frozen overlay targeted specs (serialized per BASELINE):
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build tests/meta-audit.e2e.spec.ts -t "ALG-03"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build smart_contracts/meta/records.e2e.spec.ts -t "stores payload lengths"
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build smart_contracts/arc58/plugins/meta/meta.e2e.spec.ts -t "ALG-03: atomic wallet publication"
```

### Observed failure / PC localization
- Exact error shape (all blocks): `logic eval error: box_get produced a too big (<len>) byte-array.
  Details: app=<Meta appId>, pc=4038, opcodes=bury 1; bz label143; box_get`.
- PC 4038 in `akita_meta.approval.teal` line 2359 is the `box_get` in subroutine
  `currentRecordRevision_56`:
  ```
  currentRecordRevision_56:
      proto 1 1
      bytec_2 // 0x6d ("m")
      frame_dig -1
      concat
      dup
      box_len
      bury 1                 ; pc=4034
      bz currentRecordRevision_56_block@4   ; pc=4036
      box_get                ; pc=4038  <-- traps when box > 4096 B
      assert
      intc_0 // 0
      extract_uint64
      retsub
  ```
  Localization computed with `target/triage/l3ab/pc_calc.py` (AVM v13 varint branches, matching the
  exact baseline PC and opcode sequence). Source-map rows: row 4037 -> `lib.rs:113`
  (`if self.records.exists(id)`), row 4039/4040 -> `crates/puya-sdk/src/storage.rs:2007`
  (`BoxMap::get` -> `box_read_bridge`). Callsite is
  `tests/puya_parity/akita_marketplace/akita_meta/src/lib.rs:112-117`:
  ```rust
  fn currentRecordRevision(&self, id: Bytes) -> u64 {
      if self.records.exists(id) {
          self.records.get(id).revision   // line 114 -> BoxMap::get -> full box_get
      } else { 0 }
  }
  ```
- `currentRecordRevision` is on every record path: `readRecordInfoInternal`, `readRecordInternal`,
  `writeRecord`, `storeRecord`, `dropRecord`, `removeRecord`, `recordCost`, `addData`,
  `deleteData`, `removePolicy`, etc. `BoxMap::exists` (`box_len`) succeeds; the very next full
  read traps regardless of whether the caller only needs the 8-byte revision field.

### Expected behavior (reference)
From Puya-TS `tests/references/akita-sc/projects/akita-sc/smart_contracts/meta/contract.algo.ts:214-216`
and reference artifact `.../artifacts/meta/Meta.approval.teal:3127-3155`:
```teal
currentRecordRevision:
    proto 1 1
    bytec_2 // "m"
    frame_dig -1
    concat
    dup
    box_len
    bury 1
    bz currentRecordRevision_ternary_false@2
    intc_0 // 0
    pushint 8
    box_extract        // partial read bytes [0..8)
    btoi
    retsub
```
Reference `recordInfo`/`readRecord`/`recordCost`/`storeRecord` likewise use `box_len` and
`box_extract` on record boxes (reference lines 3421-3548, 3678-3716); `box_get` occurs only on
32-byte payer boxes (lines 112,172) and small root boxes (3238,3352,3384). Reference enforces
`info.size <= MaxInlineRecordBytes (1024)` before doing a whole inline record read, and that path
returns `errMrsl` (blocks 56/57); reference revision mismatch returns `errMrev` (blocks 51/52).
Thus expected outcomes:
- Blocks 52: `/errMrev/` logged error, not `box_get`.
- Blocks 53: multipart ARC-4 write/read succeeds (box 15012 can be written/replaced because writes
  already use box_del/box_put/box_resize/box_splice).
- Blocks 54-56: payload records of 4094 bytes can be stored/replaced/read-sliced; `readRecord`
  rejects >1024 inline read with `errMrsl` (blocks 57/58 expect `/errMrsl/`).
- Block 59: max-size replacement and shrink succeed.
- Blocks 6/7/121: Meta record write/update/remove paths complete without whole-box read trap.

### Comparison evidence
- Reference `currentRecordRevision` = `box_len` + `box_extract 0 8`; puya-rs = `box_len` +
  full `box_get` + `extract_uint64`. Evidence in
  `../EVIDENCE/L3a-meta-box/reference_currentRecordRevision.txt` and
  `pc4038_teal_map_source.txt`.
- Key/prefix match: both use `'m'` prefix (`0x6d`) concatenated with `recordKey(account,key)`;
  no key encoding/offset mismatch. Reported `box_get` lengths match `META_RECORD_HEADER_BYTES (12)
  + data length` for the tests (e.g. 4094-byte parts -> 4106-byte box; 15,000-byte multi-part AR4
  -> 15012-byte box; full-budget ~16.3 KB records -> 16343..16373-byte boxes).
- This is not dynamic value-length/client-encoding: the writes created the intended box sizes; the
  reference contract deliberately stores records >4 KB via multi-part `box_resize`/`box_splice`
  and reads revision/header via `box_extract`.
- SDK docs already note whole-value reads are limited to 4 KB and direct `box_extract` accessors
  should be used (`crates/puya-sdk/src/storage.rs` module docs + `BoxMap::read_at`/`BoxMap::box_at`);
  the port used `BoxMap::get` instead.

### Attribution
- **Proposed RC ID:** `RC-L3a-01`
- **Owner component:** parity port fixture translation (`tests/puya_parity/akita_marketplace/
  akita_meta/src/lib.rs`) using `BoxMap::get` where Puya-TS emits partial field access; secondary
  `puya-sdk`/codegen ergonomics gap: `BoxMap::get(...).field`/struct-field projection is not lowered
  to partial `box_extract` (Puya-TS optimises `.value.revision` to `box_extract 0 8`).
- **Root cause statement:** `currentRecordRevision` reads the full record via `box_get`; AVM
  `box_get` traps when the box exceeds the 4096-byte max stack byte array (fails at pc 4038) before
  reaching the intended revision/size checks.
- **Expected-vs-bug:** true parity defect (behavioral, wrong opcode choice/whole-box read vs
  reference partial read); not a test pin, not harness/tooling, not a client encoding issue.
- **Confidence:** high.
- **Cross-category links:** explains block 52's embedded `errMrev` expectation and blocks 57/58's
  embedded `errMrsl` expectations (all downstream assertions mask the same pc=4038 failure). No
  other lane's primary failures are attributed here; MetaPlugin block 121 uses the same Meta app
  artifact. Meta-consumers block 8 (missing `desc`) is unrelated.

### Candidate validation
1. **Static (done):** PC calculation and map match line 2359 `box_get`; reference uses
   `box_extract 0 8`; all 11 blocks report the same Meta `pc=4038`.
2. **Throwaway patch experiment (not retained):** in a scratch copy or temporary local edit (not
   committed), replace line 114 with a partial revision read, e.g.
   `intrinsics::box_extract(self.records.box_key(id), 0, 8).as_u64()` or
   `self.records.read_at::<u64>(id, 0)`, rebuild `akita_meta` (`PUYA_PARITY_FILTER=akita_meta ...`),
   regenerate the frozen overlay only in a private workdir per BASELINE, and re-run the targeted
   specs above. Expected: `pc=4038` is `box_extract` not `box_get`; block 52 reaches `/errMrev/`,
   blocks 57/58 reach `/errMrsl/`, blocks 54-56/59 and 6/7/121 complete their write/update cases.
3. If a no-port-change validation is preferred, diff a hand-assembled patched copy of the Meta
   TEAL (`box_get` at pc 4038 replaced by `pushint 8; box_extract; btoi`) in a scratch workdir;
   this should remove the >4096 trap while preserving revision semantics.
