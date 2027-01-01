# L1b-raffle-args

Status: COMPLETE — root cause identified (RC-L1b-1); 32/32 assigned blocks share one fixture-port tail-packing defect. Evidence in `../EVIDENCE/L1b-raffle-args/`.

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Record one dossier per failing test cluster. Do not edit code, SDK, macros, fixtures, `tests/references/akita-sc`, or artifacts outside your scratch/EVIDENCE dirs.

## Assigned baseline entries

| Block | Spec | Test | Primary error (baseline) |
|---:|---|---|---|
| 5 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > RaffleSDK | Error: Resource discovery failed: transaction 5WMBEJPZTAENOSPZUJKKURXJ6TOHD3JL4D3MSV7T7OYQFVJQC4XQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 16 | `tests/compat/compat.e2e.spec.ts` | Compatibility suite: deployed MainNet programs against the Phase 2/3 tree (P2-CMP-01) > B5. raffle: the May plugin's enter is broken on every child, MainNet's included (pre-existing); its creation path is the accepted K6 break > the May plugin's enter panics on its btoi of the uint64 ticket_asset, on a NEW child and on a child of the MainNet factory + child programs alike (pre-existing) | Error: Resource discovery failed: transaction 6E6VKWVOV37T2YPGQKYUESJKQACBXQTERS4W7LBHS2JGBMP2QV3A: logic eval error: too many application args. Details: app=28825, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 60 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > creation: seller_referrer > §6.8: the v3 plugin hints its window; the factory stores the verified referrer (no registry anywhere) | Error: Resource discovery failed: transaction X2QKVLCNVA3REWLNPKTT6UKWYM2FFO2XOJUZS5QFY4U2HL7O2CLQ: logic eval error: inner tx 2 failed: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs. Details: app=48870, pc=3422, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit |
| 61 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > creation: seller_referrer > a direct (EOA) creation stores the zero address; a wallet hint at top level reverts (errHtop) | Error: Resource discovery failed: transaction ASR356MTSVSLYUT3JCJD7SCA6KSOTBQ2FNTAPFFAE5MOARLKHZTA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 63 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > P2-RAF-01: old-ABI gated methods on a new child > legacy gatedEnter and gatedAdd pass (no errBmgn); the subject is the registry origin (an EOA: itself) | Error: Resource discovery failed: transaction GYFRX62ATU3XQXLARORYPAINXZRK7GBLVFW46LPKREFU5LEIQR5A: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 64 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > P2-RAF-01: old-ABI gated methods on a new child > legacy gatedEnterAsa and gatedAddAsa pass on an ASA-ticket child | Error: Resource discovery failed: transaction 63LJUY5FHQTTLBHZF52PPY2YBIUSLUK7YLVNSH3RCDFDYJPKQVAA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 65 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > P2-RAF-01: old-ABI gated methods on a new child > the ungated methods still refuse a gated raffle (errBmgn) | Error: Resource discovery failed: transaction G5BM7KE5FFJOTMR3ZPC3JQPY7ZCCTXN6HCYPQXDNOGY2362IB5TQ: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 66 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > hinted gated methods (principal ABI) > the v3 plugin enters and adds with Gate.mustCheckFor(window ctx): referred by R1 passes, others fail | Error: Resource discovery failed: transaction 3CZGYIONBZLXMNU7ZZPCZLHYAURME6ACV44RNEA3D67T4JFUQL6Q: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 67 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > hinted gated methods (principal ABI) > direct hinted entry: only the verified context passes the target (P2-GATE-03 at the target) | Error: Resource discovery failed: transaction 2HIILGVMTLOH3KSISVPQQM6NKFKTMW4DXXAIN7F6Y4UPAOIZMMOA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 68 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > S != C: gated entries from escrow windows and external controlled addresses (v3 plugin) > E4: a named-escrow window enters and adds; the gate saw principal Wb.address (the escrow holds no badge) | Error: Resource discovery failed: transaction K6UJ6JYF62WS37WBUHDBZFRRQKBYKVAWILMO7N3YZG5AJXIWJVWA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 69 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > S != C: gated entries from escrow windows and external controlled addresses (v3 plugin) > E4 + ASA tickets: hinted gatedEnterAsa / gatedAddAsa from the escrow window | Error: Resource discovery failed: transaction Q4ET5GGMNNI3ZQQVBKRZYLXUJ5ZZMBG4QYPJ5KWH3S6DNGNX5NIQ: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 70 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > S != C: gated entries from escrow windows and external controlled addresses (v3 plugin) > external C: the default window (S = C) and the escrow window (S = Ex, principal C) both pass the badge gate | Error: Resource discovery failed: transaction 63TA442CXTN6NI4V7E52E5UMCJ2ZOAUFUNS4ZDINXN24DDEPIY5Q: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 71 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > S != C: gated entries from escrow windows and external controlled addresses (v3 plugin) > the gate never sees the spender: Wn's escrow holds the badge, Wn.address does not → errFgte | Error: Resource discovery failed: transaction 46TW3ZEP6UR5MXA2P6UPXFXRZQ54AE67CID7GKE3WRK5PYPYO2UA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 72 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > P2-GATE-03 at the target: every ctx field is pinned > a ctx with the right principal but a different wallet, or a different spender, fails (errFgte) | Error: Resource discovery failed: transaction FXQ7SQ2DTP5RMVC3VXRJUX527DQYQU6MGK7YQKSAE4LGQKKMZGOA: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 73 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > §6.11 / §7.3: a grant restricted to the DEPLOYED newRaffle selector carries over to the v3 plugin > the deployed 14-argument newRaffle passes the restriction (minEntries = 0); the minEntries overload does not | Error: Resource discovery failed: transaction FRNX2HEOZ74SJWNP6EA6WYPMM5R6O5Q6CKHXH4MANPN42EPB5QUQ: logic eval error: inner tx 2 failed: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs. Details: app=48870, pc=3422, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit |
| 74 | `smart_contracts/raffle/principal.e2e.spec.ts` | Raffle principal resolution (§6.8) > settlement pays seller_referrer > claimRafflePrize pays the creation-time referrer of the seller, whoever settles | Error: Resource discovery failed: transaction VVL4EFE4IKPBXHKA3CDJZXVW7UCY6JZXJEHV4KYPR427GDJFCVHA: logic eval error: inner tx 2 failed: logic eval error: too many application args. Details: app=48680, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs. Details: app=48870, pc=3422, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit |
| 76 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > RaffleFactorySDK > newRaffle() > should create a new ALGO ticket raffle | Error: Resource discovery failed: transaction 5WMBEJPZTAENOSPZUJKKURXJ6TOHD3JL4D3MSV7T7OYQFVJQC4XQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 77 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > RaffleFactorySDK > get() > should return RaffleSDK for existing raffle | Error: Resource discovery failed: transaction UT3FOBHOQRCDZYG22EF7ND76KOVJBCQ6T5EPP36YO7QGASSMZ6FQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 78 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AR-01/08/09: commit-reveal draw, winner search, settlement and exact factory refund | Error: Resource discovery failed: transaction OODTWWFM32OLXL56J2PEAIV2SVRUTWBGDGDFH6PE4VF3VOR2NFTA: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 79 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > anyone can pay for an entry; the tickets belong to the entrant and the entry storage returns to the payer | Error: Resource discovery failed: transaction 52L74ZKO5EDGTNSALFULK6Y6UUOFYCYFQ36ZEKAOFNVYO7EXUFSA: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 80 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > eight sponsored entries are refunded in one call, the batch size the desktop app uses | Error: Resource discovery failed: transaction NVQNL5DG3JRVGSEAUDJ7DSHS2MZ7QSZFQIVK6C5EOOOI3SR7WOLQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 81 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > no entrant cap: a raffle reserves no weights boxes, each entry funds its own slot, and refunds from the last entry down free them | Error: Resource discovery failed: transaction TYJEWNMS5QBA5OBMMAM7NW6QD75XEGSPK2MGO6XMKJKMWOPRSU2Q: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 82 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AR-07: a raffle with no entries returns the prize to the seller and can be deleted | Error: Resource discovery failed: transaction 7BNALDH4RRY5FQG7O36UMJSTUJO4IC5JGWSZQGYAEMV3EGAEOIHA: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 83 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AR-C: below the minimum entries the raffle fails, the prize returns and entrants are refunded | Error: Resource discovery failed: transaction ELAYYTH6VHB6KRXFD7ZT54UAWYBXQKVTQMN3S2VTJ4QSRD5B3KOQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 84 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AR-07: a single one-unit ticket wins without a beacon draw | Error: Resource discovery failed: transaction 47LOHSWF2UISFYI3HLVBUMTO5AVBVKMUHZVGWFYMGXNPA4O5GHVA: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 85 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AR-C: only the seller can set the minimum entries, and only before the first entry | Error: Resource discovery failed: transaction OGAVYY32G334B4K4LZUVKC6GY5RDK72XKVC6JUT62W7GXXQ6QBKQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 86 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > TRADE-3: the draw commits to a stored beacon round, completes at the first allowed reveal, and an early empty read changes nothing | Error: Resource discovery failed: transaction TYL3IBRZCEU4LW6EOWJEEB3Q3WULAKXX5QYVAC62Z3Y7IMRTEOXQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 87 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > TRADE-3: with the MainNet beacon timing a reveal in the first allowed round succeeds | Error: Resource discovery failed: transaction QBP6IQUNKZHHRHSODZ3DPKGMJ5JOSQGUPBFILUFI3KUEESIQFFUA: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 88 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > TRADE-5: in a failed ASA-ticket raffle an entrant that opted out of the ticket asset blocks neither refunds nor deletion | Error: Resource discovery failed: transaction 6IRU2CP7YUJLXIVF7F32AGNAJILJGUZDPE3VLC2DPVWFZSRXN53Q: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 89 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AUD-C6: after a settled raffle an entrant who closed their account blocks neither the refunds nor the delete | Error: Resource discovery failed: transaction ZAAOFE254IKSVOUJQOP5VF6WNHJ4XDFBB5B42DQX534B32SMVPOQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 90 | `smart_contracts/raffle/raffle.e2e.spec.ts` | Raffle SDK > Audit 2026-10 regressions > AUD-C6: in a failed raffle a closed account owed less than the minimum balance is skipped and the others are refunded | Error: Resource discovery failed: transaction H24SS24H26JANUTICE4KREOS4MUKSHTXPRD75I3GXCT62FYFCCNQ: logic eval error: too many application args. Details: app=35677, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs |
| 123 | `smart_contracts/arc58/plugins/raffle/raffle.e2e.spec.ts` | Raffle plugin contract > RafflePlugin SDK > AR-14/AR-C: creates a raffle through the plugin (factory-quoted cost incl. creation fee, min entries) and enters it | Error: Resource discovery failed: transaction ZA4GX3RDQGXIKX7ZAXYYX4CTTJX5X7UA6K4MJWYU66HGBKMKL64Q: logic eval error: inner tx 2 failed: logic eval error: too many application args. Details: app=146565, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs. Details: app=146754, pc=3422, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit |


