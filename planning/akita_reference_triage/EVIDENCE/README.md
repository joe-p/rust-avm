# Evidence Directory Layout

- `L1a-marketplace-args/`, `L1b-raffle-args/`, ... `L7-cross-cutting-teal-diff/` hold the raw evidence produced by each Phase 1 lane (including large/raw tables such as the L7 contract diff table and hot-block tables).
- `RC-001/` .. `RC-019/` hold the converged Phase 2 per-root-cause evidence packet: a `README.md` with root cause/attribution/validation plus copies of the most relevant lane snippets. Where evidence is shared with a lane, the raw files remain in the corresponding `L*/` directory.
- Large generated scratch/raw outputs are referenced by path under `target/triage/` (or `target/akita-fails.json` / `target/triage-entries.json`) instead of being committed.
