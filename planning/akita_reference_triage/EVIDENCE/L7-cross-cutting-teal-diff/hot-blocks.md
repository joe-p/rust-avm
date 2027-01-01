# L7 hot blocks around failing PCs

Derived from compiled puya-rs TEAL source maps (algod `sourcemap=true`) and puya-rs `.map` files. PC = byte offset in compiled approval program; TEAL line is 1-based line in `target/test-out/puya_parity/<id>/<id>.approval.teal`.

## `akita_arc58_guild_factory@542` — blocks [110]

- instruction at PC: `itxn_submit`
- TEAL line: 204 (enclosing label: `main_trait_dispatch_next@133`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/abi_txn.rs:2751:8`
- nearest contract source: `crates/akita_arc58_guild_core/akita_arc58_guild_factory/src/lib.rs:32:0` (pc delta -19)

```teal
  192:     dig 27
  193:     dup
  194:     len
  195:     itob
  196:     extract 6 2
  197:     swap
  198:     concat
  199:     itxn_field ApplicationArgs
  200:     pushint 6
  201:     itxn_field TypeEnum
  202:     intc_0 // 0
  203:     itxn_field Fee
>>204:     itxn_submit
  205:     itxn LastLog
  206:     dup
  207:     extract 0 4
  208:     bytec_2 // 0x151f7c75
  209:     ==
  210:     assert
  211:     extract 4 0
  212:     dup
  213:     len
  214:     intc_3 // 8
```

## `akita_auction@1111` — blocks [10]

- instruction at PC: `assert`
- TEAL line: 297 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_auction_poll/akita_auction/src/lib.rs:165:0` (pc delta 1)

```teal
  285:     itxn_field Fee
  286:     itxn_submit
  287:     b main_block@129
  288: 
  289: main_block@1094:
  290:     pushbytes 0x4552523a65727241617374
  291:     log
  292:     err
  293: 
  294: main_block@15:
  295:     txn OnCompletion
  296:     !
>>297:     assert
  298:     txn ApplicationID
  299:     bz main_block@16
  300:     pushbytess 0xbd7148d0 0x2544fdd8 0x9836c89f 0x4d585697 0xf771934b 0xd9f4f03a 0x76952931 0xb9e39c5c 0x696501de 0xbd1b27d1 0xf2ce2f46 0x9daf050a 0x65fca98b 0x05e5de4d 0x73111070 0x8fa4a160 0x6082303c 0x20895e26
  301:     txna ApplicationArgs 0
  302:     match main_block@29 main_block@34 main_block@39 main_block@44 main_block@49 main_block@54 main_block@59 main_block@64 main_block@69 main_block@74 main_block@79 main_block@84 main_block@89 main_block@94 main_block@100 main_block@106 main_block@112 main_block@118
  303:     txna ApplicationArgs 0
  304:     dup
  305:     bury 33
  306:     callsub __puya_contract_trait_dispatch_0
  307:     bz main_trait_dispatch_next@327
```

## `akita_auction_factory@218` — blocks [97, 131]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_auction_poll/akita_auction_factory/src/lib.rs:43:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 8 1 2 79800 2900 100000 1212500 4096 319200 399000 50000
  7:     bytecblock 0x616b6974615f64616f 0x6263 0x 0x151f7c75 0x616b6974615f657363726f77 0x77616c6c6574 0x4552523a657272436e7374 0x6368696c645f636f6e74726163745f76657273696f6e 0x73656c6c6572 0x66756e646572 0x4552523a6572724e70626f 0x76657273696f6e 0xc53b32cc 0x4552523a6572724e6f7074 0x4552523a65727249706179 0x4552523a657272456d666d 0x4552523a65727242696e63 0x7265666572726572 0xadf92ae4 0x000a
  8:     intc_0 // 0
  9:     dupn 2
  10:     bytec_2 // ""
  11:     dupn 2
  12:     txn OnCompletion
  13:     !
>>14:     assert
  15:     txn ApplicationID
  16:     bz main_block@1
  17:     pushbytess 0xb8c8628d 0xd1548fff 0xbae26a2b 0x73f00223 0x1714da65 0x80f44541 0xa5d42b3a
  18:     txna ApplicationArgs 0
  19:     match main_block@11 main_block@16 main_block@21 main_block@26 main_block@31 main_block@35 main_block@39
  20:     txna ApplicationArgs 0
  21:     dup
  22:     bury 6
  23:     callsub __puya_contract_trait_dispatch_0
  24:     bz main_trait_dispatch_next@292
```

## `akita_collectible_variations@4344` — blocks [28]

- instruction at PC: `itxn_submit`
- TEAL line: 2722 (enclosing label: `resolve_creator_36`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:992:8`
- nearest contract source: `crates/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:694:8` (pc delta -7)

```teal
  2710:     pushint 6
  2711:     itxn_field TypeEnum
  2712:     frame_dig -7
  2713:     itxn_field ApplicationID
  2714:     pushbytes 0x2e9b9038
  2715:     itxn_field ApplicationArgs
  2716:     bytec_0 // 0x00
  2717:     itxn_field ApplicationArgs
  2718:     frame_dig -8
  2719:     itxn_field Assets
  2720:     intc_0 // 0
  2721:     itxn_field Fee
>>2722:     itxn_submit
  2723:     itxn LastLog
  2724:     dup
  2725:     frame_bury 0
  2726:     len
  2727:     pushint 57
  2728:     >=
  2729:     bz resolve_creator_36_block@12
  2730:     frame_dig 0
  2731:     extract 0 4
  2732:     bytec_1 // 0x151f7c75
```

## `akita_collectible_variations@5968` — blocks [21, 22, 23, 24, 25, 26, 27, 29]

- instruction at PC: `extract 1 33`
- TEAL line: 3826 (enclosing label: `check_writer_set_53`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/types.rs:451:8`
- nearest contract source: `crates/akita_raffle_collectible/akita_collectible_variations/src/lib.rs:1013:11` (pc delta 4)

```teal
  3814:     bz check_writer_set_53_block@20
  3815:     frame_dig -1
  3816:     intc_1 // 1
  3817:     extract_uint64
  3818:     bz check_writer_set_53_block@12
  3819: 
  3820: check_writer_set_53_block@20:
  3821:     frame_dig 1
  3822:     pushint 4
  3823:     ==
  3824:     bz check_writer_set_53_block@24
  3825:     frame_dig -1
>>3826:     extract 1 33
  3827:     pushint 32
  3828:     bzero
  3829:     !=
  3830:     bz check_writer_set_53_block@12
  3831: 
  3832: check_writer_set_53_block@24:
  3833:     frame_dig -1
  3834:     frame_bury 0
  3835:     retsub
  3836: 
```

## `akita_inference_network@216` — blocks [30]

- instruction at PC: `assert`
- TEAL line: 21 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_social_other/akita_inference_network/src/lib.rs:71:0` (pc delta 1)

```teal
  9:     dupn 16
  10:     pushbytes ""
  11:     dupn 40
  12:     txn ApplicationID
  13:     bnz main_block@5
  14:     bytec 7 // 0x6465706f73697473
  15:     intc_0 // 0
  16:     app_global_put
  17: 
  18: main_block@5:
  19:     txn OnCompletion
  20:     !
>>21:     assert
  22:     txn ApplicationID
  23:     bz main_block@6
  24:     pushbytess 0x17866912 0x9941c0f5 0xcd7e8abe 0xe5dc1b11 0xb7c799f8 0x394eaeb2 0xb163318a 0xf4eb7f7b 0xfaf1a5de 0x0c422b1c 0xda13079b 0x26697c81 0x0e94d78a 0xa9b26014 0x85946d59 0x01e13c4c 0xbd3c0846 0x63ae5897 0xdfcbfd5a 0xbbf9c0b3 0x176f7aa6 0x412169eb 0x8e3df125 0x91812ab1 0x0aed6371 0xe5377154 0xbad7d67e 0x41243f6a 0xf4001d0f 0xc65c7d1d 0x8ddc2e24 0xe4984222 0xdcdfbe05 0xebdbf9db
  25:     txna ApplicationArgs 0
  26:     match main_block@18 main_block@23 main_block@29 main_block@34 main_block@39 main_block@44 main_block@49 main_block@54 main_block@60 main_block@66 main_block@71 main_block@76 main_block@82 main_block@87 main_block@92 main_block@97 main_block@103 main_block@109 main_block@114 main_block@119 main_block@124 main_block@129 main_block@134 main_block@141 main_block@148 main_block@154 main_block@159 main_block@165 main_block@171 main_block@177 main_block@183 main_block@190 main_block@196 main_block@202
  27:     txna ApplicationArgs 0
  28:     callsub __puya_contract_trait_dispatch_0
  29:     assert
  30: 
  31: main_block@213:
```

## `akita_inference_network@4920` — blocks [31]

- instruction at PC: `err`
- TEAL line: 2842 (enclosing label: `require_storage_payment_58`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:91:4`
- nearest contract source: `crates/akita_social_other/akita_inference_network/src/lib.rs:474:4` (pc delta -1)

```teal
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
>>2842:     err
  2843: 
  2844: 
  2845: // must_get_provider_61(l2_s0: uint64) -> bytes, bytes, bytes, uint64, uint64, uint64, uint64:
  2846: must_get_provider_61:
  2847:     proto 1 7
  2848:     bytec_3 // 0x70
  2849:     frame_dig -1
  2850:     itob
  2851:     concat
  2852:     dup
```

## `akita_marketplace@357` — blocks [132]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_marketplace/akita_marketplace/src/lib.rs:37:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 8 2 50000 79800 4096 756500
  7:     bytecblock 0x616b6974615f64616f 0x 0x6263 0x61616c 0x151f7c75 0x6170704944 0x616b6974615f657363726f77 0x77616c6c6574 0x4552523a657272436e7374 0x636f6e74726f6c6c65645f61646472657373 0x4552523a65727249706179 0x726576 0x66756e646572 0x666163746f72795f666c6f6174 0x7370656e64696e675f61646472657373 0x7265666572726572 0x4552523a65727249776c74 0x6368696c645f636f6e74726163745f76657273696f6e 0x4552523a65727249706d73 0x4552523a6572724e636c73 0x4552523a6572724e726b79 0x676174655f6964 0x4552523a657272486e6264 0x4552523a65727248746f70 0x4552523a657272486e776c 0x76657273696f6e 0x70616c 0xc53b32cc 0x4552523a65727250726c6f 0x4552523a6572724e636c77 0xadf92ae4 0x4552523a65727246677465 0x4552523a65727250746c67
  8:     intc_0 // 0
  9:     dupn 7
  10:     bytec_1 // ""
  11:     dupn 15
  12:     txn OnCompletion
  13:     !
>>14:     assert
  15:     txn ApplicationID
  16:     bz main_block@1
  17:     pushbytess 0x41bfd465 0x0ecd158b 0xe2fa9e21 0xe66ad92e 0x81dc516a 0x71d520f4 0x6e9035cc 0x5d7a6177 0x7922c1fd 0xdaa97516 0x02cfb1cf 0xc97dbb2e 0x332f6dd8
  18:     txna ApplicationArgs 0
  19:     match main_block@14 main_block@19 main_block@25 main_block@31 main_block@37 main_block@43 main_block@48 main_block@53 main_block@58 main_block@63 main_block@68 main_block@73 main_block@78
  20:     txna ApplicationArgs 0
  21:     callsub __puya_contract_trait_dispatch_0
  22:     assert
  23: 
  24: main_block@89:
```

## `akita_marketplace@5797` — blocks [2, 3, 4, 18, 32, 33, 34, 35, 36, 37, 38, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 113, 114, 115, 116, 117, 118, 119, 120]

- instruction at PC: `itxn_field ApplicationArgs`
- TEAL line: 3440 (enclosing label: `createListingChild_61`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:1095:8`
- nearest contract source: `crates/akita_marketplace/akita_marketplace/src/lib.rs:300:5` (pc delta -13)

```teal
  3428:     extract 6 2
  3429:     uncover 3
  3430:     concat
  3431:     itxn_field ApplicationArgs
  3432:     swap
  3433:     itob
  3434:     itxn_field ApplicationArgs
  3435:     itxn_field ApplicationArgs
  3436:     frame_dig -3
  3437:     itob
  3438:     itxn_field ApplicationArgs
  3439:     frame_dig -2
>>3440:     itxn_field ApplicationArgs
  3441:     frame_dig -1
  3442:     itob
  3443:     itxn_field ApplicationArgs
  3444:     intc_0 // 0
  3445:     itxn_field Fee
  3446:     itxn_submit
  3447:     itxn CreatedApplicationID
  3448:     swap
  3449:     retsub
  3450: 
```

## `akita_marketplace_plugin@435` — blocks [52]

- instruction at PC: `itxn_submit`
- TEAL line: 195 (enclosing label: `main`)
- puya `.map` at PC: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4` (pc delta 0)

```teal
  183:     itxn_field TypeEnum
  184:     dig 33
  185:     itxn_field ApplicationID
  186:     itxn_field RekeyTo
  187:     itxn_field Sender
  188:     pushbytes 0x19396c4a
  189:     itxn_field ApplicationArgs
  190:     dig 30
  191:     itob
  192:     itxn_field ApplicationArgs
  193:     intc_0 // 0
  194:     itxn_field Fee
>>195:     itxn_submit
  196:     b main_block@45
  197: 
  198: main_block@269:
  199:     global ZeroAddress
  200:     b main_block@270
  201: 
  202: main_block@25:
  203:     txna ApplicationArgs 1
  204:     dup
  205:     len
```

## `akita_marketplace_plugin@1964` — blocks [120]

- instruction at PC: `itxn_submit`
- TEAL line: 1109 (enclosing label: `main`)
- puya `.map` at PC: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4` (pc delta 0)

```teal
  1097:     dig 40
  1098:     itxn_field ApplicationArgs
  1099:     dig 4
  1100:     itob
  1101:     itxn_field ApplicationArgs
  1102:     dig 39
  1103:     itxn_field ApplicationArgs
  1104:     dig 10
  1105:     itob
  1106:     itxn_field ApplicationArgs
  1107:     intc_0 // 0
  1108:     itxn_field Fee
>>1109:     itxn_submit
  1110:     bytec_1 // 0x151f7c75
  1111:     itxn LastLog
  1112:     dup
  1113:     extract 0 4
  1114:     bytec_1 // 0x151f7c75
  1115:     ==
  1116:     assert
  1117:     extract 4 0
  1118:     dup
  1119:     len
```

## `akita_marketplace_plugin@2569` — blocks [113, 114, 115, 116, 117, 118, 119]

- instruction at PC: `itxn_submit`
- TEAL line: 1492 (enclosing label: `main`)
- puya `.map` at PC: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_marketplace_plugin/src/../../common.rs:928:4` (pc delta 0)

```teal
  1480:     concat
  1481:     itxn_field ApplicationArgs
  1482:     dig 41
  1483:     itxn_field ApplicationArgs
  1484:     dig 21
  1485:     itob
  1486:     itxn_field ApplicationArgs
  1487:     dig 11
  1488:     itob
  1489:     itxn_field ApplicationArgs
  1490:     intc_0 // 0
  1491:     itxn_field Fee
>>1492:     itxn_submit
  1493:     bytec_1 // 0x151f7c75
  1494:     itxn LastLog
  1495:     dup
  1496:     extract 0 4
  1497:     bytec_1 // 0x151f7c75
  1498:     ==
  1499:     assert
  1500:     extract 4 0
  1501:     dup
  1502:     len
```

## `akita_meta@242` — blocks [130]

- instruction at PC: `assert`
- TEAL line: 15 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_marketplace/akita_meta/src/lib.rs:42:0` (pc delta 1)

```teal
  3: #pragma autosalt false
  4: 
  5: // main() -> uint64:
  6: main:
  7:     intcblock 0 2 1 32 28500 400 1024 31700 4094 16384 100000000
  8:     bytecblock 0x 0x151f7c75 0x6d 0x24 0x616b6974615f64616f 0x72 0x747970655f66656573 0x77616c6c6574 0x706f6c6963795f777269746572 0x4552523a6572724d726576 0x00 0x616b6974615f657363726f77 0x74797065735f6964 0x854dede0 0x151f7c750000000000000000 0x4552523a6572724d707772 0x4552523a6572724e64616f 0x4552523a6572724d76737a 0x4552523a6572724d726e66 0x6c2e 0x4552523a6572724e647461 0x4552523a6572724b746c 0x4552523a6572724d6b6579 0x76657273696f6e 0x068101
  9:     intc_0 // 0
  10:     dupn 15
  11:     bytec_0 // ""
  12:     dupn 14
  13:     txn OnCompletion
  14:     !
>>15:     assert
  16:     txn ApplicationID
  17:     bz main_block@1
  18:     bytec 13 // 0x854dede0
  19:     pushbytess 0xa24c067c 0xdf287a7d 0xc6d3d704 0x42fc7202 0x06d38904 0x2bf3cc5a 0x50c36e41 0x0cf1b9cf 0x1ff7c74c 0x39c17ded 0xa03f9d9d 0x72b25981 0x7683cd25 0x9a46061d 0x501d3eb2 0x586ab34e 0xd0b62802 0xb1e6d4fb 0x17d3d05b 0x42ed6a1a 0x67ff40ca 0x75c64042
  20:     txna ApplicationArgs 0
  21:     match main_block@161 main_block@18 main_block@23 main_block@28 main_block@33 main_block@38 main_block@43 main_block@49 main_block@55 main_block@61 main_block@67 main_block@72 main_block@78 main_block@84 main_block@90 main_block@97 main_block@104 main_block@111 main_block@118 main_block@129 main_block@136 main_block@141 main_block@149
  22:     txna ApplicationArgs 0
  23:     callsub __puya_contract_trait_dispatch_0
  24:     assert
  25: 
```

## `akita_meta@4038` — blocks [6, 7, 52, 53, 54, 55, 56, 57, 58, 59, 121]

- instruction at PC: `box_get`
- TEAL line: 2359 (enclosing label: `currentRecordRevision_56`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/storage.rs:2007:18`
- nearest contract source: `crates/akita_marketplace/akita_meta/src/lib.rs:113:11` (pc delta 2)

```teal
  2347: 
  2348: 
  2349: // currentRecordRevision_56(l2_s0: bytes) -> uint64:
  2350: currentRecordRevision_56:
  2351:     proto 1 1
  2352:     bytec_2 // 0x6d
  2353:     frame_dig -1
  2354:     concat
  2355:     dup
  2356:     box_len
  2357:     bury 1
  2358:     bz currentRecordRevision_56_block@4
>>2359:     box_get
  2360:     assert
  2361:     intc_0 // 0
  2362:     extract_uint64
  2363:     retsub
  2364: 
  2365: currentRecordRevision_56_block@4:
  2366:     pop
  2367:     intc_0 // 0
  2368:     retsub
  2369: 
```

## `akita_meta_plugin@1768` — blocks [121]

- instruction at PC: `itxn_submit`
- TEAL line: 1081 (enclosing label: `main`)
- puya `.map` at PC: `crates/akita_arc58_plugins_social/akita_meta_plugin/src/../../common.rs:1144:4`
- nearest contract source: `crates/akita_arc58_plugins_social/akita_meta_plugin/src/../../common.rs:1144:4` (pc delta 0)

```teal
  1069:     itob
  1070:     extract 6 2
  1071:     uncover 2
  1072:     concat
  1073:     itxn_field ApplicationArgs
  1074:     itob
  1075:     extract 6 2
  1076:     uncover 2
  1077:     concat
  1078:     itxn_field ApplicationArgs
  1079:     itob
  1080:     itxn_field ApplicationArgs
>>1081:     itxn_submit
  1082:     bytec_3 // 0x151f7c75
  1083:     itxn LastLog
  1084:     dup
  1085:     extract 0 4
  1086:     bytec_3 // 0x151f7c75
  1087:     ==
  1088:     assert
  1089:     extract 4 0
  1090:     dup
  1091:     len
```

## `akita_poll_factory@97` — blocks [134]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `src/lib.rs:36:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 2 8 963500 28500
  7:     bytecblock 0x616b6974615f64616f 0x 0x77616c6c6574 0x6263 0x151f7c75 0x616b6974615f657363726f77 0x76657273696f6e 0x6368696c645f636f6e74726163745f76657273696f6e 0xc53b32cc
  8:     intc_0 // 0
  9:     dup
  10:     bytec_1 // ""
  11:     dup
  12:     txn OnCompletion
  13:     !
>>14:     assert
  15:     txn ApplicationID
  16:     bz main_block@1
  17:     pushbytess 0x119bc698 0x44d13a74 0x83661703
  18:     txna ApplicationArgs 0
  19:     match main_block@11 main_block@16 main_block@20
  20:     txna ApplicationArgs 0
  21:     callsub __puya_contract_trait_dispatch_0
  22:     assert
  23: 
  24: main_block@29:
```

## `akita_prize_box_factory@110` — blocks [135]

- instruction at PC: `assert`
- TEAL line: 13 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `src/lib.rs:52:0` (pc delta 1)

```teal
  1: #pragma version 11
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 2 8 228500
  7:     bytecblock 0x616b6974615f64616f 0x 0x77616c6c6574 0x6263 0x151f7c75 0x616b6974615f657363726f77 0x4552523a6572724e64616f 0x76657273696f6e 0x6368696c645f636f6e74726163745f76657273696f6e 0xc53b32cc 0x70616c
  8:     intc_0 // 0
  9:     dupn 2
  10:     bytec_1 // ""
  11:     txn OnCompletion
  12:     !
>>13:     assert
  14:     txn ApplicationID
  15:     bz main_block@1
  16:     pushbytess 0x3decb140 0x6de1cde4 0xd34f86fe
  17:     txna ApplicationArgs 0
  18:     match main_block@11 main_block@16 main_block@20
  19:     txna ApplicationArgs 0
  20:     dup
  21:     bury 3
  22:     callsub __puya_contract_trait_dispatch_0
  23:     bz main_trait_dispatch_next@66
```

## `akita_raffle_factory@135` — blocks [127, 128, 129, 133]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `src/lib.rs:49:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 8 2 4096 79800 50000
  7:     bytecblock 0x616b6974615f64616f 0x6170704944 0x6263 0x 0x77616c6c6574 0x151f7c75 0x616b6974615f657363726f77 0x4552523a6572724e64616f 0x4552523a657272436e7374 0xadf92ae4 0x76657273696f6e 0x6368696c645f636f6e74726163745f76657273696f6e 0xc53b32cc
  8:     intc_0 // 0
  9:     dupn 3
  10:     bytec_3 // ""
  11:     dup
  12:     txn OnCompletion
  13:     !
>>14:     assert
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
```

## `akita_raffle_factory@189` — blocks [17, 62]

- instruction at PC: `assert`
- TEAL line: 30 (enclosing label: `main_trait_dispatch_true@185`)
- puya `.map` at PC: `src/lib.rs:49:0`
- nearest contract source: `src/lib.rs:49:0` (pc delta 0)

```teal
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
>>30:     assert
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
```

## `akita_raffle_factory@2929` — blocks [5, 11, 16, 60, 61, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 123]

- instruction at PC: `itxn_field ApplicationArgs`
- TEAL line: 1692 (enclosing label: `create_child_app_29`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:1095:8`
- nearest contract source: `src/lib.rs:215:31` (pc delta -2)

```teal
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
>>1692:     itxn_field ApplicationArgs
  1693:     intc_0 // 0
  1694: 
  1695: create_child_app_29_block@21:
  1696:     dup
  1697:     pushint 4
  1698:     <
  1699:     bz create_child_app_29_block@24
  1700:     bytec_2 // 0x6263
  1701:     callsub boxed_program_size_97
  1702:     dup
```

## `akita_raffle_plugin@1262` — blocks [75]

- instruction at PC: `itxn_submit`
- TEAL line: 692 (enclosing label: `main_trait_dispatch_next@459`)
- puya `.map` at PC: `crates/akita_arc58_plugins_market/akita_raffle_plugin/src/../../common.rs:928:4`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_raffle_plugin/src/../../common.rs:928:4` (pc delta 0)

```teal
  680:     itxn_field Sender
  681:     itxn_field ApplicationID
  682:     itxn_field RekeyTo
  683:     pushbytes 0x8903c03f
  684:     itxn_field ApplicationArgs
  685:     dig 29
  686:     itob
  687:     itxn_field ApplicationArgs
  688:     intc_0 // 0
  689:     itxn_field Fee
  690: 
  691: main_block@722:
>>692:     itxn_submit
  693:     b main_block@87
  694: 
  695: main_block@620:
  696:     dig 34
  697:     dup
  698:     bytec_3 // 0x676174655f6964
  699:     app_global_get_ex
  700:     pop
  701:     itxn_begin
  702:     intc_2 // 6
```

## `akita_raffle_plugin@2634` — blocks [75]

- instruction at PC: `assert`
- TEAL line: 1564 (enclosing label: `main_trait_dispatch_next@459`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/arc4.rs:189:8`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_raffle_plugin/src/lib.rs:308:8` (pc delta 56)

```teal
  1552:     txna ApplicationArgs 4
  1553:     dup
  1554:     len
  1555:     intc_1 // 8
  1556:     ==
  1557:     assert
  1558:     btoi
  1559:     txna ApplicationArgs 5
  1560:     dup
  1561:     len
  1562:     intc_1 // 8
  1563:     ==
>>1564:     assert
  1565:     btoi
  1566:     txna ApplicationArgs 6
  1567:     dup
  1568:     len
  1569:     intc_1 // 8
  1570:     ==
  1571:     assert
  1572:     btoi
  1573:     txna ApplicationArgs 7
  1574:     dup
```

## `akita_raffle_plugin@3422` — blocks [60, 73, 74, 123]

- instruction at PC: `itxn_submit`
- TEAL line: 2056 (enclosing label: `newRaffleImpl_25`)
- puya `.map` at PC: `crates/akita_arc58_plugins_market/akita_raffle_plugin/src/../../common.rs:928:4`
- nearest contract source: `crates/akita_arc58_plugins_market/akita_raffle_plugin/src/../../common.rs:928:4` (pc delta 0)

```teal
  2044:     extract 6 2
  2045:     frame_dig -3
  2046:     concat
  2047:     itxn_field ApplicationArgs
  2048:     frame_dig -2
  2049:     itxn_field ApplicationArgs
  2050:     itxn_field ApplicationArgs
  2051:     frame_dig -15
  2052:     itob
  2053:     itxn_field ApplicationArgs
  2054:     intc_0 // 0
  2055:     itxn_field Fee
>>2056:     itxn_submit
  2057:     itxn LastLog
  2058:     dup
  2059:     extract 0 4
  2060:     bytec_1 // 0x151f7c75
  2061:     ==
  2062:     dup
  2063:     frame_bury -14
  2064:     assert
  2065:     extract 4 0
  2066:     dup
```

## `akita_social@484` — blocks [138]

- instruction at PC: `assert`
- TEAL line: 24 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_social_core/akita_social/src/lib.rs:1150:0` (pc delta 1)

```teal
  12:     txn ApplicationID
  13:     bnz main_block@5
  14:     bytec 25 // 0x70617977616c6c5f6964
  15:     intc_1 // 1
  16:     app_global_put
  17:     bytec 26 // 0x7265665f747970655f636f756e746572
  18:     pushint 4
  19:     app_global_put
  20: 
  21: main_block@5:
  22:     txn OnCompletion
  23:     !
>>24:     assert
  25:     txn ApplicationID
  26:     bz main_block@6
  27:     pushbytess 0x83f14748 0x02816c31 0x8e507f1b 0xf8fef376 0x335b3a9c 0x96333188 0xe15a842b 0xba46c3ec 0x010245da 0x69cc03dc 0xf65a47bd 0x281b8ba8 0xbff8c3b5 0x008873bc 0x3a9fda5e 0x6405702b 0x84fa4b5e 0xdd07a566 0x5af60227 0x8282b07f 0x63598a18 0x6e5b7702 0x510edeb6 0xa5d8912c 0x856433ea 0x9fd3e7dc 0xd09f3de8 0x3252b2e5 0x69a4ef97 0x3306b32a 0x95f9f1a3 0xe3bef943 0xe6e67bdc 0x739ea70b 0xc022be89 0x78f7185c 0x98b81f78 0x9e174bb6 0xa8912044 0xf13600d1 0x14324fb7 0xa134a278 0x344175f0 0xae84cbd8
  28:     txna ApplicationArgs 0
  29:     match main_block@19 main_block@24 main_block@29 main_block@34 main_block@39 main_block@44 main_block@50 main_block@56 main_block@62 main_block@68 main_block@73 main_block@78 main_block@83 main_block@88 main_block@94 main_block@100 main_block@105 main_block@110 main_block@116 main_block@122 main_block@128 main_block@134 main_block@139 main_block@144 main_block@150 main_block@156 main_block@161 main_block@168 main_block@173 main_block@178 main_block@183 main_block@190 main_block@196 main_block@202 main_block@208 main_block@214 main_block@220 main_block@226 main_block@232 main_block@238 main_block@244 main_block@252 main_block@259 main_block@265
  30:     txna ApplicationArgs 0
  31:     callsub __puya_contract_trait_dispatch_0
  32:     assert
  33: 
  34: main_block@276:
```

## `akita_staking_pool@761` — blocks [9, 13, 14]

- instruction at PC: `assert`
- TEAL line: 122 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_staking_pool/akita_staking_pool/src/lib.rs:113:0` (pc delta 1)

```teal
  110:     pushbytes 0x4552523a657272436f6465
  111:     log
  112:     err
  113: 
  114: main_block@1705:
  115:     pushbytes 0x4552523a657272466f6465
  116:     log
  117:     err
  118: 
  119: main_block@5:
  120:     txn OnCompletion
  121:     !
>>122:     assert
  123:     txn ApplicationID
  124:     bz main_block@6
  125:     pushbytess 0x1bcde52d 0x394eaeb2 0x443bce3a
  126:     bytec 41 // 0x71b957af
  127:     pushbytess 0xa00ccec6 0x67730a38 0x62eeb107 0x8eabef2c 0x181e8291 0xdaa2c79a 0x38e2136e 0xfdcfdff6 0xb82ed1b3 0x8d9b96dc 0xa9418d37 0xfc699cb3 0x6e76b2ca 0xcdb0ac6a 0xac6dffc2 0x17fe6f32 0xb223d35d 0x13803dfd 0xef951547 0x077a0ff2 0x33f78808 0x13ca1011 0x92e68216 0x0b41393f 0xbd82b9f6 0x592ee341 0x8fa4a160 0xe3377342 0xb14bf53a 0x9a2f21b4 0xa4b3e789
  128:     txna ApplicationArgs 0
  129:     match main_block@21 main_block@26 main_block@31 main_block@36 main_block@42 main_block@48 main_block@53 main_block@58 main_block@63 main_block@68 main_block@73 main_block@78 main_block@83 main_block@88 main_block@93 main_block@98 main_block@103 main_block@108 main_block@113 main_block@118 main_block@123 main_block@129 main_block@134 main_block@140 main_block@146 main_block@152 main_block@158 main_block@164 main_block@170 main_block@176 main_block@182 main_block@188 main_block@194 main_block@200 main_block@206
  130:     txna ApplicationArgs 0
  131:     dup
  132:     bury 66
```

## `akita_staking_pool_factory@172` — blocks [136]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_staking_pool/akita_staking_pool_factory/src/lib.rs:43:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 8 2 100000 4096 899000 25300 54500
  7:     bytecblock 0x616b6974615f64616f 0x6263 0x151f7c75 0x 0x77616c6c6574 0x61616c 0x616b6974615f657363726f77 0x7265666572726572 0x4552523a6572724e64616f 0x4552523a657272436e7374 0x76657273696f6e 0x6368696c645f636f6e74726163745f76657273696f6e 0xc53b32cc 0x394eaeb2 0x70616c 0x0001 0x7374616b696e675f66656573 0x73616c
  8:     intc_0 // 0
  9:     dupn 6
  10:     bytec_3 // ""
  11:     dup
  12:     txn OnCompletion
  13:     !
>>14:     assert
  15:     txn ApplicationID
  16:     bz main_block@1
  17:     pushbytess 0xd4540529 0x2b25ac89 0xc7478f9d 0x47c93c3a 0x470c6ed7 0xa4b3e789
  18:     txna ApplicationArgs 0
  19:     match main_block@11 main_block@16 main_block@21 main_block@25 main_block@30 main_block@35
  20:     txna ApplicationArgs 0
  21:     dup
  22:     bury 7
  23:     callsub __puya_contract_trait_dispatch_0
  24:     bz main_trait_dispatch_next@160
```

## `akita_subscription_guild_consensus@2613` — blocks [110]

- instruction at PC: `assert`
- TEAL line: 1502 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_arc58_guild_consensus/akita_subscription_guild_consensus/src/../../common.rs:462:0` (pc delta 1)

```teal
  1490:     extract_uint16
  1491:     intc_3 // 2
  1492:     +
  1493:     dig 1
  1494:     len
  1495:     ==
  1496:     assert
  1497:     dup
  1498:     extract 2 0
  1499:     len
  1500:     pushint 16
  1501:     ==
>>1502:     assert
  1503:     dup
  1504:     intc_3 // 2
  1505:     extract_uint64
  1506:     dup
  1507:     cover 2
  1508:     bury 25
  1509:     pushint 10
  1510:     extract_uint64
  1511:     bury 23
  1512:     bz main_block@607
```

## `akita_subscriptions@392` — blocks [137]

- instruction at PC: `assert`
- TEAL line: 14 (enclosing label: `main`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:97:4`
- nearest contract source: `crates/akita_subscriptions/akita_subscriptions/src/lib.rs:63:0` (pc delta 1)

```teal
  2: #pragma typetrack false
  3: 
  4: // main() -> uint64:
  5: main:
  6:     intcblock 0 1 8 32 18900 34900 60500 28500 1378900 144200 79800 100000
  7:     bytecblock 0x151f7c75 0x6f 0x616b6974615f64616f 0x73 0x616b6974615f657363726f77 0x66 0x62 0x0075 0x77616c6c6574 0x6c 0x6d 0x00 0x4552523a65727253646e65 0x70 0x69 0x7061737365735f72657072696365645f6174 0x4552523a6572724e726b79 0x4552523a6572724e636c73 0x7265666572726572 0xc8835130 0x394eaeb2 0x4552523a65727249706d61 0x4552523a65727249706d72 0x4552523a65727255646e65 0x4552523a657272426c6b64 0x4552523a65727246677465 0x4552523a6572724173616d 0x4552523a65727249706179 0x4552523a65727249706d73 0x4552523a657272536e6163 0x4552523a65727254746c67 0x76657273696f6e 0x4552523a6572724e6f7074 0x4552523a65727249736571 0x4552523a6572724d696e76 0x4552523a6572724d616d74 0x636f6e74726f6c6c65645f61646472657373 0x4552523a65727249776c74 0x4552523a6572724e737663
  8:     intc_0 // 0
  9:     dupn 44
  10:     pushbytes ""
  11:     dupn 15
  12:     txn OnCompletion
  13:     !
>>14:     assert
  15:     txn ApplicationID
  16:     bz main_block@1
  17:     pushbytess 0x468ebe63 0x9b0f89d6 0x366d5b27 0x9ba020b6 0xac592add 0x505177f8 0x83f56c46
  18:     bytec 19 // 0xc8835130
  19:     pushbytess 0x17c8730b 0x4cdf0cd7 0x87e055c6 0xb59c8a54 0xaeebb378 0x7291c08e 0x5355da6d 0xa047c7f7 0x10f00c3a 0x77245a84 0xa68e6963 0x4cb155ee 0xb10a306e 0xf2355b55 0x1ac4a758 0xe3aeb25c 0xeaaaa4d3 0x1765387d 0x281b891b 0xc3d9f1dc 0x594eba1d 0xc0ff2730 0x275203af 0x19a548fa 0x1269d87e 0x4303668e 0x0d6a47a3 0x2207078e 0x1dc78371 0xb1bac2cb 0x09a3158e 0x992f9892 0xf99963d4 0xd4b16e7a 0xb16baac3 0x74def59a 0x25b812a7 0x969ced9b 0x33d8e5ad 0x603d7297 0xdfe602cf 0xd8a6c523
  20:     bytec 20 // 0x394eaeb2
  21:     pushbytes 0x33f78808
  22:     txna ApplicationArgs 0
  23:     match main_block@14 main_block@20 main_block@26 main_block@32 main_block@37 main_block@42 main_block@47 main_block@52 main_block@57 main_block@62 main_block@67 main_block@72 main_block@77 main_block@82 main_block@88 main_block@94 main_block@100 main_block@106 main_block@112 main_block@118 main_block@124 main_block@130 main_block@135 main_block@140 main_block@145 main_block@150 main_block@156 main_block@162 main_block@168 main_block@174 main_block@180 main_block@185 main_block@191 main_block@197 main_block@203 main_block@209 main_block@215 main_block@221 main_block@227 main_block@233 main_block@240 main_block@246 main_block@252 main_block@258 main_block@264 main_block@271 main_block@278 main_block@285 main_block@291 main_block@297 main_block@303 main_block@308
  24:     txna ApplicationArgs 0
```

## `akita_update_akita_dao_plugin@2526` — blocks [9, 10, 13, 14, 30, 97, 127, 128, 129, 131, 132, 133, 134, 135, 136, 137, 138]

- instruction at PC: `itxn_submit`
- TEAL line: 1510 (enclosing label: `push_update_19`)
- puya `.map` at PC: `/home/joe.guest/git/joe-p/puya-rs/crates/puya-sdk/src/lib.rs:992:8`
- nearest contract source: `crates/akita_arc58_plugins_small/akita_update_akita_dao_plugin/src/lib.rs:390:5` (pc delta -1)

```teal
  1498:     itob
  1499:     extract 6 2
  1500:     swap
  1501:     concat
  1502:     itxn_field ApplicationArgs
  1503:     itxn_field ApprovalProgramPages
  1504:     itxn_field ApprovalProgramPages
  1505:     itxn_field ApprovalProgramPages
  1506:     itxn_field ApprovalProgramPages
  1507:     itxn_field ClearStateProgramPages
  1508:     intc_0 // 0
  1509:     itxn_field Fee
>>1510:     itxn_submit
  1511:     retsub
  1512: 
  1513: push_update_19_block@38:
  1514:     global ZeroAddress
  1515:     b push_update_19_block@37
  1516: 
  1517: push_update_19_block@43:
  1518:     frame_dig 0
  1519:     intc_1 // 1
  1520:     -
```

