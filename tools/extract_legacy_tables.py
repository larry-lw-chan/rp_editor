#!/usr/bin/env python3
"""Extract the device model from the archived `reference/effects.c` into TOML.

The legacy C implementation encodes every device, effect, parameter range and
display label as static initializers.  This tool parses those initializers and
emits readable TOML under `data/`:

    data/values.toml       EffectValues tables (ranges, labels, formatting)
    data/params.toml       EffectSettings tables (named parameter lists)
    data/effects.toml      effect groups, slots, lists, pages, devices, banks
    data/modifiers.toml    expression pedal / LFO linkable parameters
    data/xml.toml          preset-XML display metadata
    data/positions.toml    position number -> signal chain name

Identifiers are emitted by their C name; numeric literals stay numbers.  The
Rust model resolves names through `ids.rs` (generated from the headers) and
validates them at load time.  Unresolvable entries are reported on stderr.

Run: python3 tools/extract_legacy_tables.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path
from typing import Any

from gen_ids import EXPR_IDENTIFIER, collect

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "reference" / "effects.c"
DATA = ROOT / "data"

CONSTANTS: dict[str, int] = {}
WARNINGS: list[str] = []
KNOWN_ARRAYS: set[str] = set()


# --------------------------------------------------------------------------
# C source helpers
# --------------------------------------------------------------------------


def strip_comments(text: str) -> str:
    out: list[str] = []
    index = 0
    length = len(text)
    while index < length:
        char = text[index]
        if char == '"':
            end = index + 1
            while end < length:
                if text[end] == "\\":
                    end += 2
                    continue
                if text[end] == '"':
                    end += 1
                    break
                end += 1
            out.append(text[index:end])
            index = end
        elif text.startswith("//", index):
            end = text.find("\n", index)
            index = length if end < 0 else end
        elif text.startswith("/*", index):
            end = text.find("*/", index + 2)
            index = length if end < 0 else end + 2
        else:
            out.append(char)
            index += 1
    return "".join(out)


def remove_preprocessor(text: str) -> str:
    """Drop directives and the DEVELOPMENT_MODE-only blocks."""
    lines = text.splitlines()
    result: list[str] = []
    skip_depth = 0
    for line in lines:
        stripped = line.strip()
        if skip_depth:
            if stripped.startswith("#if"):
                skip_depth += 1
            elif stripped.startswith("#endif"):
                skip_depth -= 1
            continue
        if stripped.startswith("#if") and "DEVELOPMENT_MODE" in stripped:
            skip_depth = 1
            continue
        if stripped.startswith("#"):
            continue
        result.append(line)
    return "\n".join(result)


def extract_block(text: str, start: int) -> str:
    """Return the contents of the brace block starting at `start`."""
    assert text[start] == "{"
    depth = 0
    index = start
    while index < len(text):
        char = text[index]
        if char == '"':
            index += 1
            while index < len(text):
                if text[index] == "\\":
                    index += 2
                    continue
                if text[index] == '"':
                    break
                index += 1
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[start + 1 : index]
        index += 1
    raise ValueError("unterminated brace block")


def split_top_level(text: str, separator: str = ",") -> list[str]:
    parts: list[str] = []
    depth = 0
    start = 0
    index = 0
    while index < len(text):
        char = text[index]
        if char == '"':
            index += 1
            while index < len(text):
                if text[index] == "\\":
                    index += 2
                    continue
                if text[index] == '"':
                    break
                index += 1
        elif char in "({[":
            depth += 1
        elif char in ")}]":
            depth -= 1
        elif char == separator[0] and depth == 0:
            parts.append(text[start:index])
            start = index + 1
        index += 1
    tail = text[start:]
    if tail.strip():
        parts.append(tail)
    return parts


# --------------------------------------------------------------------------
# Token parsing
# --------------------------------------------------------------------------


def unescape_c_string(token: str) -> str:
    body = token[1:-1]
    replacements = {
        r"\"": '"',
        r"\\": "\\",
        r"\n": "\n",
        r"\t": "\t",
        r"\0": "\0",
    }
    for source, target in replacements.items():
        body = body.replace(source, target)
    return body


def evaluate_number(expression: str) -> int | float | None:
    expression = expression.strip()
    if not expression:
        return None

    def substitute(match: re.Match[str]) -> str:
        name = match.group(0)
        if name in CONSTANTS:
            return f"({CONSTANTS[name]})"
        raise KeyError(name)

    try:
        cooked = EXPR_IDENTIFIER.sub(substitute, expression)
    except KeyError:
        return None
    if not re.fullmatch(r"[0-9A-Za-z.()<>&|^~+\-*/ \t]+", cooked):
        return None
    try:
        value = eval(cooked, {"__builtins__": {}}, {})  # noqa: S307 - arithmetic only
    except Exception:
        return None
    if isinstance(value, bool):
        return None
    if isinstance(value, (int, float)):
        return value
    return None


def parse_token(token: str) -> tuple[str, Any]:
    """Return (kind, value); kinds are str/null/ref/sym/count/num/expr."""
    token = token.strip()
    if not token:
        return ("null", None)
    if token.startswith('"'):
        return ("str", unescape_c_string(token))
    if token == "NULL":
        return ("null", None)
    if token.startswith("&"):
        return ("ref", token[1:].strip())
    match = re.fullmatch(r"G_N_ELEMENTS\s*\(\s*(\w+)\s*\)", token)
    if match:
        return ("count", match.group(1))
    # A bare identifier is a symbolic name and must stay symbolic in the data.
    if re.fullmatch(r"[A-Za-z_]\w*", token):
        return ("sym", token)
    if re.match(r"[-+0-9.]", token):
        number = evaluate_number(token)
        if number is not None:
            return ("num", number)
    number = evaluate_number(token)
    if number is not None:
        return ("num", number)
    return ("expr", token)


def parse_entry(entry: str) -> dict[str, tuple[str, Any]] | list[tuple[str, Any]]:
    entry = entry.strip()
    if not entry:
        return []
    # Array elements are wrapped in their own braces: "{ ... }, { ... }".
    if entry.startswith("{") and entry.endswith("}"):
        entry = entry[1:-1].strip()
    fields = split_top_level(entry)
    if entry.startswith("."):
        designated: dict[str, tuple[str, Any]] = {}
        for field in fields:
            name, _, value = field.partition("=")
            designated[name.strip().lstrip(".")] = parse_token(value)
        return designated
    return [parse_token(field) for field in fields]


def parse_entries(body: str) -> list[Any]:
    return [parse_entry(entry) for entry in split_top_level(body) if entry.strip()]


def resolve_id(token: tuple[str, Any]) -> Any:
    kind, value = token
    if kind in ("sym", "ref"):
        if value not in CONSTANTS:
            WARNINGS.append(f"unknown identifier {value!r}")
        return value
    if kind == "num":
        return int(value) if isinstance(value, float) and value.is_integer() else value
    if kind == "null":
        return None
    WARNINGS.append(f"unresolved identifier expression {value!r}")
    return value


def resolve_ref(token: tuple[str, Any]) -> str | None:
    kind, value = token
    if kind in ("sym", "ref"):
        return value
    if kind == "null":
        return None
    WARNINGS.append(f"unresolved reference {value!r}")
    return None


def resolve_string(token: tuple[str, Any]) -> str | None:
    kind, value = token
    if kind == "str":
        return value
    if kind == "null":
        return None
    WARNINGS.append(f"expected string, got {kind} {value!r}")
    return None


# --------------------------------------------------------------------------
# TOML rendering
# --------------------------------------------------------------------------


def toml_string(value: str) -> str:
    escaped = (
        value.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\t", "\\t")
        .replace("\x00", "\\u0000")
    )
    return f'"{escaped}"'


def toml_number(value: Any) -> str:
    if isinstance(value, float):
        if value.is_integer():
            return f"{value:.1f}"
        return repr(value)
    return str(value)


def toml_value(value: Any) -> str:
    if value is None:
        return '""'
    if isinstance(value, str):
        return toml_string(value)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return toml_number(value)
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(item) for item in value) + "]"
    if isinstance(value, dict):
        inner = ", ".join(f"{key} = {toml_value(item)}" for key, item in value.items())
        return "{ " + inner + " }"
    raise TypeError(f"cannot render {value!r}")


def write_table(path: Path, header: str, rows: list[tuple[str, list[dict[str, Any]]]]) -> None:
    lines = [f"# {header}", ""]
    for name, entries in rows:
        lines.append(f"[{name}]")
        lines.append("entries = [")
        for entry in entries:
            lines.append(f"  {toml_value(entry)},")
        lines.append("]")
        lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")


# --------------------------------------------------------------------------
# Extraction
# --------------------------------------------------------------------------

DECLARATIONS = re.compile(
    r"(?:static\s+)?"
    r"(gchar\s*\*\s*|gchar\s+|EffectValues\s+|EffectSettings\s+|EffectGroup\s+|"
    r"EffectList\s+|EffectPage\s+|Effect\s+|Device\s+|Banks\s+|Modifier\s+|XmlSettings\s+)"
    r"(\w+)\s*(\[\s*\])?\s*=\s*\{"
)

DECLARATION_KINDS = {
    "gchar *": "labels",
    "gchar": "labels",
    "EffectValues": "values",
    "EffectSettings": "params",
    "EffectGroup": "group",
    "Effect": "slot",
    "EffectList": "list",
    "EffectPage": "page",
    "Device": "device",
    "Banks": "banks",
    "Modifier": "modifier",
    "XmlSettings": "xml",
}

LABEL_ARRAYS: dict[str, list[str]] = {}


def parse_values(name: str, body: str) -> dict[str, Any]:
    entry = body.strip()
    if entry.startswith("{") and entry.endswith("}"):
        entry = entry[1:-1].strip()
    # EffectValues is sometimes initialized positionally:
    #   {0.0, 198.0, .type = VALUE_TYPE_PLAIN}
    # The field order is min, max, type, labels, offset, step, suffix, extra, decimal.
    positional_fields = [
        "min",
        "max",
        "type",
        "labels",
        "offset",
        "step",
        "suffix",
        "extra",
        "decimal",
    ]
    fields: dict[str, tuple[str, Any]] = {}
    positional = 0
    for field in split_top_level(entry):
        field = field.strip()
        if not field:
            continue
        if field.startswith("."):
            key, _, value = field.partition("=")
            fields[key.strip().lstrip(".")] = parse_token(value)
        else:
            if positional >= len(positional_fields):
                WARNINGS.append(f"values {name}: too many positional fields")
                continue
            fields[positional_fields[positional]] = parse_token(field)
            positional += 1

    spec: dict[str, Any] = {
        "min": 0.0,
        "max": 0.0,
        "display": "plain",
    }
    decimal_flag = False
    for field, token in fields.items():
        kind, value = token
        if field in ("min", "max"):
            spec[field] = float(value) if isinstance(value, (int, float)) else 0.0
        elif field == "type":
            bits = int(value) if isinstance(value, (int, float)) else 0
            if bits & 8:  # VALUE_TYPE_LABEL
                spec["display"] = "label"
            elif bits & 64:  # VALUE_TYPE_POSID
                spec["display"] = "posid"
            elif bits & 128:  # VALUE_TYPE_NONE
                spec["display"] = "none"
            decimal_flag = bool(bits & 32)  # VALUE_TYPE_DECIMAL
            # OFFSET/STEP/SUFFIX/DECIMAL are followed by their own fields.
        elif field == "labels":
            ref = resolve_ref(token)
            if ref:
                spec["labels"] = LABEL_ARRAYS.get(ref, [])
                if ref not in LABEL_ARRAYS:
                    WARNINGS.append(f"values {name}: missing label array {ref}")
        elif field == "extra":
            ref = resolve_ref(token)
            if ref:
                spec["extra"] = ref
        elif field in ("offset", "step", "decimal"):
            if isinstance(value, float) and value.is_integer():
                value = int(value)
            spec[field] = value
        elif field == "suffix":
            spec["suffix"] = resolve_string(token)
    if decimal_flag:
        spec.setdefault("decimal", 2)
    else:
        spec.pop("decimal", None)
    return spec


def parse_param_list(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    params: list[dict[str, Any]] = []
    for entry in entries:
        if not entry:
            continue
        if isinstance(entry, dict):
            WARNINGS.append(f"params {name}: unexpected designated entry")
            continue
        if len(entry) < 4:
            WARNINGS.append(f"params {name}: short entry {entry!r}")
            continue
        label, id_token, position_token, values_token = entry[:4]
        param: dict[str, Any] = {
            "label": resolve_string(label) or "",
            "id": resolve_id(id_token),
            "position": resolve_id(position_token),
        }
        values = resolve_ref(values_token)
        if values:
            param["values"] = values
        params.append(param)
    return params


def parse_groups(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    groups: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        type_token, label_token, settings_token, _count = (entry + [("null", None)] * 4)[:4]
        item: dict[str, Any] = {"type": resolve_id(type_token)}
        label = resolve_string(label_token)
        if label is not None:
            item["label"] = label
        settings = resolve_ref(settings_token)
        if settings:
            item["settings"] = settings
            if settings not in KNOWN_ARRAYS:
                WARNINGS.append(f"group {name}: missing settings {settings}")
        groups.append(item)
    return groups


def parse_slots(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    slots: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        fields = (entry + [("null", None)] * 5)[:5]
        label_token, on_off_token, type_token, position_token, group_token = fields
        item: dict[str, Any] = {}
        label = resolve_string(label_token)
        if label is not None:
            item["label"] = label
        on_off = resolve_id(on_off_token)
        if isinstance(on_off, str) or (isinstance(on_off, int) and on_off >= 0):
            item["on_off"] = on_off
        type_id = resolve_id(type_token)
        if isinstance(type_id, str) or (isinstance(type_id, int) and type_id >= 0):
            item["type"] = type_id
        position = resolve_id(position_token)
        if isinstance(position, str) or (isinstance(position, int) and position >= 0):
            item["position"] = position
        group = resolve_ref(group_token)
        if group:
            item["group"] = group
            if group not in KNOWN_ARRAYS:
                WARNINGS.append(f"slot {name}: missing group {group}")
        slots.append(item)
    return slots


def parse_lists(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    lists: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        label, slots, _count = (entry + [("null", None)] * 3)[:3]
        item: dict[str, Any] = {"label": resolve_string(label) or ""}
        slot_name = resolve_ref(slots)
        if slot_name:
            item["slots"] = slot_name
            if slot_name not in KNOWN_ARRAYS:
                WARNINGS.append(f"list {name}: missing slots {slot_name}")
        lists.append(item)
    return lists


def parse_pages(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    pages: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        page_name, lists, _count, rows = (entry + [("num", 1)] * 4)[:4]
        item: dict[str, Any] = {
            "name": resolve_string(page_name) or "",
            "rows": resolve_id(rows) or 1,
        }
        list_name = resolve_ref(lists)
        if list_name:
            item["lists"] = list_name
            if list_name not in KNOWN_ARRAYS:
                WARNINGS.append(f"page {name}: missing list {list_name}")
        pages.append(item)
    return pages


def parse_device(name: str, body: str) -> dict[str, Any]:
    fields = parse_entry(body)
    if isinstance(fields, list):
        WARNINGS.append(f"device {name}: unexpected positional initializer")
        return {}
    device: dict[str, Any] = {"name": name}
    for field, token in fields.items():
        if field == "name":
            device["name"] = resolve_string(token) or name
        elif field in ("family_id", "product_id"):
            device[field] = resolve_id(token)
        elif field in ("pages", "banks"):
            device[field] = resolve_ref(token)
        # n_pages / n_banks are derived from the referenced arrays.
    return device


def parse_banks(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    banks: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        label, bank = (entry + [("null", None)] * 2)[:2]
        banks.append({"name": resolve_string(label) or "", "bank": resolve_id(bank)})
    return banks


def parse_modifiers(entries: list[Any]) -> list[dict[str, Any]]:
    modifiers: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        label, id_token, position_token, values_token = (entry + [("null", None)] * 4)[:4]
        item: dict[str, Any] = {
            "label": resolve_string(label) or "",
            "id": resolve_id(id_token),
            "position": resolve_id(position_token),
        }
        values = resolve_ref(values_token)
        if values:
            item["values"] = values
        modifiers.append(item)
    return modifiers


def parse_xml(entries: list[Any]) -> list[dict[str, Any]]:
    settings: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        fields = (entry + [("null", None)] * 6)[:6]
        id_token, position_token, label_token, values_token, labels_token, _count = fields
        item: dict[str, Any] = {
            "id": resolve_id(id_token),
            "position": resolve_id(position_token),
            "label": resolve_string(label_token) or "",
        }
        values = resolve_ref(values_token)
        if values:
            item["values"] = values
        label_array = resolve_ref(labels_token)
        if label_array:
            raw_labels = LABEL_PAIRS.get(label_array)
            if raw_labels is None:
                WARNINGS.append(f"xml: missing label group {label_array}")
            else:
                item["labels"] = raw_labels
        settings.append(item)
    return settings


def parse_positions(body: str) -> dict[str, str]:
    positions: dict[str, str] = {}
    for entry in split_top_level(body):
        entry = entry.strip()
        match = re.fullmatch(r'\[\s*(\w+)\s*\]\s*=\s*"((?:[^"\\]|\\.)*)"', entry)
        if not match:
            continue
        positions[match.group(1)] = unescape_c_string(f'"{match.group(2)}"')
    return positions


LABEL_PAIRS: dict[str, list[dict[str, Any]]] = {}


def parse_label_pairs(name: str, entries: list[Any]) -> list[dict[str, Any]]:
    pairs: list[dict[str, Any]] = []
    for entry in entries:
        if not entry or isinstance(entry, dict):
            continue
        type_token, label_token = (entry + [("null", None)] * 2)[:2]
        pairs.append(
            {
                "type": resolve_id(type_token),
                "label": resolve_string(label_token) or "",
            }
        )
    return pairs


def main() -> int:
    global CONSTANTS
    CONSTANTS, _ = collect((ROOT / "reference" / "gdigi.h").read_text(encoding="utf-8"))
    extra, _ = collect((ROOT / "reference" / "effects.h").read_text(encoding="utf-8"))
    CONSTANTS.update(extra)

    source = remove_preprocessor(strip_comments(SOURCE.read_text(encoding="utf-8")))

    values: dict[str, dict[str, Any]] = {}
    params: dict[str, list[dict[str, Any]]] = {}
    groups: dict[str, list[dict[str, Any]]] = {}
    slots: dict[str, list[dict[str, Any]]] = {}
    lists: dict[str, list[dict[str, Any]]] = {}
    pages: dict[str, list[dict[str, Any]]] = {}
    devices: dict[str, dict[str, Any]] = {}
    banks: dict[str, list[dict[str, Any]]] = {}
    modifiers: list[dict[str, Any]] = []
    xml_entries: list[dict[str, Any]] = []
    positions: dict[str, str] = {}

    declarations: list[tuple[str, str, bool, str]] = []
    for match in DECLARATIONS.finditer(source):
        type_name = re.sub(r"\s+", " ", match.group(1)).strip()
        name = match.group(2)
        is_array = match.group(3) is not None
        body = extract_block(source, match.end() - 1)
        kind = DECLARATION_KINDS[type_name]
        declarations.append((kind, name, is_array, body))

    # First pass: label arrays and value specs, because later tables refer to them.
    for kind, name, _is_array, body in declarations:
        if kind == "labels" and name == "Positions":
            continue  # sparse designated array, handled in the second pass
        entries = parse_entries(body)
        if kind == "labels":
            labels = [value for value in (resolve_string(entry[0]) for entry in entries if entry) if value is not None]
            LABEL_ARRAYS[name] = labels
        elif kind == "values":
            values[name] = parse_values(name, body)
        elif kind == "xml" and name != "xml_settings":
            LABEL_PAIRS[name] = parse_label_pairs(name, entries)

    # Names referenced by other tables must be known before parsing them.
    for kind, name, _is_array, _body in declarations:
        if kind in ("params", "group", "slot", "list", "page", "banks", "device"):
            KNOWN_ARRAYS.add(name)

    # xml label groups are declared as XmlLabel arrays, not XmlSettings.
    xml_label_decl = re.compile(
        r"(?:static\s+)?XmlLabel\s+(\w+)\s*\[\s*\]\s*=\s*\{"
    )
    for match in xml_label_decl.finditer(source):
        name = match.group(1)
        LABEL_PAIRS[name] = parse_label_pairs(name, parse_entries(extract_block(source, match.end() - 1)))

    for kind, name, _is_array, body in declarations:
        entries = parse_entries(body)
        if kind == "params":
            params[name] = parse_param_list(name, entries)
        elif kind == "group":
            groups[name] = parse_groups(name, entries)
        elif kind == "slot":
            slots[name] = parse_slots(name, entries)
        elif kind == "list":
            lists[name] = parse_lists(name, entries)
        elif kind == "page":
            pages[name] = parse_pages(name, entries)
        elif kind == "device":
            devices[name] = parse_device(name, body)
        elif kind == "banks":
            banks[name] = parse_banks(name, entries)
        elif kind == "modifier":
            modifiers = parse_modifiers(entries)
        elif kind == "xml" and name == "xml_settings":
            xml_entries = parse_xml(entries)
        elif kind == "labels" and name == "Positions":
            positions = parse_positions(body)

    for kind, name, _is_array, _body in declarations:
        pass  # references were validated during the second pass

    # Devices: keep only device tables whose references exist.
    for name, device in devices.items():
        missing = [key for key in ("pages", "banks") if not device.get(key)]
        if missing:
            WARNINGS.append(f"device {name}: missing {missing}")

    DATA.mkdir(exist_ok=True)
    write_table(DATA / "params.toml", "Parameter lists, extracted from the archived C tables", list(params.items()))
    write_table(DATA / "modifiers.toml", "Expression pedal / LFO linkable parameters", [("modifiers", modifiers)])
    write_table(DATA / "xml.toml", "Preset XML display metadata", [("xml", xml_entries)])

    # Effects file also needs slots/lists/pages/devices/banks; append them.
    lines = [f"# Effect groups, slots, lists, pages, devices and banks", ""]
    for table_name, rows in (
        ("groups", groups),
        ("slots", slots),
        ("lists", lists),
        ("pages", pages),
        ("banks", banks),
    ):
        for name, entries in rows.items():
            lines.append(f"[{table_name}.{name}]")
            lines.append("entries = [")
            for entry in entries:
                lines.append(f"  {toml_value(entry)},")
            lines.append("]")
            lines.append("")
    for name, device in devices.items():
        if not device.get("pages") or not device.get("banks"):
            continue
        lines.append(f"[devices.{name}]")
        for key in ("name", "family_id", "product_id", "pages", "banks"):
            if key in device:
                lines.append(f"{key} = {toml_value(device[key])}")
        lines.append("")
    (DATA / "effects.toml").write_text("\n".join(lines), encoding="utf-8")

    # Values
    lines = ["# Parameter value ranges and display formatting", ""]
    for name, spec in values.items():
        lines.append(f"[values.{name}]")
        for key in ("min", "max", "display"):
            if key in spec:
                lines.append(f"{key} = {toml_value(spec[key])}")
        for key in ("labels", "offset", "step", "decimal", "suffix", "extra"):
            if key in spec and spec[key] not in (None, ""):
                lines.append(f"{key} = {toml_value(spec[key])}")
        lines.append("")
    (DATA / "values.toml").write_text("\n".join(lines), encoding="utf-8")

    # Positions
    lines = ["# Position number -> signal chain name", "", "[positions]"]
    for name, label in positions.items():
        lines.append(f"{toml_string(name)} = {toml_string(label)}")
    (DATA / "positions.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")

    # G_N_ELEMENTS(X) is resolved by counting X. Every array referenced that
    # way must have been parsed; otherwise the data would silently miss it.
    lengths = {
        **{name: len(entries) for name, entries in params.items()},
        **{name: len(entries) for name, entries in groups.items()},
        **{name: len(entries) for name, entries in slots.items()},
        **{name: len(entries) for name, entries in lists.items()},
        **{name: len(entries) for name, entries in pages.items()},
        **{name: len(entries) for name, entries in banks.items()},
        **{name: len(entries) for name, entries in LABEL_ARRAYS.items()},
        **{name: len(entries) for name, entries in LABEL_PAIRS.items()},
        "Positions": len(positions),
        "modifiers": len(modifiers),
        "xml_settings": len(xml_entries),
        "supported_devices": len(devices),
    }
    referenced = {match.group(1) for match in re.finditer(r"G_N_ELEMENTS\s*\(\s*(\w+)\s*\)", source)}
    missing = sorted(referenced - lengths.keys())
    if missing:
        WARNINGS.append(f"arrays counted by G_N_ELEMENTS but not parsed: {', '.join(missing)}")

    report = DATA / "extraction-report.txt"
    if WARNINGS:
        report.write_text("\n".join(sorted(set(WARNINGS))) + "\n", encoding="utf-8")
        print(f"{len(set(WARNINGS))} warnings written to {report}", file=sys.stderr)
        for warning in sorted(set(WARNINGS))[:20]:
            print(f"  {warning}", file=sys.stderr)
    elif report.exists():
        report.unlink()

    print(
        "extracted "
        f"{len(values)} value specs, {len(params)} parameter lists, {len(groups)} groups, "
        f"{len(slots)} slots, {len(lists)} lists, {len(pages)} pages, {len(devices)} devices, "
        f"{len(banks)} bank tables, {len(modifiers)} modifiers, {len(xml_entries)} xml entries, "
        f"{len(positions)} positions"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
