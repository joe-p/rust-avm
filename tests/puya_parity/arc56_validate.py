#!/usr/bin/env python3
"""Validate emitted ARC-56 JSON documents against ARC-56 schema/type rules.

Usage:
    arc56_validate.py <file-or-directory> [...]
    arc56_validate.py --emit-root <file-or-directory>

Directories are searched recursively for ``*.arc56.json`` artifacts. The validator
uses only the Python standard library and exits non-zero if any artifact is invalid,
printing every error with the artifact path and JSON field path.
"""

from __future__ import annotations

import argparse
import base64
import binascii
import json
import re
import sys
from pathlib import Path
from typing import Any

AVM_TYPES = frozenset({"AVMUint64", "AVMString", "AVMBytes"})
SIMPLE_ABI_TYPES = frozenset(
    {
        "bool",
        "string",
        "address",
        "account",
        "application",
        "asset",
        "pay",
        "keyreg",
        "acfg",
        "axfer",
        "afrz",
        "appl",
        "txn",
    }
)
UINT_RE = re.compile(r"^uint([0-9]+)$")
UFIXED_RE = re.compile(r"^ufixed([0-9]+)x([0-9]+)$")
IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# ARC-56 StructName lexical shape (optionally module/crate qualified). Emitted template
# variables can reference a struct that is not otherwise reachable in `structs`.
STRUCT_NAME_RE = re.compile(
    r"^(?:[A-Za-z_][A-Za-z0-9_]*::)*[A-Z][A-Za-z0-9_]*$"
)


class AbiTypeError(ValueError):
    pass


class AbiTypeParser:
    """Recursive-descent parser for canonical ARC-4 ABI type strings."""

    def __init__(self, text: str) -> None:
        self.text = text
        self.pos = 0

    def parse(self) -> str:
        if not self.text:
            raise AbiTypeError("empty ABI type")
        ty = self.parse_type()
        if self.pos != len(self.text):
            raise AbiTypeError(
                f"unexpected trailing input {self.text[self.pos:]!r} at offset {self.pos}"
            )
        return ty

    def peek(self) -> str:
        return self.text[self.pos] if self.pos < len(self.text) else ""

    def expect(self, char: str) -> None:
        if self.peek() != char:
            found = self.peek() or "end of input"
            raise AbiTypeError(
                f"expected {char!r} at offset {self.pos}, found {found!r}"
            )
        self.pos += 1

    def parse_type(self) -> str:
        if self.peek() == "(":
            self.pos += 1
            if self.peek() == ")":
                raise AbiTypeError("empty tuple type is not a valid ABI type")
            elements = [self.parse_type()]
            while self.peek() == ",":
                self.pos += 1
                if self.peek() == ")":
                    raise AbiTypeError("trailing comma in tuple type")
                elements.append(self.parse_type())
            self.expect(")")
            base = "(" + ",".join(elements) + ")"
        else:
            base = self.parse_base()
        return self.parse_array_suffixes(base)

    def parse_identifier(self) -> str:
        match = IDENT_RE.match(self.text, self.pos)
        if not match:
            found = self.peek() or "end of input"
            raise AbiTypeError(f"expected type name at offset {self.pos}, found {found!r}")
        ident = match.group(0)
        self.pos = match.end()
        return ident

    def parse_base(self) -> str:
        ident = self.parse_identifier()
        if ident == "byte":
            # ARC-4 has no bare `byte`; it must be `byte[N]` or `byte[]`.
            if self.peek() != "[":
                raise AbiTypeError("bare 'byte' is not a valid ABI type; use byte[N] or byte[]")
            # Leave the bracket for parse_array_suffixes, but ensure it is present.
            return "byte"
        if ident in SIMPLE_ABI_TYPES:
            return ident
        match = UINT_RE.match(ident)
        if match:
            digits = match.group(1)
            bits = int(digits)
            if bits < 8 or bits > 512 or bits % 8 != 0 or digits != str(bits):
                raise AbiTypeError(
                    f"invalid uint width in {ident!r}; expected uint8..uint512 in steps of 8"
                )
            return f"uint{bits}"
        match = UFIXED_RE.match(ident)
        if match:
            bits_digits, decimals_digits = match.group(1), match.group(2)
            bits, decimals = int(bits_digits), int(decimals_digits)
            if bits < 8 or bits > 512 or bits % 8 != 0 or bits_digits != str(bits):
                raise AbiTypeError(
                    f"invalid ufixed bit width in {ident!r}; expected 8..512 in steps of 8"
                )
            if decimals < 1 or decimals > 160 or decimals_digits != str(decimals):
                raise AbiTypeError(
                    f"invalid ufixed decimals in {ident!r}; expected 1..160 without leading zeros"
                )
            return f"ufixed{bits}x{decimals}"
        raise AbiTypeError(
            f"unknown ABI type {ident!r} (bare struct names are not valid ABI types)"
        )

    def parse_array_suffixes(self, base: str) -> str:
        ty = base
        saw_byte_array = False
        while self.peek() == "[":
            self.pos += 1
            start = self.pos
            while self.peek().isdigit():
                self.pos += 1
            digits = self.text[start : self.pos]
            self.expect("]")
            if digits:
                if len(digits) > 1 and digits.startswith("0"):
                    raise AbiTypeError(f"array length {digits!r} has leading zeros")
                # A fixed length of zero is accepted for storage metadata compatibility
                # (e.g. raw empty byte payloads), but still must be canonical digits.
                ty = f"{ty}[{digits}]"
            else:
                ty = f"{ty}[]"
            if base == "byte":
                saw_byte_array = True
        if base == "byte" and not saw_byte_array:
            raise AbiTypeError("bare 'byte' is not a valid ABI type; use byte[N] or byte[]")
        return ty


