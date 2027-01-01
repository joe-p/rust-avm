# Block 31 evidence — InferenceNetwork.setAttestation `errInbp`

## Baseline error (block 31)
```
Error: Resource discovery failed: transaction B2PSMMFQO2SE34XIFZBGDE3XAR2JHQY7IBM3V4TGVSRIGJPPJVOA: logic eval error: err opcode executed. Details: app=43915, pc=4920, opcodes=bytec 21 // "ERR:errInbp"; log; err; label45:
```
PC 4920 maps to `require_storage_payment_58_block@9` (`require_storage_payment_58` failure path), i.e. a payment mismatch inside `setAttestation`, not `requireOwner` (`errInow` earlier passed for the stranger call).

## puya-rs TEAL
`require_storage_payment_58` checks receiver, amount, close remainder, rekey and on failure logs `errInbp`:
2814: // require_storage_payment_58(l2_s0: uint64, l3_s0: uint64) -> void:
2815: require_storage_payment_58:
2816:     proto 2 0
2817:     frame_dig -2
2818:     gtxns Receiver
2819:     global CurrentApplicationAddress
2820:     ==
2821:     bz require_storage_payment_58_block@9
2822:     frame_dig -2
2823:     gtxns Amount
2824:     frame_dig -1
2825:     ==
2826:     bz require_storage_payment_58_block@9
2827:     frame_dig -2
2828:     gtxns CloseRemainderTo
2829:     global ZeroAddress
2830:     ==
2831:     bz require_storage_payment_58_block@9
2832:     frame_dig -2
2833:     gtxns RekeyTo
2834:     global ZeroAddress
2835:     ==
2836:     bz require_storage_payment_58_block@9
2837:     retsub
2838: 
2839: require_storage_payment_58_block@9:
2840:     bytec 21 // 0x4552523a657272496e6270
2841:     log
2842:     err

`setAttestation` route computes cost via `select` over `box_len`:
1580:     ==
1581:     assert
1582:     btoi
1583:     txna ApplicationArgs 2
1584:     dup
1585:     len
1586:     pushint 72
1587:     ==
1588:     assert
1589:     dig 1
1590:     callsub require_owner_76
1591:     pop
1592:     swap
1593:     itob
1594:     pushbytes 0x61
1595:     swap
1596:     concat
1597:     dup
1598:     box_len
1599:     bury 1
1600:     pushint 31700
1601:     intc_0 // 0
1602:     uncover 2
1603:     select
1604:     uncover 3
1605:     swap
1606:     callsub require_storage_payment_58
1607:     swap
1608:     box_put
and line 1600 is `pushint 31700` (cost when the attestation box does not exist).

## Source constants
- puya-rs `tests/puya_parity/akita_social_other/common.rs:135`:
  `pub const INFERENCE_ATTESTATION_MBR: u64 = 31_700;`
- Reference `tests/references/akita-sc/projects/akita-sc/smart_contracts/inference/constants.ts:37`:
  `INFERENCE_ATTESTATION_MBR = 2_500 + 400 * (9 + 8 + 32 + 32) = 34_900`
- Reference test `inference.e2e.spec.ts:30`: `ATTESTATION_MBR = 2_500n + 400n * (9n + 8n + 32n + 32n)` (= 34_900), paid at line 231.
- The port omitted the `+ 8` (uint64 `kind` field) from the box estimate: `31_700 = 2_500 + 400*(9+32+32)`.

## Reference artifact
Reference `setAttestation` passes `pushint 34900`:
1836:     // this.requireStoragePayment(payment, this.attestations(provider).exists ? 0 : INFERENCE_ATTESTATION_MBR)
1837:     dup
1838:     box_len
1839:     bury 1
1840:     pushint 34900
1841:     intc_0 // 0
1842:     uncover 2
1843:     select
1844:     uncover 3
1845:     swap
1846:     callsub requireStoragePayment

## Attribution
- Root cause: puya-rs fixture constant `INFERENCE_ATTESTATION_MBR` is wrong (`31_700` vs `34_900`); test pays 34_900 and owner `setAttestation` expects 31_700, so `require_storage_payment` fails with `errInbp`.
- Owner: puya-rs parity fixture `tests/puya_parity/akita_social_other/common.rs:135` (source port constant); not compiler.
- Confidence high. Proposed RC: `RC-L3c-02`.
