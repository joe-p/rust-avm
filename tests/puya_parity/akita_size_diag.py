#!/usr/bin/env python3
"""Offline Phase 0 size diagnostics for the Akita size parity plan.

Reads already-compiled Rust artifacts from `target/test-out/puya_parity` and
reference TEAL from `tests/references/akita-sc/...` (paths from
`tests/puya_parity/manifest.tsv`). No network, algod, or builds are required.

Reports per contract (Rust vs reference where applicable):
  1. stack/frame op counts (`dig`, `bury`, `frame_dig`, `frame_bury`,
     `uncover`, `cover`, `swap`) and fixed `dupn` prologue slot count;
  2. macro/router attributed bytes decoded from `*.teal.map` lines whose
     source text is a `#[puya_sdk::contract...]` macro line or `__puya_*`
     generated line;
  3. multi-return subroutine callers discarding results via `popn`/`cover`;
  4. duplicate validator subroutines (canonical alpha-equivalent bodies,
     e.g. repeated `dyn_body_validate_elem_*`);
  5. inline error/literal bytes (`pushbytes ERR:` etc.) vs `bytecblock`
     entry counts (literal bytes match the PLAN baseline definition: hex and
     quoted-string payloads; base64/base32-encoded program chunks excluded);
  6. `select` / branch (`bz`, `b`, `bnz`) counts.

Usage:
  python3 tests/puya_parity/akita_size_diag.py
  python3 tests/puya_parity/akita_size_diag.py --targets
  python3 tests/puya_parity/akita_size_diag.py --filter akita_social
  python3 tests/puya_parity/akita_size_diag.py --targets --json /tmp/diag.json
"""

from __future__ import annotations

import argparse
import base64
import difflib
import json
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Optional

ROOT = Path(__file__).resolve().parent.parent.parent
MANIFEST = ROOT / "tests/puya_parity/manifest.tsv"
OUT_DIR = ROOT / "target/test-out/puya_parity"
REF_BASE = ROOT / "tests/references/puya"
PARITY_WORKSPACE = ROOT / "target/puya-parity-workspace"

# 34 Akita contracts with byte delta >= +100 B from
# planning/todo/akita_size_parity/PLAN.md section 3.
TARGET_CONTRACTS = [
    "akita_social",
    "akita_arc58_dao",
    "akita_arc58_guild",
    "akita_subscriptions",
    "akita_subscription_guild_consensus",
    "akita_fixed_signer_guild_consensus",
    "akita_arc58_nfd_plugin",
    "akita_inference_plugin",
    "akita_staking_pool",
    "akita_locked_token_guild_consensus",
    "akita_staking",
    "akita_revenue_manager_plugin",
    "akita_marketplace",
    "akita_marketplace_plugin",
    "akita_auction_plugin",
    "akita_abstracted_account",
    "akita_poll_plugin_contract",
    "akita_raffle_factory",
    "akita_meta_plugin",
    "akita_rewards_plugin",
    "akita_arc58_dao_plugin",
    "akita_hyper_swap_plugin",
    "akita_arc58_guild_factory",
    "akita_sunset_contract",
    "akita_arc58_dao_types",
    "akita_update_akita_dao_plugin",
    "akita_guild_plugin",
    "akita_raffle_plugin",
    "akita_merkle_asset_gate",
    "akita_sunset_plugin",
    "akita_staking_plugin",
    "akita_merkle_address_gate",
    "akita_inference_network",
    "akita_staking_pool_plugin",
]
TARGET_SET = set(TARGET_CONTRACTS)

STACK_OPS = (
    "dig",
    "bury",
    "frame_dig",
    "frame_bury",
    "uncover",
    "cover",
    "swap",
)
BRANCH_OPS = ("bz", "b", "bnz")
SELECT_OPS = ("select",)

# Immediate layout per opcode: u=uint8/int8/enum (1 byte), v=varuint,
# b=bytes (varuint length + bytes), V=varuint array, B=bytes array,
# l=label (2-byte int16 for AVM v<13, signed varint for v13+),
# L=label array (1-byte count + 2-byte offset per label).
OP_IMMEDIATES = {
    "ecdsa_verify": "u",
    "ecdsa_pk_decompress": "u",
    "ecdsa_pk_recover": "u",
    "intcblock": "V",
    "intc": "u",
    "bytecblock": "B",
    "bytec": "u",
    "arg": "u",
    "txn": "u",
    "global": "u",
    "gtxn": "uu",
    "load": "u",
    "store": "u",
    "txna": "uu",
    "gtxna": "uuu",
    "gtxns": "u",
    "gtxnsa": "uu",
    "gload": "uu",
    "gloads": "u",
    "gaid": "u",
    "bnz": "l",
    "bz": "l",
    "b": "l",
    "bury": "u",
    "popn": "u",
    "dupn": "u",
    "dig": "u",
    "cover": "u",
    "uncover": "u",
    "substring": "uu",
    "extract": "uu",
    "replace2": "u",
    "base64_decode": "u",
    "json_ref": "u",
    "asset_holding_get": "u",
    "asset_params_get": "u",
    "app_params_get": "u",
    "acct_params_get": "u",
    "voter_params_get": "u",
    "app_params_set": "u",
    "pushbytes": "b",
    "pushint": "v",
    "pushbytess": "B",
    "pushints": "V",
    "callsub": "l",
    "proto": "uu",
    "frame_dig": "u",
    "frame_bury": "u",
    "switch": "L",
    "match": "L",
    "itxn_field": "u",
    "itxn": "u",
    "itxna": "uu",
    "gitxn": "uu",
    "gitxna": "uuu",
    "txnas": "u",
    "gtxnas": "uu",
    "gtxnsas": "u",
    "itxnas": "u",
    "gitxnas": "uu",
    "vrf_verify": "u",
    "block": "u",
    "ec_add": "u",
    "ec_scalar_mul": "u",
    "ec_pairing_check": "u",
    "ec_multi_scalar_mul": "u",
    "ec_subgroup_check": "u",
    "ec_map_to": "u",
    "mimc": "u",
    "poseidon2": "u",
}
SUBCODE_OPS = {
    "app_box_create",
    "app_box_extract",
    "app_box_replace",
    "app_box_del",
    "app_box_len",
    "app_box_get",
    "app_box_put",
    "app_box_splice",
    "app_box_resize",
}
VARINT_BRANCH_OPS = {"b", "bz", "bnz", "callsub"}