def is_abi_type(text: Any) -> tuple[bool, str]:
    if not isinstance(text, str) or not text:
        return False, "type must be a non-empty string"
    try:
        parser = AbiTypeParser(text)
        parsed = parser.parse()
    except AbiTypeError as exc:
        return False, str(exc)
    # The parser rejects whitespace/non-canonical digit spellings, so a successful
    # parse should reproduce the input exactly. This guards against normalization drift.
    if parsed != text:
        return False, f"non-canonical ABI type {text!r} (canonical form is {parsed!r})"
    return True, ""


def is_base64(text: Any) -> bool:
    if not isinstance(text, str):
        return False
    try:
        base64.b64decode(text, validate=True)
    except (binascii.Error, ValueError):
        return False
    return True


class Validator:
    def __init__(self) -> None:
        self.errors: list[str] = []
        self.structs: dict[str, Any] = {}
        self.struct_expansions: dict[str, str | None] = {}

    def err(self, path: str, message: str) -> None:
        self.errors.append(f"{path}: {message}" if path else message)

    def require_object(self, value: Any, path: str) -> bool:
        if not isinstance(value, dict):
            self.err(path, f"expected object, got {type_name(value)}")
            return False
        return True

    def require_list(self, value: Any, path: str) -> bool:
        if not isinstance(value, list):
            self.err(path, f"expected list, got {type_name(value)}")
            return False
        return True

    def require_string(self, value: Any, path: str) -> bool:
        if not isinstance(value, str):
            self.err(path, f"expected string, got {type_name(value)}")
            return False
        return True

    def validate(self, doc: Any) -> bool:
        if not isinstance(doc, dict):
            self.err("$", f"top-level JSON value must be an object, got {type_name(doc)}")
            return False

        for key in (
            "arcs",
            "name",
            "methods",
            "structs",
            "state",
            "bareActions",
            "events",
            "templateVariables",
        ):
            if key not in doc:
                self.err(key, "missing required top-level field")

        if "desc" in doc:
            self.require_string(doc["desc"], "desc")

        if "arcs" in doc:
            arcs = doc["arcs"]
            if self.require_list(arcs, "arcs"):
                for idx, arc in enumerate(arcs):
                    if not isinstance(arc, int) or isinstance(arc, bool):
                        self.err(f"arcs[{idx}]", f"expected integer ARC number, got {type_name(arc)}")

        if "name" in doc:
            self.require_string(doc["name"], "name")

        # Validate structs first so method/event/storage references can resolve them.
        if "structs" in doc:
            self.validate_structs(doc["structs"])
        else:
            self.structs = {}

        if "methods" in doc:
            self.validate_methods(doc["methods"])

        if "state" in doc:
            self.validate_state(doc["state"])

        if "bareActions" in doc:
            self.validate_bare_actions(doc["bareActions"])

        if "events" in doc:
            self.validate_events(doc["events"], "events")

        if "templateVariables" in doc:
            self.validate_template_variables(doc["templateVariables"])

        # Build-specific/unknown top-level fields (byteCode, source, sourceInfo,
        # compilerInfo, networks, scratchVariables, etc.) are intentionally ignored.
        return not self.errors

    def validate_structs(self, structs: Any) -> None:
        if not self.require_object(structs, "structs"):
            self.structs = {}
            return
        self.structs = structs
        seen_names: set[str] = set()
        for struct_name, fields in structs.items():
            base = f"structs.{struct_name}"
            if not struct_name:
                self.err("structs", "struct name must be non-empty")
            self.require_list(fields, base)
            if not isinstance(fields, list):
                continue
            for idx, field in enumerate(fields):
                field_path = f"{base}[{idx}]"
                if not self.require_object(field, field_path):
                    continue
                if "name" not in field:
                    self.err(f"{field_path}.name", "missing required field name")
                else:
                    self.require_string(field["name"], f"{field_path}.name")
                if "type" not in field:
                    self.err(f"{field_path}.type", "missing required field type")
                    continue
                ftype = field["type"]
                if not self.require_string(ftype, f"{field_path}.type"):
                    continue
                if ftype in structs:
                    # Direct struct-name reference; resolution is checked by the cycle/ref pass.
                    continue
                ok, detail = is_abi_type(ftype)
                if not ok:
                    # Detect likely unresolved bare struct references more clearly.
                    if re.match(r"^[A-Za-z_][A-Za-z0-9_:]*$", ftype):
                        self.err(
                            f"{field_path}.type",
                            f"unknown struct reference or invalid ABI type {ftype!r}: {detail}",
                        )
                    else:
                        self.err(f"{field_path}.type", f"invalid ABI type {ftype!r}: {detail}")
            seen_names.add(struct_name)

        # Detect direct-reference cycles and precompute canonical expansions.
        visiting: list[str] = []
        done: set[str] = set()
        reported_cycles: set[tuple[str, ...]] = set()

        def visit(name: str) -> None:
            if name in done:
                return
            if name in visiting:
                cycle_start = visiting.index(name)
                cycle = tuple(visiting[cycle_start:] + [name])
                if cycle not in reported_cycles:
                    reported_cycles.add(cycle)
                    self.err(
                        f"structs.{name}",
                        "cyclic struct reference: " + " -> ".join(cycle),
                    )
                return
            fields = structs.get(name)
            if not isinstance(fields, list):
                done.add(name)
                return
            visiting.append(name)
            for field in fields:
                if not isinstance(field, dict):
                    continue
                ftype = field.get("type")
                if isinstance(ftype, str) and ftype in structs:
                    visit(ftype)
            visiting.pop()
            done.add(name)

        for struct_name in structs:
            visit(struct_name)

    def expansion(self, struct_name: str, stack: tuple[str, ...] = ()) -> str | None:
        if struct_name in self.struct_expansions:
            return self.struct_expansions[struct_name]
        if struct_name in stack:
            self.err(
                f"structs.{struct_name}",
                "cyclic struct reference: " + " -> ".join(stack + (struct_name,)),
            )
            self.struct_expansions[struct_name] = None
            return None
        fields = self.structs.get(struct_name)
        if not isinstance(fields, list):
            self.struct_expansions[struct_name] = None
            return None
        parts: list[str] = []
        for field in fields:
            if not isinstance(field, dict):
                self.struct_expansions[struct_name] = None
                return None
            ftype = field.get("type")
            if not isinstance(ftype, str):
                self.struct_expansions[struct_name] = None
                return None
            if ftype in self.structs:
                nested = self.expansion(ftype, stack + (struct_name,))
                if nested is None:
                    self.struct_expansions[struct_name] = None
                    return None
                parts.append(nested)
            else:
                ok, _ = is_abi_type(ftype)
                if not ok:
                    self.struct_expansions[struct_name] = None
                    return None
                parts.append(ftype)
        expansion = "(" + ",".join(parts) + ")"
        self.struct_expansions[struct_name] = expansion
        return expansion

    def validate_typed_ref(
        self,
        obj: Any,
        path: str,
        *,
        allow_void: bool = False,
    ) -> None:
        if not self.require_object(obj, path):
            return
        if "type" not in obj:
            self.err(f"{path}.type", "missing required field type")
            return
        ty = obj["type"]
        if not self.require_string(ty, f"{path}.type"):
            return
        if not ty:
            self.err(f"{path}.type", "type must be non-empty")
            return

        if "desc" in obj:
            self.require_string(obj["desc"], f"{path}.desc")

        if "struct" in obj:
            struct_name = obj["struct"]
            if not isinstance(struct_name, str) or not struct_name:
                self.err(
                    f"{path}.struct",
                    f"expected non-empty struct name string, got {type_name(struct_name)}",
                )
                return
            if struct_name not in self.structs:
                self.err(
                    f"{path}.struct",
                    f"unknown struct {struct_name!r} (not present in top-level structs)",
                )
                return
            if ty == "void":
                self.err(f"{path}.type", "'void' cannot be annotated with a struct reference")
                return
            expected = self.expansion(struct_name)
            if expected is None:
                self.err(
                    f"{path}.type",
                    f"cannot expand struct {struct_name!r}; struct definition is invalid",
                )
                return
            if ty != expected:
                self.err(
                    f"{path}.type",
                    f"type {ty!r} does not match canonical ABI expansion {expected!r} "
                    f"of struct {struct_name!r}",
                )
            return

        if allow_void and ty == "void":
            return
        if ty in self.structs:
            self.err(
                f"{path}.type",
                f"bare struct name {ty!r} is not a canonical ABI type; emit an expanded "
                f"tuple and a 'struct' field instead",
            )
            return
        ok, detail = is_abi_type(ty)
        if not ok:
            self.err(f"{path}.type", f"invalid canonical ABI type {ty!r}: {detail}")

    def validate_events(self, events: Any, path: str) -> None:
        if not self.require_list(events, path):
            return
        for idx, event in enumerate(events):
            event_path = f"{path}[{idx}]"
            if not self.require_object(event, event_path):
                continue
            if "name" not in event:
                self.err(f"{event_path}.name", "missing required event name")
            else:
                self.require_string(event["name"], f"{event_path}.name")
            if "desc" in event:
                self.require_string(event["desc"], f"{event_path}.desc")
            if "args" not in event:
                self.err(f"{event_path}.args", "missing required event args list")
                continue
            args = event["args"]
            if not self.require_list(args, f"{event_path}.args"):
                continue
            for arg_idx, arg in enumerate(args):
                arg_path = f"{event_path}.args[{arg_idx}]"
                if not self.require_object(arg, arg_path):
                    continue
                if "name" not in arg:
                    self.err(f"{arg_path}.name", "missing required event argument name")
                else:
                    self.require_string(arg["name"], f"{arg_path}.name")
                self.validate_typed_ref(arg, arg_path)

    def validate_methods(self, methods: Any) -> None:
        if not self.require_list(methods, "methods"):
            return
        for idx, method in enumerate(methods):
            base = f"methods[{idx}]"
            if not self.require_object(method, base):
                continue
            if "name" not in method:
                self.err(f"{base}.name", "missing required method name")
            else:
                self.require_string(method["name"], f"{base}.name")
            if "desc" in method:
                self.require_string(method["desc"], f"{base}.desc")

            if "args" not in method:
                self.err(f"{base}.args", "missing required method args list")
            elif self.require_list(method["args"], f"{base}.args"):
                for arg_idx, arg in enumerate(method["args"]):
                    arg_path = f"{base}.args[{arg_idx}]"
                    if not self.require_object(arg, arg_path):
                        continue
                    if "name" not in arg:
                        self.err(f"{arg_path}.name", "missing required argument name")
                    else:
                        self.require_string(arg["name"], f"{arg_path}.name")
                    if "defaultValue" in arg and not isinstance(arg["defaultValue"], dict):
                        self.err(
                            f"{arg_path}.defaultValue",
                            f"expected object, got {type_name(arg['defaultValue'])}",
                        )
                    self.validate_typed_ref(arg, arg_path)

            if "returns" not in method:
                self.err(f"{base}.returns", "missing required method returns object")
            else:
                self.validate_typed_ref(method["returns"], f"{base}.returns", allow_void=True)

            if "actions" not in method:
                self.err(f"{base}.actions", "missing required method actions object")
            else:
                actions = method["actions"]
                if self.require_object(actions, f"{base}.actions"):
                    for action_key in ("create", "call"):
                        action_path = f"{base}.actions.{action_key}"
                        if action_key not in actions:
                            self.err(action_path, "missing required action list")
                            continue
                        action_list = actions[action_key]
                        if self.require_list(action_list, action_path):
                            for action_idx, action in enumerate(action_list):
                                if not isinstance(action, str):
                                    self.err(
                                        f"{action_path}[{action_idx}]",
                                        f"expected string action, got {type_name(action)}",
                                    )

            if "readonly" not in method:
                self.err(f"{base}.readonly", "missing required readonly boolean")
            elif not isinstance(method["readonly"], bool):
                self.err(
                    f"{base}.readonly",
                    f"expected boolean, got {type_name(method['readonly'])}",
                )

            if "recommendations" not in method:
                self.err(f"{base}.recommendations", "missing required recommendations object")
            else:
                self.require_object(method["recommendations"], f"{base}.recommendations")

            if "events" not in method:
                self.err(f"{base}.events", "missing required method events list")
            else:
                self.validate_events(method["events"], f"{base}.events")

    def validate_base64(self, value: Any, path: str) -> None:
        if not self.require_string(value, path):
            return
        if not is_base64(value):
            self.err(path, f"value {value!r} is not valid canonical base64")

    def validate_storage_type(self, value: Any, path: str) -> None:
        if not self.require_string(value, path):
            return
        if not value:
            self.err(path, "storage type must be non-empty")
            return
        if value in AVM_TYPES:
            return
        if value in self.structs:
            return
        ok, detail = is_abi_type(value)
        if not ok:
            self.err(
                path,
                f"invalid storage type {value!r} (expected ABI type, "
                f"AVMUint64/AVMString/AVMBytes, or a struct name in structs): {detail}",
            )

    def validate_state(self, state: Any) -> None:
        if not self.require_object(state, "state"):
            return

        if "schema" not in state:
            self.err("state.schema", "missing required state schema object")
        elif self.require_object(state["schema"], "state.schema"):
            schema = state["schema"]
            for scope in ("global", "local"):
                scope_path = f"state.schema.{scope}"
                if scope not in schema:
                    self.err(scope_path, "missing required schema scope")
                    continue
                sizes = schema[scope]
                if not self.require_object(sizes, scope_path):
                    continue
                for kind in ("ints", "bytes"):
                    kind_path = f"{scope_path}.{kind}"
                    if kind not in sizes:
                        self.err(kind_path, "missing required schema count")
                        continue
                    count = sizes[kind]
                    if (
                        not isinstance(count, int)
                        or isinstance(count, bool)
                        or count < 0
                    ):
                        self.err(
                            kind_path,
                            f"expected nonnegative integer, got {type_name(count)} {count!r}",
                        )

        for section in ("keys", "maps"):
            section_path = f"state.{section}"
            if section not in state:
                self.err(section_path, f"missing required state {section} object")
                continue
            entries_by_scope = state[section]
            if not self.require_object(entries_by_scope, section_path):
                continue
            for scope in ("global", "local", "box"):
                scope_path = f"{section_path}.{scope}"
                if scope not in entries_by_scope:
                    self.err(scope_path, f"missing required {section} scope object")
                    continue
                entries = entries_by_scope[scope]
                if not self.require_object(entries, scope_path):
                    continue
                for name, entry in entries.items():
                    entry_path = f"{scope_path}.{name}"
                    if not self.require_object(entry, entry_path):
                        continue
                    if "desc" in entry:
                        self.require_string(entry["desc"], f"{entry_path}.desc")
                    if section == "keys":
                        if "key" not in entry:
                            self.err(f"{entry_path}.key", "missing required storage key")
                        else:
                            self.validate_base64(entry["key"], f"{entry_path}.key")
                        if "keyType" not in entry:
                            self.err(f"{entry_path}.keyType", "missing required keyType")
                        else:
                            key_type = entry["keyType"]
                            if not isinstance(key_type, str) or key_type not in {
                                "AVMString",
                                "AVMBytes",
                            }:
                                self.err(
                                    f"{entry_path}.keyType",
                                    f"expected 'AVMString' or 'AVMBytes', got {key_type!r}",
                                )
                        if "valueType" not in entry:
                            self.err(f"{entry_path}.valueType", "missing required valueType")
                        else:
                            self.validate_storage_type(
                                entry["valueType"], f"{entry_path}.valueType"
                            )
                    else:
                        if "prefix" not in entry:
                            self.err(f"{entry_path}.prefix", "missing required map prefix")
                        else:
                            self.validate_base64(entry["prefix"], f"{entry_path}.prefix")
                        for field in ("keyType", "valueType"):
                            field_path = f"{entry_path}.{field}"
                            if field not in entry:
                                self.err(field_path, f"missing required {field}")
                            else:
                                self.validate_storage_type(entry[field], field_path)

    def validate_bare_actions(self, bare: Any) -> None:
        if not self.require_object(bare, "bareActions"):
            return
        for key in ("create", "call"):
            path = f"bareActions.{key}"
            if key not in bare:
                self.err(path, "missing required bare action list")
                continue
            if not self.require_list(bare[key], path):
                continue
            for idx, action in enumerate(bare[key]):
                if not isinstance(action, str):
                    self.err(f"{path}[{idx}]", f"expected string action, got {type_name(action)}")

    def validate_template_variables(self, tvars: Any) -> None:
        if not self.require_object(tvars, "templateVariables"):
            return
        for name, entry in tvars.items():
            base = f"templateVariables.{name}"
            if not self.require_object(entry, base):
                continue
            if "type" not in entry:
                self.err(f"{base}.type", "missing required template variable type")
                continue
            tv_type = entry["type"]
            type_path = f"{base}.type"
            if not self.require_string(tv_type, type_path):
                pass
            elif not tv_type:
                self.err(type_path, "template variable type must be non-empty")
            elif tv_type in AVM_TYPES or tv_type in self.structs:
                pass
            else:
                ok, detail = is_abi_type(tv_type)
                if not ok and not STRUCT_NAME_RE.match(tv_type):
                    self.err(
                        type_path,
                        f"invalid template variable type {tv_type!r} (expected ABI type, "
                        f"AVMUint64/AVMString/AVMBytes, or a struct name): {detail}",
                    )
            if "desc" in entry:
                self.require_string(entry["desc"], f"{base}.desc")


