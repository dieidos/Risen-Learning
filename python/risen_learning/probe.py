"""The probes' fingerprints: a value never leaves this machine, only its salted fingerprint does.

This module turns a Python value into a *value tree* and hands it to the core (`core`, the same code under
Python, TypeScript and Rust), which decides its canonical bytes, its fingerprint and its shape. The same value gives
the same fingerprint in the three languages; the public vectors (`vectors/probe-fingerprints-v1.json`) prove it.

    from risen_learning import probe
    probe.fingerprint({"lines": [("pen", 3, 1.5)]}, salt)   # 32 hex digits
    probe.shape({"lines": [("pen", 3, 1.5)]})               # 'm{s:l[l[f|i|s]]}'

What a value becomes:

| Python                                   | Tree                                            |
|------------------------------------------|-------------------------------------------------|
| `None`                                   | nothing                                         |
| `bool`                                   | a boolean                                       |
| `int`                                    | an integer, of any size                         |
| `float`                                  | a float; a whole one (`3.0`) is the integer `3` |
| `str`                                    | text                                            |
| `bytes`, `bytearray`, `memoryview`       | bytes                                           |
| `list`, `tuple`                          | a sequence, in order                            |
| `dict`                                   | a mapping; its order does not matter            |
| `set`, `frozenset`                       | a set (a mapping of each item to nothing)       |
| a dataclass instance                     | the mapping of its fields                       |
| anything else                            | opaque: only the name of its type is kept       |
"""

from __future__ import annotations

import dataclasses
import json
import struct

__all__ = ["tree", "fingerprint", "shape", "CoreMissing", "MAX_DEPTH"]

MAX_DEPTH = 32  # the core's own limit; beyond it the core refuses by name (VALUE_TOO_DEEP)


class CoreMissing(ImportError):
    """The compiled core is not beside this package."""


def _core():
    try:
        from . import _core as core  # inside every wheel; in a checkout, built beside this package
    except ImportError as e:
        raise CoreMissing(
            "the probes need their compiled core, inside every `risen-learning` installed by pip; this is a checkout: "
            "`pip install -e .`, or `python core/build_bindings.py`."
        ) from e
    return core


def tree(value, _depth: int = 0) -> list:
    """The value tree of a Python value (see the table above)."""
    if _depth > MAX_DEPTH + 1:  # stop following; the core names the refusal
        return ["n"]
    if value is None:
        return ["n"]
    if isinstance(value, bool):
        return ["b", value]
    if isinstance(value, int):
        return ["i", str(value)]
    if isinstance(value, float):
        return ["f", struct.pack(">d", value).hex()]
    if isinstance(value, str):
        return ["s", value]
    if isinstance(value, (bytes, bytearray, memoryview)):
        return ["y", bytes(value).hex()]
    d = _depth + 1
    if isinstance(value, (list, tuple)):
        return ["l", [tree(item, d) for item in value]]
    if isinstance(value, dict):
        return ["m", [[tree(k, d), tree(v, d)] for k, v in value.items()]]
    if isinstance(value, (set, frozenset)):
        return ["m", [[tree(item, d), ["n"]] for item in value]]
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return ["m", [[["s", f.name], tree(getattr(value, f.name), d)] for f in dataclasses.fields(value)]]
    return ["o", type(value).__qualname__]


def _text(value) -> str:
    return json.dumps(tree(value), ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def fingerprint(value, salt: str) -> str:
    """The salted fingerprint of a value: 32 hex digits. `salt` is the repository's salt, in hex (16 bytes or more).

    A refusal is a `ValueError` carrying its name (`SALT_MALFORMED`, `VALUE_TOO_DEEP`).
    """
    return _core().fingerprint(salt, _text(value))


def shape(value) -> str:
    """The shape of a value: its kinds, without any content."""
    return _core().shape(_text(value))