B64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
B64_VALUES = {ch: idx for idx, ch in enumerate(B64_ALPHABET)}

PRAGMA_VERSION_RE = re.compile(r"^#pragma\s+version\s+(\d+)\b")


@dataclass
class Case:
    id: str
    category: str
    rust_path: str
    puya_approval: Optional[str]
    puya_clear: Optional[str]
    required_ops: str


@dataclass
class TealOp:
    index: int
    name: str
    args: list[str]
    line_no: int
    raw: str


@dataclass
class ParsedTeal:
    version: int
    ops: list[TealOp]
    labels: dict[str, int]
    op_sizes: list[int]
    pcs: list[int]
    bytecode_size: int


@dataclass
class Subroutine:
    name: str
    start: int
    end: int
    params: int
    returns: int
    size_bytes: int
    canonical: tuple
    calls: int = 0
    discard_calls: int = 0
    popn_slots: int = 0
    cover_ops: int = 0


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


def varuint_len(value: int) -> int:
    if value < 0:
        value &= (1 << 64) - 1
    n = 1
    while value >= 128:
        value >>= 7
        n += 1
    return n


def encode_varuint(value: int) -> bytes:
    if value < 0:
        value &= (1 << 64) - 1
    out = bytearray()
    while True:
        bits = value & 0x7F
        value >>= 7
        if value:
            out.append(0x80 | bits)
        else:
            out.append(bits)
            return bytes(out)


def encode_signed_varint(value: int) -> bytes:
    zigzag = (value << 1) ^ (value >> 63)
    return encode_varuint(zigzag)


def strip_comment(raw: str) -> str:
    in_quotes = False
    escaped = False
    for i, ch in enumerate(raw):
        if in_quotes:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_quotes = False
        else:
            if ch == '"':
                in_quotes = True
            elif (
                ch == "/"
                and i + 1 < len(raw)
                and raw[i + 1] == "/"
                and (i == 0 or raw[i - 1].isspace())
            ):
                return raw[:i]
    return raw


def tokenize_teal_args(text: str) -> list[str]:
    tokens: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        while i < n and text[i].isspace():
            i += 1
        if i >= n:
            break
        start = i
        if text[i] == '"':
            i += 1
            escaped = False
            while i < n:
                ch = text[i]
                if escaped:
                    escaped = False
                elif ch == "\\":
                    escaped = True
                elif ch == '"':
                    i += 1
                    break
                i += 1
            tokens.append(text[start:i])
            continue
        if text.startswith("base64(", i) or text.startswith("base32(", i):
            end = text.find(")", i)
            if end != -1:
                tokens.append(text[start : end + 1])
                i = end + 1
                continue
        while i < n and not text[i].isspace():
            i += 1
        tokens.append(text[start:i])
    return tokens


def decode_string_token(tok: str) -> bytes:
    inner = tok[1:-1] if len(tok) >= 2 and tok[0] == '"' and tok[-1] == '"' else tok
    out = bytearray()
    i = 0
    while i < len(inner):
        ch = inner[i]
        if ch == "\\" and i + 1 < len(inner):
            nxt = inner[i + 1]
            if nxt == "x" and i + 3 < len(inner):
                try:
                    out.append(int(inner[i + 2 : i + 4], 16))
                    i += 4
                    continue
                except ValueError:
                    pass
            mapping = {"n": b"\n", "r": b"\r", "t": b"\t", "\\": b"\\", '"': b'"'}
            if nxt in mapping:
                out.extend(mapping[nxt])
                i += 2
                continue
            out.extend(nxt.encode("utf-8"))
            i += 2
            continue
        out.extend(ch.encode("utf-8"))
        i += 1
    return bytes(out)


def literal_bytes(tok: str) -> bytes:
    if tok in ('""', "0x") or tok.startswith(("TMPL_", "PRFX_")):
        return b""
    if tok.startswith('"') and tok.endswith('"'):
        return decode_string_token(tok)
    if tok.startswith("0x"):
        hex_part = tok[2:]
        if len(hex_part) % 2:
            hex_part = "0" + hex_part
        return bytes.fromhex(hex_part)
    if tok.startswith("base64(") and tok.endswith(")"):
        payload = tok[len("base64(") : -1]
        payload += "=" * ((4 - len(payload) % 4) % 4)
        return base64.b64decode(payload)
    if tok.startswith("base32(") and tok.endswith(")"):
        payload = tok[len("base32(") : -1].upper()
        payload += "=" * ((8 - len(payload) % 8) % 8)
        return base64.b32decode(payload)
    return tok.encode("utf-8")


def parse_int_token(tok: str) -> int:
    if tok.startswith(("TMPL_", "PRFX_")):
        return 0
    try:
        return int(tok, 0)
    except ValueError:
        return int(tok)


