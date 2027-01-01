# L1a-marketplace-args

Status: **investigation complete** (static artifact/source analysis; no source, SDK, macro,
fixture, reference, or artifact edits; no LocalNet/workdir mutation).

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.

## Result summary

All 29 assigned baseline tests (blocks 2, 3, 4, 18, 32–38, 41–50, 113–120) share **one
root cause**:

- **Proposed RC ID:** `RC-L1A-01` — Marketplace port `createListingChild` manually emits
  `Listing.create`'s 17 ARC-4 arguments as 17 separate `itxn_field ApplicationArgs`
  (plus selector = 18 fields) instead of packing args 14..16 into the ARC-4 tail tuple in
  `ApplicationArgs[15]`. The AVM rejects the 17th field (`sellerReferrer`) with
  `too many application args` at Marketplace PC **5797** (TEAL line 3440).
- **Affected blocks:** 29/29 assigned (21 direct Marketplace/SDK/compat/audit paths +
  8 MarketplacePlugin paths). One further cross-lane candidate (`RC-L1-02-CANDIDATE`)
  is the same missing packed-tail pattern in `RaffleFactory` (L1b/L1c).
- **Owner:** Akita parity port source
  `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs:246-299`
  (`createListingChild`, fields at lines 279-296). `puya-sdk` already provides
  `AbiPackedTailArgs` / generated clients and `rustc_codegen_puya` correctly lowers each
  explicit `itxn::field_application_args`; the defect is that the port does not pack the
  >15-arg call. (AuctionFactory's port already packs its tail correctly: see cross-lane.)
- **Confidence:** High (static PC/source-map/field-count evidence exact; reference TEAL
  emits 16 fields with the packed tail; no LocalNet rerun performed in this lane).
- **Expected-vs-bug:** True parity defect (port fixture behavior vs Puya-TS reference),
  not an expected bytecode pin or harness/tooling issue.

### Cluster / subgroup breakdown

| Subgroup | Blocks | Count | Entry path to shared failure |
|---|---|---:|---|
| Direct Marketplace/SDK/compat/audit | 2, 3, 4, 18, 32, 34, 35, 36, 37, 38, 41–50 | 21 | `Marketplace.list` (or legacy `list` shim) → `listImpl` → `createListingChild` → `Listing.create` inner call (18 fields) |
| MarketplacePlugin path | 113–120 | 8 | Plugin `list`/`listPrizeBox` emits a valid 11-/8-field inner call to Marketplace → Marketplace `listImpl`/`listPrizeBoxImpl` → same `createListingChild` (18 fields) |

Notes:
- **Block 33** (MKT-05) is an `AssertionError` whose embedded primary error is the same
  Marketplace PC 5797 `too many application args`; the expected `errPrlo` is raised by the
  child `Listing.create` (`assertPriceSettles`), which is never reached because the caller
  aborts fielding the 17th arg before invoking the child.
- Blocks 113–120 all fail in the shared listing setup path (`createListing`/`createPrizeBoxListing`)
  or `list`; e.g. plugin delist/purchase tests fail before reaching the named target method.
  Block 120 uses `MarketplacePlugin.listPrizeBox` → `Marketplace.listPrizeBox` →
  `createListingChild`, still the same 18-field inner create.
- No evidence of a second mechanism inside the assigned set: every error line names
  `Marketplace` PC 5797 with opcodes `itxn_field ApplicationArgs; frame_dig -2; itxn_field ApplicationArgs`
  (or the plugin wrapper preserving that inner failure).

---

## Dossier `RC-L1A-01`: Marketplace `Listing.create` inner call misses ARC-4 >15-arg tail packing

### ID / tests

All assigned block IDs and test names (source trace tables in
`../EVIDENCE/L1a-marketplace-args/assigned-blocks.tsv`):

| Block | Spec / test | tx / failure summary |
|---:|---|---|
| 2 | `smart_contracts/marketplace/compat.e2e.spec.ts` — Marketplace compatibility with the deployed generation (P2-CMP-01, P2-REF-01/02) | `HREW6...`, app 57220, pc 5797 |
| 3 | `smart_contracts/marketplace/marketplace.e2e.spec.ts` — Marketplace SDK > ListingSDK | `OTIYN...`, app 76264, pc 5797 |
| 4 | `smart_contracts/marketplace/principal.e2e.spec.ts` — Marketplace principal resolution (§6.7) | `ZRVX5...`, app 61248, pc 5797 (`warmUp` line 202) |
| 18 | `tests/compat/compat.e2e.spec.ts` — B6 marketplace May plugin/rev-3 child list/float/delist | `XBBI6...`, app 28820, pc 5797 |
| 32 | `audit-09.e2e.spec.ts` — MKT-03 royalty raised/agreed reverts/succeeds | `3LOTD...`, app 94578, pc 5797 |
| 33 | `audit-09.e2e.spec.ts` — MKT-05 price shares cannot fit refused at list/changePrice | outer `AssertionError` expected `errPrlo`; embedded primary error app 94578, pc 5797 too many application args |
| 34 | `audit-09.e2e.spec.ts` — MKT-06 payment-asset unit does not block delist | `37ATX...`, app 94578, pc 5797 |
| 35 | `audit-09.e2e.spec.ts` — MKT-07 fee to DAO escrow / sale settles | `KICJF...`, app 94578, pc 5797 |
| 36 | `audit-09.e2e.spec.ts` — MKT-01 new NFT listed with one opt-in | `ZG3A7...`, app 94578, pc 5797 |
| 37 | `audit-09.e2e.spec.ts` — audit 13 XSY-03 sale pays named escrow | `F4WID...`, app 94578, pc 5797 |
| 38 | `marketplace.e2e.spec.ts` — MarketplaceSDK > list() > should create a new ASA listing | `GQSMG...`, app 76264, pc 5797 |
| 41 | `marketplace.e2e.spec.ts` — delist() should allow seller to delist before purchase | `HEBDJ...`, app 76264, pc 5797 (list setup at spec:211) |
| 42 | `marketplace.e2e.spec.ts` — MKT-05/01/03 ASA-priced listing create/purchaseAsa/factory whole | `HRBFI...`, app 76264, pc 5797 |
| 43 | `marketplace.e2e.spec.ts` — MKT-04 purchaseAsa paying with prize asset rejected | `NOZ3O...`, app 76264, pc 5797 |
| 44 | `marketplace.e2e.spec.ts` — MKT-04 purchaseAsa transfer from non-caller rejected | `R5GAK...`, app 76264, pc 5797 |
| 45 | `marketplace.e2e.spec.ts` — MKT-06 clawed-back listing cannot be sold | `6LZRK...`, app 76264, pc 5797 |
| 46 | `marketplace.e2e.spec.ts` — TRADE-6 donated unit fungible listing | `UPLA3...`, app 76264, pc 5797 |
| 47 | `marketplace.e2e.spec.ts` — MKT-07 changePrice below minimum rejected | `WWX2S...`, app 76264, pc 5797 |
| 48 | `marketplace.e2e.spec.ts` — MKT-02 same-round purchase/changePrice cooldown | `BSXXO...`, app 76264, pc 5797 |
| 49 | `marketplace.e2e.spec.ts` — MKT-03 buyer not opted into prize | `HXVUY...`, app 76264, pc 5797 |
| 50 | `marketplace.e2e.spec.ts` — I-2 ASA sale settles seller not opted into payment asset | `5RZ2P...`, app 76264, pc 5797 |
| 113 | `arc58/plugins/marketplace/marketplace.e2e.spec.ts` — lists ASA and changes price via plugin | `7CBFQ...`; inner tx 2: app 97299 (Marketplace) pc 5797, wrapper app 97490 (plugin) pc 2569 |
| 114 | same plugin spec — delists ASA listing via plugin path | `7ZPCQ...`; same Marketplace pc 5797 / plugin pc 2569 |
| 115 | same plugin spec — purchases ASA listing via plugin path | `EWF4N...`; same Marketplace pc 5797 / plugin pc 2569 |
| 116 | same plugin spec — MKT-02 purchase reverts price > buyer maxPrice | `5R6GS...`; same Marketplace pc 5797 / plugin pc 2569 |
| 117 | same plugin spec — MKT-09 lists ASA priced in new ASA | `Q6A2M...`; same Marketplace pc 5797 / plugin pc 2569 |
| 118 | same plugin spec — audit 09 MKT-01 plugin opts factory into prize | `D4YIL...`; same Marketplace pc 5797 / plugin pc 2569 |
| 119 | same plugin spec — audit 09 MKT-03 highest seller-accepted royalty | `OEG5O...`; same Marketplace pc 5797 / plugin pc 2569 |
| 120 | same plugin spec — lists a prize box via plugin path | `4CI5R...`; Marketplace pc 5797, plugin pc 1964 (`listPrizeBox` submit) |

### Minimal reproduction

Static (no LocalNet/workdir mutation):

```bash
# Observe the 18 ApplicationArgs fields in createListingChild_61 (TEAL lines 3387-3446)
nl -ba target/test-out/puya_parity/akita_marketplace/akita_marketplace.approval.teal | sed -n '3387,3446p'

# Confirm PC 5797 -> TEAL line 3440 via algod compile sourcemap (read-only compile call)
curl -sS -X POST 'http://localhost:4001/v2/teal/compile?sourcemap=true' \
  -H 'X-Algo-API-Token: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' \
  --data-binary '@target/test-out/puya_parity/akita_marketplace/akita_marketplace.approval.teal' \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["sourcemap"])'

# Reference comparison (16 fields, packed tail tuple)
nl -ba tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/marketplace/Marketplace.approval.teal | sed -n '4160,4321p'
```

Targeted LocalNet reproduction (serialize with the shared lock; frozen workdir only;
do not modify overlay/clients; not re-run during this static investigation):

```bash
flock /tmp/akita-localnet.lock bash -c '
  cd target/akita-ref-tests/projects/akita-sc &&
  ../../node_modules/.bin/vitest run smart_contracts/marketplace/marketplace.e2e.spec.ts \
    -t "should create a new ASA listing"
'
# Harness equivalent:
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/marketplace/marketplace.e2e.spec.ts -t "should create a new ASA listing"

# Other cluster repros:
#   audit-09 MKT-05 (block 33): target ... vitest run smart_contracts/marketplace/audit-09.e2e.spec.ts -t "MKT-05"
#   plugin (blocks 113+):       target ... vitest run smart_contracts/arc58/plugins/marketplace/marketplace.e2e.spec.ts \
#                                  -t "lists an ASA and changes its price through the plugin path"
```

### Observed failure (exact)

Representative error (block 38 / direct):
`Error: Resource discovery failed: transaction GQSMG...: logic eval error: too many
application args. Details: app=76264, pc=5797, opcodes=itxn_field ApplicationArgs;
frame_dig -2; itxn_field ApplicationArgs`

- **App / PC:** Marketplace app, bytecode **PC 5797**.
- **PC→TEAL:** algod compile sourcemap maps PC 5795→TEAL line 3439 `frame_dig -2`,
  PC **5797**→line 3440 `itxn_field ApplicationArgs`, PC 5799→line 3441 `frame_dig -1`.
  This is the 17th `ApplicationArgs` field in `createListingChild_61`.
- **TEAL context** (`target/test-out/puya_parity/akita_marketplace/akita_marketplace.approval.teal:3387-3446`):
  selector `0x9c542409` (`Listing.create`) at 3387, then 17 argument fields at lines
  3388, 3391, 3396, 3399, 3402, 3405, 3407, 3412, 3414, 3417, 3420, 3422, 3431, 3434,
  3435, 3438, **3440**, 3443. Total = **18** `itxn_field ApplicationArgs`.
- **Source-map location:** `.puya.map` is PC-indexed (`mappings.split(';')[pc]`). PC 5797
  maps to `crates/puya-sdk/src/lib.rs:1095:8` (`itxn::field_application_args`, an
  `#[inline(always)]` wrapper), so the map identifies the wrapper rather than the call
  site. Call-site sequence is unambiguously the 18 consecutive
  `itxn::field_application_args(...)` calls in
  `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs:279-296`
  (`createListingChild`, lines 246-299): field 17 = line 295
  `sellerReferrer.as_bytes()`; field 18 = line 296 `float.arc4_encode()` never executes.
- **Stack/args context:** first 16 fields are selector + 15 args (prize, isPrizeBox,
  price, paymentAsset, expiration, seller, funder, reservedFor, creatorRoyalty, gateID,
  marketplace, childVersion, akitaDAO, escrow, prizeAmount). AVM permits at most 16
  `ApplicationArgs`; the 17th (`sellerReferrer`) triggers `too many application args`.
- **Plugin wrapper (113–120):** plugin TEAL PCs are **2569** (TEAL line 1492 `itxn_submit`
  in `list`, `.puya.map` → `common.rs:928 submit_inner`) and **1964** (TEAL line 1109
  `itxn_submit` in `listPrizeBox`). Plugin itself emits only 11 fields (`list`, selector
  `0x0ecd158b` at TEAL 1458 + 10 args) or 8 fields (`listPrizeBox`, selector
  `0xe66ad92e` at TEAL 1087 + 7 args), well under 16; it stages a valid group whose inner
  tx 2 calls Marketplace, which then fails at PC 5797.
- **Block 33 (MKT-05):** test calls `list(nft, 4n, ...)` expecting `errPrlo`.
  `LISTING_MINIMUM_PRICE == 4` (`tests/puya_parity/akita_marketplace/common.rs:110`), so
  Marketplace accepts price 4 and enters `createListingChild`; the intended `errPrlo` is
  from child `Listing.create` → `assertPriceSettles` → `amountsAt` → `logged_err!("errPrlo")`
  (`akita_listing/src/lib.rs:71-91,336`). The 17th-field abort occurs before invoking the
  child, masking `errPrlo` with `too many application args`.

### Expected behavior (reference)

Reference Puya-TS `Marketplace.approval.teal` (lines 4160-4321) compiles the same call as
**16** `ApplicationArgs` fields:

- selector + 14 head arguments individually (`ApplicationArgs[0..=14]`);
- **args 14..16 packed into one ARC-4 tuple in `ApplicationArgs[15]`**: TEAL lines
  4168-4176 concatenate `assetXfer.assetAmount` (`uint64`), `sellerReferrer` (address),
  and `float` (`uint64`) as a 48-byte static tuple `(uint64,address,uint64)`.
- Reference `Listing.create` router (`Listing.approval.teal` lines ~785-820) decodes
  `txna ApplicationArgs 15` with `len == 48`, then `extract_uint64 0`, `extract 8 32`,
  `extract_uint64 40` — identical to puya-rs `Listing.approval.teal` lines 1062-1090
  (`txna ApplicationArgs 15`, `len == 48`, same offsets). Both contracts therefore expect
  the packed tail convention; the reference Marketplace caller implements it and the
  puya-rs Marketplace caller does not.
- Reference source `marketplace.algo.ts:308-328` uses
  `listing.call.create({ args: [ ...17 args... ] })`; Puya-TS emits >15-arg tail packing
  automatically. puya-rs port `createListingChild` constructs the inner txn manually and
  writes all 17 args one by one.

### Comparison evidence (puya-rs vs Puya-TS reference)

- **TEAL field count:** puya-rs `createListingChild_61` = **18** `itxn_field ApplicationArgs`
  (TEAL 3388-3443); reference = **16** (TEAL 4289-4320; tail tuple built at 4168-4176).
- **ARC-56 method signatures match exactly** (normalized ignoring `desc`):
  - `Listing.create`: 17 args in identical order/type in both
    `target/test-out/puya_parity/akita_listing/akita_listing.arc56.json` and
    `tests/references/akita-sc/.../marketplace/Listing.arc56.json`;
    signature `create(uint64,bool,uint64,uint64,uint64,address,(address,uint64),address,uint64,uint64,address,string,uint64,(string,uint64),uint64,address,uint64)void`
    selector `0x9c542409` in both.
  - `Marketplace`/`MarketplacePlugin` all methods match (e.g. `Marketplace.list` 12 params
    incl. 2 txn params = 10 ABI args; `listPrizeBox` 8 args; plugin method sets identical).
- **Generated TS client:** frozen overlaid `MarketplaceClient.ts` and reference
  `MarketplaceClient.ts` expose identical `list(...)` argument types/count (10-arg legacy
  and 12-param overloads); client encoding is not the source of the excess. For reference
  comparison, the generated TS client calls the outer `Marketplace.list` (13 app fields
  including selector), not the internal `Listing.create` call.
- **Router arg forwarding/unpacking:** outer `Marketplace.list` decoding matches reference
  method signature; failure occurs inside contract after router unpack and during inner
  child creation, not in outer router decoding.
- **ARC-4 encoding:** individual encodings are valid; the missing step is packing the
  last three values `(prizeAmount, sellerReferrer, float)` as one 48-byte tuple rather
  than three separate fields. No duplicated args: the 18 fields are a 1:1 sequence of
  selector + 17 declared `Listing.create` parameters.
- **SDK capability exists:** `crates/puya-sdk/src/abi_txn.rs:2319-2341` defines
  `AbiPackedTailArgs` (head first 14, tail encoded into slot 15); generated clients use it
  for >15 args (`crates/puya-macros/src/abi_client.rs:266-268`); router decodes slot 15
  (`crates/puya-macros/src/contract.rs:3070-3129`). The port simply did not use it/perform
  the packing for this manual inner txn.

### Attribution

- **Component owner:** Akita parity port fixture
  `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs`
  (`createListingChild`, lines 246-299, especially 279-296). Not a compiler codegen bug:
  `crates/rustc_codegen_puya` lowers each explicit `itxn::field_application_args` as
  requested; `puya-sdk` provides correct packing helpers.
- **Root cause statement:** In `createListingChild`, the port emits the 17 arguments of
  `Listing.create` (17-arg ARC-4 method, >15 threshold) plus selector as 18 individual
  `ApplicationArgs` fields. AVM max is 16; field 17 (`sellerReferrer`) fails. Must emit
  first 14 ABI args individually and pack args 14..16 (`prizeAmount`, `sellerReferrer`,
  `float`) as one ARC-4 tuple in `ApplicationArgs[15]` (16 total fields), matching
  Puya-TS `listing.call.create` and both routers.
- **Confidence:** High.
- **Expected-vs-bug:** True parity defect in the port source (expected behavior from
  reference TEAL/source), not an accepted break, bytecode pin, or harness issue.
- **Explains:** All 29 assigned blocks / 31 baseline test entries? (29 assigned blocks
  includes block 33 single entry; exactly 29 assigned entries). Also downstream
  `marketplace.e2e.spec.ts` `getListing()` / `purchase()` TypeErrors (blocks 39/40, L5c)
  are consequences of failed `list()` setup/`listingSDK` undefined.

### Candidate validation (smallest experiment)

1. **Static confirmation (already observed):** In a scratch copy/patch of
   `createListingChild`, replace the last three `field_application_args` calls
   (lines 294-296: `prizeAmount`, `sellerReferrer`, `float`) with one packed tuple call:
   `itxn::field_application_args((prizeAmount, sellerReferrer, float).arc4_encode())`
   (or use `AbiPackedTailArgs`/generated client). Recompile `akita_marketplace`; expect
   exactly 16 `itxn_field ApplicationArgs` in `createListingChild`, ending in a 48-byte
   encoded tuple, and PC of the former failure removed. Verify the tail bytes against
   reference TEAL 4168-4176 / Listing router `ApplicationArgs 15` length-48 decode.
2. **Targeted runtime (optional, temporary throwaway patch not retained):** Run the
   minimal repro command above for block 38 (`list()` should create a new ASA listing) and
   block 33 (`audit-09 -t MKT-05`, which should then reach child `Listing.create` and
   produce `errPrlo`); then plugin block 113 `-t "lists an ASA and changes its price through
   the plugin path"` to confirm plugin propagation disappears. Serialize with
   `flock /tmp/akita-localnet.lock`, use frozen workdir `--skip-overlay --skip-build`.

### Evidence packet

- `../EVIDENCE/L1a-marketplace-args/assigned-blocks.tsv` — all 29 assigned blocks, tx
  hashes, failure summaries, first spec frame.
- `../EVIDENCE/L1a-marketplace-args/observed-pc5797-teal.txt` — puya-rs TEAL lines
  3387-3446 with 1..18 field numbering, PC 5797 mapping, source lines 246-299.
- `../EVIDENCE/L1a-marketplace-args/reference-packed-tail-teal.txt` — reference
  Marketplace TEAL packing + 16 fields.
- `../EVIDENCE/L1a-marketplace-args/signature-and-client-compare.txt` — ARC-56 and TS
  client comparison.
- `../EVIDENCE/L1a-marketplace-args/plugin-inner-call.txt` — plugin PC 2569/1964 and field
  counts vs reference.
- `../EVIDENCE/L1a-marketplace-args/block33-expected-chain.txt` — block 33 expected
  `errPrlo` path.
- `../EVIDENCE/L1a-marketplace-args/cross-lane-raffle-factory.txt` — shared pattern in
  RaffleFactory (L1b).

---

## Cross-lane findings / candidates

- **Shared with L1b / L1c (`RC-L1-02-CANDIDATE`):** `RaffleFactory` port
  `tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs:190-214`
  (`create_child_app`) emits 17 `ApplicationArgs` fields for 16-arg `Raffle.create`
  (selector + 16) instead of packing args 14..15 into slot 15. puya-rs
  `akita_raffle_factory.approval.teal` TEAL lines 1642-1692 contain 17 fields; 17th at
  1691-1692 `frame_dig -1; itxn_field ApplicationArgs` (PC 2929, matching baseline Raffle
  blocks e.g. block 5: pc 2929, opcodes `itxn_field ApplicationArgs; frame_dig -1;
  itxn_field ApplicationArgs`). Reference `RaffleFactory.approval.teal` lines 3365-3400
  emits 16 fields with packed tail. Same missing-tail mechanism; different port file, so
  likely a separate port fix under the same shared root-cause mechanism.
- **Shared with L1b/L1c positive control:** `AuctionFactory`
  (`tests/puya_parity/akita_auction_poll/akita_auction_factory/src/lib.rs:181-199`) already
  packs its 16-arg `Auction.create` tail via `let tail = (akita_config, seller_referrer);
  .field_application_args(tail.arc4_encode())`; it emits 16 fields and does not show this
  failure.
- **Shared with L5c:** Marketplace SDK `getListing()` and `purchase()` TypeErrors (blocks
  39/40) are downstream of failed `list()` in the same spec; fixing `RC-L1A-01` should
  remove that setup failure.
- **Shared with L5b/L7:** Any metadata/ABI or bytecode-pin test that uses Marketplace
  `list`/Listing `create` as setup may be shadowed by this PC 5797 failure; check whether
  failures remain once tail packing is restored. (Marketplace MKT-09 `listCost`
  value mismatch is a different calculation path and not explained by this RC.)
- **No shared cause with L3/L4/L6** found for this lane's blocks (block 33's expected
  `errPrlo` is the same child-creation path, not a separate logic error).

## Unresolved items

None unresolved for the 29 assigned blocks. Open validation item: a throwaway packed-tail
patch + targeted LocalNet rerun was not performed in this investigation-only lane; static
TEAL/ARC-56/source-map evidence is complete. Next experiment if runtime confirmation is
needed: apply the 3-arg tail pack in a private copy and run block 38 then block 33 targeted
specs under `flock /tmp/akita-localnet.lock` with `--skip-overlay --skip-build`.
