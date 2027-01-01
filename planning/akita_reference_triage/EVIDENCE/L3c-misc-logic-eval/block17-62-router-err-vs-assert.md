# Blocks 17 & 62 evidence — router reject opcode: `assert failed` vs `err opcode executed`

## Baseline errors
Block 17 (`tests/compat/compat.e2e.spec.ts` B5 K6 accepted break):
```
AssertionError: expected [Function] to throw error matching /err opcode executed/ but got 'Resource discovery failed: transaction BQIOZ5QCZBOW7KSCXGVCK5LJWNHYK54U2C2BO65RCNMEECPPICZQ: logic eval error: inner tx 2 failed: logic eval error: assert failed pc=189. Details: app=28825, pc=189, opcodes=bz label7; label9:; intc_1 // 1; label12:; assert; label14:. Details: app=30838, pc=879, opcodes=intc_0 // 0; itxn_field Fee; itxn_submit'
```
Block 62 (`smart_contracts/raffle/principal.e2e.spec.ts` creation K6):
```
AssertionError: expected [Function] to throw error matching /err opcode executed/ but got 'Resource discovery failed: transaction TJTDPORC3VA4JKIHHKLUZQ7CMDID6BN2O2TLL5XGPU6UJKVCU3YA: logic eval error: assert failed pc=189. Details: app=48680, pc=189, opcodes=bz label7; label9:; intc_1 // 1; label12:; assert; label14:'
```
Both failing apps (28825 and 48680) are the puya-rs `RaffleFactory`; PC 189 is the router's selector-miss rejection.

## puya-rs RaffleFactory TEAL / source map
8:     intc_0 // 0
9:     dupn 3
10:     bytec_3 // ""
11:     dup
12:     txn OnCompletion
13:     !
14:     assert
15:     txn ApplicationID
16:     bz main_block@1
17:     pushbytess 0x808311ee 0xf3119cb4 0x91dd3c75 0x9ad7d33d
18:     txna ApplicationArgs 0
19:     match main_block@11 main_block@16 main_block@21 main_block@25
20:     txna ApplicationArgs 0
21:     dup
22:     bury 5
23:     callsub __puya_contract_trait_dispatch_0
24:     bz main_trait_dispatch_next@186
25: 
26: main_trait_dispatch_true@185:
27:     intc_1 // 1
28: 
29: main_block@29:
30:     assert
31: 
32: main_block@34:
33:     intc_1 // 1
34:     return
35: 
36: main_trait_dispatch_next@186:
37:     dig 3
38:     callsub __puya_contract_trait_dispatch_1
39:     bnz main_trait_dispatch_true@185
40:     dig 3
41:     callsub __puya_contract_trait_dispatch_2
42:     bnz main_trait_dispatch_true@185
43:     dig 3
44:     callsub __puya_contract_trait_dispatch_3
45:     bnz main_trait_dispatch_true@185
46:     intc_0 // 0
47:     b main_block@29
48: 

PC map: 185=`bz main_trait_dispatch_next@186`, 188=`intc_1 // 1`, 189=`assert` (mapped to generated router at `src/lib.rs:49` impl contract attribute), 190=`intc_1`, 191=`return`.
Unknown selector -> all method/trait dispatches false -> `intc_0; b main_block@29` -> `assert(0)` (pc 189) -> `assert failed`.

Relevant pipeline optimization: `puya/crates/puya-ir/src/optimize/control_op_simplification.rs` folds a conditional branch to an `err`/`Fail` block into an `assert` node
(`"inlining condition branch to err block into an assert false"`; lines 128-184). This removes the `err` opcode from the rejection path.

## Reference Puya-TS RaffleFactory TEAL
Reference routes unmatched selectors directly to `err`:
29:     txn OnCompletion
30:     !
31:     assert
32:     txn ApplicationID
33:     bz main_create_NoOp@21
34:     pushbytess 0x808311ee 0xf3119cb4 0x91dd3c75 0x9ad7d33d // method "newRaffle(pay,axfer,uint64,uint64,uint64,uint64,uint64,uint64,uint64,address,string,byte[32][],uint64,uint64)uint64", method "newPrizeBoxRaffle(appl,pay,uint64,uint64,uint64,uint64,uint64,uint64,uint64,address,uint64,uint64)uint64", method "deleteRaffle(uint64)void", method "newRaffleCost(bool,uint64,uint64,uint64)uint64"
35:     bytec 9 // method "initBoxedContract(string,uint64)void"
36:     pushbytess 0xdca2d862 0xd346b1a4 0x394eaeb2 0x33f78808 0xae84cbd8 0x33e92c94 0x854dede0 0xd9a35fa4 // method "loadBoxedContract(uint64,byte[])void", method "deleteBoxedContract()void", method "optIn(pay,uint64)void", method "optInCost(uint64)uint64", method "updateAkitaDAOEscrow((string,uint64))void", method "updateAkitaDAO(uint64)void", method "opUp()void", method "mbr()(uint64,uint64,uint64)"
37:     txna ApplicationArgs 0
38:     match newRaffle newPrizeBoxRaffle deleteRaffle newRaffleCost initBoxedContract loadBoxedContract deleteBoxedContract optIn optInCost updateAkitaDAOEscrow updateAkitaDAO main_opUp_route@18 main_mbr_route@19
39:     err

and create-NoOp unknown selector to `err`:
55: main_create_NoOp@21:
56:     // smart_contracts/raffle/factory.algo.ts:31-37
57:     // @contract({
58:     //   stateTotals: {
59:     //     globalBytes: FactoryGlobalStateMaxBytes,
60:     //     globalUints: FactoryGlobalStateMaxUints
61:     //   }
62:     // })
63:     // export class RaffleFactory extends classes(BaseRaffle, FactoryContract) {
64:     pushbytes 0x81153628 // method "create(string,string,uint64,(string,uint64))void"
65:     txna ApplicationArgs 0
66:     match create
67:     err

## Test intent
- Compat K6 title says accepted break: "May plugin's newRaffle has no route on the upgraded RaffleFactory (err opcode), and nothing is created"; it asserts `/err opcode executed/` and same created-app set + wallet balance (`tests/references/akita-sc/projects/akita-sc/tests/compat/compat.e2e.spec.ts:627-657`).
- Principal K6 asserts `/err opcode executed/` for deployed newRaffle selector and deployed newPrizeBox selector (`.../raffle/principal.e2e.spec.ts:227-252`).

## Attribution
- Functional behavior (rejection, nothing created, all state rolled back) matches the K6 accepted break; only the rejection opcode/trapping instruction differs (`assert failed` vs `err opcode executed`).
- Owner: `puya` IR optimizer `simplify_control_ops` (called from puya-rs `ssa.opt`) folding an explicit `Fail`/`err` block into `assert`; alternatively router lowering could keep explicit `err`.
- True parity defect (opcode-level) exposing accepted-break tests; confidence high.
- Proposed RC: `RC-L3c-01` (blocks 17 & 62; same mechanism).