def op_size(
    name: str,
    args: list[str],
    version: int,
    *,
    placeholder_labels: bool,
) -> int:
    size = 1 + (1 if name in SUBCODE_OPS else 0)
    kinds = OP_IMMEDIATES.get(name)
    if not kinds:
        return size
    for kind, arg in zip(kinds, args):
        if kind == "u":
            size += 1
        elif kind == "v":
            size += varuint_len(parse_int_token(arg))
        elif kind == "b":
            lit_len = len(literal_bytes(arg))
            size += varuint_len(lit_len) + lit_len
        elif kind == "V":
            values = [parse_int_token(a) for a in args]
            size += varuint_len(len(values)) + sum(varuint_len(v) for v in values)
            break
        elif kind == "B":
            lengths = [len(literal_bytes(a)) for a in args]
            size += varuint_len(len(lengths)) + sum(varuint_len(n) + n for n in lengths)
            break
        elif kind == "l":
            if version >= 13 and placeholder_labels:
                size += 3
            else:
                size += 2
        elif kind == "L":
            size += 1 + 2 * len(args)
            break
    return size


def parse_teal(text: str) -> ParsedTeal:
    version = 11
    for line in text.splitlines():
        stripped = line.strip()
        m = PRAGMA_VERSION_RE.match(stripped)
        if m:
            version = int(m.group(1))
            break

    ops: list[TealOp] = []
    labels: dict[str, int] = {}
    for line_no, raw in enumerate(text.splitlines(), start=1):
        stripped = raw.strip()
        if not stripped or stripped.startswith("//") or stripped.startswith("#"):
            continue
        if stripped.endswith(":") and not any(ch.isspace() for ch in stripped):
            labels[stripped[:-1]] = len(ops)
            continue
        clean = strip_comment(raw).strip()
        if not clean:
            continue
        parts = tokenize_teal_args(clean)
        if not parts:
            continue
        ops.append(TealOp(len(ops), parts[0], parts[1:], line_no, raw))

    sizes = [
        op_size(
            op.name,
            op.args,
            version,
            placeholder_labels=version >= 13 and op.name in VARINT_BRANCH_OPS,
        )
        for op in ops
    ]
    version_bytes = varuint_len(version)
    pcs = [version_bytes]
    for size in sizes:
        pcs.append(pcs[-1] + size)

    if version >= 13:
        branch_indexes = [
            i
            for i, op in enumerate(ops)
            if op.name in VARINT_BRANCH_OPS and op.args and op.args[0] in labels
        ]
        changed = True
        iterations = 0
        while changed:
            iterations += 1
            if iterations > 100:
                break
            changed = False
            pcs = [version_bytes]
            for size in sizes:
                pcs.append(pcs[-1] + size)
            for i in branch_indexes:
                op = ops[i]
                dest_index = labels[op.args[0]]
                op_start = pcs[i]
                op_end = pcs[i + 1]
                dest_pc = pcs[dest_index]
                jump = (dest_pc - op_start) if dest_pc < op_start else (dest_pc - op_end)
                needed = len(encode_signed_varint(jump))
                new_size = 1 + (1 if op.name in SUBCODE_OPS else 0) + needed
                if new_size != sizes[i]:
                    sizes[i] = new_size
                    changed = True
        pcs = [version_bytes]
        for size in sizes:
            pcs.append(pcs[-1] + size)

    return ParsedTeal(
        version=version,
        ops=ops,
        labels=labels,
        op_sizes=sizes,
        pcs=pcs,
        bytecode_size=pcs[-1],
    )


def prologue_slots(parsed: ParsedTeal) -> int:
    if not parsed.ops:
        return 0
    i = parsed.labels.get("main", 0)
    ops = parsed.ops
    while i < len(ops) and ops[i].name in ("intcblock", "bytecblock"):
        i += 1

    bytecblock_values: list[bytes] = []
    for op in ops:
        if op.name == "bytecblock":
            try:
                bytecblock_values = [literal_bytes(a) for a in op.args]
            except Exception:
                bytecblock_values = []
            break

    def is_empty_bytec(op: TealOp) -> bool:
        if op.name.startswith("bytec_"):
            try:
                idx = int(op.name.split("_", 1)[1])
            except ValueError:
                return False
            return 0 <= idx < len(bytecblock_values) and bytecblock_values[idx] == b""
        if op.name == "bytec" and op.args:
            try:
                idx = parse_int_token(op.args[0])
            except Exception:
                return False
            return 0 <= idx < len(bytecblock_values) and bytecblock_values[idx] == b""
        return False

    slots = 0
    if i < len(ops) and ops[i].name == "intc_0":
        i += 1
    if i < len(ops) and ops[i].name == "dupn" and ops[i].args:
        slots += parse_int_token(ops[i].args[0])
        i += 1
    if i < len(ops):
        op = ops[i]
        if op.name == "pushbytes" and op.args and literal_bytes(op.args[0]) == b"":
            i += 1
        elif is_empty_bytec(op):
            i += 1
    if i < len(ops) and ops[i].name == "dupn" and ops[i].args:
        slots += parse_int_token(ops[i].args[0])
        i += 1
    return slots


def analyze_subroutines(parsed: ParsedTeal) -> list[Subroutine]:
    starts: list[tuple[str, int, int, int]] = []
    for label, idx in parsed.labels.items():
        if 0 <= idx < len(parsed.ops) and parsed.ops[idx].name == "proto":
            args = parsed.ops[idx].args
            if len(args) >= 2:
                try:
                    params = parse_int_token(args[0])
                    returns = parse_int_token(args[1])
                except ValueError:
                    continue
                starts.append((label, idx, params, returns))
    starts.sort(key=lambda item: (item[1], item[0]))

    subs: list[Subroutine] = []
    for pos, (name, start, params, returns) in enumerate(starts):
        end = starts[pos + 1][1] if pos + 1 < len(starts) else len(parsed.ops)
        internal_labels = {
            label: f"L{idx - start}"
            for label, idx in parsed.labels.items()
            if start <= idx < end
        }
        canonical_ops = []
        for op in parsed.ops[start:end]:
            canon_args = []
            for arg in op.args:
                if arg in internal_labels:
                    canon_args.append(internal_labels[arg])
                elif arg in parsed.labels:
                    canon_args.append(f"EXTERNAL:{arg}")
                else:
                    canon_args.append(arg)
            canonical_ops.append((op.name, tuple(canon_args)))
        subs.append(
            Subroutine(
                name=name,
                start=start,
                end=end,
                params=params,
                returns=returns,
                size_bytes=sum(parsed.op_sizes[start:end]),
                canonical=tuple(canonical_ops),
            )
        )
    return subs