def type_name(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, int):
        return "integer"
    if isinstance(value, float):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "list"
    if isinstance(value, dict):
        return "object"
    return type(value).__name__


def collect_artifacts(inputs: list[str]) -> tuple[list[Path], list[str]]:
    files: list[Path] = []
    errors: list[str] = []
    seen: set[Path] = set()
    for raw in inputs:
        path = Path(raw)
        if not path.exists():
            errors.append(f"{raw}: path does not exist")
            continue
        if path.is_dir():
            found = sorted(
                p for p in path.rglob("*.arc56.json") if p.is_file()
            )
            if not found:
                errors.append(f"{raw}: no *.arc56.json artifacts found")
            for item in found:
                resolved = item.resolve()
                if resolved not in seen:
                    seen.add(resolved)
                    files.append(item)
        elif path.is_file():
            resolved = path.resolve()
            if resolved not in seen:
                seen.add(resolved)
                files.append(path)
        else:
            errors.append(f"{raw}: not a regular file or directory")
    files.sort(key=lambda p: str(p.resolve()))
    return files, errors


def validate_file(path: Path) -> list[str]:
    try:
        text = path.read_text()
    except OSError as exc:
        return [f"{path}: failed to read file: {exc}"]
    try:
        doc = json.loads(text)
    except json.JSONDecodeError as exc:
        return [f"{path}: invalid JSON at line {exc.lineno} column {exc.colno}: {exc.msg}"]
    validator = Validator()
    validator.validate(doc)
    return [f"{path}: {err}" for err in validator.errors]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Validate emitted ARC-56 JSON artifacts against ARC-56 rules."
    )
    parser.add_argument(
        "paths",
        nargs="*",
        help="ARC-56 JSON files or directories (searched recursively for *.arc56.json)",
    )
    parser.add_argument(
        "--emit-root",
        action="append",
        default=[],
        metavar="PATH",
        help="artifact root file/directory to validate (searched recursively)",
    )
    args = parser.parse_args(argv)

    inputs = list(args.emit_root) + list(args.paths)
    if not inputs:
        parser.error("provide at least one artifact path/directory or --emit-root PATH")

    files, errors = collect_artifacts(inputs)
    for path in files:
        errors.extend(validate_file(path))

    if errors:
        for err in errors:
            print(err, file=sys.stderr)
        print(
            f"ARC-56 validation failed: {len(errors)} error(s) across {len(files)} artifact(s).",
            file=sys.stderr,
        )
        return 1
    print(f"ARC-56 validation passed: {len(files)} artifact(s) valid.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