---

## Lane findings

### Proposed root cause `RC-L1b-1` — missing ARC-4 >15-arg tuple-tail packing in `RaffleFactory.create_child_app`

**Affected blocks:** all 32 assigned blocks (5, 16, 60, 61, 63–74, 76–90, 123).
**Owner / component:** Akita parity port fixture source
`tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs`
(`RaffleFactory::create_child_app`, lines 189–214), not `rustc_codegen_puya`, `puya-sdk`,
`puya-macros`, ARC-56/client generation, or the reference harness.
**Classification:** true parity defect in the hand-written port (reference compiler
auto-packs >15 ABI args; the port bypasses that packing with raw `itxn::field_application_args`).
**Confidence:** high.

#### Observed failure

Every assigned block's primary error contains the same failure site:
`logic eval error: too many application args. Details: app=<factory>, pc=2929,
opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs`.

- **Blocks 5, 76–90** (direct factory SDK calls): `app=35677` (suite `raffle.e2e.spec.ts`
  universe `RaffleFactory`), `pc=2929`.
- **Block 16** (compat B5 setup): `app=28825` (compat universe `RaffleFactory`),
  `pc=2929`, at `tests/compat/compat.e2e.spec.ts:578`
  `await universe.raffleFactory.newRaffle(...)` — fails before the May-plugin enter
  assertion is reached.
