# Block 11 evidence — migration raffle newRaffle (L1c)

## Baseline error (block 11)
`tests/migration-scripts.e2e.spec.ts > migration deployment and update scripts > updates an existing raffle and preserves its sale state`
```
Error: Resource discovery failed: transaction UFJYIJT4TIK6WKT3ALMMHAQYPJB6EWXDPFYJ6TT35BQBQRZCA3JA: logic eval error: too many application args. Details: app=121539, pc=2929, opcodes=itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs
```

Test triggers `boot.raffleFactory!.newRaffle(...)` at `tests/references/akita-sc/projects/akita-sc/tests/migration-scripts.e2e.spec.ts:129`
(the new factory is deployed from the overlaid puya-rs `RaffleFactory` artifact).

## Source-map / TEAL mapping (puya-rs RaffleFactory)
`map_tool.py target/test-out/puya_parity/akita_raffle_factory/akita_raffle_factory.approval.teal.map ... 2929`
reports:
- bytecode length 4070; map segments 4070
- PC 2929 -> `itxn_field ApplicationArgs` at TEAL line 1692
- source-map entry at PC 2929 -> `crates/puya-sdk/src/lib.rs:1095:8` (`itxn_field_application_args`), inlined from `src/lib.rs` `create_child_app`.

### puya-rs TEAL: 17 `itxn_field ApplicationArgs` (selector + 16 fields)
1642:     pushbytes 0xfde2777e
1643:     itxn_field ApplicationArgs
1644:     frame_dig -12
1645:     itob
1646:     itxn_field ApplicationArgs
1647:     pushbytes 0x00
1648:     intc_0 // 0
1649:     frame_dig -14
1650:     setbit
1651:     itxn_field ApplicationArgs
1652:     frame_dig -11
1653:     itob
1654:     itxn_field ApplicationArgs
1655:     frame_dig -10
1656:     itob
1657:     itxn_field ApplicationArgs
1658:     frame_dig -9
1659:     itob
1660:     itxn_field ApplicationArgs
1661:     txn Sender
1662:     itxn_field ApplicationArgs
1663:     frame_dig -13
1664:     gtxns Sender
1665:     uncover 2
1666:     itob
1667:     concat
1668:     itxn_field ApplicationArgs
1669:     frame_dig -8
1670:     itob
1671:     itxn_field ApplicationArgs
1672:     frame_dig -7
1673:     itob
1674:     itxn_field ApplicationArgs
1675:     frame_dig -6
1676:     itob
1677:     itxn_field ApplicationArgs
1678:     frame_dig -5
1679:     itob
1680:     itxn_field ApplicationArgs
1681:     frame_dig -4
1682:     itob
1683:     itxn_field ApplicationArgs
1684:     frame_dig -3
1685:     itxn_field ApplicationArgs
1686:     bytec_0 // 0x616b6974615f64616f
1687:     app_global_get
1688:     itob
1689:     itxn_field ApplicationArgs
1690:     itxn_field ApplicationArgs
1691:     frame_dig -1
1692:     itxn_field ApplicationArgs
1693:     intc_0 // 0
1694: 

Count in this block: 17 `itxn_field ApplicationArgs`.

### puya-rs source: manually emits 16 ARC-4 args after selector
189:         let clearProgram = Bytes::from_slice(RaffleChild::CLEAR_STATE_PROGRAM);
190:         itxn::begin();
191:         itxn::field_type_enum(TxnType::ApplicationCall);
192:         itxn::field_application_args(Bytes::from_slice(RaffleChild::METHOD_CREATE));
193:         itxn::field_application_args(prizeID.arc4_encode());
194:         itxn::field_application_args(isPrizeBox.arc4_encode());
195:         itxn::field_application_args(ticketAsset.arc4_encode());
196:         itxn::field_application_args(startTimestamp.arc4_encode());
197:         itxn::field_application_args(endTimestamp.arc4_encode());
198:         itxn::field_application_args(tx::sender().arc4_encode());
199:         itxn::field_application_args(
200:             FunderInfo {
201:                 account: payment.sender(),
202:                 amount: totalMBR,
203:             }
204:             .arc4_encode(),
205:         );
206:         itxn::field_application_args(creatorRoyalty.arc4_encode());
207:         itxn::field_application_args(minTickets.arc4_encode());
208:         itxn::field_application_args(maxTickets.arc4_encode());
209:         itxn::field_application_args(minEntries.arc4_encode());
210:         itxn::field_application_args(gateID.arc4_encode());
211:         itxn::field_application_args(marketplace.arc4_encode());
212:         itxn::field_application_args(self.akita_dao().get().arc4_encode());
213:         itxn::field_application_args(self.akita_dao_escrow().get().arc4_encode());
214:         itxn::field_application_args(sellerReferrer.arc4_encode());
215:         let mut chunk_i: u64 = 0;