def analyze_multi_return(parsed: ParsedTeal, subs: list[Subroutine]) -> dict:
    sub_by_name = {sub.name: sub for sub in subs}
    stop_ops = {
        "b",
        "bz",
        "bnz",
        "match",
        "switch",
        "callsub",
        "retsub",
        "return",
        "err",
    }
    for op_idx, op in enumerate(parsed.ops):
        if op.name != "callsub" or not op.args:
            continue
        sub = sub_by_name.get(op.args[0])
        if sub is None or sub.returns <= 1:
            continue
        sub.calls += 1
        popn_slots = 0
        popn_count = 0
        cover_count = 0
        scanned = 0
        j = op_idx + 1
        while j < len(parsed.ops) and scanned < 12:
            nxt = parsed.ops[j]
            if nxt.name in stop_ops:
                break
            if nxt.name == "popn" and nxt.args:
                try:
                    popn_slots += parse_int_token(nxt.args[0])
                    popn_count += 1
                except ValueError:
                    pass
            elif nxt.name == "cover":
                cover_count += 1
            j += 1
            scanned += 1
        if popn_count or cover_count:
            sub.discard_calls += 1
        sub.popn_slots += popn_slots
        sub.cover_ops += cover_count

    multi = [s for s in subs if s.returns > 1]
    called_multi = [s for s in multi if s.calls > 0]
    return {
        "subroutines": len(multi),
        "called_subroutines": len(called_multi),
        "calls": sum(s.calls for s in multi),
        "discard_calls": sum(s.discard_calls for s in multi),
        "popn_slots": sum(s.popn_slots for s in multi),
        "cover_ops": sum(s.cover_ops for s in multi),
        "details": [
            {
                "name": s.name,
                "returns": s.returns,
                "calls": s.calls,
                "discard_calls": s.discard_calls,
                "popn_slots": s.popn_slots,
                "cover_ops": s.cover_ops,
                "size_bytes": s.size_bytes,
            }
            for s in sorted(
                called_multi,
                key=lambda s: (
                    -s.popn_slots,
                    -s.discard_calls,
                    -s.calls,
                    -s.returns,
                    s.name,
                ),
            )
        ],
    }


def is_validator_name(name: str) -> bool:
    lowered = name.lower()
    return "validate" in lowered or "validator" in lowered


def validator_base_name(name: str) -> str:
    return re.sub(r"_\d+$", "", name)


def analyze_duplicates(subs: list[Subroutine], parsed: ParsedTeal) -> dict:
    groups: dict[tuple, list[Subroutine]] = defaultdict(list)
    for sub in subs:
        groups[sub.canonical].append(sub)
    duplicate_groups = [
        sorted(members, key=lambda s: s.name)
        for members in groups.values()
        if len(members) > 1
    ]
    duplicate_groups.sort(key=lambda members: (-len(members), members[0].name))

    def group_record(members: list[Subroutine]) -> dict:
        names = [m.name for m in members]
        extra_bytes = sum(m.size_bytes for m in members[1:])
        validator = all(is_validator_name(m.name) for m in members)
        return {
            "names": names,
            "count": len(members),
            "extra_subroutines": len(members) - 1,
            "size_bytes_each": members[0].size_bytes,
            "extra_bytes": extra_bytes,
            "validator": validator,
        }

    records = [group_record(members) for members in duplicate_groups]
    validator_records = [r for r in records if r["validator"]]
    all_validators = [s for s in subs if is_validator_name(s.name)]

    # Near-duplicate validators: alpha-equivalent bodies are already covered above,
    # but monomorphized `dyn_body_validate_elem_*` copies commonly differ in a few
    # immediate constants / error branches while sharing the same validator family
    # and opcode shape. Cluster such validator subroutines deterministically.
    validator_subs = sorted(all_validators, key=lambda s: s.name)
    op_names: dict[str, list[str]] = {}
    for sub in validator_subs:
        op_names[sub.name] = [op.name for op in parsed.ops[sub.start : sub.end]]

    parent: dict[str, str] = {sub.name: sub.name for sub in validator_subs}

    def find(name: str) -> str:
        while parent[name] != name:
            parent[name] = parent[parent[name]]
            name = parent[name]
        return name

    def union(a: str, b: str) -> None:
        ra, rb = find(a), find(b)
        if ra == rb:
            return
        if ra < rb:
            parent[rb] = ra
        else:
            parent[ra] = rb

    for i, left in enumerate(validator_subs):
        for right in validator_subs[i + 1 :]:
            same_family = validator_base_name(left.name) == validator_base_name(right.name)
            ratio = difflib.SequenceMatcher(
                None,
                op_names[left.name],
                op_names[right.name],
                autojunk=False,
            ).ratio()
            if (same_family and ratio >= 0.85) or ratio >= 0.98:
                union(left.name, right.name)

    clusters: dict[str, list[Subroutine]] = defaultdict(list)
    for sub in validator_subs:
        clusters[find(sub.name)].append(sub)
    near_groups = [
        sorted(members, key=lambda s: s.name)
        for members in clusters.values()
        if len(members) > 1
    ]
    near_groups.sort(key=lambda members: (-len(members), members[0].name))

    near_records = []
    for members in near_groups:
        names = [m.name for m in members]
        near_records.append(
            {
                "names": names,
                "count": len(members),
                "extra_subroutines": len(members) - 1,
                "size_bytes_each": [m.size_bytes for m in members],
                "extra_bytes": sum(m.size_bytes for m in members[1:]),
                "op_counts": [len(parsed.ops[m.start : m.end]) for m in members],
            }
        )

    return {
        "validator_subroutines": len(all_validators),
        "dyn_body_validate_subroutines": sum(
            1 for s in subs if s.name.startswith("dyn_body_validate_elem")
        ),
        "duplicate_groups": len(records),
        "extra_subroutines": sum(r["extra_subroutines"] for r in records),
        "extra_bytes": sum(r["extra_bytes"] for r in records),
        "duplicate_validator_groups": len(validator_records),
        "duplicate_validator_extra": sum(r["extra_subroutines"] for r in validator_records),
        "duplicate_validator_extra_bytes": sum(r["extra_bytes"] for r in validator_records),
        "near_duplicate_validator_groups": len(near_records),
        "near_duplicate_validator_subroutines": sum(r["count"] for r in near_records),
        "near_duplicate_validator_extra": sum(r["extra_subroutines"] for r in near_records),
        "near_duplicate_validator_extra_bytes": sum(r["extra_bytes"] for r in near_records),
        "details": records,
        "near_duplicate_validator_details": near_records,
    }