- **Blocks 61, 63–72** (direct `eoaRaffle` helper): `app=48680` (principal-suite
  `RaffleFactory`), `pc=2929`.
- **Blocks 60, 73, 74** (plugin creation path): inner factory `app=48680`, `pc=2929`,
  wrapped as `inner tx 2 failed` in plugin `app=48870`, `pc=3422`,
  `opcodes=intc_0 // 0; itxn_field Fee; itxn_submit`.
- **Block 123** (RafflePlugin SDK creation): inner factory `app=146565`, `pc=2929`,
  wrapped in plugin `app=146754`, `pc=3422` (same plugin submit propagation).

**Source-map / PC mapping (verified against the frozen factory artifact):**
- puya-rs `.teal.map`: opaque bytes `2923..2929` map to
  `crates/puya-sdk/src/lib.rs:1095` (`itxn::field_application_args` intrinsic);
  next instruction `2931` maps to `src/lib.rs:215` (`let mut chunk_i: u64 = 0;`),
  immediately after `src/lib.rs:214`
  `itxn::field_application_args(sellerReferrer.arc4_encode());`.
- algod `/v2/teal/compile?sourcemap=true` for the same TEAL maps
  `pc 2929 -> TEAL line 1692 = itxn_field ApplicationArgs` (line 1691 `frame_dig -1`,
  line 1690 preceding `itxn_field ApplicationArgs`), matching the reported opcode
  window. That is the **17th** `ApplicationArgs` field emitted while constructing the
  child `create` inner transaction (selector + 16 individual ABI args).
