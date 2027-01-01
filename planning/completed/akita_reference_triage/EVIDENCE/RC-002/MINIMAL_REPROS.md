# L2 minimal reproduction commands

All Vitest runs must run in the frozen workdir with the shared LocalNet lock and
`--skip-overlay --skip-build` (per BASELINE.md). From repo root:

```bash
# Cluster A: DAO external factory/singleton upgrades (blocks 131-138, 97, 127-129, 30)
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/arc58/dao/tests/upgrade/dao.upgrade.e2e.spec.ts \
  -t "should upgrade AuctionFactory to MockAuctionFactory"

# Cluster B: migration scripts update existing child (blocks 9, 10)
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build tests/migration-scripts.e2e.spec.ts \
  -t "updates an existing"

# Cluster C: update-resume downstream assertions (blocks 13, 14)
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build tests/update-resume.e2e.spec.ts \
  -t "runUpdate --proposal-id resumes"

# Cluster D: unauthorized Meta update expected errNdao (block 130)
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py \
  --skip-overlay --skip-build \
  smart_contracts/arc58/plugins/update-akita-dao/update-akita-dao.e2e.spec.ts \
  -t "Meta upgrades require DAO authorization"
```

Static (LocalNet not needed beyond existing artifacts):
```bash
sed -n '6,25p' target/test-out/puya_parity/akita_auction_factory/akita_auction_factory.approval.teal
sed -n '1,100p' tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/auction/AuctionFactory.approval.teal
python3 target/triage/l2/probe_pcs.py   # decodes algod source map + puya map for all 18 PCs
```
Compile one contract after backend/macro changes:
```bash
CARGO_TARGET_DIR=$PWD/target/puya-parity-target target/debug/cargo-puya build --offline \
  --manifest-path tests/puya_parity/akita_auction_poll/akita_auction_factory/Cargo.toml \
  --backend $PWD/target/debug/librustc_codegen_puya.so \
  --out-dir $PWD/target/akita-work/akita_auction_factory
```
(Note: `cargo-puya` requires the backend build; artifacts in `target/test-out/puya_parity/<id>/` are fresh per BASELINE.md.)
