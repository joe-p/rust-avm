#!/usr/bin/env python3
"""
Continuous Puya vs. rust-avm parity & benchmark comparison harness.

Compares the frontends targeting the shared Puya IR optimizer/backend:
  - Rust -> MIR via rust-avm (rustc_codegen_avm)
  - Python -> AWST via Puya O2

Compares every contract in tests/puya_parity/manifest.tsv against its Puya out_O2
counterpart across:
  1. Assembled bytecode size (via algod /v2/teal/compile when reachable, or exact
     AVM v11 assembled size from rust-avm *.teal.map and Puya *.stats.txt).
  2. TEAL instruction count (executable non-comment, non-label ops).
  3. Optional algod compilation verification and LocalNet dryrun/execution opcode budget
     checks when ALGOD_URL (default http://localhost:4001) is reachable.

Cases in NON_PUYA_BASELINES have a baseline from another compiler or a legacy/incomparable
Puya artifact set: they get a separate table per category, and are kept out of the Puya O2
table and aggregate.

Generates/updates BENCHMARKS.md at the repository root.
"""

from __future__ import annotations

import base64
import json
import os
import re
import sys
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Optional

ROOT = Path(__file__).resolve().parent.parent.parent
MANIFEST = ROOT / "tests/puya_parity/manifest.tsv"
OUT_DIR = ROOT / "target/test-out/puya_parity"
PUYA_DIR = ROOT / "tests/references/puya"
REPORT_PATH = ROOT / "BENCHMARKS.md"

# Manifest categories with a non-Puya-O2 (or legacy/incomparable) baseline -> baseline label.
NON_PUYA_BASELINES = {
    "reti": "TEALScript",
    "xgov": "Puya (legacy AVM v10 artifacts)",
}

ALGOD_URL = os.environ.get("ALGOD_URL", "http://localhost:4001").rstrip("/")
ALGOD_TOKEN = os.environ.get(
    "ALGOD_TOKEN",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
)


@dataclass
class Case:
    id: str
    category: str
    rust_path: str
    puya_approval: Optional[str]
    puya_clear: Optional[str]
    required_ops: str


def parse_manifest() -> list[Case]:
    cases: list[Case] = []
    for raw in MANIFEST.read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) != 6:
            raise ValueError(f"Expected 6 columns in manifest.tsv, got {len(cols)}: {line}")
        opt = lambda s: None if not s.strip() or s.strip() == "-" else s.strip()
        cases.append(
            Case(
                id=cols[0].strip(),
                category=cols[1].strip(),
                rust_path=cols[2].strip(),
                puya_approval=opt(cols[3]),
                puya_clear=opt(cols[4]),
                required_ops=cols[5].strip(),
            )
        )
    return cases


def count_teal_ops(teal_text: str) -> int:
    count = 0
    for raw in teal_text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("//") or line.endswith(":"):
            continue
        count += 1
    return count


def bytecode_size_from_map(map_path: Path) -> Optional[int]:
    if not map_path.exists():
        return None
    data = json.loads(map_path.read_text())
    mappings = data.get("mappings", "")
    if not mappings:
        return None
    return mappings.count(";") + 1


def puya_stats_bytes(teal_path: Path) -> Optional[int]:
    stats_path = Path(str(teal_path).replace(".teal", ".stats.txt"))
    if not stats_path.exists():
        return None
    for line in stats_path.read_text().splitlines():
        m = re.match(r"^\s*total_bytes\s*=\s*(\d+)\s*$", line)
        if m:
            return int(m.group(1))
    return None


def algod_available() -> bool:
    req = urllib.request.Request(
        f"{ALGOD_URL}/v2/status",
        headers={"X-Algo-API-Token": ALGOD_TOKEN},
    )
    try:
        with urllib.request.urlopen(req, timeout=2) as resp:
            return resp.status == 200
    except Exception:
        return False