def analyze_literals(parsed: ParsedTeal) -> dict:
    inline_pushbytes_count = 0
    inline_pushbytes_lit_bytes = 0
    inline_err_count = 0
    inline_err_bytes = 0
    bytecblock_entries = 0
    bytecblock_lit_bytes = 0
    bytecblock_err_entries = 0
    bytecblock_err_bytes = 0
    for op in parsed.ops:
        if op.name == "pushbytes" and op.args:
            tok = op.args[0]
            try:
                data = literal_bytes(tok)
            except Exception:
                data = b""
            inline_pushbytes_count += 1
            if not tok.startswith(("base64(", "base32(")):
                inline_pushbytes_lit_bytes += len(data)
            if data.startswith(b"ERR:"):
                inline_err_count += 1
                inline_err_bytes += len(data)
        elif op.name == "bytecblock":
            for arg in op.args:
                try:
                    data = literal_bytes(arg)
                except Exception:
                    data = b""
                bytecblock_entries += 1
                bytecblock_lit_bytes += len(data)
                if data.startswith(b"ERR:"):
                    bytecblock_err_entries += 1
                    bytecblock_err_bytes += len(data)
    return {
        "inline_pushbytes_count": inline_pushbytes_count,
        "inline_pushbytes_lit_bytes": inline_pushbytes_lit_bytes,
        "inline_err_count": inline_err_count,
        "inline_err_bytes": inline_err_bytes,
        "bytecblock_entries": bytecblock_entries,
        "bytecblock_lit_bytes": bytecblock_lit_bytes,
        "bytecblock_err_entries": bytecblock_err_entries,
        "bytecblock_err_bytes": bytecblock_err_bytes,
    }


def analyze_teal_metrics(parsed: ParsedTeal) -> dict:
    counts = Counter(op.name for op in parsed.ops)
    subs = analyze_subroutines(parsed)
    multi = analyze_multi_return(parsed, subs)
    duplicates = analyze_duplicates(subs, parsed)
    literals = analyze_literals(parsed)
    stack_counts = {name: counts.get(name, 0) for name in STACK_OPS}
    return {
        "bytecode_size": parsed.bytecode_size,
        "version": parsed.version,
        "prologue_slots": prologue_slots(parsed),
        "stack_ops": stack_counts,
        "stack_total": sum(stack_counts.values()),
        "dupn_count": counts.get("dupn", 0),
        "select": sum(counts.get(name, 0) for name in SELECT_OPS),
        "branch_bz": counts.get("bz", 0),
        "branch_b": counts.get("b", 0),
        "branch_bnz": counts.get("bnz", 0),
        "branch_total": sum(counts.get(name, 0) for name in BRANCH_OPS),
        "multi_return": multi,
        "duplicates": duplicates,
        "literals": literals,
    }


def decode_vlq_segment(segment: str) -> list[int]:
    out: list[int] = []
    result = 0
    shift = 0
    for ch in segment:
        digit = B64_VALUES.get(ch)
        if digit is None:
            raise ValueError(f"invalid base64 VLQ char: {ch!r}")
        continuation = (digit & 0x20) != 0
        result |= (digit & 0x1F) << shift
        shift += 5
        if not continuation:
            is_neg = (result & 1) != 0
            magnitude = result >> 1
            out.append(-magnitude if is_neg else magnitude)
            result = 0
            shift = 0
    if shift:
        raise ValueError("truncated VLQ segment")
    return out


def decode_mappings(mappings: str) -> dict[int, tuple[int, int, int]]:
    entries: dict[int, tuple[int, int, int]] = {}
    cur_src = 0
    cur_line = 0
    cur_col = 0
    for pc, seg in enumerate(mappings.split(";")):
        if not seg:
            continue
        vals = decode_vlq_segment(seg)
        if len(vals) < 4:
            continue
        cur_src += vals[1]
        cur_line += vals[2]
        cur_col += vals[3]
        entries[pc] = (cur_src, cur_line + 1, cur_col)
    return entries


def resolve_source_path(source: str) -> Optional[Path]:
    path = Path(source)
    if path.is_absolute():
        return path if path.exists() else None
    candidates = [
        PARITY_WORKSPACE / source,
        ROOT / "tests/puya_parity" / source,
    ]
    if source.startswith("crates/"):
        candidates.append(ROOT / "tests/puya_parity" / source[len("crates/") :])
    for candidate in candidates:
        if candidate.exists():
            return candidate
    return None


def is_macro_attributed_line(line_text: str) -> bool:
    stripped = line_text.strip()
    return (
        stripped.startswith("#[puya_sdk::contract")
        or stripped.startswith("#[puya_macros::contract")
        or stripped.startswith("#[contract")
        or "__puya_" in stripped
    )


