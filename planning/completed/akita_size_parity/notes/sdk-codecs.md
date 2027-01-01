# Wave 1 Lane 1C — SDK Bool/u8 ARC-4 Codecs

## Scope

Owned/edited files:

- `crates/puya-sdk/src/arc4.rs` (only source edit)
- this report: `planning/todo/akita_size_parity/notes/sdk-codecs.md`

## Changes

`impl Arc4Codec for bool` in `crates/puya-sdk/src/arc4.rs`:

- `arc4_decode` / `arc4_decode_unchecked`: replaced `bytes.get_byte(0) != 0`
  (`getbyte; intc_0 0; !=`) with `bytes.get_bit(0)` (`intc_0 0; getbit`).
  The `assert(bytes.len() == 1)` length check in strict `arc4_decode` is unchanged.
- `arc4_decode_at` / `arc4_decode_at_unchecked`: replaced
  `bytes.get_byte(offset) != 0` with `bytes.get_bit(offset * 8)` (the trait
  offset is a byte offset; AVM `getbit` indexes bits from the start of `bytes`).
- `arc4_encode` left unchanged: `Bytes::from_slice(&[0x00]).set_bit(0, self)`
  already emits the reference branch-free form (`pushbytes 0x00; intc 0;
  uncover 2; setbit`). Alternatives (`bzero` or `itob` + shift + `extract 7 1`)
  are equal or larger and/or add an instruction.

Narrow integer codecs audited, no changes kept:

- `u8::arc4_encode` (`itob; extract 7 1`), `u16::arc4_encode`
  (`itob; extract 6 2`), and `u32::arc4_encode` (`itob; extract 4 4`) are 4
  bytes / 2 instructions and match the Puya-TS reference output. Direct
  `setbyte`/`bzero` construction is larger (`pushbytes 0x00; intc 0; uncover 2;
  setbyte` etc.), and `u8`/`u16`/`u32` `arc4_decode_at` already lower to
  single-op `getbyte`/`extract_uint16`/`extract_uint32`.
- `Bool::native()` already used `self.data.get_bit(0)`.

## Verification

- `CARGO_TARGET_DIR=$PWD/target/sdk-codecs-target cargo +nightly-2026-12-27 test --offline -p puya-sdk`
  — pass (1 unit test + doctests; 3 ignored).
- `CARGO_TARGET_DIR=$PWD/target/sdk-codecs-target cargo +nightly-2026-12-27 clippy --offline -p puya-sdk --all-targets -- -D warnings`
  — pass.
- No new unit tests added in `arc4.rs`: codec methods call codegen intrinsics
  that are stubs on host, so runtime codec behavior is validated by contract
  compilation/algod below rather than host unit tests.
- Representative Akita contracts built with `cargo-puya build --offline` and
  checked through LocalNet `algod /v2/teal/compile` (approval sizes in bytes).
  Baseline/after A/B rebuilt with `HEAD` `arc4.rs` vs edited `arc4.rs` on the
  same working tree (parallel port-lane edits were held constant during the A/B;
  `common.rs` hashes verified unchanged).

| Contract | Initial task-start baseline | Clean SDK-only before | After | SDK-only delta | After vs task-start |
|---|---:|---:|---:|---:|---:|
| `akita_merkle_address_gate` | 820 | 820 | 818 | -2 | -2 |
| `akita_merkle_asset_gate` | 903 | 903 | 901 | -2 | -2 |
| `akita_auction_plugin` | 4086 | 3822 | 3796 | -26 | -290 |
| `akita_guild_plugin` | 5714 | 5714 | 5666 | -48 | -48 |
| `akita_poll_plugin_contract` | 1245 | 1198 | 1192 | -6 | -53 |

Clear programs remain 4 bytes; all compiled approval/clear programs pass
`algod`. Per-occurrence delta is -2 bytes (removes `getbyte`, `intc_0 0`, `!=`
and adds `getbit`); the larger task-start-to-after reductions on auction/poll
include concurrent port-lane `common.rs` changes (not owned by this lane).

## Risks / notes

- Malformed non-canonical bool bytes such as `0x01` previously decoded as `true`
  via `get_byte != 0`; `get_bit(0)`/`getbit` now treats only MSB set (`0x80`)
  as true, matching the Puya-TS reference and ARC-4 canonical encoding.
  Length validation/trapping is unchanged.
- `arc4_decode_at` keeps byte-offset semantics by multiplying by 8; packed
  bool arrays do not use these methods (they use the `bool_array_*` / bit bridges).
- No files outside the allowed ownership were modified. No blockers.
