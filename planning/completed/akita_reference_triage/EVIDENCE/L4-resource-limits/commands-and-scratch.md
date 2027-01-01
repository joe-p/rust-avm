# Commands, logs, scratch

All LocalNet/Vitest commands ran under `flock /tmp/akita-localnet.lock` in the frozen workdir `target/akita-ref-tests/projects/akita-sc` with `--skip-overlay --skip-build` (no overlay/client rebuild, no workdir source/artifact edits).

Targeted reproductions:
- Block 20: `../../node_modules/.bin/vitest run smart_contracts/auction/principal.e2e.spec.ts -t "the v3 plugin bids on a DEPLOYED child" --reporter=verbose` → `target/triage/l4/repro_20.log`
- Block 92: `../../node_modules/.bin/vitest run smart_contracts/staking-pool/staking-pool.e2e.spec.ts -t "a sponsored SOFT pool entry returns" --reporter=verbose` → `target/triage/l4/repro_92.log`
- Block 111 (native): `../../node_modules/.bin/vitest run smart_contracts/arc58/guilds/tests/maximum-members.e2e.spec.ts --reporter=verbose` → `target/triage/l4/repro_111.log`

Static/analysis scratch (not part of repo deliverables):
- `target/triage/l4/opcode_hist.py` — TEAL instruction histogram comparison
- `target/triage/l4/size_by_source.py` + `size_by_source.txt` — PC->source attribution using `.teal.map` / reference `.puya.map` (generated line is PC byte offset)
- `target/triage/l4/segment_sizes.py` — puya-rs TEAL PC/line byte spans from L7 compiled algod sourcemaps
- `target/triage/l4/ref_line_bytes.py` — reference TEAL line byte spans via algod compile sourcemap
- `target/triage/l4/repro_111.ts` — scratch controlled experiment loading either puya-rs or reference FixedSigner approval into MockGuildConsensusHost; logs `repro_111_P.log` / `repro_111_R.log` (puya 14072 opcodes/18 carriers; ref 11291 opcodes/14 carriers; both 17 boxes/1 app)
