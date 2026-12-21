#!/usr/bin/env python3
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load_json(path: Path):
    with path.open("r", encoding="utf-8") as handle:
        return json.load(handle)


package = load_json(ROOT / "package.json")
language = load_json(ROOT / "language-configuration.json")
grammar = load_json(ROOT / "syntaxes" / "fear.tmLanguage.json")

languages = package["contributes"]["languages"]
fear_language = next(item for item in languages if item["id"] == "fear")
assert ".fear" in fear_language["extensions"]
assert ".ftm" in fear_language["extensions"]

grammars = package["contributes"]["grammars"]
fear_grammar = next(item for item in grammars if item["language"] == "fear")
assert fear_grammar["scopeName"] == "source.fear"
assert fear_grammar["path"] == "./syntaxes/fear.tmLanguage.json"
assert grammar["scopeName"] == "source.fear"

assert language["comments"]["lineComment"] == ";"
assert ["{", "}"] in language["brackets"]
assert ["(", ")"] in language["brackets"]
assert ["[", "]"] in language["brackets"]

repository = grammar["repository"]
for name in (
    "comments",
    "strings",
    "symbols",
    "functions",
    "globals",
    "blocks",
    "instructions",
    "types",
    "attributes",
    "ssa",
    "constants",
    "keywords",
    "operators",
):
    assert name in repository, name

instruction_regex = " ".join(
    pattern["match"]
    for pattern in repository["instructions"]["patterns"]
    if "match" in pattern
)
for opcode in (
    "add", "sub", "mul", "sdiv", "udiv", "srem", "urem", "neg",
    "fadd", "fsub", "fmul", "fdiv", "frem", "fneg",
    "and", "or", "xor", "not", "shl", "lshr", "ashr",
    "cmp", "fcmp", "alloca", "nalloca", "load", "load.volatile",
    "store", "store.volatile", "ptroffset", "elementptr", "call",
    "indcall", "cast", "select", "globaddr", "funcaddr", "br",
    "condbr", "ret", "iconst", "fconst", "undef",
):
    vocabulary = opcode.replace(".", r"\.")
    assert opcode in instruction_regex or vocabulary in instruction_regex, opcode

attribute_regex = " ".join(
    pattern["match"]
    for pattern in repository["attributes"]["patterns"]
    if "match" in pattern
)
for value in ("external", "internal", "weak", "default", "c", "sysv", "msabi", "fast"):
    assert re.search(r"\b" + value + r"\b", attribute_regex), value

for unsupported in ("private", "common", "appending", "cdecl", "fastcall", "stdcall", "win64", "sysv64"):
    assert unsupported not in attribute_regex

fixture = (ROOT / "tests" / "syntax.fear").read_text(encoding="utf-8")
assert 'module "syntax fixture"' in fixture
assert '@"global with spaces"' in fixture
assert r'Hello, \"FEAR\"!\n' in fixture
assert r"'\n'" in fixture
assert "bb1(%value: i32)" in fixture
assert "%fn = funcaddr @puts" in fixture
assert "indcall fast %fn i32" in fixture
assert "condbr %cmp, bb2(%value), bb3()" in fixture
assert "-0x10" in fixture
assert "1.25e3" in fixture

print("FEAR extension manifest, language configuration, and grammar validation passed")