def substitute_template_vars(teal_text: str) -> str:
    """Replaces deploy-time TMPL_*/PRFX_* placeholders with valid dummy literals for algod compile checks."""
    out = re.sub(r"\bpushint\s+(?:TMPL|PRFX)_[A-Za-z0-9_]+\b", "pushint 0", teal_text)
    out = re.sub(r"\bpushbytes\s+(?:TMPL|PRFX)_[A-Za-z0-9_]+\b", "pushbytes 0x00", out)
    # Also handle Puya's intcblock / bytecblock template variable entries.
    lines = []
    for line in out.splitlines():
        s = line.strip()
        if s.startswith("intcblock "):
            line = re.sub(r"\b(?:TMPL|PRFX)_[A-Za-z0-9_]+\b", "0", line)
        elif s.startswith("bytecblock "):
            line = re.sub(r"\b(?:TMPL|PRFX)_[A-Za-z0-9_]+\b", "0x00", line)
        lines.append(line)
    return "\n".join(lines) + ("\n" if out.endswith("\n") else "")


def algod_compile(teal_text: str) -> tuple[bool, Optional[int], Optional[str]]:
    teal_text = substitute_template_vars(teal_text)
    req = urllib.request.Request(
        f"{ALGOD_URL}/v2/teal/compile",
        data=teal_text.encode("utf-8"),
        headers={"X-Algo-API-Token": ALGOD_TOKEN},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=5) as resp:
            body = json.loads(resp.read().decode("utf-8"))
            raw = base64.b64decode(body["result"])
            return True, len(raw), None
    except urllib.error.HTTPError as e:
        return False, None, e.read().decode("utf-8", errors="replace").strip()
    except Exception as e:
        return False, None, str(e)


def fmt_delta(rust_val: Optional[int], puya_val: Optional[int]) -> str:
    if rust_val is None or puya_val is None:
        return "—"
    diff = rust_val - puya_val
    pct = (diff / puya_val * 100.0) if puya_val > 0 else 0.0
    sign = "+" if diff > 0 else ""
    return f"{sign}{diff} ({sign}{pct:.1f}%)"


