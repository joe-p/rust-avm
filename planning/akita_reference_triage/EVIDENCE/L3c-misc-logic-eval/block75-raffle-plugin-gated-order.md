# Block 75 evidence — RafflePlugin gated enter inner-tx order

## Baseline error (block 75)
```
Error: ... logic eval error: inner tx 2 failed: logic eval error: assert failed pc=2634. Details: app=50123, pc=2634, opcodes=pushint 6; ==; assert. Details: app=50101, pc=1262, opcodes=intc_0 // 0; itxn_field Fee; label43:; itxn_submit
```
- app=50101 = puya-rs `RafflePlugin`; PC 1262 is the shared `itxn_submit` (TEAL line 692 / `main_block@722`).
- app=50123 = deployed MainNet Raffle child (program from `tests/references/akita-sc/.../raffle/compat/deployed/Raffle.arc56.json` byteCode).
- Test (`raffle/principal.e2e.spec.ts:548-579`, P2-REF-02) calls `v3Enter` with `args: [EMPTY_ARG]` -> gated=true; deployed child has `ticketAsset=0` and no `seller_referrer` -> plugin takes ALGO-ticket, gated, non-principal branch (`legacyGatedEnter`/`gatedEnter`).

## Deployed Raffle disassembly (extracted from deployed bytecode)
At PC 2634 (`target/triage/l1c_l3c/deployed_Raffle.disasm.teal`, lines 1154-1161):
```
2623: txn GroupIndex
2625: pushint 2
2627: -
2628: dup
2629: gtxns TypeEnum
2631: pushint 6
2633: ==
2634: assert
2635: txn GroupIndex
...
2642: gtxns TypeEnum
2644: intc_1 // 1
2645: ==
2646: assert
```
So the deployed child's gated-enter asserts that the transaction at `GroupIndex-2` is an ApplicationCall (`TypeEnum == 6`, the gateTxn) and `GroupIndex-1` is a Payment (`TypeEnum == 1`), i.e. inner group order must be `[gateTxn, payment, raffleCall]`.

## puya-rs plugin source/TEAL emits `[payment, gateTxn, raffleCall]`
Source `tests/puya_parity/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:387-430`:
```rust
emit_payment(true, sender, receiver, amount + mbr);   // first
emit_gate_call(false, ...);                           // second
... emit_app_call(... SEL_RAFFLE_GATED_ENTER_LEGACY ..., (marketplace,));
```
Emitted TEAL lines 1207-1259 + 1262-1299 show:
- line 1210 `itxn_begin` / `intc_3 // 1` `TypeEnum` (Payment)
- line 1268 `itxn_next` / gate call `intc_2 // 6` `TypeEnum` + selector `0x43922655`
- line 1287 `itxn_next` / raffle call `intc_2 // 6` `TypeEnum` + selector `0x5c57f6d8`
- line 1299 jumps to shared `main_block@722` -> `itxn_submit` at TEAL line 692 (PC 1262).
Thus group index 2 = raffle, index 0 = payment (TypeEnum 1), so `GroupIndex-2` check fails at PC 2634.

## Reference plugin emits `[gateTxn, payment, raffleCall]`
Reference TS source (`.../arc58/plugins/raffle/contract.algo.ts:358-395`) builds `gateTxn` and `payment` then calls
`abiCall<typeof Raffle.prototype.legacyGatedEnter>({ args: [gateTxn, payment, marketplace], ... })`.
Reference artifact `RafflePlugin.approval.teal` lines 1120-1192:
- 1120 `itxn_begin` (gate ApplicationCall, TypeEnum 6 at 1139)
- 1145 `itxn_next` (payment TypeEnum 1 at 1158)
- 1169 `itxn_next` (raffle gatedEnter selector 0x5c57f6d8 at 1185)
- 1192 `itxn_submit`

1120:     itxn_begin
1121:     swap
1122:     itxn_field ApplicationArgs
1123:     swap
1124:     itxn_field ApplicationArgs
1125:     itxn_field ApplicationArgs
1126:     uncover 2
1127:     itxn_field ApplicationArgs
1128:     uncover 2
1129:     itxn_field ApplicationID
1130:     swap
1131:     dup
1132:     itxn_field Sender
1133:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:366-370
1134:     // const gateTxn = itxn.applicationCall({
1135:     //   sender,
1136:     //   appId: getAkitaAppList(this.akitaDAO.value).gate,
1137:     //   appArgs: [this.gateSelector(principalAbi), this.gateSubject(wallet, sender, principalAbi), this.gateID(appId), encodeArc4(args)]
1138:     // })
1139:     intc_3 // 6
1140:     itxn_field TypeEnum
1141:     intc_0 // 0
1142:     itxn_field Fee
1143:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:382
1144:     // args: [gateTxn, payment, marketplace],
1145:     itxn_next
1146:     swap
1147:     itxn_field Amount
1148:     swap
1149:     itxn_field Receiver
1150:     dup
1151:     itxn_field Sender
1152:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:358-362
1153:     // const payment = itxn.payment({
1154:     //   sender,
1155:     //   receiver: appId.address,
1156:     //   amount: amount + mbr,
1157:     // })
1158:     intc_2 // 1
1159:     itxn_field TypeEnum
1160:     intc_0 // 0
1161:     itxn_field Fee
1162:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:379-384
1163:     // abiCall<typeof Raffle.prototype.legacyGatedEnter>({
1164:     //   sender,
1165:     //   appId,
1166:     //   args: [gateTxn, payment, marketplace],
1167:     //   rekeyTo: rekeyAddress(rekeyBack, wallet),
1168:     // })
1169:     itxn_next
1170:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:383
1171:     // rekeyTo: rekeyAddress(rekeyBack, wallet),
1172:     uncover 3
1173:     uncover 3
1174:     callsub rekeyAddress
1175:     itxn_field RekeyTo
1176:     itxn_field Sender
1177:     itxn_field ApplicationID
1178:     // smart_contracts/arc58/plugins/raffle/contract.algo.ts:379-384
1179:     // abiCall<typeof Raffle.prototype.legacyGatedEnter>({
1180:     //   sender,
1181:     //   appId,
1182:     //   args: [gateTxn, payment, marketplace],
1183:     //   rekeyTo: rekeyAddress(rekeyBack, wallet),
1184:     // })
1185:     pushbytes 0x5c57f6d8 // method "gatedEnter(appl,pay,address)void"
1186:     itxn_field ApplicationArgs
1187:     itxn_field ApplicationArgs
1188:     intc_3 // appl
1189:     itxn_field TypeEnum
1190:     intc_0 // 0
1191:     itxn_field Fee
1192:     itxn_submit

## Cross-cutting note
Rust `RafflePlugin::add` gated ALGO branch (`src/lib.rs:535-547`) has the same reversed order
(`emit_payment(true)` before `emit_gate_call(false)`) and will hit the same contract-side group checks.

## Attribution
- Root cause: puya-rs parity fixture `akita_raffle_plugin/src/lib.rs` emits inner tx order `[payment, gate, raffle]` in the gated ALGO branch, while reference Puya-TS `abiCall` emits `[gateTxn, payment, raffle]`.
- Owner: puya-rs fixture (`akita_raffle_plugin`), not compiler/router.
- Confidence high. Proposed RC: `RC-L3c-03` (block 75; affects gated ALGO `enter` and likely `add`).