- Plugin `pc=3422` source-map maps to
  `tests/puya_parity/akita_arc58_plugins_market/common.rs:928`
  (`intrinsics::itxn_submit();` in `submit_inner()`), i.e. downstream submission of the
  failing inner factory transaction, not a second plugin argument overflow.
Evidence snippets: `../EVIDENCE/L1b-raffle-args/pc2929_factory_trace.txt`,
`../EVIDENCE/L1b-raffle-args/arc56_client_plugin_compare.txt`.

#### Expected behavior from Puya-TS reference

In `tests/references/akita-sc/projects/akita-sc/smart_contracts/raffle/factory.algo.ts:
141-172`, the reference calls `raffle.call.create({ args: [16 ABI args] })`. Puya-TS
auto-packs args 14–15 (`this.akitaDAOEscrow.value`, `sellerReferrer`) into an ARC-4
tail tuple in `ApplicationArgs[15]` and emits exactly 16 fields total:
- `RaffleFactory.approval.teal` lines 3255–3262 construct the tail:
  `pushbytes 0x0022; frame_dig -1; concat; uncover 14; concat`
  (`0x0022 || sellerReferrer(32B) || escrow_body`, head offset 34).
- Lines 3365–3395 field selector + args 0–13 individually (15 fields) and the packed
  tail tuple as field 16.
- The reference `Raffle` router (`Raffle.approval.teal` lines 810–842) expects
  `ApplicationArgs[15]` to be that packed tuple with offset 34 and inner offset 10.

The puya-rs `Raffle` child router already implements the identical packed-tail contract
(`target/test-out/puya_parity/akita_raffle/akita_raffle.approval.teal` lines 2077–2134:
`txna ApplicationArgs 15`, `len >= 34`, `extract_uint16 == 34`, `extract 2 32` for
`sellerReferrer`). Therefore this is **not** a router/unpacking or ARC-4/ABI encoding
defect; only the factory caller omitted the tail packing.

#### Comparison evidence (alternatives ruled out)

- **ARC-56/method signatures:** `Raffle.create` is 16 args with identical canonical types,
  structs (`FunderInfo`, `EscrowConfig`), and selector `0xfde2777e` in puya-rs and
  reference. `RaffleFactory.newRaffle` and `RafflePlugin.newRaffle`/min-entries overload
  are 14 args with identical type/order (only `desc` text / JSON key ordering differs).
- **Generated TS clients:** overlaid `RaffleClient.ts` / `RaffleFactoryClient.ts` diffs vs
  reference are declaration ordering / metadata only; no arg-count or encoding change.
  External `RaffleFactorySDK.newRaffle` sends selector + 12 ABI args (≤16), reaches the
  factory, and only then traps at factory `pc 2929`.
- **Plugin forwarding:** `RafflePlugin.newRaffleImpl` (`akita_raffle_plugin/src/lib.rs:
  87-160`) calls factory `newRaffle` with 12 ABI args via `emit_app_call` (selector + 12
  app args). It succeeds in building the call; the failure is the inner factory child
  `create`, propagated at plugin `pc 3422` (`submit_inner`).