def analyze_attr_bytes(map_path: Path, parsed: ParsedTeal) -> dict:
    result = {
        "attr_bytes": 0,
        "attributed_bytes": 0,
        "unmatched_map_pcs": 0,
        "attr_lines": [],
    }
    if not map_path.exists():
        return result
    try:
        data = json.loads(map_path.read_text())
    except Exception:
        return result
    mappings = data.get("mappings", "")
    if not mappings:
        return result
    sources = data.get("sources", [])
    entries = decode_mappings(mappings)
    pc_sizes = {
        parsed.pcs[i]: parsed.op_sizes[i]
        for i in range(len(parsed.ops))
    }
    line_cache: dict[str, list[str]] = {}
    attr_lines: Counter[tuple[str, int]] = Counter()
    total = 0
    attr = 0
    unmatched = 0
    for pc, (src_idx, line, _col) in entries.items():
        size = pc_sizes.get(pc)
        if size is None:
            unmatched += 1
            continue
        total += size
        if not (0 <= src_idx < len(sources)):
            continue
        source = sources[src_idx]
        if source not in line_cache:
            resolved = resolve_source_path(source)
            if resolved is not None:
                try:
                    line_cache[source] = resolved.read_text(errors="replace").splitlines()
                except Exception:
                    line_cache[source] = []
            else:
                line_cache[source] = []
        lines = line_cache[source]
        text = lines[line - 1] if 0 < line <= len(lines) else ""
        if is_macro_attributed_line(text):
            attr += size
            attr_lines[(source, line)] += size
    result["attr_bytes"] = attr
    result["attributed_bytes"] = total
    result["unmatched_map_pcs"] = unmatched
    result["attr_lines"] = [
        {"source": source, "line": line, "bytes": byte_count}
        for (source, line), byte_count in sorted(
            attr_lines.items(), key=lambda item: (-item[1], item[0][0], item[0][1])
        )
    ]
    return result


def find_rust_artifacts(case: Case) -> tuple[Optional[Path], Optional[Path]]:
    case_dir = OUT_DIR / case.id
    approval = case_dir / f"{case.id}.approval.teal"
    if approval.exists():
        return approval, case_dir / f"{case.id}.approval.teal.map"
    lsig = case_dir / f"{case.id}.lsig.teal"
    if lsig.exists():
        return lsig, case_dir / f"{case.id}.lsig.teal.map"
    return None, None


def find_reference_artifact(case: Case) -> Optional[Path]:
    if not case.puya_approval:
        return None
    path = (REF_BASE / case.puya_approval).resolve()
    return path if path.exists() else None


def analyze_case(case: Case) -> Optional[dict]:
    rust_teal_path, rust_map_path = find_rust_artifacts(case)
    if rust_teal_path is None:
        return None
    rust_text = rust_teal_path.read_text()
    rust_parsed = parse_teal(rust_text)
    rust_metrics = analyze_teal_metrics(rust_parsed)
    map_size = None
    if rust_map_path and rust_map_path.exists():
        try:
            map_data = json.loads(rust_map_path.read_text())
            mappings = map_data.get("mappings", "")
            if mappings:
                map_size = mappings.count(";") + 1
        except Exception:
            map_size = None
    if map_size is not None:
        rust_bytes = map_size
    else:
        rust_bytes = rust_parsed.bytecode_size
    attr = analyze_attr_bytes(rust_map_path, rust_parsed) if rust_map_path else {
        "attr_bytes": 0,
        "attributed_bytes": 0,
        "unmatched_map_pcs": 0,
        "attr_lines": [],
    }
    rust_metrics["bytes"] = rust_bytes
    rust_metrics["attr"] = attr

    ref_path = find_reference_artifact(case)
    ref_metrics = None
    ref_bytes = None
    if ref_path is not None:
        ref_text = ref_path.read_text()
        ref_parsed = parse_teal(ref_text)
        ref_metrics = analyze_teal_metrics(ref_parsed)
        ref_bytes = ref_metrics["bytecode_size"]
        ref_metrics["bytes"] = ref_bytes

    byte_delta = (
        rust_bytes - ref_bytes
        if rust_bytes is not None and ref_bytes is not None
        else None
    )
    return {
        "id": case.id,
        "category": case.category,
        "rust_bytes": rust_bytes,
        "reference_bytes": ref_bytes,
        "byte_delta": byte_delta,
        "rust": rust_metrics,
        "reference": ref_metrics,
    }


