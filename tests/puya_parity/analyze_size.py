#!/usr/bin/env python3
"""Offline bytecode-size diagnostic report for the Puya parity suite.

This is the Phase 0 instrumentation tool from planning/bytecode_size/PLAN.md.
It reads the already-compiled artifacts under target/test-out/puya_parity and
the Puya O2 baselines referenced by tests/puya_parity/manifest.tsv, so it works
without algod or LocalNet.

For every paired contract it reports:
  - rust vs. Puya bytecode size / TEAL op counts and deltas,
  - top excess TEAL opcodes,
  - narrow-integer mask sequences (`& 65535`, `& 255`, `& 0xffffffff`),
  - `len == N; assert` guards (candidate redundant per-field validation),
  - assert-heavy blocks,
  - top-level blocks, helper subroutines and callsub counts.

Usage:
  python3 tests/puya_parity/analyze_size.py
  python3 tests/puya_parity/analyze_size.py --filter large_box
  python3 tests/puya_parity/analyze_size.py --top 25 --only-positive
  python3 tests/puya_parity/analyze_size.py --json /tmp/size.json
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional

ROOT = Path(__file__).resolve().parent.parent.parent
MANIFEST = ROOT / "tests/puya_parity/manifest.tsv"
OUT_DIR = ROOT / "target/test-out/puya_parity"
PUYA_DIR = ROOT / "tests/references/puya"


@dataclass
class Case:
    id: str
    category: str
    rust_path: str
    puya_approval: Optional[str]
    puya_clear: Optional[str]
    required_ops: str


@dataclass
class TealStats:
    ops: list[str] = field(default_factory=list)
    op_counts: Counter[str] = field(default_factory=Counter)
    masks: Counter[str] = field(default_factory=Counter)
    len_eq_asserts: int = 0
    assert_count: int = 0
    assert_heavy_blocks: int = 0
    blocks: int = 0
    subroutines: int = 0
    callsubs: int = 0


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


def bytecode_size_from_map(map_path: Path) -> Optional[int]:
    if not map_path.exists():
        return None
    try:
        data = json.loads(map_path.read_text())
    except Exception:
        return None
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


_CONST_RE = re.compile(r"^(?:intc(?:_\d+)?|int)\s+(?:\d+\s*)?//\s*(-?\d+)\b")
_PUSHINT_RE = re.compile(r"^pushint\s+(-?\d+)\b")


def analyze_teal(teal_text: str) -> TealStats:
    stats = TealStats()
    # Labels present in the file are used to identify callsub targets.
    label_re = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*):$")
    callsub_targets: set[str] = set()
    all_labels: set[str] = set()
    for line in teal_text.splitlines():
        s = line.strip()
        m = label_re.match(s)
        if m:
            all_labels.add(m.group(1))
        elif s.startswith("callsub "):
            parts = s.split(None, 1)
            if len(parts) == 2:
                callsub_targets.add(parts[1].strip())

    block_asserts = 0
    block_has_label = False
    last_const: Optional[str] = None
    recent_ops: list[str] = []
    pending_len_assert = 0

    def finish_block() -> None:
        nonlocal block_asserts, block_has_label
        if block_has_label:
            if block_asserts >= 5:
                stats.assert_heavy_blocks += 1
            block_asserts = 0
            block_has_label = False

    for raw in teal_text.splitlines():
        s = raw.strip()
        if not s or s.startswith("#") or s.startswith("//"):
            continue
        if s.endswith(":"):
            finish_block()
            if not s.startswith("#"):
                stats.blocks += 1
                block_has_label = True
            continue
        if s.startswith("pragma "):
            continue
        # executable TEAL line
        token = s.split(None, 1)[0]
        stats.ops.append(token)
        stats.op_counts[token] += 1
        if token == "assert":
            stats.assert_count += 1
            block_asserts += 1
        if token == "callsub":
            stats.callsubs += 1

        # Detect `len == N; assert` style guards (constants may sit between ops).
        if token == "assert":
            if pending_len_assert > 0:
                stats.len_eq_asserts += 1
                pending_len_assert = 0
        elif token == "==":
            if "len" in recent_ops[-3:]:
                pending_len_assert = 3
        elif token in {
            "b",
            "bz",
            "bnz",
            "callsub",
            "retsub",
            "return",
            "err",
            "switch",
            "match",
        }:
            pending_len_assert = 0
        elif pending_len_assert > 0 and token not in {
            "pushint",
            "int",
            "intc_0",
            "intc_1",
            "intc_2",
            "intc_3",
            "pushbytes",
            "bytec_0",
            "bytec_1",
            "bytec_2",
            "bytec_3",
            "intc",
            "bytec",
        } and not token.startswith(("intc_", "bytec_", "pushint", "pushbytes")):
            pending_len_assert -= 1

        # Track mask sequences: const 65535/255/4294967295 immediately before `&`.
        if token == "&":
            if last_const in ("255", "65535", "4294967295", "0xffffffff"):
                key = "255" if last_const == "255" else (
                    "65535" if last_const == "65535" else "0xffffffff"
                )
                stats.masks[key] += 1
            last_const = None
        else:
            cm = _CONST_RE.match(s)
            pm = _PUSHINT_RE.match(s)
            if pm:
                last_const = pm.group(1)
            elif cm:
                last_const = cm.group(1)
            elif token not in {"dup", "swap", "cover", "uncover", "dig", "bury"}:
                last_const = None

        recent_ops.append(token)
        if len(recent_ops) > 8:
            recent_ops.pop(0)

    finish_block()

    # Subroutines are callsub targets that are top-level labels not used as CFG blocks.
    # Rust's Puya backend names blocks `main_block@N` / `*_block@N`; helper functions
    # have plain names. Count plain labels other than `main` that are callsub targets
    # plus any plain labels that contain retsub.
    plain_labels = [
        lbl for lbl in all_labels if not lbl.startswith("main") and "_block@" not in lbl
    ]
    stats.subroutines = len(plain_labels)
    return stats


def count_teal_ops(teal_text: str) -> int:
    return len(analyze_teal(teal_text).ops)


def find_rust_artifacts(case: Case) -> tuple[Optional[Path], Optional[Path]]:
    case_dir = OUT_DIR / case.id
    approval = case_dir / f"{case.id}.approval.teal"
    if approval.exists():
        return approval, case_dir / f"{case.id}.approval.teal.map"
    lsig = case_dir / f"{case.id}.lsig.teal"
    if lsig.exists():
        return lsig, case_dir / f"{case.id}.lsig.teal.map"
    return None, None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--filter", default=None, help="Substring match on contract id or category")
    parser.add_argument("--top", type=int, default=20, help="Number of top positive deltas to show")
    parser.add_argument("--only-positive", action="store_true", help="Only include contracts larger than Puya")
    parser.add_argument("--json", type=Path, default=None, help="Write full JSON metrics to this path")
    parser.add_argument("--opcodes", type=int, default=15, help="Number of excess opcodes to print")
    args = parser.parse_args()

    cases = parse_manifest()
    if args.filter:
        cases = [c for c in cases if args.filter in c.id or args.filter in c.category]

    rows = []
    total_rust_bytes = total_puya_bytes = 0
    total_rust_ops = total_puya_ops = 0
    paired = 0
    positive_excess = 0
    positive_count = 0
    excess_ops_positive: Counter[str] = Counter()
    category_excess: Counter[str] = Counter()
    category_counts: Counter[str] = Counter()
    global_masks: Counter[str] = Counter()

    for case in cases:
        rust_teal_path, rust_map_path = find_rust_artifacts(case)
        if rust_teal_path is None:
            continue
        rust_teal = rust_teal_path.read_text()
        rust_stats = analyze_teal(rust_teal)
        rust_bytes = bytecode_size_from_map(rust_map_path) if rust_map_path else None

        puya_bytes: Optional[int] = None
        puya_ops: Optional[int] = None
        puya_stats: Optional[TealStats] = None
        if case.puya_approval:
            puya_path = PUYA_DIR / case.puya_approval
            if puya_path.exists():
                puya_stats = analyze_teal(puya_path.read_text())
                puya_ops = len(puya_stats.ops)
                puya_bytes = puya_stats_bytes(puya_path)

        row = {
            "id": case.id,
            "category": case.category,
            "rust_bytes": rust_bytes,
            "puya_bytes": puya_bytes,
            "rust_ops": len(rust_stats.ops),
            "puya_ops": puya_ops,
            "rust_masks": dict(rust_stats.masks),
            "puya_masks": dict(puya_stats.masks) if puya_stats else {},
            "rust_len_eq_asserts": rust_stats.len_eq_asserts,
            "puya_len_eq_asserts": puya_stats.len_eq_asserts if puya_stats else None,
            "rust_asserts": rust_stats.assert_count,
            "puya_asserts": puya_stats.assert_count if puya_stats else None,
            "rust_assert_heavy_blocks": rust_stats.assert_heavy_blocks,
            "puya_assert_heavy_blocks": puya_stats.assert_heavy_blocks if puya_stats else None,
            "rust_blocks": rust_stats.blocks,
            "puya_blocks": puya_stats.blocks if puya_stats else None,
            "rust_subroutines": rust_stats.subroutines,
            "puya_subroutines": puya_stats.subroutines if puya_stats else None,
            "rust_callsubs": rust_stats.callsubs,
            "puya_callsubs": puya_stats.callsubs if puya_stats else None,
            "excess_opcodes": {},
        }

        if rust_bytes is not None:
            total_rust_bytes += rust_bytes
        if rust_ops := row["rust_ops"]:
            total_rust_ops += rust_ops
        if puya_bytes is not None and puya_ops is not None:
            paired += 1
            total_puya_bytes += puya_bytes
            total_puya_ops += puya_ops
            for k, v in rust_stats.masks.items():
                global_masks[k] += v
            if rust_bytes is not None and rust_bytes > puya_bytes:
                positive_count += 1
                positive_excess += rust_bytes - puya_bytes
                category_excess[case.category] += rust_bytes - puya_bytes
                category_counts[case.category] += 1
                diff = rust_stats.op_counts - puya_stats.op_counts
                excess_ops_positive.update(diff)
                row["excess_opcodes"] = diff.most_common(args.opcodes)

        if args.only_positive:
            if not (rust_bytes is not None and puya_bytes is not None and rust_bytes > puya_bytes):
                continue
        rows.append(row)

    def fmt_delta(a: Optional[int], b: Optional[int]) -> str:
        if a is None or b is None:
            return "—"
        d = a - b
        pct = (d / b * 100.0) if b else 0.0
        return f"{d:+d} ({pct:+.1f}%)"

    print(
        f"Paired contracts: {paired}/{len(cases)} | "
        f"bytes {total_rust_bytes} vs {total_puya_bytes} ({fmt_delta(total_rust_bytes, total_puya_bytes)}) | "
        f"ops {total_rust_ops} vs {total_puya_ops} ({fmt_delta(total_rust_ops, total_puya_ops)})"
    )
    print(
        f"Contracts larger than Puya: {positive_count} (excess {positive_excess} B) | "
        f"masks in Rust TEAL: "
        + ", ".join(f"&{k}={v}" for k, v in sorted(global_masks.items()))
    )

    if positive_count:
        print("\nExcess by category (rust > puya):")
        print(f"{'category':<22} {'contracts':>9} {'excess B':>10}")
        for cat, excess in category_excess.most_common():
            print(f"{cat:<22} {category_counts[cat]:>9} {excess:>10}")

        print("\nTop excess opcodes across larger contracts (rust - puya):")
        for op, diff in excess_ops_positive.most_common(args.opcodes):
            print(f"  {op:<18} {diff:+d}")

    rows_sorted = sorted(
        rows,
        key=lambda r: (
            r["puya_bytes"] is None,
            -((r["rust_bytes"] or 0) - (r["puya_bytes"] or 0)),
        ),
    )
    print(f"\nTop {min(args.top, len(rows_sorted))} contracts by byte delta:")
    header = (
        f"{'contract':<42} {'cat':<12} {'rustB':>6} {'puyaB':>6} {'delta':>11} "
        f"{'rOps':>5} {'pOps':>5} {'mask':>5} {'len==':>5} {'subs':>5} {'calls':>5}"
    )
    print(header)
    print("-" * len(header))
    for r in rows_sorted[: args.top]:
        mask_total = sum(r["rust_masks"].values())
        rust_b = str(r["rust_bytes"]) if r["rust_bytes"] is not None else "—"
        puya_b = str(r["puya_bytes"]) if r["puya_bytes"] is not None else "—"
        puya_ops = str(r["puya_ops"]) if r["puya_ops"] is not None else "—"
        print(
            f"{r['id']:<42} {r['category']:<12} {rust_b:>6} {puya_b:>6} "
            f"{fmt_delta(r['rust_bytes'], r['puya_bytes']):>11} "
            f"{r['rust_ops']:>5} {puya_ops:>5} {mask_total:>5} "
            f"{r['rust_len_eq_asserts']:>5} {r['rust_subroutines']:>5} {r['rust_callsubs']:>5}"
        )

    if args.json:
        args.json.write_text(json.dumps(rows, indent=2) + "\n")
        print(f"\nWrote JSON metrics to {args.json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