## Reference Puya-TS artifact / source
Reference `factory.algo.ts` passes 16 args to `raffle.call.create(...)`:
141:     const appId = raffle.call
142:       .create({
143:         args: [
144:           prizeID,
145:           isPrizeBox,
146:           ticketAsset,
147:           startTimestamp,
148:           endTimestamp,
149:           Txn.sender,
150:           { account: payment.sender, amount: totalMBR },
151:           creatorRoyalty,
152:           minTickets,
153:           maxTickets,
154:           minEntries,
155:           gateID,
156:           marketplace,
157:           this.akitaDAO.value,
158:           this.akitaDAOEscrow.value,
159:           sellerReferrer,
160:         ],

Puya-TS compiles this to **16 total ApplicationArgs**: selector + 14 individual args + the last two args (`akitaDAOEscrow`, `sellerReferrer`)
packed as an ARC-4 tail tuple (`pushbytes 0x0022` header offset 34 = 2-byte offset + 32-byte address, then concat escrow payload):
3245:     // this.akitaDAO.value,
3246:     intc_0 // 0
3247:     // smart_contracts/utils/base-contracts/upgradeable.ts:16
3248:     // akitaDAO = GlobalState<Application>({ key: GlobalStateKeyAkitaDAO })
3249:     bytec_0 // "akita_dao"
3250:     // smart_contracts/raffle/factory.algo.ts:157
3251:     // this.akitaDAO.value,
3252:     app_global_get_ex
3253:     assert // check GlobalState exists
3254:     itob
3255:     // smart_contracts/raffle/factory.algo.ts:158-159
3256:     // this.akitaDAOEscrow.value,
3257:     // sellerReferrer,
3258:     pushbytes 0x0022
3259:     frame_dig -1
3260:     concat
3261:     uncover 14
3262:     concat
3263:     // smart_contracts/raffle/factory.algo.ts:163
3264:     // this.childApprovalChunk(0),
3265:     intc_0 // 0

Then selector + 15 `itxn_field ApplicationArgs` (14 individual + 1 packed tuple = 16 total):
3365:     pushbytes 0xfde2777e // method "create(uint64,bool,uint64,uint64,uint64,address,(address,uint64),uint64,uint64,uint64,uint64,uint64,address,uint64,(string,uint64),address)void"
3366:     itxn_field ApplicationArgs
3367:     uncover 13
3368:     itxn_field ApplicationArgs
3369:     uncover 11
3370:     itxn_field ApplicationArgs
3371:     uncover 11
3372:     itxn_field ApplicationArgs
3373:     uncover 10
3374:     itxn_field ApplicationArgs
3375:     uncover 9
3376:     itxn_field ApplicationArgs
3377:     uncover 8
3378:     itxn_field ApplicationArgs
3379:     uncover 7
3380:     itxn_field ApplicationArgs
3381:     uncover 6
3382:     itxn_field ApplicationArgs
3383:     uncover 5
3384:     itxn_field ApplicationArgs
3385:     uncover 4
3386:     itxn_field ApplicationArgs
3387:     uncover 3
3388:     itxn_field ApplicationArgs
3389:     uncover 2
3390:     itxn_field ApplicationArgs
3391:     frame_dig -3
3392:     itxn_field ApplicationArgs
3393:     swap
3394:     itxn_field ApplicationArgs
3395:     itxn_field ApplicationArgs
3396:     pushint 6 // appl
3397:     itxn_field TypeEnum
3398:     intc_0 // 0
3399:     itxn_field Fee
3400:     itxn_submit

## Attribution
- Same root cause/PC as L1b (`pc=2929`, opcodes `itxn_field ApplicationArgs; frame_dig -1; itxn_field ApplicationArgs`) — all are the RaffleFactory `create_child_app` child-creation itxn.
- The Rust port (`tests/puya_parity/akita_raffle_collectible/akita_raffle_factory/src/lib.rs:189-214`) bypasses `AbiCall`/ARC-4 tail packing and emits 17 raw ApplicationArgs; AVM traps at the 17th with `too many application args`.
- Reference test expects `newRaffle` to succeed (`migration-scripts.e2e.spec.ts:119-135`).
- Proposed RC: merge with L1b `RC-L1b-01` (RaffleFactory child-create >15-arg tail packing missing); fixture/port source defect, not codegen.