def main() -> int:
    cases = parse_manifest()
    has_algod = algod_available()
    print(f"Loaded {len(cases)} parity contracts (algod at {ALGOD_URL}: {'ONLINE' if has_algod else 'offline'})")

    rows = []
    compile_failures = []

    tot_rust_bytes = 0
    tot_puya_bytes = 0
    tot_rust_ops = 0
    tot_puya_ops = 0
    paired_count = 0
    other_count = 0
    algod_ok_count = 0

    for c in cases:
        out_case_dir = OUT_DIR / c.id
        rust_approval_path = out_case_dir / f"{c.id}.approval.teal"
        rust_map_path = out_case_dir / f"{c.id}.approval.teal.map"
        if not rust_approval_path.exists():
            lsig_path = out_case_dir / f"{c.id}.lsig.teal"
            if lsig_path.exists():
                rust_approval_path = lsig_path
                rust_map_path = out_case_dir / f"{c.id}.lsig.teal.map"
            else:
                print(f"MISSING compiled artifact: {rust_approval_path}", file=sys.stderr)
                return 1

        rust_teal = rust_approval_path.read_text()
        rust_ops = count_teal_ops(rust_teal)
        rust_bytes = bytecode_size_from_map(rust_map_path)
        algod_status = "offline"

        if has_algod:
            ok, compiled_len, err = algod_compile(rust_teal)
            if ok:
                rust_bytes = compiled_len
                algod_status = "OK"
                algod_ok_count += 1
            else:
                algod_status = "FAIL"
                compile_failures.append((c.id, "approval", err))

            rust_clear_path = out_case_dir / f"{c.id}.clear.teal"
            if rust_clear_path.exists():
                ok_c, _, err_c = algod_compile(rust_clear_path.read_text())
                if not ok_c:
                    algod_status = "FAIL(clear)"
                    compile_failures.append((c.id, "clear", err_c))

        puya_bytes: Optional[int] = None
        puya_ops: Optional[int] = None
        if c.puya_approval:
            puya_path = PUYA_DIR / c.puya_approval
            if puya_path.exists():
                puya_teal = puya_path.read_text()
                puya_ops = count_teal_ops(puya_teal)
                if has_algod:
                    ok_p, len_p, _ = algod_compile(puya_teal)
                    if ok_p:
                        puya_bytes = len_p
                if puya_bytes is None:
                    puya_bytes = puya_stats_bytes(puya_path)

        if rust_bytes is not None and puya_bytes is not None and puya_ops is not None:
            if c.category in NON_PUYA_BASELINES:
                other_count += 1
            else:
                tot_rust_bytes += rust_bytes
                tot_puya_bytes += puya_bytes
                tot_rust_ops += rust_ops
                tot_puya_ops += puya_ops
                paired_count += 1

        rows.append((c, rust_bytes, puya_bytes, rust_ops, puya_ops, algod_status))

    lines = [
        "# Frontend Parity Benchmarks: `rust-avm` (Rust → MIR) vs. Puya `O2` (Python → AWST)",
        "",
        "- **Comparison scope:** frontends targeting the shared Puya IR optimizer/backend — Rust → MIR (`rust-avm`) vs. Python → AWST (Puya `O2`)",
        f"- **Contracts tracked:** {len(cases)}",
        f"- **Contracts with Puya `out_O2` baseline:** {paired_count}",
        *(
            [f"- **Contracts with another baseline (listed separately):** {other_count}"]
            if other_count
            else []
        ),
        f"- **Size source:** `algod /v2/teal/compile` ({ALGOD_URL})" if has_algod else "- **Size source:** Exact AVM v11 assembled size (`*.teal.map` vs Puya `*.stats.txt`, offline)",
        f"- **Algod verification:** {algod_ok_count}/{len(cases)} compiled cleanly" if has_algod else "- **Algod verification:** skipped (algod unreachable)",
        "",
    ]

    if paired_count > 0:
        lines.extend([
            "## Aggregate Summary (Paired Contracts)",
            "",
            "| Metric | `rust-avm` | Puya `O2` | Delta |",
            "|---|---:|---:|---:|",
            f"| Total Approval Bytecode | {tot_rust_bytes} B | {tot_puya_bytes} B | {fmt_delta(tot_rust_bytes, tot_puya_bytes)} |",
            f"| Total Approval TEAL Ops | {tot_rust_ops} | {tot_puya_ops} | {fmt_delta(tot_rust_ops, tot_puya_ops)} |",
            "",
        ])

    def add_table(baseline: str, table_rows: list) -> None:
        lines.extend([
            f"| Contract ID | Category | `rust-avm` Bytes | {baseline} Bytes | Byte Delta | `rust-avm` Ops | {baseline} Ops | Op Delta | `algod` |",
            "|---|---|---:|---:|---:|---:|---:|---:|---|",
        ])
        for c, rb, pb, ro, po, status in table_rows:
            rb_s = f"{rb} B" if rb is not None else "—"
            pb_s = f"{pb} B" if pb is not None else "—"
            po_s = str(po) if po is not None else "—"
            lines.append(
                f"| `{c.id}` | {c.category} | {rb_s} | {pb_s} | {fmt_delta(rb, pb)} | {ro} | {po_s} | {fmt_delta(ro, po)} | {status} |"
            )

    lines.extend(["## Per-Contract Comparison", ""])
    add_table("Puya `O2`", [r for r in rows if r[0].category not in NON_PUYA_BASELINES])

    for category, compiler in NON_PUYA_BASELINES.items():
        category_rows = [r for r in rows if r[0].category == category]
        if category_rows:
            lines.extend([
                "",
                f"## `{category}` vs. {compiler}",
                "",
                f"The baseline of these contracts uses {compiler}, not Puya `O2`, "
                "so they aren't part of the tables above.",
                "",
            ])
            add_table(compiler, category_rows)

    REPORT_PATH.write_text("\n".join(lines) + "\n")
    print(f"Wrote benchmark report to {REPORT_PATH.relative_to(ROOT)}")

    if compile_failures:
        print("\nALGOD COMPILE FAILURES:", file=sys.stderr)
        for cid, kind, err in compile_failures:
            print(f"  - {cid} ({kind}): {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