def summarize(rows: list[dict]) -> dict:
    def sum_rust(key_path: tuple[str, ...]) -> int:
        total = 0
        for row in rows:
            node = row["rust"]
            for key in key_path:
                node = node[key]
            total += node
        return total

    def sum_ref(key_path: tuple[str, ...]) -> int:
        total = 0
        for row in rows:
            ref = row.get("reference")
            if not ref:
                continue
            node = ref
            for key in key_path:
                node = node[key]
            total += node
        return total

    stack_rust = {
        name: sum_rust(("stack_ops", name)) for name in STACK_OPS
    }
    stack_ref = {
        name: sum_ref(("stack_ops", name)) for name in STACK_OPS
    }
    rust_bytes = sum(r["rust_bytes"] for r in rows if r["rust_bytes"] is not None)
    ref_bytes = sum(r["reference_bytes"] for r in rows if r["reference_bytes"] is not None)
    paired = sum(1 for r in rows if r["rust_bytes"] is not None and r["reference_bytes"] is not None)
    return {
        "contracts": len(rows),
        "paired": paired,
        "rust_bytes": rust_bytes,
        "reference_bytes": ref_bytes,
        "byte_delta": rust_bytes - ref_bytes if paired else None,
        "prologue_slots": sum_rust(("prologue_slots",)),
        "reference_prologue_slots": sum_ref(("prologue_slots",)),
        "stack_ops": stack_rust,
        "reference_stack_ops": stack_ref,
        "stack_total": sum(stack_rust.values()),
        "reference_stack_total": sum(stack_ref.values()),
        "attr_bytes": sum_rust(("attr", "attr_bytes")),
        "multi_return": {
            key: sum_rust(("multi_return", key))
            for key in (
                "subroutines",
                "called_subroutines",
                "calls",
                "discard_calls",
                "popn_slots",
                "cover_ops",
            )
        },
        "reference_multi_return": {
            key: sum_ref(("multi_return", key))
            for key in (
                "subroutines",
                "called_subroutines",
                "calls",
                "discard_calls",
                "popn_slots",
                "cover_ops",
            )
        },
        "duplicates": {
            key: sum_rust(("duplicates", key))
            for key in (
                "validator_subroutines",
                "dyn_body_validate_subroutines",
                "duplicate_groups",
                "extra_subroutines",
                "extra_bytes",
                "duplicate_validator_groups",
                "duplicate_validator_extra",
                "duplicate_validator_extra_bytes",
                "near_duplicate_validator_groups",
                "near_duplicate_validator_subroutines",
                "near_duplicate_validator_extra",
                "near_duplicate_validator_extra_bytes",
            )
        },
        "reference_duplicates": {
            key: sum_ref(("duplicates", key))
            for key in (
                "validator_subroutines",
                "dyn_body_validate_subroutines",
                "duplicate_groups",
                "extra_subroutines",
                "extra_bytes",
                "duplicate_validator_groups",
                "duplicate_validator_extra",
                "duplicate_validator_extra_bytes",
                "near_duplicate_validator_groups",
                "near_duplicate_validator_subroutines",
                "near_duplicate_validator_extra",
                "near_duplicate_validator_extra_bytes",
            )
        },
        "literals": {
            key: sum_rust(("literals", key))
            for key in (
                "inline_pushbytes_count",
                "inline_pushbytes_lit_bytes",
                "inline_err_count",
                "inline_err_bytes",
                "bytecblock_entries",
                "bytecblock_lit_bytes",
                "bytecblock_err_entries",
                "bytecblock_err_bytes",
            )
        },
        "reference_literals": {
            key: sum_ref(("literals", key))
            for key in (
                "inline_pushbytes_count",
                "inline_pushbytes_lit_bytes",
                "inline_err_count",
                "inline_err_bytes",
                "bytecblock_entries",
                "bytecblock_lit_bytes",
                "bytecblock_err_entries",
                "bytecblock_err_bytes",
            )
        },
        "select": sum_rust(("select",)),
        "reference_select": sum_ref(("select",)),
        "branch_bz": sum_rust(("branch_bz",)),
        "reference_branch_bz": sum_ref(("branch_bz",)),
        "branch_b": sum_rust(("branch_b",)),
        "reference_branch_b": sum_ref(("branch_b",)),
        "branch_bnz": sum_rust(("branch_bnz",)),
        "reference_branch_bnz": sum_ref(("branch_bnz",)),
    }


def fmt_int(value: Optional[int]) -> str:
    return "—" if value is None else str(value)


def fmt_delta(value: Optional[int]) -> str:
    if value is None:
        return "—"
    return f"{value:+d}"


def fmt_pair(rust_value: Optional[int], ref_value: Optional[int]) -> str:
    if rust_value is None:
        return "—"
    if ref_value is None:
        return str(rust_value)
    return f"{rust_value}/{ref_value}"


def fmt_rust_delta(rust_value: int, ref_value: Optional[int]) -> str:
    if ref_value is None:
        return str(rust_value)
    return f"{rust_value}({rust_value - ref_value:+d})"


def print_summary(summary: dict) -> None:
    print(
        f"Contracts: {summary['contracts']} (paired {summary['paired']}) | "
        f"bytes {summary['rust_bytes']} vs {summary['reference_bytes']} "
        f"({fmt_delta(summary['byte_delta'])} B)"
    )
    print(
        "Prologue slots: "
        f"{summary['prologue_slots']} vs {summary['reference_prologue_slots']} | "
        f"stack ops total {summary['stack_total']} vs {summary['reference_stack_total']} "
        f"({summary['stack_total'] - summary['reference_stack_total']:+d})"
    )
    stack_parts = []
    for name in STACK_OPS:
        rust_count = summary["stack_ops"][name]
        ref_count = summary["reference_stack_ops"][name]
        stack_parts.append(f"{name}={rust_count}/{ref_count}({rust_count - ref_count:+d})")
    print("Stack/frame ops R/ref(delta): " + ", ".join(stack_parts))
    print(f"Macro/router attributed bytes: {summary['attr_bytes']}")

    mr = summary["multi_return"]
    rmr = summary["reference_multi_return"]
    print(
        "Multi-return subroutines: "
        f"{mr['subroutines']} (calls {mr['calls']}, discard calls {mr['discard_calls']}, "
        f"popn slots {mr['popn_slots']}, cover ops {mr['cover_ops']}) vs ref "
        f"{rmr['subroutines']} (calls {rmr['calls']}, discard calls {rmr['discard_calls']}, "
        f"popn slots {rmr['popn_slots']}, cover ops {rmr['cover_ops']})"
    )

    dups = summary["duplicates"]
    rdups = summary["reference_duplicates"]
    print(
        "Duplicate/validator subroutines: "
        f"validators {dups['validator_subroutines']} "
        f"(dyn_body_validate {dups['dyn_body_validate_subroutines']}), "
        f"exact duplicate groups {dups['duplicate_groups']} "
        f"(extra {dups['extra_subroutines']} / {dups['extra_bytes']} B), "
        f"near-duplicate validator groups {dups['near_duplicate_validator_groups']} "
        f"({dups['near_duplicate_validator_subroutines']} subroutines, "
        f"extra {dups['near_duplicate_validator_extra']} / "
        f"{dups['near_duplicate_validator_extra_bytes']} B) | ref validators "
        f"{rdups['validator_subroutines']} "
        f"(dyn_body_validate {rdups['dyn_body_validate_subroutines']}), "
        f"near-duplicate validator groups {rdups['near_duplicate_validator_groups']} "
        f"(extra {rdups['near_duplicate_validator_extra']})"
    )

    lit = summary["literals"]
    rlit = summary["reference_literals"]
    print(
        "Inline literals: "
        f"pushbytes {lit['inline_pushbytes_count']} "
        f"({lit['inline_pushbytes_lit_bytes']} B) vs ref "
        f"{rlit['inline_pushbytes_count']} ({rlit['inline_pushbytes_lit_bytes']} B); "
        f"ERR pushes {lit['inline_err_count']} ({lit['inline_err_bytes']} B) vs ref "
        f"{rlit['inline_err_count']} ({rlit['inline_err_bytes']} B); "
        f"bytecblock entries {lit['bytecblock_entries']} "
        f"(ERR {lit['bytecblock_err_entries']}) vs ref "
        f"{rlit['bytecblock_entries']} (ERR {rlit['bytecblock_err_entries']})"
    )
    print(
        "Select/branch R/ref(delta): "
        f"select={summary['select']}/{summary['reference_select']}"
        f"({summary['select'] - summary['reference_select']:+d}), "
        f"bz={summary['branch_bz']}/{summary['reference_branch_bz']}"
        f"({summary['branch_bz'] - summary['reference_branch_bz']:+d}), "
        f"b={summary['branch_b']}/{summary['reference_branch_b']}"
        f"({summary['branch_b'] - summary['reference_branch_b']:+d}), "
        f"bnz={summary['branch_bnz']}/{summary['reference_branch_bnz']}"
        f"({summary['branch_bnz'] - summary['reference_branch_bnz']:+d})"
    )


