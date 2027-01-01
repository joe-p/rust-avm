# L5a-state-undefined

Status: COMPLETE (investigation only; no source/artifact changes)

See `../PLAN.md` §3 (evidence standard) and `../BASELINE.md` for tooling/rules.
Evidence directory: `../EVIDENCE/L5a-state-undefined/`.
Scratch/logs: `target/triage/l5a/`.

## Summary

All 12 assigned entries have **one shared root cause** (proposed `RC-L5A-01`):

The Akita port `tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs`
(`AbstractedAccount`) omits the create-time initialization of `rekeyIndex` to `0`.
In the Puya-TS reference, `rekeyIndex = GlobalState<uint64>({ initialValue: 0, key: ... })`
causes the compiler to emit an unconditional `app_global_put("rekey_index", 0)` at app
creation (before the router). The puya-rs contract never writes `rekey_index` in `create()`
or any `#[puya_sdk::init]`; it only writes it in the later `arc58_verifyAuthAddress`
(`set(0)`) and `arc58_rekeyToPlugin` (`set(Txn.groupIndex)`) methods. Therefore, after
creation and any scenario whose calls are all rejected (or that never reach a successful
rekey+verify pair), the key is absent from on-chain global state and
`state.global.getAll().rekeyIndex` is `undefined` instead of `0n`.

- **Attribution / owner:** puya-rs Akita contract port (`akita_abstracted_account` port
  source missing implicit `GlobalState(initialValue: 0)` initialization), not ARC-56
  metadata, not generated TS client, not compiler/SDK lowering, not harness/LocalNet.
- **Classification:** true parity defect (state-initialization parity).
- **Confidence:** high. Static TEAL/source proof + differential reproduction
  (`safe-denies` cooldown variants pass because they perform one successful `invokeRaw`
  that writes `rekey_index=0`; expiry variant fails because it has no prior successful call).
- **Blocks explained:** all 12 entries: `98-108` and `122` (CAUSE_MATRIX row IDs; see raw
  report-marker mapping below).
- **Cross-lane/systemic:** the same Puya-TS `GlobalState({ initialValue })` construct is
  used by 39 reference contracts. Most puya-rs ports reproduce it via `#[puya_sdk::init]`
  (e.g. `Poll`, `Auction`, `AkitaSocial`, gates, guild consensus, `AkitaDAO`), but an
  audit is warranted for any remaining ports (e.g. `akita_raffle` appears to omit its
  `initialValue` puts). That is a related systemic class, not needed to explain any L5a
  failure.

## Assigned entries and mapping

Note on block IDs: `CAUSE_MATRIX.tsv` row IDs split the two same-block pairs in
`AKITA_TEST_FAILS.txt` (`blocks 101` and `105` above). Raw `[n/138]` report markers are
shown for traceability; every row fails on the same `expect(global.rekeyIndex).toBe(0n)`
assertion.

