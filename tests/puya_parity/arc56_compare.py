#!/usr/bin/env python3
"""Semantic ARC-56 reference comparator for the Akita and xGov parity ports.

This tool maps every ``akita``/``xgov`` entry in ``tests/puya_parity/manifest.tsv`` to
its reference ``.arc56.json`` artifact (derived from the manifest approval TEAL path)
and compares the emitted artifact under ``target/test-out/puya_parity/<id>/<crate>.arc56.json``
(or an explicitly supplied root/directory) against that reference.

The comparison is semantic:
  * compared: name, arcs, methods (name, args name/type/struct/defaultValue, returns
    type/struct, actions, readonly, events, recommendations), bareActions, structs
    (names and ordered field name/type), state (schema, keys, maps), events (names,
    args, descriptions only if strict), templateVariables, scratchVariables
  * methods are matched by ABI ``name`` as a name-keyed collection: the ``methods``
    array order is ignored. Distinct same-name ABI overloads are compared as an
    order-insensitive multiset of complete method objects (exact JSON-equal objects
    are paired first, then remaining entries are paired deterministically for
    detailed field comparison), while method ``args``/``returns`` order and struct
    field order remain strict. Identical/JSON-equal duplicate method objects within
    either document are errors, as are missing/extra method names or overload count
    mismatches; field diffs are reported by method name (plus an overload index when
    needed), never by array order/index.
  * ignored: build/compiler-specific fields (byteCode, source, sourceInfo,
    compilerInfo, networks), JSON object key order, and optional ``desc`` prose
    (unless ``--strict-desc`` is passed)

It also has a ``--report`` mode that audits reference resolution and the reference
field/type conventions without compiling or checking emitted artifacts, and a
``--self-check`` mode that runs synthetic comparator regression checks.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable, Optional

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_MANIFEST = ROOT / "tests/puya_parity/manifest.tsv"
DEFAULT_REFERENCES_BASE = ROOT / "tests/references/puya"
DEFAULT_EMIT_ROOT = ROOT / "target/test-out/puya_parity"

TARGET_CATEGORIES = ("akita", "xgov")
IGNORED_BUILD_FIELDS = frozenset(
    {"byteCode", "source", "sourceInfo", "compilerInfo", "networks"}
)


class _Missing:
    def __repr__(self) -> str:
        return "<missing>"


MISSING = _Missing()


@dataclass
class Case:
    id: str
    category: str
    rust_path: str
    puya_approval: Optional[str]
    puya_clear: Optional[str]
    required_ops: str
    crate_name: str = ""
    reference_path: Optional[Path] = None
    reference_status: str = "unresolved"
    reference_note: str = ""


@dataclass
class Diff:
    category: str
    path: str
    expected: Any
    actual: Any
    message: str = ""

    def to_dict(self) -> dict[str, Any]:
        return {
            "category": self.category,
            "path": self.path,
            "expected": jsonish(self.expected),
            "actual": jsonish(self.actual),
            "message": self.message,
        }


@dataclass
class CompareOptions:
    ignore_desc: bool = True


def jsonish(value: Any) -> Any:
    if value is MISSING:
        return "<missing>"
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    if isinstance(value, dict):
        return {str(k): jsonish(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [jsonish(v) for v in value]
    return str(value)


def compact(value: Any, limit: int = 220) -> str:
    text = json.dumps(jsonish(value), ensure_ascii=False, sort_keys=True)
    if len(text) > limit:
        return text[: limit - 3] + "..."
    return text


def json_equal(a: Any, b: Any) -> bool:
    """Strict JSON-value equality (keeps bool distinct from int)."""
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return type(a) is type(b) and a == b
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(json_equal(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(json_equal(x, y) for x, y in zip(a, b))
    return a == b


def add_diff(
    diffs: list[Diff],
    category: str,
    path: str,
    expected: Any,
    actual: Any,
    message: str = "",
) -> None:
    diffs.append(Diff(category, path, expected, actual, message))


def compare_scalar(
    diffs: list[Diff], category: str, path: str, expected: Any, actual: Any
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        message = (
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON"
        )
        add_diff(diffs, category, path, expected, actual, message)
        return
    if not json_equal(expected, actual):
        add_diff(diffs, category, path, expected, actual)


def deep_compare(
    diffs: list[Diff],
    category: str,
    path: str,
    expected: Any,
    actual: Any,
    ignore_desc: bool = False,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            category,
            path,
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if isinstance(expected, dict) and isinstance(actual, dict):
        keys = sorted(set(expected) | set(actual))
        for key in keys:
            if ignore_desc and key == "desc":
                continue
            child = f"{path}.{key}"
            if key not in expected:
                add_diff(
                    diffs,
                    category,
                    child,
                    MISSING,
                    actual[key],
                    "unexpected field in emitted JSON",
                )
            elif key not in actual:
                add_diff(
                    diffs,
                    category,
                    child,
                    expected[key],
                    MISSING,
                    "field missing in emitted JSON",
                )
            else:
                deep_compare(
                    diffs,
                    category,
                    child,
                    expected[key],
                    actual[key],
                    ignore_desc=ignore_desc,
                )
        return
    if isinstance(expected, list) and isinstance(actual, list):
        if len(expected) != len(actual):
            add_diff(
                diffs,
                category,
                path,
                len(expected),
                len(actual),
                "list length differs",
            )
        for idx in range(min(len(expected), len(actual))):
            deep_compare(
                diffs,
                category,
                f"{path}[{idx}]",
                expected[idx],
                actual[idx],
                ignore_desc=ignore_desc,
            )
        return
    if not json_equal(expected, actual):
        add_diff(diffs, category, path, expected, actual)


def report_extra_fields(
    diffs: list[Diff],
    category: str,
    base_path: str,
    expected: dict[str, Any],
    actual: dict[str, Any],
    known: set[str],
    ignore_desc: bool,
) -> None:
    keys = sorted((set(expected) | set(actual)) - known)
    for key in keys:
        if ignore_desc and key == "desc":
            continue
        if key in IGNORED_BUILD_FIELDS:
            continue
        path = f"{base_path}.{key}" if base_path else key
        if key not in expected:
            add_diff(
                diffs,
                category,
                path,
                MISSING,
                actual[key],
                "unexpected field in emitted JSON",
            )
        elif key not in actual:
            add_diff(
                diffs,
                category,
                path,
                expected[key],
                MISSING,
                "field missing in emitted JSON",
            )
        else:
            deep_compare(
                diffs,
                category,
                path,
                expected[key],
                actual[key],
                ignore_desc=ignore_desc,
            )


def compare_args(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
    path: str,
    options: CompareOptions,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "methods.args",
            path,
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, list) or not isinstance(actual, list):
        add_diff(diffs, "methods.args", path, expected, actual, "expected an array")
        return
    if len(expected) != len(actual):
        add_diff(
            diffs,
            "methods.args",
            path,
            len(expected),
            len(actual),
            "argument count differs",
        )
    known = {"type", "name", "struct", "defaultValue", "desc"}
    for idx in range(min(len(expected), len(actual))):
        arg_path = f"{path}[{idx}]"
        ref_arg = expected[idx]
        emit_arg = actual[idx]
        if not isinstance(ref_arg, dict) or not isinstance(emit_arg, dict):
            if not json_equal(ref_arg, emit_arg):
                add_diff(diffs, "methods.args", arg_path, ref_arg, emit_arg)
            continue
        report_extra_fields(
            diffs,
            "methods.args",
            arg_path,
            ref_arg,
            emit_arg,
            known,
            options.ignore_desc,
        )
        for field_name in ("name", "type", "struct"):
            compare_scalar(
                diffs,
                "methods.args",
                f"{arg_path}.{field_name}",
                ref_arg.get(field_name, MISSING),
                emit_arg.get(field_name, MISSING),
            )
        if "defaultValue" in ref_arg or "defaultValue" in emit_arg:
            deep_compare(
                diffs,
                "methods.args",
                f"{arg_path}.defaultValue",
                ref_arg.get("defaultValue", MISSING),
                emit_arg.get("defaultValue", MISSING),
                ignore_desc=False,
            )
        if not options.ignore_desc:
            compare_scalar(
                diffs,
                "methods.args",
                f"{arg_path}.desc",
                ref_arg.get("desc", MISSING),
                emit_arg.get("desc", MISSING),
            )


def compare_returns(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
    path: str,
    options: CompareOptions,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "methods.returns",
            path,
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, dict) or not isinstance(actual, dict):
        add_diff(diffs, "methods.returns", path, expected, actual)
        return
    known = {"type", "struct", "desc"}
    report_extra_fields(
        diffs,
        "methods.returns",
        path,
        expected,
        actual,
        known,
        options.ignore_desc,
    )
    for field_name in ("type", "struct"):
        compare_scalar(
            diffs,
            "methods.returns",
            f"{path}.{field_name}",
            expected.get(field_name, MISSING),
            actual.get(field_name, MISSING),
        )
    if not options.ignore_desc:
        compare_scalar(
            diffs,
            "methods.returns",
            f"{path}.desc",
            expected.get("desc", MISSING),
            actual.get("desc", MISSING),
        )


def compare_event_list(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
    category: str,
    path: str,
    options: CompareOptions,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            category,
            path,
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, list) or not isinstance(actual, list):
        add_diff(diffs, category, path, expected, actual, "expected an array")
        return
    ref_names = [
        e.get("name", f"<index {i}>") if isinstance(e, dict) else f"<index {i}>"
        for i, e in enumerate(expected)
    ]
    emit_names = [
        e.get("name", f"<index {i}>") if isinstance(e, dict) else f"<index {i}>"
        for i, e in enumerate(actual)
    ]
    if ref_names != emit_names:
        if Counter(ref_names) == Counter(emit_names):
            add_diff(
                diffs,
                category,
                f"{path}[order]",
                ref_names,
                emit_names,
                "event order differs",
            )
        else:
            for name in ref_names:
                if name not in emit_names:
                    add_diff(
                        diffs,
                        category,
                        f"{path}.{name}",
                        "<event>",
                        MISSING,
                        "missing event",
                    )
            for name in emit_names:
                if name not in ref_names:
                    add_diff(
                        diffs,
                        category,
                        f"{path}.{name}",
                        MISSING,
                        "<event>",
                        "unexpected event",
                    )
    ref_by_name = {
        name: event
        for name, event in zip(ref_names, expected)
        if isinstance(event, dict)
    }
    emit_by_name = {
        name: event
        for name, event in zip(emit_names, actual)
        if isinstance(event, dict)
    }
    for name in ref_names:
        if name not in emit_by_name or name not in ref_by_name:
            continue
        ref_event = ref_by_name[name]
        emit_event = emit_by_name[name]
        base = f"{path}.{name}"
        known = {"name", "args", "desc"}
        report_extra_fields(
            diffs,
            category,
            base,
            ref_event,
            emit_event,
            known,
            options.ignore_desc,
        )
        compare_scalar(
            diffs,
            category,
            f"{base}.name",
            ref_event.get("name", MISSING),
            emit_event.get("name", MISSING),
        )
        if not options.ignore_desc:
            compare_scalar(
                diffs,
                category,
                f"{base}.desc",
                ref_event.get("desc", MISSING),
                emit_event.get("desc", MISSING),
            )
        ref_args = ref_event.get("args", MISSING)
        emit_args = emit_event.get("args", MISSING)
        if ref_args is MISSING or emit_args is MISSING:
            compare_scalar(
                diffs,
                category,
                f"{base}.args",
                ref_args,
                emit_args,
            )
            continue
        if not isinstance(ref_args, list) or not isinstance(emit_args, list):
            add_diff(
                diffs,
                category,
                f"{base}.args",
                ref_args,
                emit_args,
                "expected an array",
            )
            continue
        if len(ref_args) != len(emit_args):
            add_diff(
                diffs,
                category,
                f"{base}.args",
                len(ref_args),
                len(emit_args),
                "event argument count differs",
            )
        arg_known = {"type", "name", "struct", "desc"}
        for idx in range(min(len(ref_args), len(emit_args))):
            arg_path = f"{base}.args[{idx}]"
            ra = ref_args[idx]
            ea = emit_args[idx]
            if not isinstance(ra, dict) or not isinstance(ea, dict):
                if not json_equal(ra, ea):
                    add_diff(diffs, category, arg_path, ra, ea)
                continue
            report_extra_fields(
                diffs,
                category,
                arg_path,
                ra,
                ea,
                arg_known,
                options.ignore_desc,
            )
            for field_name in ("name", "type", "struct"):
                compare_scalar(
                    diffs,
                    category,
                    f"{arg_path}.{field_name}",
                    ra.get(field_name, MISSING),
                    ea.get(field_name, MISSING),
                )
            if not options.ignore_desc:
                compare_scalar(
                    diffs,
                    category,
                    f"{arg_path}.desc",
                    ra.get("desc", MISSING),
                    ea.get("desc", MISSING),
                )


def _index_methods_by_name(
    diffs: list[Diff],
    methods: list[Any],
    side: str,
) -> dict[str, list[dict[str, Any]]]:
    """Group method objects by ABI name, reporting malformed and identical duplicates."""
    label = "reference" if side == "reference" else "emitted"
    by_name: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for method in methods:
        if not isinstance(method, dict):
            expected = method if side == "reference" else MISSING
            actual = MISSING if side == "reference" else method
            add_diff(
                diffs,
                "methods",
                "methods",
                expected,
                actual,
                f"non-object method entry in {label} JSON",
            )
            continue
        name = method.get("name", MISSING)
        if not isinstance(name, str):
            expected = method if side == "reference" else MISSING
            actual = MISSING if side == "reference" else method
            add_diff(
                diffs,
                "methods",
                "methods",
                expected,
                actual,
                f"method entry missing string 'name' in {label} JSON",
            )
            continue
        by_name[name].append(method)
    for name in sorted(by_name):
        entries = by_name[name]
        if len(entries) <= 1:
            continue
        reported: set[int] = set()
        for idx, entry in enumerate(entries):
            if idx in reported:
                continue
            identical = [
                other
                for other in range(idx + 1, len(entries))
                if other not in reported and json_equal(entry, entries[other])
            ]
            if not identical:
                continue
            reported.add(idx)
            reported.update(identical)
            duplicate_count = len(identical) + 1
            if side == "reference":
                add_diff(
                    diffs,
                    "methods",
                    f"methods.{name}",
                    f"{duplicate_count} entries",
                    1,
                    "duplicate method name in reference JSON",
                )
            else:
                add_diff(
                    diffs,
                    "methods",
                    f"methods.{name}",
                    1,
                    f"{duplicate_count} entries",
                    "duplicate method name in emitted JSON",
                )
    return dict(by_name)


def _strip_desc(value: Any) -> Any:
    if isinstance(value, dict):
        return {key: _strip_desc(val) for key, val in value.items() if key != "desc"}
    if isinstance(value, list):
        return [_strip_desc(item) for item in value]
    return value


def _canonical_method_key(method: dict[str, Any], ignore_desc: bool) -> str:
    value = _strip_desc(method) if ignore_desc else method
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def _compare_method_object(
    diffs: list[Diff],
    ref_m: dict[str, Any],
    emit_m: dict[str, Any],
    base: str,
    options: CompareOptions,
) -> None:
    known = {
        "name",
        "args",
        "returns",
        "actions",
        "readonly",
        "events",
        "recommendations",
        "desc",
    }
    report_extra_fields(
        diffs,
        "methods",
        base,
        ref_m,
        emit_m,
        known,
        options.ignore_desc,
    )
    compare_scalar(
        diffs,
        "methods",
        f"{base}.name",
        ref_m.get("name", MISSING),
        emit_m.get("name", MISSING),
    )
    compare_args(
        diffs,
        ref_m.get("args", MISSING),
        emit_m.get("args", MISSING),
        f"{base}.args",
        options,
    )
    compare_returns(
        diffs,
        ref_m.get("returns", MISSING),
        emit_m.get("returns", MISSING),
        f"{base}.returns",
        options,
    )
    deep_compare(
        diffs,
        "methods.actions",
        f"{base}.actions",
        ref_m.get("actions", MISSING),
        emit_m.get("actions", MISSING),
        ignore_desc=False,
    )
    compare_scalar(
        diffs,
        "methods.readonly",
        f"{base}.readonly",
        ref_m.get("readonly", MISSING),
        emit_m.get("readonly", MISSING),
    )
    compare_event_list(
        diffs,
        ref_m.get("events", MISSING),
        emit_m.get("events", MISSING),
        "methods.events",
        f"{base}.events",
        options,
    )
    ref_rec = ref_m.get("recommendations", MISSING)
    emit_rec = emit_m.get("recommendations", MISSING)
    if ref_rec is not MISSING or emit_rec is not MISSING:
        deep_compare(
            diffs,
            "methods.recommendations",
            f"{base}.recommendations",
            ref_rec,
            emit_rec,
            ignore_desc=False,
        )
    if not options.ignore_desc:
        compare_scalar(
            diffs,
            "methods",
            f"{base}.desc",
            ref_m.get("desc", MISSING),
            emit_m.get("desc", MISSING),
        )


def compare_methods(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
    options: CompareOptions,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "methods",
            "methods",
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, list) or not isinstance(actual, list):
        add_diff(diffs, "methods", "methods", expected, actual, "expected an array")
        return
    ref_by_name = _index_methods_by_name(diffs, expected, "reference")
    emit_by_name = _index_methods_by_name(diffs, actual, "emitted")
    ref_names = set(ref_by_name)
    emit_names = set(emit_by_name)
    for name in sorted(ref_names - emit_names):
        add_diff(
            diffs,
            "methods",
            f"methods.{name}",
            "<method>",
            MISSING,
            "missing method",
        )
    for name in sorted(emit_names - ref_names):
        add_diff(
            diffs,
            "methods",
            f"methods.{name}",
            MISSING,
            "<method>",
            "unexpected method",
        )
    for name in sorted(ref_names & emit_names):
        ref_entries = ref_by_name[name]
        emit_entries = emit_by_name[name]
        if len(ref_entries) != len(emit_entries):
            message = (
                "missing method overload entries"
                if len(emit_entries) < len(ref_entries)
                else "unexpected extra method overload entries"
            )
            add_diff(
                diffs,
                "methods",
                f"methods.{name}",
                len(ref_entries),
                len(emit_entries),
                message,
            )
            continue
        # Match exact JSON-equal overload objects first, independent of array order.
        unmatched_ref: list[dict[str, Any]] = []
        unmatched_emit = list(emit_entries)
        for ref_m in ref_entries:
            match_idx = next(
                (
                    idx
                    for idx, emit_m in enumerate(unmatched_emit)
                    if json_equal(ref_m, emit_m)
                ),
                None,
            )
            if match_idx is None:
                unmatched_ref.append(ref_m)
            else:
                unmatched_emit.pop(match_idx)
        if not unmatched_ref:
            continue
        # Equal counts leave the same number of unmatched overloads on both sides.
        # Sort by canonical JSON so pairing (and reported diffs) is deterministic.
        unmatched_ref.sort(key=lambda m: _canonical_method_key(m, options.ignore_desc))
        unmatched_emit.sort(key=lambda m: _canonical_method_key(m, options.ignore_desc))
        multiple = len(ref_entries) > 1
        for overload_idx, (ref_m, emit_m) in enumerate(
            zip(unmatched_ref, unmatched_emit)
        ):
            base = (
                f"methods.{name}[{overload_idx}]" if multiple else f"methods.{name}"
            )
            _compare_method_object(diffs, ref_m, emit_m, base, options)


def compare_structs(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "structs",
            "structs",
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, dict) or not isinstance(actual, dict):
        add_diff(diffs, "structs", "structs", expected, actual, "expected an object")
        return
    for name in sorted(set(expected) | set(actual)):
        base = f"structs.{name}"
        if name not in actual:
            add_diff(
                diffs,
                "structs",
                base,
                expected[name],
                MISSING,
                "missing struct definition",
            )
            continue
        if name not in expected:
            add_diff(
                diffs,
                "structs",
                base,
                MISSING,
                actual[name],
                "unexpected struct definition",
            )
            continue
        ref_fields = expected[name]
        emit_fields = actual[name]
        if not isinstance(ref_fields, list) or not isinstance(emit_fields, list):
            add_diff(diffs, "structs", base, ref_fields, emit_fields, "expected an array")
            continue
        if len(ref_fields) != len(emit_fields):
            add_diff(
                diffs,
                "structs",
                base,
                len(ref_fields),
                len(emit_fields),
                "struct field count differs",
            )
        for idx in range(min(len(ref_fields), len(emit_fields))):
            field_path = f"{base}[{idx}]"
            rf = ref_fields[idx]
            ef = emit_fields[idx]
            if not isinstance(rf, dict) or not isinstance(ef, dict):
                if not json_equal(rf, ef):
                    add_diff(diffs, "structs", field_path, rf, ef)
                continue
            report_extra_fields(
                diffs,
                "structs",
                field_path,
                rf,
                ef,
                {"name", "type"},
                ignore_desc=True,
            )
            for field_name in ("name", "type"):
                compare_scalar(
                    diffs,
                    "structs",
                    f"{field_path}.{field_name}",
                    rf.get(field_name, MISSING),
                    ef.get(field_name, MISSING),
                )


def compare_state(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
    options: CompareOptions,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "state",
            "state",
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, dict) or not isinstance(actual, dict):
        add_diff(diffs, "state", "state", expected, actual, "expected an object")
        return
    report_extra_fields(
        diffs,
        "state",
        "state",
        expected,
        actual,
        {"schema", "keys", "maps"},
        options.ignore_desc,
    )

    # schema
    ref_schema = expected.get("schema", MISSING)
    emit_schema = actual.get("schema", MISSING)
    if ref_schema is MISSING or emit_schema is MISSING:
        compare_scalar(diffs, "state.schema", "state.schema", ref_schema, emit_schema)
    elif not isinstance(ref_schema, dict) or not isinstance(emit_schema, dict):
        add_diff(
            diffs, "state.schema", "state.schema", ref_schema, emit_schema, "expected an object"
        )
    else:
        report_extra_fields(
            diffs,
            "state.schema",
            "state.schema",
            ref_schema,
            emit_schema,
            {"global", "local"},
            options.ignore_desc,
        )
        for scope in ("global", "local"):
            ref_sizes = ref_schema.get(scope, MISSING)
            emit_sizes = emit_schema.get(scope, MISSING)
            base = f"state.schema.{scope}"
            if ref_sizes is MISSING or emit_sizes is MISSING:
                compare_scalar(diffs, "state.schema", base, ref_sizes, emit_sizes)
                continue
            if not isinstance(ref_sizes, dict) or not isinstance(emit_sizes, dict):
                add_diff(diffs, "state.schema", base, ref_sizes, emit_sizes, "expected an object")
                continue
            report_extra_fields(
                diffs,
                "state.schema",
                base,
                ref_sizes,
                emit_sizes,
                {"ints", "bytes"},
                options.ignore_desc,
            )
            for field_name in ("ints", "bytes"):
                compare_scalar(
                    diffs,
                    "state.schema",
                    f"{base}.{field_name}",
                    ref_sizes.get(field_name, MISSING),
                    emit_sizes.get(field_name, MISSING),
                )

    # keys
    ref_keys = expected.get("keys", MISSING)
    emit_keys = actual.get("keys", MISSING)
    if ref_keys is MISSING or emit_keys is MISSING:
        compare_scalar(diffs, "state.keys", "state.keys", ref_keys, emit_keys)
    elif not isinstance(ref_keys, dict) or not isinstance(emit_keys, dict):
        add_diff(diffs, "state.keys", "state.keys", ref_keys, emit_keys, "expected an object")
    else:
        report_extra_fields(
            diffs,
            "state.keys",
            "state.keys",
            ref_keys,
            emit_keys,
            {"global", "local", "box"},
            options.ignore_desc,
        )
        for scope in ("global", "local", "box"):
            ref_entries = ref_keys.get(scope, MISSING)
            emit_entries = emit_keys.get(scope, MISSING)
            base = f"state.keys.{scope}"
            if ref_entries is MISSING or emit_entries is MISSING:
                compare_scalar(diffs, "state.keys", base, ref_entries, emit_entries)
                continue
            if not isinstance(ref_entries, dict) or not isinstance(emit_entries, dict):
                add_diff(
                    diffs, "state.keys", base, ref_entries, emit_entries, "expected an object"
                )
                continue
            for name in sorted(set(ref_entries) | set(emit_entries)):
                entry_base = f"{base}.{name}"
                if name not in emit_entries:
                    add_diff(
                        diffs,
                        "state.keys",
                        entry_base,
                        ref_entries[name],
                        MISSING,
                        "missing storage key",
                    )
                    continue
                if name not in ref_entries:
                    add_diff(
                        diffs,
                        "state.keys",
                        entry_base,
                        MISSING,
                        emit_entries[name],
                        "unexpected storage key",
                    )
                    continue
                re = ref_entries[name]
                ee = emit_entries[name]
                if not isinstance(re, dict) or not isinstance(ee, dict):
                    if not json_equal(re, ee):
                        add_diff(diffs, "state.keys", entry_base, re, ee)
                    continue
                report_extra_fields(
                    diffs,
                    "state.keys",
                    entry_base,
                    re,
                    ee,
                    {"key", "keyType", "valueType", "desc"},
                    options.ignore_desc,
                )
                for field_name in ("key", "keyType", "valueType"):
                    compare_scalar(
                        diffs,
                        "state.keys",
                        f"{entry_base}.{field_name}",
                        re.get(field_name, MISSING),
                        ee.get(field_name, MISSING),
                    )
                if not options.ignore_desc:
                    compare_scalar(
                        diffs,
                        "state.keys",
                        f"{entry_base}.desc",
                        re.get("desc", MISSING),
                        ee.get("desc", MISSING),
                    )

    # maps
    ref_maps = expected.get("maps", MISSING)
    emit_maps = actual.get("maps", MISSING)
    if ref_maps is MISSING or emit_maps is MISSING:
        compare_scalar(diffs, "state.maps", "state.maps", ref_maps, emit_maps)
    elif not isinstance(ref_maps, dict) or not isinstance(emit_maps, dict):
        add_diff(diffs, "state.maps", "state.maps", ref_maps, emit_maps, "expected an object")
    else:
        report_extra_fields(
            diffs,
            "state.maps",
            "state.maps",
            ref_maps,
            emit_maps,
            {"global", "local", "box"},
            options.ignore_desc,
        )
        for scope in ("global", "local", "box"):
            ref_entries = ref_maps.get(scope, MISSING)
            emit_entries = emit_maps.get(scope, MISSING)
            base = f"state.maps.{scope}"
            if ref_entries is MISSING or emit_entries is MISSING:
                compare_scalar(diffs, "state.maps", base, ref_entries, emit_entries)
                continue
            if not isinstance(ref_entries, dict) or not isinstance(emit_entries, dict):
                add_diff(
                    diffs, "state.maps", base, ref_entries, emit_entries, "expected an object"
                )
                continue
            for name in sorted(set(ref_entries) | set(emit_entries)):
                entry_base = f"{base}.{name}"
                if name not in emit_entries:
                    add_diff(
                        diffs,
                        "state.maps",
                        entry_base,
                        ref_entries[name],
                        MISSING,
                        "missing storage map",
                    )
                    continue
                if name not in ref_entries:
                    add_diff(
                        diffs,
                        "state.maps",
                        entry_base,
                        MISSING,
                        emit_entries[name],
                        "unexpected storage map",
                    )
                    continue
                re = ref_entries[name]
                ee = emit_entries[name]
                if not isinstance(re, dict) or not isinstance(ee, dict):
                    if not json_equal(re, ee):
                        add_diff(diffs, "state.maps", entry_base, re, ee)
                    continue
                report_extra_fields(
                    diffs,
                    "state.maps",
                    entry_base,
                    re,
                    ee,
                    {"prefix", "keyType", "valueType", "desc"},
                    options.ignore_desc,
                )
                for field_name in ("prefix", "keyType", "valueType"):
                    compare_scalar(
                        diffs,
                        "state.maps",
                        f"{entry_base}.{field_name}",
                        re.get(field_name, MISSING),
                        ee.get(field_name, MISSING),
                    )
                if not options.ignore_desc:
                    compare_scalar(
                        diffs,
                        "state.maps",
                        f"{entry_base}.desc",
                        re.get("desc", MISSING),
                        ee.get("desc", MISSING),
                    )


def compare_template_variables(
    diffs: list[Diff],
    expected: Any,
    actual: Any,
) -> None:
    if expected is MISSING or actual is MISSING:
        if expected is MISSING and actual is MISSING:
            return
        add_diff(
            diffs,
            "templateVariables",
            "templateVariables",
            expected,
            actual,
            "field missing in emitted JSON"
            if expected is not MISSING
            else "unexpected field in emitted JSON",
        )
        return
    if not isinstance(expected, dict) or not isinstance(actual, dict):
        add_diff(
            diffs,
            "templateVariables",
            "templateVariables",
            expected,
            actual,
            "expected an object",
        )
        return
    for name in sorted(set(expected) | set(actual)):
        base = f"templateVariables.{name}"
        if name not in actual:
            add_diff(
                diffs,
                "templateVariables",
                base,
                expected[name],
                MISSING,
                "missing template variable",
            )
            continue
        if name not in expected:
            add_diff(
                diffs,
                "templateVariables",
                base,
                MISSING,
                actual[name],
                "unexpected template variable",
            )
            continue
        re = expected[name]
        ee = actual[name]
        if not isinstance(re, dict) or not isinstance(ee, dict):
            if not json_equal(re, ee):
                add_diff(diffs, "templateVariables", base, re, ee)
            continue
        report_extra_fields(
            diffs,
            "templateVariables",
            base,
            re,
            ee,
            {"type", "value"},
            ignore_desc=True,
        )
        compare_scalar(
            diffs,
            "templateVariables",
            f"{base}.type",
            re.get("type", MISSING),
            ee.get("type", MISSING),
        )
        if "value" in re or "value" in ee:
            compare_scalar(
                diffs,
                "templateVariables",
                f"{base}.value",
                re.get("value", MISSING),
                ee.get("value", MISSING),
            )


def compare_docs(
    reference: Any,
    emitted: Any,
    options: CompareOptions = CompareOptions(),
) -> list[Diff]:
    diffs: list[Diff] = []
    if not isinstance(reference, dict) or not isinstance(emitted, dict):
        add_diff(diffs, "top-level", "", reference, emitted, "expected JSON objects")
        return diffs

    handled = {
        "name",
        "arcs",
        "methods",
        "bareActions",
        "structs",
        "state",
        "events",
        "templateVariables",
        "scratchVariables",
        "desc",
    } | IGNORED_BUILD_FIELDS

    for key in sorted(set(reference) | set(emitted)):
        if key in handled:
            continue
        if key in emitted:
            add_diff(
                diffs,
                "top-level",
                key,
                MISSING,
                emitted[key],
                "unexpected top-level field",
            )
        else:
            add_diff(
                diffs,
                "top-level",
                key,
                reference[key],
                MISSING,
                "reference top-level field missing in emitted JSON",
            )

    compare_scalar(
        diffs,
        "name",
        "name",
        reference.get("name", MISSING),
        emitted.get("name", MISSING),
    )
    compare_scalar(
        diffs,
        "arcs",
        "arcs",
        reference.get("arcs", MISSING),
        emitted.get("arcs", MISSING),
    )
    compare_methods(
        diffs,
        reference.get("methods", MISSING),
        emitted.get("methods", MISSING),
        options,
    )
    deep_compare(
        diffs,
        "bareActions",
        "bareActions",
        reference.get("bareActions", MISSING),
        emitted.get("bareActions", MISSING),
        ignore_desc=False,
    )
    compare_structs(
        diffs,
        reference.get("structs", MISSING),
        emitted.get("structs", MISSING),
    )
    compare_state(
        diffs,
        reference.get("state", MISSING),
        emitted.get("state", MISSING),
        options,
    )
    compare_event_list(
        diffs,
        reference.get("events", MISSING),
        emitted.get("events", MISSING),
        "events",
        "events",
        options,
    )
    compare_template_variables(
        diffs,
        reference.get("templateVariables", MISSING),
        emitted.get("templateVariables", MISSING),
    )
    ref_scratch = reference.get("scratchVariables", MISSING)
    emit_scratch = emitted.get("scratchVariables", MISSING)
    if ref_scratch is not MISSING or emit_scratch is not MISSING:
        deep_compare(
            diffs,
            "scratchVariables",
            "scratchVariables",
            ref_scratch,
            emit_scratch,
            ignore_desc=False,
        )
    if not options.ignore_desc:
        compare_scalar(
            diffs,
            "desc",
            "desc",
            reference.get("desc", MISSING),
            emitted.get("desc", MISSING),
        )
    return diffs


def parse_manifest(path: Path) -> list[Case]:
    cases: list[Case] = []
    for line_no, raw in enumerate(path.read_text().splitlines(), start=1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) != 6:
            raise ValueError(
                f"{path}:{line_no}: expected 6 tab-separated columns, got {len(cols)}"
            )

        def opt(value: str) -> Optional[str]:
            value = value.strip()
            return None if not value or value == "-" else value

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


def parse_crate_name(case: Case, manifest_dir: Path) -> str:
    cargo_path = Path(case.rust_path)
    if not cargo_path.is_absolute():
        cargo_path = manifest_dir / cargo_path
    if cargo_path.exists():
        in_package = False
        for line in cargo_path.read_text().splitlines():
            stripped = line.strip()
            if stripped.startswith("["):
                in_package = stripped == "[package]"
                continue
            if in_package:
                match = re.match(r'^name\s*=\s*"([^"]+)"', stripped)
                if match:
                    return match.group(1)
    if cargo_path.name == "Cargo.toml":
        return cargo_path.parent.name
    return case.id


def resolve_reference(
    case: Case, references_base: Path
) -> tuple[Optional[Path], str, str]:
    if not case.puya_approval:
        return None, "no-manifest-teal", "manifest approval TEAL column is '-'"
    path = Path(case.puya_approval)
    if not path.is_absolute():
        path = references_base / path
    text = str(path)
    if text.endswith(".approval.teal"):
        ref = Path(text[: -len(".approval.teal")] + ".arc56.json")
        if ref.exists():
            return ref.resolve(), "resolved", ""
        return None, "missing-arc56", f"missing reference ARC-56 artifact: {ref}"
    if text.endswith(".teal"):
        ref = Path(text[: -len(".teal")] + ".arc56.json")
        if ref.exists():
            return ref.resolve(), "resolved", ""
        return (
            None,
            "logicsig-no-arc56",
            f"LogicSig manifest TEAL has no adjacent ARC-56 artifact: {ref}",
        )
    return None, "unsupported-teal-path", f"unsupported manifest TEAL path: {path}"


def select_cases(cases: Iterable[Case], filters: list[str]) -> list[Case]:
    tokens: list[str] = []
    for item in filters:
        tokens.extend(token.strip().lower() for token in item.split(",") if token.strip())
    if not tokens:
        return list(cases)
    selected = []
    for case in cases:
        haystack = f"{case.id} {case.category} {case.rust_path}".lower()
        if any(token in haystack for token in tokens):
            selected.append(case)
    return selected


def reference_audit(cases: list[Case], args: argparse.Namespace) -> int:
    categories: dict[str, dict[str, Any]] = {
        category: {
            "contracts": 0,
            "methods": 0,
            "method_args": 0,
            "method_args_with_struct": 0,
            "method_returns_with_struct": 0,
            "structs": 0,
            "struct_fields": 0,
            "global_keys": 0,
            "box_keys": 0,
            "box_maps": 0,
            "events": 0,
            "event_args": 0,
            "template_variables": 0,
            "contract_desc": 0,
            "method_desc": 0,
            "arg_desc": 0,
            "return_desc": 0,
            "event_desc": 0,
        }
        for category in TARGET_CATEGORIES
    }
    arcs: Counter[str] = Counter()
    bare_actions: Counter[str] = Counter()
    method_key_sets: Counter[str] = Counter()
    arg_key_sets: Counter[str] = Counter()
    returns_key_sets: Counter[str] = Counter()
    event_key_sets: Counter[str] = Counter()
    top_key_sets: Counter[str] = Counter()
    storage_types: dict[str, dict[str, Counter[str]]] = defaultdict(
        lambda: defaultdict(Counter)
    )
    template_vars: dict[str, Any] = {}
    recommendations_present = 0
    recommendations_nonempty = 0
    default_values = 0
    contracts_with_scratch_variables = 0
    keyword_struct_fields: Counter[str] = Counter()
    self_check_failures: list[dict[str, Any]] = []
    resolved_cases: list[Case] = []
    skipped_cases: list[Case] = []
    missing_references: list[tuple[Case, str]] = []

    for case in cases:
        status = case.reference_status
        if status == "resolved" and case.reference_path is not None:
            resolved_cases.append(case)
        elif status == "logicsig-no-arc56":
            skipped_cases.append(case)
        else:
            missing_references.append((case, case.reference_note))

    for case in resolved_cases:
        assert case.reference_path is not None
        try:
            data = json.loads(case.reference_path.read_text())
        except Exception as exc:  # noqa: BLE001 - report any read/parse error
            self_check_failures.append(
                {
                    "id": case.id,
                    "error": f"failed to parse reference: {exc}",
                }
            )
            missing_references.append((case, f"failed to parse: {exc}"))
            continue
        if not isinstance(data, dict):
            self_check_failures.append(
                {"id": case.id, "error": "reference JSON root is not an object"}
            )
            continue
        diffs = compare_docs(data, data, CompareOptions(ignore_desc=True))
        if diffs:
            self_check_failures.append(
                {
                    "id": case.id,
                    "error": "self-check produced diffs",
                    "diffs": [d.to_dict() for d in diffs[:10]],
                }
            )

        cat = case.category
        stats = categories.setdefault(
            cat,
            defaultdict(int),
        )
        stats["contracts"] += 1
        key_set = tuple(sorted(data.keys()))
        top_key_sets[",".join(key_set)] += 1
        arcs[",".join(str(a) for a in data.get("arcs", []))] += 1
        bare_actions[json.dumps(data.get("bareActions"), sort_keys=True)] += 1
        if "desc" in data:
            stats["contract_desc"] += 1
        if "scratchVariables" in data:
            contracts_with_scratch_variables += 1
        template_vars.update(data.get("templateVariables") or {})
        stats["template_variables"] += len(data.get("templateVariables") or {})
        stats["structs"] += len(data.get("structs") or {})
        for fields in (data.get("structs") or {}).values():
            stats["struct_fields"] += len(fields)
            for fld in fields:
                if fld.get("name") in {
                    "type",
                    "ref",
                    "match",
                    "move",
                    "self",
                    "crate",
                    "super",
                    "loop",
                    "fn",
                    "let",
                    "mod",
                    "use",
                    "async",
                    "await",
                    "dyn",
                    "impl",
                    "trait",
                    "where",
                    "in",
                    "box",
                    "static",
                    "const",
                    "mut",
                    "pub",
                    "as",
                    "break",
                    "continue",
                    "else",
                    "enum",
                    "extern",
                    "for",
                    "if",
                    "return",
                    "struct",
                    "unsafe",
                    "while",
                    "true",
                    "false",
                }:
                    keyword_struct_fields[f"{fld.get('name')}:{fld.get('type')}"] += 1
        state = data.get("state") or {}
        for scope in ("global", "local", "box"):
            for entry in (state.get("keys") or {}).get(scope, {}).values():
                storage_types[f"keys.{scope}"]["keyType"][entry.get("keyType")] += 1
                storage_types[f"keys.{scope}"]["valueType"][entry.get("valueType")] += 1
            for entry in (state.get("maps") or {}).get(scope, {}).values():
                storage_types[f"maps.{scope}"]["keyType"][entry.get("keyType")] += 1
                storage_types[f"maps.{scope}"]["valueType"][entry.get("valueType")] += 1
        stats["global_keys"] += len((state.get("keys") or {}).get("global", {}))
        stats["box_keys"] += len((state.get("keys") or {}).get("box", {}))
        stats["box_maps"] += len((state.get("maps") or {}).get("box", {}))

        for method in data.get("methods") or []:
            stats["methods"] += 1
            method_key_sets[",".join(sorted(method.keys()))] += 1
            if "desc" in method:
                stats["method_desc"] += 1
            if "recommendations" in method:
                recommendations_present += 1
                if method["recommendations"]:
                    recommendations_nonempty += 1
            if "returns" in method:
                returns_key_sets[",".join(sorted(method["returns"].keys()))] += 1
                if "desc" in method["returns"]:
                    stats["return_desc"] += 1
                if "struct" in method["returns"]:
                    stats["method_returns_with_struct"] += 1
            for arg in method.get("args") or []:
                stats["method_args"] += 1
                arg_key_sets[",".join(sorted(arg.keys()))] += 1
                if "desc" in arg:
                    stats["arg_desc"] += 1
                if "struct" in arg:
                    stats["method_args_with_struct"] += 1
                if "defaultValue" in arg:
                    default_values += 1

        for event in data.get("events") or []:
            stats["events"] += 1
            event_key_sets[",".join(sorted(event.keys()))] += 1
            if "desc" in event:
                stats["event_desc"] += 1
            stats["event_args"] += len(event.get("args") or [])

    selected_by_category = Counter(case.category for case in cases)
    resolved_by_category = Counter(case.category for case in resolved_cases)
    report = {
        "mode": "report",
        "manifest": str(args.manifest),
        "selected": len(cases),
        "selected_by_category": dict(selected_by_category),
        "resolved": len(resolved_cases),
        "resolved_by_category": dict(resolved_by_category),
        "skipped": [
            {
                "id": case.id,
                "category": case.category,
                "reason": case.reference_status,
                "note": case.reference_note,
            }
            for case in skipped_cases
        ],
        "missing_references": [
            {"id": case.id, "category": case.category, "reason": case.reference_status, "note": note}
            for case, note in missing_references
        ],
        "self_check": {
            "passed": len(resolved_cases) - len(self_check_failures),
            "failed": self_check_failures,
        },
        "categories": categories,
        "arcs": dict(arcs),
        "bareActions": dict(bare_actions),
        "top_level_key_sets": dict(top_key_sets),
        "method_key_sets": dict(method_key_sets),
        "arg_key_sets": dict(arg_key_sets),
        "returns_key_sets": dict(returns_key_sets),
        "event_key_sets": dict(event_key_sets),
        "storage_types": {
            key: {kind: dict(counter) for kind, counter in value.items()}
            for key, value in storage_types.items()
        },
        "templateVariables": template_vars,
        "recommendations_present": recommendations_present,
        "recommendations_nonempty": recommendations_nonempty,
        "defaultValue_present": default_values,
        "contracts_with_scratchVariables": contracts_with_scratch_variables,
        "keyword_struct_fields": dict(keyword_struct_fields),
    }

    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print("ARC-56 reference audit")
        print(f"  manifest: {display_path(args.manifest)}")
        print(
            "  selected cases: "
            f"{report['selected']} "
            f"(akita={selected_by_category.get('akita', 0)}, "
            f"xgov={selected_by_category.get('xgov', 0)})"
        )
        print(
            "  resolved references: "
            f"{report['resolved']} "
            f"(akita={resolved_by_category.get('akita', 0)}, "
            f"xgov={resolved_by_category.get('xgov', 0)})"
        )
        if skipped_cases:
            print(
                f"  skipped (LogicSig/no ARC-56 reference): {len(skipped_cases)} "
                + ", ".join(case.id for case in skipped_cases)
            )
        if missing_references:
            print(f"  missing/invalid references: {len(missing_references)}")
            for case, note in missing_references:
                print(f"    {case.id}: {note}")
        else:
            print("  missing/invalid references: 0")
        print(
            "  self-check (reference vs itself): "
            f"{report['self_check']['passed']} passed, "
            f"{len(self_check_failures)} failed"
        )
        for failure in self_check_failures[:10]:
            print(f"    {failure['id']}: {failure['error']}")
        print()
        print("Reference field/type statistics:")
        for cat in TARGET_CATEGORIES:
            cs = categories.get(cat, {})
            if not cs.get("contracts"):
                continue
            print(
                f"  {cat}: {cs.get('contracts', 0)} contracts, "
                f"{cs.get('methods', 0)} methods, "
                f"{cs.get('method_args', 0)} args "
                f"({cs.get('method_args_with_struct', 0)} with struct), "
                f"{cs.get('method_returns_with_struct', 0)} struct returns, "
                f"{cs.get('structs', 0)} structs/{cs.get('struct_fields', 0)} fields, "
                f"{cs.get('events', 0)} events/{cs.get('event_args', 0)} args, "
                f"{cs.get('global_keys', 0)} global keys, "
                f"{cs.get('box_keys', 0)} box keys, "
                f"{cs.get('box_maps', 0)} box maps, "
                f"{cs.get('template_variables', 0)} template vars"
            )
        print(f"  arcs: {dict(arcs)}")
        print(f"  bareActions: {dict(bare_actions)}")
        print("  top-level key sets:")
        for keys, count in top_key_sets.items():
            print(f"    {count}x [{keys}]")
        print("  method key sets:")
        for keys, count in method_key_sets.items():
            print(f"    {count}x [{keys}]")
        print("  arg key sets:")
        for keys, count in arg_key_sets.items():
            print(f"    {count}x [{keys}]")
        print("  returns key sets:")
        for keys, count in returns_key_sets.items():
            print(f"    {count}x [{keys}]")
        print("  event key sets:")
        for keys, count in event_key_sets.items():
            print(f"    {count}x [{keys}]")
        print(
            "  desc presence: "
            f"contract={sum(c.get('contract_desc', 0) for c in categories.values())}/"
            f"{report['resolved']}, "
            f"method={sum(c.get('method_desc', 0) for c in categories.values())}/"
            f"{sum(c.get('methods', 0) for c in categories.values())}, "
            f"arg={sum(c.get('arg_desc', 0) for c in categories.values())}/"
            f"{sum(c.get('method_args', 0) for c in categories.values())}, "
            f"returns={sum(c.get('return_desc', 0) for c in categories.values())}/"
            f"{sum(c.get('methods', 0) for c in categories.values())}, "
            f"event={sum(c.get('event_desc', 0) for c in categories.values())}/"
            f"{sum(c.get('events', 0) for c in categories.values())}"
        )
        print(
            f"  method recommendations: present={recommendations_present}/"
            f"{sum(c.get('methods', 0) for c in categories.values())}, "
            f"nonempty={recommendations_nonempty}"
        )
        print(f"  method defaultValue present: {default_values}")
        print(f"  contracts with scratchVariables: {contracts_with_scratch_variables}")
        print(f"  templateVariables entries: {json.dumps(template_vars, sort_keys=True)}")
        if keyword_struct_fields:
            print(f"  keyword-like struct field names: {dict(keyword_struct_fields)}")
        print("  storage type distributions:")
        for location in sorted(storage_types):
            for kind in sorted(storage_types[location]):
                counter = storage_types[location][kind]
                limit = None if args.verbose else 12
                print(f"    {location}.{kind}: {format_counter(counter, limit)}")

    failures = len(missing_references) + len(self_check_failures)
    return 0 if failures == 0 else 1


def format_counter(counter: Counter[str] | dict[str, int], limit: Optional[int]) -> str:
    items = sorted(counter.items(), key=lambda item: (-item[1], str(item[0])))
    if limit is not None and len(items) > limit:
        shown = items[:limit]
        suffix = f", ... (+{len(items) - limit} more)"
    else:
        shown = items
        suffix = ""
    return "{" + ", ".join(f"{key!r}: {count}" for key, count in shown) + suffix + "}"


def display_path(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(ROOT))
    except Exception:  # noqa: BLE001
        return str(path)


def resolve_emitted_path(case: Case, args: argparse.Namespace) -> Path:
    crate = case.crate_name or case.id
    if args.emit_dir is not None:
        root = args.emit_dir
        candidate = root / case.id / f"{crate}.arc56.json"
        if candidate.exists():
            return candidate
        direct = root / f"{crate}.arc56.json"
        if direct.exists():
            return direct
        return candidate
    root = args.emit_root if args.emit_root is not None else DEFAULT_EMIT_ROOT
    return root / case.id / f"{crate}.arc56.json"


def compare_mode(cases: list[Case], args: argparse.Namespace) -> int:
    results: list[dict[str, Any]] = []
    category_summary: dict[str, dict[str, Any]] = {}
    skipped_cases: list[Case] = []
    missing_references: list[tuple[Case, str]] = []
    passed = failed = compared = missing_emitted = parse_errors = 0
    total_diffs = 0
    options = CompareOptions(ignore_desc=not args.strict_desc)

    def add_category(category: str, case_id: str) -> None:
        entry = category_summary.setdefault(category, {"diffs": 0, "cases": []})
        entry["diffs"] += 1
        if case_id not in entry["cases"]:
            entry["cases"].append(case_id)

    for case in cases:
        if case.reference_status == "logicsig-no-arc56":
            skipped_cases.append(case)
            results.append(
                {
                    "id": case.id,
                    "category": case.category,
                    "status": "skipped",
                    "reason": case.reference_status,
                    "note": case.reference_note,
                }
            )
            continue
        if case.reference_status != "resolved" or case.reference_path is None:
            missing_references.append((case, case.reference_note))
            results.append(
                {
                    "id": case.id,
                    "category": case.category,
                    "status": "missing-reference",
                    "reference": case.puya_approval,
                    "error": case.reference_note,
                }
            )
            continue
        emitted_path = resolve_emitted_path(case, args)
        if not emitted_path.exists():
            missing_emitted += 1
            results.append(
                {
                    "id": case.id,
                    "category": case.category,
                    "status": "missing-emitted",
                    "reference": display_path(case.reference_path),
                    "emitted": display_path(emitted_path),
                    "error": f"emitted artifact not found: {display_path(emitted_path)}",
                }
            )
            continue
        try:
            reference_data = json.loads(case.reference_path.read_text())
            emitted_data = json.loads(emitted_path.read_text())
        except Exception as exc:  # noqa: BLE001 - report any read/parse error
            parse_errors += 1
            results.append(
                {
                    "id": case.id,
                    "category": case.category,
                    "status": "parse-error",
                    "reference": display_path(case.reference_path),
                    "emitted": display_path(emitted_path),
                    "error": str(exc),
                }
            )
            continue
        compared += 1
        diffs = compare_docs(reference_data, emitted_data, options)
        total_diffs += len(diffs)
        for diff in diffs:
            add_category(diff.category, case.id)
        status = "pass" if not diffs else "fail"
        if diffs:
            failed += 1
        else:
            passed += 1
        result: dict[str, Any] = {
            "id": case.id,
            "category": case.category,
            "status": status,
            "reference": display_path(case.reference_path),
            "emitted": display_path(emitted_path),
            "diff_count": len(diffs),
        }
        if not (args.summary and args.json):
            result["diffs"] = [diff.to_dict() for diff in diffs]
        results.append(result)

    summary = {
        "selected": len(cases),
        "compared": compared,
        "passed": passed,
        "failed": failed,
        "skipped": len(skipped_cases),
        "missing_emitted": missing_emitted,
        "missing_reference": len(missing_references),
        "parse_errors": parse_errors,
        "total_diffs": total_diffs,
        "field_categories": {
            category: {"diffs": info["diffs"], "cases": info["cases"]}
            for category, info in sorted(category_summary.items())
        },
    }
    report = {
        "mode": "compare",
        "manifest": display_path(args.manifest),
        "emit_root": display_path(
            args.emit_root if args.emit_root is not None else DEFAULT_EMIT_ROOT
        ),
        "emit_dir": display_path(args.emit_dir) if args.emit_dir is not None else None,
        "summary": summary,
        "cases": results,
        "skipped": [
            {
                "id": case.id,
                "category": case.category,
                "reason": case.reference_status,
                "note": case.reference_note,
            }
            for case in skipped_cases
        ],
        "missing_references": [
            {"id": case.id, "category": case.category, "note": note}
            for case, note in missing_references
        ],
    }

    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print("ARC-56 semantic comparison")
        print(f"  manifest: {display_path(args.manifest)}")
        if args.emit_dir is not None:
            print(f"  emit dir: {display_path(args.emit_dir)}")
        else:
            print(
                "  emit root: "
                + display_path(
                    args.emit_root if args.emit_root is not None else DEFAULT_EMIT_ROOT
                )
            )
        print(
            "  cases: "
            f"selected={summary['selected']} compared={summary['compared']} "
            f"passed={summary['passed']} failed={summary['failed']} "
            f"skipped={summary['skipped']} missing_emitted={summary['missing_emitted']} "
            f"missing_reference={summary['missing_reference']} "
            f"parse_errors={summary['parse_errors']}"
        )
        if skipped_cases:
            print(
                "  skipped LogicSig/no-reference cases: "
                + ", ".join(case.id for case in skipped_cases)
            )
        if summary["field_categories"]:
            print("  diffs by field category:")
            for category, info in summary["field_categories"].items():
                print(
                    f"    {category}: {info['diffs']} in "
                    f"{len(info['cases'])} case(s)"
                )
        else:
            print("  diffs by field category: none")
        if missing_references:
            print("  missing references:")
            for case, note in missing_references:
                print(f"    {case.id}: {note}")
        if args.summary:
            if missing_emitted:
                print("  missing emitted artifacts:")
                for result in results:
                    if result.get("status") == "missing-emitted":
                        print(f"    {result['id']}: {result['emitted']}")
            if failed:
                print("  failed cases: " + ", ".join(
                    result["id"] for result in results if result.get("status") == "fail"
                ))
        else:
            if args.verbose:
                for result in results:
                    if result.get("status") == "pass":
                        print(f"PASS {result['id']} [{result['category']}]")
            if missing_emitted:
                print("  missing emitted artifacts:")
                for result in results:
                    if result.get("status") == "missing-emitted":
                        print(f"    {result['id']}: {result['emitted']}")
            for result in results:
                if result.get("status") in ("missing-emitted", "skipped"):
                    continue
                if result.get("status") == "pass":
                    continue
                if result.get("status") in ("missing-reference", "parse-error"):
                    print(
                        f"{result['status'].upper()} {result['id']} "
                        f"[{result['category']}]: {result.get('error', '')}"
                    )
                    continue
                print(f"FAIL {result['id']} [{result['category']}] ({result['diff_count']} diffs)")
                for diff in result.get("diffs", []):
                    expected = compact(diff["expected"])
                    actual = compact(diff["actual"])
                    message = f" ({diff['message']})" if diff["message"] else ""
                    print(
                        f"  [{diff['category']}] {diff['path']}: "
                        f"expected {expected}, got {actual}{message}"
                    )

    any_error = bool(
        failed
        or missing_emitted
        or missing_references
        or parse_errors
    )
    return 1 if any_error else 0


def _self_check_method(
    name: str,
    *,
    args: Optional[list[dict[str, Any]]] = None,
    returns: Optional[dict[str, Any]] = None,
    readonly: bool = False,
) -> dict[str, Any]:
    return {
        "name": name,
        "args": [{"type": "uint64", "name": "x"}] if args is None else args,
        "returns": {"type": "void"} if returns is None else returns,
        "actions": {"create": [], "call": ["NoOp"]},
        "readonly": readonly,
        "events": [],
        "recommendations": {},
    }


def _self_check_doc(methods: list[Any]) -> dict[str, Any]:
    return {
        "name": "ComparatorSelfCheck",
        "arcs": [22, 28],
        "methods": methods,
        "bareActions": {"create": [], "call": []},
        "structs": {},
        "state": {"schema": {}, "keys": {}, "maps": {}},
        "events": [],
        "templateVariables": {},
        "scratchVariables": {},
    }


def run_self_checks() -> int:
    failures: list[str] = []
    passed = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal passed
        if ok:
            passed += 1
            print(f"SELF-CHECK PASS: {name}")
        else:
            failures.append(name)
            suffix = f" ({detail})" if detail else ""
            print(f"SELF-CHECK FAIL: {name}{suffix}")

    def expect_equal(name: str, reference: Any, emitted: Any) -> None:
        diffs = compare_docs(reference, emitted, CompareOptions())
        detail = json.dumps([d.to_dict() for d in diffs[:5]], sort_keys=True)
        check(name, not diffs, detail)

    def expect_diff(
        name: str,
        reference: Any,
        emitted: Any,
        *,
        path_contains: Optional[str] = None,
        message_contains: Optional[str] = None,
    ) -> None:
        diffs = compare_docs(reference, emitted, CompareOptions())
        ok = bool(diffs)
        if ok and path_contains is not None:
            ok = any(path_contains in diff.path for diff in diffs)
        if ok and message_contains is not None:
            ok = any(message_contains in diff.message for diff in diffs)
        detail = json.dumps([d.to_dict() for d in diffs[:5]], sort_keys=True)
        check(name, ok, detail)

    alpha = _self_check_method("alpha")
    beta = _self_check_method(
        "beta",
        args=[{"type": "byte[]", "name": "payload"}],
        returns={"type": "uint64"},
    )

    expect_equal(
        "reordered methods compare equal",
        _self_check_doc([alpha, beta]),
        _self_check_doc([beta, alpha]),
    )
    overload_u64 = _self_check_method("newRaffle")
    overload_bytes = _self_check_method(
        "newRaffle",
        args=[{"type": "byte[]", "name": "payload"}],
        returns={"type": "uint64"},
    )
    expect_equal(
        "reordered distinct same-name overloads compare equal",
        _self_check_doc([overload_u64, overload_bytes]),
        _self_check_doc([overload_bytes, overload_u64]),
    )
    expect_diff(
        "changed one same-name overload fails",
        _self_check_doc([overload_u64, overload_bytes]),
        _self_check_doc(
            [
                overload_u64,
                _self_check_method(
                    "newRaffle",
                    args=[{"type": "byte[]", "name": "payload"}],
                    returns={"type": "byte[]"},
                ),
            ]
        ),
        path_contains="methods.newRaffle",
    )
    expect_diff(
        "identical duplicate in reference fails even when matched",
        _self_check_doc([overload_u64, overload_u64]),
        _self_check_doc([overload_u64, overload_u64]),
        path_contains="methods.newRaffle",
        message_contains="duplicate method name in reference JSON",
    )
    expect_diff(
        "identical duplicate in emitted fails even when matched",
        _self_check_doc([overload_u64, overload_u64]),
        _self_check_doc([overload_u64, overload_u64]),
        path_contains="methods.newRaffle",
        message_contains="duplicate method name in emitted JSON",
    )
    expect_diff(
        "missing method overload fails",
        _self_check_doc([overload_u64, overload_bytes]),
        _self_check_doc([overload_u64]),
        path_contains="methods.newRaffle",
        message_contains="overload",
    )
    expect_diff(
        "extra method overload fails",
        _self_check_doc([overload_u64]),
        _self_check_doc([overload_u64, overload_bytes]),
        path_contains="methods.newRaffle",
        message_contains="overload",
    )
    expect_diff(
        "changed method object fails",
        _self_check_doc([alpha]),
        _self_check_doc([_self_check_method("alpha", returns={"type": "uint64"})]),
        path_contains="methods.alpha.returns",
    )
    expect_diff(
        "changed method args order fails",
        _self_check_doc(
            [
                _self_check_method(
                    "swap",
                    args=[
                        {"type": "uint64", "name": "first"},
                        {"type": "uint64", "name": "second"},
                    ],
                )
            ]
        ),
        _self_check_doc(
            [
                _self_check_method(
                    "swap",
                    args=[
                        {"type": "uint64", "name": "second"},
                        {"type": "uint64", "name": "first"},
                    ],
                )
            ]
        ),
        path_contains="methods.swap.args",
    )
    expect_diff(
        "duplicate method name in reference fails",
        _self_check_doc([alpha, alpha]),
        _self_check_doc([alpha]),
        path_contains="methods.alpha",
        message_contains="duplicate method name in reference JSON",
    )
    expect_diff(
        "duplicate method name in emitted fails",
        _self_check_doc([alpha]),
        _self_check_doc([alpha, alpha]),
        path_contains="methods.alpha",
        message_contains="duplicate method name in emitted JSON",
    )
    expect_diff(
        "missing method name fails",
        _self_check_doc([alpha, beta]),
        _self_check_doc([alpha]),
        path_contains="methods.beta",
        message_contains="missing method",
    )
    expect_diff(
        "extra method name fails",
        _self_check_doc([alpha]),
        _self_check_doc([alpha, beta]),
        path_contains="methods.beta",
        message_contains="unexpected method",
    )
    expect_diff(
        "non-object method entry is reported",
        _self_check_doc([alpha, "not-an-object"]),
        _self_check_doc([alpha]),
        message_contains="non-object method entry in reference JSON",
    )
    expect_diff(
        "method entry missing name is reported",
        _self_check_doc([alpha, {"args": []}]),
        _self_check_doc([alpha]),
        message_contains="method entry missing string 'name' in reference JSON",
    )
    ref_structs = _self_check_doc([alpha])
    ref_structs["structs"] = {
        "Pair": [
            {"name": "first", "type": "uint64"},
            {"name": "second", "type": "uint64"},
        ]
    }
    emit_structs = _self_check_doc([alpha])
    emit_structs["structs"] = {
        "Pair": list(reversed(ref_structs["structs"]["Pair"]))
    }
    expect_diff(
        "struct field order remains strict",
        ref_structs,
        emit_structs,
        path_contains="structs.Pair",
    )

    print(f"SELF-CHECK SUMMARY: {passed} passed, {len(failures)} failed")
    return 0 if not failures else 1


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Compare emitted Akita/xGov ARC-56 artifacts against reference "
            ".arc56.json files, or audit the reference artifacts. Method arrays "
            "are matched by ABI name (array order ignored), including distinct "
            "same-name overloads; identical duplicate method objects, overload "
            "count mismatches, changed method objects/argument/return order, and "
            "struct field order differences fail."
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "Examples:\n"
            "  arc56_compare.py --report\n"
            "  arc56_compare.py --self-check\n"
            "  arc56_compare.py --emit-root target/test-out/puya_parity\n"
            "  arc56_compare.py --filter xgov_registry --json\n"
            "  arc56_compare.py --filter akita_staking_pool,xgov_council --summary\n"
        ),
    )
    parser.add_argument(
        "--manifest",
        type=Path,
        default=DEFAULT_MANIFEST,
        help=f"manifest TSV path (default: {display_path(DEFAULT_MANIFEST)})",
    )
    parser.add_argument(
        "--emit-root",
        type=Path,
        default=None,
        help=(
            "directory containing per-case emitted artifacts as "
            "<id>/<crate>.arc56.json "
            f"(default: {display_path(DEFAULT_EMIT_ROOT)})"
        ),
    )
    parser.add_argument(
        "--emit-dir",
        type=Path,
        default=None,
        help=(
            "explicit directory to search for emitted artifacts: first "
            "<dir>/<id>/<crate>.arc56.json, then <dir>/<crate>.arc56.json"
        ),
    )
    parser.add_argument(
        "--filter",
        action="append",
        default=[],
        help=(
            "substring filter on case id/category/rust path; may be repeated "
            "or comma-separated"
        ),
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="emit the machine-readable JSON report to stdout",
    )
    parser.add_argument(
        "--summary",
        action="store_true",
        help="print only the summary (and omit per-diff details)",
    )
    parser.add_argument(
        "--report",
        action="store_true",
        help="audit reference artifact resolution and field/type conventions",
    )
    parser.add_argument(
        "--self-check",
        action="store_true",
        help=(
            "run synthetic comparator self-checks (order-insensitive methods/"
            "overloads, strict method/args order, identical duplicates, "
            "missing/extra names and overload counts) and exit"
        ),
    )
    parser.add_argument(
        "--strict-desc",
        action="store_true",
        help="also compare optional desc fields (ignored by default)",
    )
    parser.add_argument(
        "--verbose",
        "-v",
        action="store_true",
        help="include passed cases and full reference type distributions",
    )
    return parser


def main(argv: Optional[list[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.self_check:
        return run_self_checks()
    manifest_path = args.manifest
    if not manifest_path.is_absolute():
        manifest_path = Path.cwd() / manifest_path
    if not manifest_path.exists():
        parser.error(f"manifest not found: {manifest_path}")
    args.manifest = manifest_path
    try:
        all_cases = parse_manifest(manifest_path)
    except Exception as exc:  # noqa: BLE001
        print(f"error: failed to parse manifest: {exc}", file=sys.stderr)
        return 2
    manifest_dir = manifest_path.parent
    target_cases = [case for case in all_cases if case.category in TARGET_CATEGORIES]
    for case in target_cases:
        case.crate_name = parse_crate_name(case, manifest_dir)
        ref, status, note = resolve_reference(case, DEFAULT_REFERENCES_BASE)
        case.reference_path = ref
        case.reference_status = status
        case.reference_note = note
    cases = select_cases(target_cases, args.filter)
    if not cases:
        print("error: no akita/xgov manifest cases matched the selection", file=sys.stderr)
        return 2
    if args.report:
        return reference_audit(cases, args)
    return compare_mode(cases, args)


if __name__ == "__main__":
    sys.exit(main())