- **Reference sibling already-packing pattern:** `akita_auction_factory/src/lib.rs:171`
  uses `let tail = (akita_config, seller_referrer);` and fields it once as
  `tail.arc4_encode()` (lines 184–199), matching the reference compiler behavior.
  `akita_raffle_factory/src/lib.rs:189-214` has no such tail tuple and fields
  `akitaDAOEscrow` and `sellerReferrer` separately.
Evidence snippets: `../EVIDENCE/L1b-raffle-args/reference_packed_tail_vs_rust.txt`,
`../EVIDENCE/L1b-raffle-args/arc56_client_plugin_compare.txt`.

#### Minimal reproduction commands

Baseline artifacts in `target/test-out/puya_parity` were frozen/verified byte-identical to
the overlay per `BASELINE.md`; static artifact/source comparison was sufficient for this
lane (no LocalNet test re-run). Target repros (serialize with the shared lock):

```bash
# Direct factory call (blocks 76 or 5; frozen workdir, targeted spec only)
cd /home/joe.guest/git/joe-p/puya-rs
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
  smart_contracts/raffle/raffle.e2e.spec.ts -t "should create a new ALGO ticket raffle"

# Principal creation path (block 61)
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
  smart_contracts/raffle/principal.e2e.spec.ts \
  -t "a direct (EOA) creation stores the zero address"

# Plugin->factory path (block 123)
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
  smart_contracts/arc58/plugins/raffle/raffle.e2e.spec.ts \
  -t "AR-14/AR-C: creates a raffle through the plugin"
```

Expected baseline result for each: `logic eval error: too many application args`, factory
`pc=2929`, `itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs`.

#### Candidate validation (smallest confirming experiment)

1. **Static check (done):** 17 `itxn_field ApplicationArgs` in puya-rs factory
   `create_child_app` vs 16 in reference; PC 2929 maps to TEAL line 1692 and src line 214;
   child router expects `ApplicationArgs[15]` packed tail.
2. **Throwaway patch experiment (not retained; must use private copy/scratch, not frozen
   workdir):** in `akita_raffle_factory/src/lib.rs` `create_child_app`, emit args 0–13
   individually (through `self.akita_dao().get()` = prizeID…akitaDAO) and then
   `let tail = (self.akita_dao_escrow().get(), seller_referrer);
   itxn::field_application_args(tail.arc4_encode());` — mirroring the reference tail and
   the auction factory pattern. Rebuild the factory artifact in a private workdir and run
   the three targeted repros above. Expected: no trap at PC 2929; child decodes
   `sellerReferrer`/escrow from the packed tuple and the test progresses to its scenario
   assertions.

#### Cross-lane candidate causes / unresolved items

- **L1c exact duplicate:** block 11 (`tests/migration-scripts.e2e.spec.ts`, "updates an
  existing raffle and preserves its sale state") fails at `app=121539, pc=2929` with the
  same opcode window; it exercises the same `RaffleFactory.create_child_app` path and
  should be mapped to `RC-L1b-1` unless another setup call is found.
- **L1a sibling variant (high-likelihood shared mechanism):**
  `tests/puya_parity/akita_marketplace/akita_marketplace/src/lib.rs:279-296`
  (`listing_create`) emits selector + **17** individual ABI args = 18 `ApplicationArgs`
  fields with no tail packing. Its failure site is marketplace `pc=5797`,
  `itxn_field ApplicationArgs; frame_dig -2; itxn_field ApplicationArgs` (same
  `sdk/lib.rs:1095` field intrinsic), affecting marketplace blocks 2, 3, 4, 18, 32,
  34–38, 41–50, 113–120 (and likely other marketplace/plugin setup failures). Same
  mechanism/owner class (fixture port missing >15-arg tail packing), different file;
  L1a should validate method signatures/packing for `listing_create` and any other
  hand-written inner calls.
- **L7 diff signature:** searches for missing ARC-4 tuple-tail packs in manually fielded
  inner calls (17/18 `itxn_field ApplicationArgs` vs reference 16/17) will surface these
  outliers; auction factory is already correct and is a good template.
- **Unresolved (masked by setup failure):** all assertions after creation in blocks
  16, 60–74, 76–90, 123 have not run in the baseline. After the packing fix, re-run
  targeted specs under `flock` and verify principal-resolution gated paths, plugin hint
  propagation, compat May-plugin BTOI expectation, and audit scenarios for any secondary
  failures. In particular block 16's intended `BTOI_PANIC` assertion and block 123's
  plugin enter should be re-checked post-fix.