| Row block | Raw marker | Spec | Test | Stack |
|---:|---:|---|---|---|
| 98 | `[98/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 caller types and lifecycle > safe-denies expiry in both preflight and execution (`expiry` variant) | `:494` → `:335` |
| 99 | `[99/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 caller types and lifecycle > rejects a different app inserted inside an otherwise granted rekey sandwich | `:525` → `:335` |
| 100 | `[100/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 removal and emergency revocation > configured emergency app removes a Global grant for every caller | `:734` → `:335` |
| 101 | `[101/138]` (pair) | `agent-delegation.e2e.spec.ts` | ARC-58 execution-key and auth-address invariants > rolls back an approved plugin call that leaves the main account rekeyed | `:761` → `:335` |
| 102 | `[101/138]` (pair) | `agent-delegation.e2e.spec.ts` | ARC-58 execution-key and auth-address invariants > rolls back an approved plugin call that leaves the named escrow rekeyed | `:761` → `:335` |
| 103 | `[102/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 execution-key and auth-address invariants > safe-denies an unlisted group, consumes all listed alternatives once, and restores authority | `:794` → `:335` |
| 104 | `[103/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 direct-call bypass resistance > a direct PayPlugin call cannot spend from the wallet | `:877` → `:335` |
| 105 | `[104/138]` (pair) | `agent-delegation.e2e.spec.ts` | ARC-58 direct-call bypass resistance > an agent signature cannot directly spend from the main account | `:913` → `:335` |
| 106 | `[104/138]` (pair) | `agent-delegation.e2e.spec.ts` | ARC-58 direct-call bypass resistance > an agent signature cannot directly spend from the named escrow | `:913` → `:335` |
| 107 | `[105/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 direct-call bypass resistance > an EOA cannot directly rekey a wallet-created escrow | `:950` → `:335` |
| 108 | `[106/138]` | `agent-delegation.e2e.spec.ts` | ARC-58 invalid caller enum regression > unknown caller types cannot alias an Other grant | `:973` → `:335` |
| 122 | `[120/138]` | `auto-renew.e2e.spec.ts` | NFD plugin caller price bounds (MISC-1, MISC-S1) > purchase rejects a seller price raised above maxPrice and pays exactly the listed price at the bound | `:777` → `:380` → `:364` |

Contract ID from `tests/puya_parity/manifest.tsv`: `akita_abstracted_account`
(`tests/puya_parity/akita_arc58_account/akita_abstracted_account/Cargo.toml`), artifact
files `AbstractedAccount.*` under `arc58/account/`. All tests create the wallet via
`deployArc58AgentDelegationFixture` / `createFreshAgentWallet` → `AbstractedAccountFactory`
(see `tests/fixtures/arc58-agent-delegation.ts`), and `auto-renew.e2e.spec.ts` uses the same
base fixture.

## Dossier `RC-L5A-01` — `AbstractedAccount.rekeyIndex` not initialized at create

### Minimal reproduction

Compile the contract (if artifacts need refresh; frozen artifacts already exist under
`target/test-out/puya_parity/akita_abstracted_account/`):

```bash
PUYA_PARITY_FILTER=akita_abstracted_account \
  cargo +nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity -- --nocapture
```

Targeted LocalNet reproduction (serialized, frozen workdir, no overlay mutation):

```bash
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
    smart_contracts/arc58/account/agent-delegation.e2e.spec.ts \
    -t "safe-denies expiry in both preflight and execution"
```

Differential proof (expiry fails, plugin/method cooldown variants pass):

```bash
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
    smart_contracts/arc58/account/agent-delegation.e2e.spec.ts -t "safe-denies"
```

NFD repro (same wallet contract):

```bash
flock /tmp/akita-localnet.lock \
  python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build \
    smart_contracts/arc58/plugins/nfd/auto-renew.e2e.spec.ts \
    -t "purchase rejects a seller price raised above maxPrice"
```

Precondition: LocalNet/algod healthy (`http://localhost:4001`), frozen overlay workdir
from Phase 0; each test creates a fresh wallet app.

### Observed failure

Exact error (both specs):

```
AssertionError: expected undefined to be 0n // Object.is equality
- Expected: 0n
+ Received: undefined
```

- `agent-delegation.e2e.spec.ts:333-335`:
  `const global = await context.scenario.wallet.client.state.global.getAll()`
  passes `global.spendingAddress` (`ALGORAND_ZERO_ADDRESS_STRING`), then fails at
  `expect(global.rekeyIndex).toBe(0n)`.
- `auto-renew.e2e.spec.ts:362-364`: same `wallet.client.state.global.getAll()` and same
  failing `expect(global.rekeyIndex).toBe(0n)` inside `expectAuthorityRestored`, called
  from `expectRejectedWithoutMutation` (`:380`) for the rejected over-maxPrice purchase
  (`:777`).
- Local reproduction output is saved in
  `../EVIDENCE/L5a-state-undefined/repro-agent-delegation-expiry.txt` (and
  `repro-safe-denies-differential.txt`). 27 other tests were skipped in the single-test run;
  the differential run shows the exact split: expiry fails, plugin/method cooldown pass.

Why the key is absent (not mis-keyed or mis-decoded):
- The scenario/create succeeds; `spendingAddress` (written in `create()`) is present and
  decoded correctly.
- The contract never wrote `rekey_index` in the failing scenarios. The only puya-rs TEAL
  writes to `rekey_index` are at `verifyAuthAddress` and `rekeyToPlugin` (see TEAL evidence).
  All failing scenarios are rejected groups/requests (atomic rollback, no persisted write)
  or never invoke those methods successfully before the assertion.
- Conversely, tests that do one successful `invokeRaw` (which includes
  `arc58VerifyAuthAddress`) write `rekey_index=0` and pass at `:335`; this includes the
  `plugin cooldown` / `method cooldown` variants of the same `test.each` at
  `agent-delegation.e2e.spec.ts:489` (`if (kind !== 'expiry') await invokeRaw(...)`).

### Expected behavior

Puya-TS reference `tests/references/akita-sc/.../arc58/account/contract.algo.ts:161`:

```ts
rekeyIndex = GlobalState<uint64>({ initialValue: 0, key: AbstractAccountGlobalStateKeysRekeyIndex })
```

The Puya-TS compiler emits a creation-time initialization block before dispatch
(`tests/references/akita-sc/.../AbstractedAccount.approval.teal:9-15`):

```teal
txn ApplicationID
bnz main_after_if_else@2
// smart_contracts/arc58/account/contract.algo.ts:161
// rekeyIndex = GlobalState<uint64>({ initialValue: 0, key: AbstractAccountGlobalStateKeysRekeyIndex })
bytec 21 // "rekey_index"
intc_0 // 0
app_global_put
```

Therefore every reference-created `AbstractedAccount` has `rekey_index = 0` stored from
creation, so `wallet.client.state.global.getAll().rekeyIndex === 0n` immediately and after
any rejected scenario. The reference `create()` body itself does not assign `rekeyIndex`
(`contract.algo.ts:866-909`); the initialization is compiler-generated from `initialValue`.

### Comparison evidence

All files under `../EVIDENCE/L5a-state-undefined/`:

1. **Source comparison** (`contract-source-compare.txt`):
   - Reference declaration has `initialValue: 0`; only `rekeyIndex` in this contract has
     `initialValue`. Reference `create()` does not write `rekeyIndex`.
   - Puya-rs port (`tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs:48-49`)
     declares plain `GlobalState<u64>`, has no `#[puya_sdk::init]`, and `create()`
     (`:826-897`) writes all the other creation state fields (`version`, `akita_dao`,
     `admin`, `domain`, `controlled_address`, `escrow_factory`, `spending_address`,
     `revocation`, `nickname`, `factory_app`, `referrer`, `factory_update_settings`, `salt`,
     timestamps) but **not** `rekey_index`.
   - Only `rekey_index` writes in the port are `:1013` inside `arc58_verify_auth_address`
     (`set(0)`) and `:1109` inside `arc58_rekey_to_plugin` (`set(tx::group_index())`).
2. **TEAL comparison** (`teal-init-compare.txt`):
   - Reference: top-level create-time `app_global_put("rekey_index", 0)` at lines 9-15;
     later writes at `verifyAuthAddress` (~1389) and `rekeyToPlugin` (~7809).
   - Puya-rs overlay (byte-identical to `target/test-out/puya_parity/akita_abstracted_account/akita_abstracted_account.approval.teal`):
     TEAL starts directly at router (`main:` → `intc_0; dupn 21; bytec_0; dupn 27;
     txna ApplicationArgs 0 ...`); no `txn ApplicationID` create-init block. The `create`
     method block writes all other fields (`version`, `akita_dao`, `admin`, ...,
     `spending_address`, ..., timestamps) but no `rekey_index`; only `bytec 33
     // 0x72656b65795f696e646578` appears at the two later methods.
3. **ARC-56 schema/key metadata comparison** (`arc56-state-compare.txt`):
   - Reference, frozen overlay, and `target/test-out/puya_parity/akita_abstracted_account/akita_abstracted_account.arc56.json`
     all have identical schema `global { ints: 12, bytes: 30 }, local {0,0}`.
   - Every global key is identical across all three, including
     `rekeyIndex: key="cmVrZXlfaW5kZXg=" (rekey_index), keyType=AVMString, valueType=AVMUint64`.
   - No key/prefix naming or schema discrepancy.
4. **Generated client / decoding comparison** (`client-state-decoding.txt`):
   - Generated `AbstractedAccountClient.state.global.getAll()` maps `result.rekeyIndex`
     from `appClient.state.global.getAll()`; ARC-56 key list is correct.
   - `@algorandfoundation/algokit-utils/types/app-client.js:1015-1055` `getAll` iterates
     all ARC-56 keys and `getValue` looks up the key in algod's returned app state by
     `keyBase64`; if the key is absent on-chain it returns `undefined`. `getGlobalState()`
     delegates to `algorand.app.getGlobalState(appId)` (algod app info). So `undefined`
     is not a client-decoding bug; it proves the on-chain state key is absent.
5. **NFD auto-renew comparison**:
   - `auto-renew.e2e.spec.ts` uses `deployArc58AgentDelegationFixture` → same
     `AbstractedAccount` wallet; its failure at `auto-renew.e2e.spec.ts:364` is the same
     missing `rekey_index` key after `expectRejectedWithoutMutation` rejects the
     over-maxPrice purchase. NFD plugin's own state writes/reads are not implicated by the
     failure stack.

### Attribution

- **Component owner:** Akita reference port
  `tests/puya_parity/akita_arc58_account/akita_abstracted_account/src/lib.rs`
  (missing `GlobalState({ initialValue: 0 })` semantics for `rekeyIndex`).
- **Root cause statement:** `AbstractedAccount` omits the creation-time write of
  `rekey_index = 0` that Puya-TS emits for `GlobalState` with `initialValue: 0`; the port
  only writes `rekey_index` in later rekey/verify methods, so rejected/non-rekey scenarios
  leave the key absent and off-chain `state.global.getAll().rekeyIndex` returns `undefined`.
- **Confidence:** high (static source/TEAL/ARC-56/client comparison + live differential
  reproduction).
- **Expected vs bug:** bug / true parity defect (not an expected test pin, not expected
  Puya-TS bytecode hash/size difference, not harness/environment).
- **Explains:** all 12 assigned entries (11 `agent-delegation` failures + 1 `auto-renew`
  failure); no other categories needed.
- **Does not require changes to:** ARC-56 emitter, TS client generator, or compiler/SDK
  lowering for these failures. (A general `GlobalState` initial-value SDK feature could be
  considered separately, but the port already uses `#[puya_sdk::init]` for the same
  pattern elsewhere.)

### Candidate validation (for implementation phase; not applied here)

Smallest confirming experiment: in a private copy/throwaway patch of the port, add either
`self.rekey_index.set(0);` in `create()` or a `#[puya_sdk::init] pub fn init(&mut self) {
self.rekey_index.set(0); }` (matching the `Poll`/`Auction`/`Social` port pattern), rebuild
`akita_abstracted_account` (`PUYA_PARITY_FILTER=akita_abstracted_account cargo
+nightly-2026-12-27 test --offline -p cargo-puya --test puya_parity`), regenerate a private
frozen workdir overlay, and rerun the three targeted spec commands above. Expect:

- All 12 entries to advance past `global.rekeyIndex === 0n` (`:335` / `:364`), and the
  differential run to show expiry + "safe-denies an unlisted group..." no longer failing
  at `:335`.
- If any of those tests still fail on a later assertion (notably `:794` test 102 continues
  into consuming listed alternatives after the first `expectAuthority...`), those are
  separate issues; do not assume they share this RC. The reported baseline failure stack
  is strictly the `:335` `rekeyIndex` assertion for all 12, so this RC is proven to be the
  first blocker.
- Also rerun the full `agent-delegation.e2e.spec.ts` and `auto-renew.e2e.spec.ts` specs
  once to confirm no regression in already-passing variants (they currently pass because
  they write `rekey_index` via successful `invokeRaw`).
- Systemic follow-up: audit remaining Akita ports for `GlobalState({initialValue})` fields
  missing creation-time puts (e.g. `akita_raffle`'s `entryCount/ticketCount/...` are not
  initialized at create in the current port). This is cross-lane and separate from RC-L5A-01.

### Cross-lane links

- No overlap with L1/L3/L4 failures in these 12 entries (all fail earlier/deterministically
  at the state assertion; no embedded logic-eval failure).
- Potential shared systemic pattern with any lane observing missing off-chain global state
  keys or checked `.value()` traps for other `initialValue: 0` fields; see cross-lane note
  above. Owner is the Akita port fixtures, not compiler/Akita SDK.
