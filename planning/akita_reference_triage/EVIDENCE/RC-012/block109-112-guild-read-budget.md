# Blocks 109 & 112 — Guild read budget exceeded (6709 > 6144)

- **Tests:**
  - 109: `smart_contracts/arc58/guilds/tests/audit-remediation.e2e.spec.ts` › `Guild audit remediation (2026-10-02)` › `L-2: a committed self-upgrade still applies after its proposer closes their account`
  - 112: `smart_contracts/arc58/guilds/tests/real-wallet.e2e.spec.ts` › `Guild production ARC-58 wallet integration` › `executes only the exact voted Guild update group, consumes its authorization, and refunds its storage`
- **Observed:** `TransactionPool.Remember: ... read budget exceeded (6709 > 6144)` for both groups. Both tests explicitly add 3 box references including one empty reference (`boxReadHeadroom`), supplying `3 * 2048 = 6144` B of box read budget.
- **Artifact comparison:** puya-rs `akita_arc58_guild.approval` = **14605 B** (+ clear 4 B = 14609); reference Puya-TS `Guild.arc56.json.byteCode.approval` = **12958 B** (+ clear 4 B = 12962). Delta **+1647 B (+12.7%)**.
- **Exact budget math (algod charges program bytes above 8192 to group box read budget, once per oversized app touched):**
  - puya-rs program excess = `14609 - 8192 = 6417` B; observed requirement `6709 - 6417 = 292` B is the same non-program box-read component in both. `6417 + 292 = 6709 > 6144` → reject.
  - reference program excess = `12962 - 8192 = 4770` B; `4770 + 292 = 5062 <= 6144` → pass.
  - The entire 1647 B delta is exactly `6709 - 5062`.
- **Size delta contributors:** 8325 vs 7484 instructions (+841, +11.2%). Heavy `#[arc4_struct]` generated codecs for shared structs in `common.rs` (`GuildProposalSettings` 1158 B, `GuildProposal` 456 B, `GuildBaseConfig` 346 B, `GuildProposalAddPlugin` 202 B, `GuildProposalAddNamedPlugin` 196 B alone ≈ 2358 B / 16%), plus inlined SDK helpers (`types.rs` 2515 B, `lib.rs` 739, `arc4.rs` 689, `abi_txn.rs` 787, storage/arrays 797). Opcode profile: puya-rs has +453 `dig`, +259 `pushint`, +204 `bury`, +199 `extract_uint64`, +165 `itob`, +141 `dup`, +86 `concat`; fewer `bytec` (-177), `app_global_get_ex`/`pop` (-95 each), `bnz` (-90).
- **Attribution:** true puya-rs codegen/size defect (shared Guild approval size root cause with block 125/124). Not ABI/resource encoding or harness behavior; box replacements are identical and the residual 292 B matches. Confidence **high** for causal chain; **medium** for exact source-size breakdown.
- **Validation:** recompile Guild to ≤14040 B approval (program excess ≤5852 B; current 14605 B needs ≥565 B shrink) and rerun both specs; expected pass. (A larger read-budget headroom would also mask it, but reference passes with current group.)