def print_table(rows: list[dict], top: int = 0) -> None:
    header = (
        f"{'contract':<43} {'rustB':>6} {'refB':>6} {'delta':>7} {'slots':>5} "
        f"{'stack(R/Δ)':>12} {'attrB':>6} {'mret(call/drop)':>15} {'dupV':>9} "
        f"{'errB(R/ref)':>12} {'bytec(R/ref)':>12} "
        f"{'sel(R/Δ)':>10} {'bz(R/Δ)':>10} {'b(R/Δ)':>10} {'bnz(R/Δ)':>10}"
    )
    print(header)
    print("-" * len(header))
    selected = rows if top <= 0 else rows[:top]
    for row in selected:
        rust = row["rust"]
        ref = row.get("reference")
        stack_ref = ref["stack_total"] if ref else None
        dup_validator_copies = rust["duplicates"]["near_duplicate_validator_subroutines"]
        dup_validator_extra = rust["duplicates"]["near_duplicate_validator_extra"]
        dup_validator = (
            f"{dup_validator_copies}(+{dup_validator_extra})"
            if dup_validator_copies
            else "0"
        )
        mret = rust["multi_return"]
        sel_ref = ref["select"] if ref else None
        bz_ref = ref["branch_bz"] if ref else None
        b_ref = ref["branch_b"] if ref else None
        bnz_ref = ref["branch_bnz"] if ref else None
        print(
            f"{row['id']:<43} "
            f"{fmt_int(row['rust_bytes']):>6} "
            f"{fmt_int(row['reference_bytes']):>6} "
            f"{fmt_delta(row['byte_delta']):>7} "
            f"{rust['prologue_slots']:>5} "
            f"{fmt_rust_delta(rust['stack_total'], stack_ref):>12} "
            f"{rust['attr']['attr_bytes']:>6} "
            f"{mret['calls']:>7}/{mret['discard_calls']:<7} "
            f"{dup_validator:>9} "
            f"{fmt_pair(rust['literals']['inline_err_bytes'], ref['literals']['inline_err_bytes'] if ref else None):>12} "
            f"{fmt_pair(rust['literals']['bytecblock_entries'], ref['literals']['bytecblock_entries'] if ref else None):>12} "
            f"{fmt_rust_delta(rust['select'], sel_ref):>10} "
            f"{fmt_rust_delta(rust['branch_bz'], bz_ref):>10} "
            f"{fmt_rust_delta(rust['branch_b'], b_ref):>10} "
            f"{fmt_rust_delta(rust['branch_bnz'], bnz_ref):>10}"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--filter", default=None, help="Substring match on contract id or category")
    parser.add_argument(
        "--targets",
        action="store_true",
        help="Restrict to the 34 Akita target contracts from PLAN.md section 3",
    )
    parser.add_argument(
        "--all",
        action="store_true",
        help="Include non-Akita manifest contracts when no --filter is supplied",
    )
    parser.add_argument(
        "--top",
        type=int,
        default=0,
        help="Show only the first N rows in the table (0 = all; JSON still has all selected rows)",
    )
    parser.add_argument("--json", type=Path, default=None, help="Write full JSON metrics to this path")
    args = parser.parse_args()

    cases = parse_manifest()
    if args.filter:
        cases = [
            c
            for c in cases
            if args.filter in c.id or args.filter in c.category
        ]
    elif args.targets:
        cases = [c for c in cases if c.id in TARGET_SET]
    elif not args.all:
        cases = [c for c in cases if c.category == "akita"]

    if args.targets:
        cases = [c for c in cases if c.id in TARGET_SET]

    rows = []
    for case in cases:
        row = analyze_case(case)
        if row is not None:
            rows.append(row)

    rows.sort(
        key=lambda row: (
            row["byte_delta"] is None,
            -(row["byte_delta"] or 0),
            row["id"],
        )
    )
    summary = summarize(rows)
    print_summary(summary)
    print()
    print_table(rows, top=args.top)

    if args.json:
        args.json.write_text(json.dumps(rows, indent=2) + "\n")
        print(f"\nWrote JSON diagnostics to {args.json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
