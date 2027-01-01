"""Idempotent patches for the throwaway akita reference test-suite copy.

``tests/references/akita-sc`` is a pinned, read-only submodule. The reference
suite is copied into a throwaway workdir and overlaid with puya-rs artifacts,
whose TEAL uses different textual conventions from Puya-TS (trait-dispatch
subroutines, snake_case helper labels, no ``// method "..."`` comments) and
whose ARC-4 decoder rejects stale fixed-struct test inputs. These patches adapt
only the copied harness/test files in the workdir; fresh copies and reused
workdirs get the same explicit, idempotent fixes on every ``ensure_workdir``.
"""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class TextPatch:
    relpath: str
    old: str
    new: str
    description: str
    # Older patched blocks that may be present in an already-used workdir; they are upgraded to ``new``.
    previous_news: tuple[str, ...] = ()


PATCHES: tuple[TextPatch, ...] = (
    TextPatch(
        relpath="projects/akita-sc/tests/compat/lib/teal-facts.ts",
        description="RC-017: track trait-dispatch function ranges",
        old=r"""  // instructions as [op, operands]
  const instrs = lines
    .filter((l) => !l.endsWith(':'))
    .map((l) => {
      const space = l.indexOf(' ')
      return space < 0 ? { op: l, rest: '' } : { op: l.slice(0, space), rest: l.slice(space + 1) }
    })
""",
        new=r"""  // instructions as [op, operands]
  const instrs = lines
    .filter((l) => !l.endsWith(':'))
    .map((l) => {
      const space = l.indexOf(' ')
      return space < 0 ? { op: l, rest: '' } : { op: l.slice(0, space), rest: l.slice(space + 1) }
    })
  // instruction indices inside `__puya_contract_trait_dispatch_*` (top-level labels have no `@`)
  const inTraitDispatch: boolean[] = []
  const funcStartAt: number[] = []
  {
    let current = ''
    let currentStart = 0
    let idx = 0
    for (const l of lines) {
      if (l.endsWith(':')) {
        const label = l.slice(0, -1)
        if (!label.includes('@')) {
          current = label
          currentStart = idx
        }
      } else {
        inTraitDispatch[idx] = current.startsWith('__puya_contract_trait_dispatch_')
        funcStartAt[idx] = currentStart
        idx++
      }
    }
  }
""",
    ),
    TextPatch(
        relpath="projects/akita-sc/tests/compat/lib/teal-facts.ts",
        description="RC-017: recognize puya-rs trait-dispatch route tables",
        old=r"""  for (let i = 0; i < instrs.length; i++) {
    if (!isArg0(i)) continue
    for (const b of routesAt(i)) if (b.length === 4) routes.add(b.toString('hex'))
  }
""",
        new=r"""  /**
   * Routes matched by a puya-rs dispatch scrutinee: byte constants feeding
   * `match` after `frame_dig -1`/`dig N`, or a single equality
   * (`frame_dig -1`/`dig N; pushbytes/bytec X; ==`) in trait-dispatch helpers
   * or inline routers. The dispatch argument is the ApplicationArgs[0] selector.
   */
  const isSelectorScrutinee = (i: number): boolean => {
    const { op, rest } = instrs[i] ?? { op: '', rest: '' }
    const first = rest.replace(/\/\/.*$/, '').trim().split(/\s+/)[0]
    return op === 'dig' ? /^\d+$/.test(first) : op === 'frame_dig' && first === '-1'
  }

  const dispatchRoutesAt = (i: number): Buffer[] => {
    if (!isSelectorScrutinee(i)) return []
    if (instrs[i + 1]?.op === 'match') {
      const labels = instrs[i + 1].rest.replace(/\s\/\/.*$/, '').split(/\s+/).filter(Boolean).length
      if (labels === 0) return []
      const out: Buffer[] = []
      for (let j = i - 1; j >= funcStartAt[i] && out.length < labels; j--) {
        const pushed = pushedBytes(j)
        if (pushed.length === 0) break
        out.unshift(...pushed)
      }
      return out.length === labels ? out : []
    }
    // `frame_dig -1` equality dispatch only occurs in trait-dispatch helpers; inline routers use `dig N`.
    if (instrs[i].op === 'frame_dig' && !inTraitDispatch[i]) return []
    if (pushedBytes(i + 1).length === 1 && instrs[i + 2]?.op === '==') return pushedBytes(i + 1)
    if (i - 1 >= funcStartAt[i] && pushedBytes(i - 1).length === 1 && instrs[i + 1]?.op === '==') return pushedBytes(i - 1)
    return []
  }

  for (let i = 0; i < instrs.length; i++) {
    if (isArg0(i)) {
      for (const b of routesAt(i)) if (b.length === 4) routes.add(b.toString('hex'))
    } else if (instrs[i].op === 'dig' || instrs[i].op === 'frame_dig') {
      for (const b of dispatchRoutesAt(i)) if (b.length === 4) routes.add(b.toString('hex'))
    }
  }
""",
        previous_news=(
            r"""  /**
   * Routes matched by a puya-rs dispatch scrutinee: byte constants feeding
   * `match` after `frame_dig -1`/`dig N`, or a single equality
   * (`frame_dig -1; pushbytes/bytec X; ==`) inside a trait-dispatch helper.
   * The dispatch argument is the ApplicationArgs[0] selector.
   */
  const isSelectorScrutinee = (i: number): boolean => {
    const { op, rest } = instrs[i] ?? { op: '', rest: '' }
    const first = rest.replace(/\/\/.*$/, '').trim().split(/\s+/)[0]
    return op === 'dig' ? /^\d+$/.test(first) : op === 'frame_dig' && first === '-1'
  }

  const dispatchRoutesAt = (i: number): Buffer[] => {
    if (!isSelectorScrutinee(i)) return []
    if (instrs[i + 1]?.op === 'match') {
      const labels = instrs[i + 1].rest.replace(/\s\/\/.*$/, '').split(/\s+/).filter(Boolean).length
      if (labels === 0) return []
      const out: Buffer[] = []
      for (let j = i - 1; j >= funcStartAt[i] && out.length < labels; j--) {
        const pushed = pushedBytes(j)
        if (pushed.length === 0) break
        out.unshift(...pushed)
      }
      return out.length === labels ? out : []
    }
    if (!inTraitDispatch[i]) return []
    if (pushedBytes(i + 1).length === 1 && instrs[i + 2]?.op === '==') return pushedBytes(i + 1)
    if (i - 1 >= funcStartAt[i] && pushedBytes(i - 1).length === 1 && instrs[i + 1]?.op === '==') return pushedBytes(i - 1)
    return []
  }

  for (let i = 0; i < instrs.length; i++) {
    if (isArg0(i)) {
      for (const b of routesAt(i)) if (b.length === 4) routes.add(b.toString('hex'))
    } else if (instrs[i].op === 'dig' || instrs[i].op === 'frame_dig') {
      for (const b of dispatchRoutesAt(i)) if (b.length === 4) routes.add(b.toString('hex'))
    }
  }
""",
        ),
    ),
    TextPatch(
        relpath="projects/akita-sc/smart_contracts/social/legacy-abi.test.ts",
        description="RC-017: accept puya-rs legacy_terms_* label and exact canonical genesis hash",
        old=r"""  test('the compiled legacyTerms checks the caller app, the genesis hash and every pinned id', () => {
    const start = teal.indexOf('\nlegacyTerms:')
    expect(start).toBeGreaterThan(0)
    // the subroutine runs until the next subroutine header
    const body = teal.slice(start, teal.indexOf('::AkitaSocial.', start))
    expect(body).toContain('global CallerApplicationID')
    expect(body).toContain('global GenesisHash')
    expect(body).toContain('pushbytes base64(wGHE2Pwdvd7S12BL5FaOP20EGYesN73ktiC1qzkkit8=)')
    for (const pin of pins) {
      expect(body).toContain(`pushint ${socialConstant(pin)}`)
    }
  })
""",
        new=r"""  test('the compiled legacyTerms checks the caller app, the genesis hash and every pinned id', () => {
    // puya-rs derives subroutine labels from Rust function names (`legacy_terms_144`), while the
    // reference Puya-TS program uses camelCase `legacyTerms`.
    const header = /\n(?:legacyTerms|legacy_terms_\d+):\n/.exec(teal)
    expect(header).not.toBeNull()
    const start = header!.index
    const rest = teal.slice(start + header![0].length)
    // the subroutine runs until the next section header/subroutine label
    const next = rest.search(/\n(?:\/\/[^\n]*::AkitaSocial\.|[A-Za-z_][A-Za-z0-9_]*:)/)
    const body = next < 0 ? teal.slice(start) : teal.slice(start, start + header![0].length + next)
    expect(body).toContain('global CallerApplicationID')
    expect(body).toContain('global GenesisHash')
    // Puya-TS emits the hash as base64; puya-rs emits the same 32 bytes as a 0x hex constant.
    expect(body).toMatch(
      /global GenesisHash\n\s+pushbytes (?:base64\(wGHE2Pwdvd7S12BL5FaOP20EGYesN73ktiC1qzkkit8=\)|0xc061c4d8fc1dbdded2d7604be4568e3f6d041987ac37bde4b620b5ab39248adf)/,
    )
    for (const pin of pins) {
      expect(body).toContain(`pushint ${socialConstant(pin)}`)
    }
  })
""",
        previous_news=(
            r"""  test('the compiled legacyTerms checks the caller app, the genesis hash and every pinned id', () => {
    // puya-rs derives subroutine labels from Rust function names (`legacy_terms_144`), while the
    // reference Puya-TS program uses camelCase `legacyTerms`.
    const header = /\n(?:legacyTerms|legacy_terms_\d+):\n/.exec(teal)
    expect(header).not.toBeNull()
    const start = header!.index
    const rest = teal.slice(start + header![0].length)
    // the subroutine runs until the next section header/subroutine label
    const next = rest.search(/\n(?:\/\/[^\n]*::AkitaSocial\.|[A-Za-z_][A-Za-z0-9_]*:)/)
    const body = next < 0 ? teal.slice(start) : teal.slice(start, start + header![0].length + next)
    expect(body).toContain('global CallerApplicationID')
    expect(body).toContain('global GenesisHash')
    // Puya-TS emits the hash as base64; puya-rs emits the 32 bytes as a 0x hex constant.
    expect(body).toMatch(
      /global GenesisHash\n\s+pushbytes (?:base64\(wGHE2Pwdvd7S12BL5FaOP20EGYesN73ktiC1qzkkit8=\)|0x[0-9a-f]{64})/,
    )
    for (const pin of pins) {
      expect(body).toContain(`pushint ${socialConstant(pin)}`)
    }
  })
""",
        ),
    ),
    TextPatch(
        relpath="projects/akita-sc/smart_contracts/subscriptions/guild-consensus-abi.test.ts",
        description="RC-017: resolve bare inner-call selectors through ARC-56 method tables",
        old=r"""/** Each inner call in the TEAL that pushes a selector: its signature and the ApplicationArgs it sets. */
const innerCalls = (teal: string) => {
  const lines = teal.split('\n').map((l) => l.trim()).filter((l) => l !== '' && !l.startsWith('//'))
  const calls: { sig: string; appArgs: number }[] = []
  for (let i = 0; i < lines.length; i++) {
    const m = /^pushbytes 0x[0-9a-f]{8} \/\/ method "([^"]+)"$/.exec(lines[i])
    if (!m || lines[i + 1] !== 'itxn_field ApplicationArgs') continue
    let appArgs = 0
    for (let j = i + 1; j < lines.length && !/^itxn_(next|submit)$/.test(lines[j]); j++) {
      if (lines[j] === 'itxn_field ApplicationArgs') appArgs++
    }
    calls.push({ sig: m[1], appArgs })
  }
  return calls
}
""",
        new=r"""const selectorOf = (sig: string) =>
  Buffer.from(algosdk.ABIMethod.fromSignature(sig).getSelector()).toString('hex')
const methodBySelector = new Map(
  [...subscriptions.methods, ...mock.methods].map((m) => [selectorOf(signature(m)), signature(m)]),
)

/** Each inner call in the TEAL that pushes a selector: its signature and the ApplicationArgs it sets. */
const innerCalls = (teal: string) => {
  const lines = teal.split('\n').map((l) => l.trim()).filter((l) => l !== '' && !l.startsWith('//'))
  const calls: { sig: string; appArgs: number }[] = []
  for (let i = 0; i < lines.length; i++) {
    const commented = /^pushbytes 0x[0-9a-f]{8} \/\/ method "([^"]+)"$/.exec(lines[i])
    const bare = /^pushbytes 0x([0-9a-f]{8})(?:\s+\/\/.*)?$/.exec(lines[i])
    if (!commented && !bare) continue
    if (lines[i + 1] !== 'itxn_field ApplicationArgs') continue
    // Puya-TS annotates selector pushes with `// method "..."`; puya-rs emits bare selector bytes, so
    // resolve them through the ARC-56 method tables of the target and its mock.
    const sig = commented ? commented[1] : methodBySelector.get(bare![1])
    if (!sig) continue
    let appArgs = 0
    for (let j = i + 1; j < lines.length && !/^itxn_(next|submit|begin)$/.test(lines[j]); j++) {
      if (lines[j] === 'itxn_field ApplicationArgs') appArgs++
    }
    calls.push({ sig, appArgs })
  }
  return calls
}
""",
    ),
    TextPatch(
        relpath="projects/akita-sc/smart_contracts/arc58/guilds/tests/factory.e2e.spec.ts",
        description="RC-009: use the 16-byte SubscriptionConsensusConfig encoding in the reference test",
        old=r"""    const subscription = await mintGuild(
      environment,
      SUBSCRIPTIONS,
      encodeAbi('(uint64,address,uint64)', [1n, environment.creator.addr.toString(), 1n]),
    )
""",
        new=r"""    const subscription = await mintGuild(
      environment,
      SUBSCRIPTIONS,
      // SubscriptionConsensusConfig is the 16-byte `(uint64,uint64)` struct (subscriptions + minimumApprovals).
      encodeAbi('(uint64,uint64)', [1n, 1n]),
    )
""",
    ),
)


def apply_reference_harness_patches(workdir: Path) -> None:
    """Apply all reference-harness patches to ``workdir`` (idempotent)."""
    applied = 0
    already = 0
    for patch in PATCHES:
        path = workdir / patch.relpath
        if not path.is_file():
            raise SystemExit(f"reference harness patch target is missing: {path}")
        text = path.read_text()
        if patch.new in text:
            already += 1
            continue
        source = None
        if text.count(patch.old) == 1:
            source = patch.old
        else:
            stale = [block for block in patch.previous_news if text.count(block) == 1]
            if len(stale) == 1:
                source = stale[0]
        if source is None:
            occurrences = text.count(patch.old)
            raise SystemExit(
                f"reference harness patch {patch.description!r} did not match {path}: "
                f"expected 1 occurrence of the original block, found {occurrences}"
            )
        path.write_text(text.replace(source, patch.new, 1))
        applied += 1
    print(
        f"Reference harness patches: {applied} applied, {already} already present "
        f"in {workdir}"
    )
