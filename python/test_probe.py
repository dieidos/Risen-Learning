"""The probes' fingerprints, against the vectors every language reads. No network.

    python test_probe.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import dataclasses
import json
import math
import pathlib
import sys

from risen_learning import probe

VECTORS = json.loads(
    (pathlib.Path(__file__).resolve().parents[1] / "vectors" / "probe-fingerprints-v1.json").read_text(encoding="utf-8")
)
SALT = VECTORS["salt"]


def native(d):
    """A Python value from a vector's `native` description."""
    if isinstance(d, list):
        return [native(x) for x in d]
    if isinstance(d, dict):
        if "$float" in d:
            return {"nan": math.nan, "inf": math.inf, "-inf": -math.inf, "-0": -0.0}.get(d["$float"]) if d["$float"] in (
                "nan", "inf", "-inf", "-0") else float(d["$float"])
        if "$int" in d:
            return int(d["$int"])
        if "$bytes" in d:
            return bytes.fromhex(d["$bytes"])
        if "$map" in d:
            return {native(k): native(v) for k, v in d["$map"]}
        if "$set" in d:
            return {native(x) for x in d["$set"]}
        return {k: native(v) for k, v in d.items()}
    return d


def _checks():
    out = []
    check = lambda name, ok: out.append((name, bool(ok)))  # noqa: E731
    core = probe._core()
    for case in VECTORS["cases"]:
        name = case["name"]
        text = json.dumps(case["tree"], ensure_ascii=False)
        check(f"the tree of « {name} »", core.fingerprint(SALT, text) == case["fingerprint"] and core.shape(text) == case["shape"])
        if "native" in case:
            value = native(case["native"])
            check(f"the Python value of « {name} »",
                  probe.fingerprint(value, SALT) == case["fingerprint"] and probe.shape(value) == case["shape"])
    for r in VECTORS["refusals"]:
        try:
            core.fingerprint(r["salt"], r["tree_text"])
            got = ""
        except ValueError as e:
            got = str(e)
        check(f"refused by its name: {r['name']}", got == r["refused"])

    check("a tuple is a list", probe.fingerprint((1, "a", None), SALT) == probe.fingerprint([1, "a", None], SALT))
    check("a bool is not an integer", probe.fingerprint(True, SALT) != probe.fingerprint(1, SALT))
    check("text is not bytes", probe.fingerprint("ab", SALT) != probe.fingerprint(b"ab", SALT))

    @dataclasses.dataclass
    class Order:
        lines: list
        code: object = None

    check("a dataclass is the mapping of its fields",
          probe.fingerprint(Order([["pen", 3, 1.5]]), SALT) == probe.fingerprint({"lines": [["pen", 3, 1.5]], "code": None}, SALT))
    check("an object is opaque: its type's name, never its content",
          probe.tree(object()) == ["o", "object"] and probe.shape(object()) == "o")

    deep = []
    for _ in range(40):
        deep = [deep]
    try:
        probe.fingerprint(deep, SALT)
        got = ""
    except ValueError as e:
        got = str(e)
    check("too deep is refused by its name", got == "VALUE_TOO_DEEP")
    check("another salt, another fingerprint", probe.fingerprint(3, SALT) != probe.fingerprint(3, "11" * 16))
    return out


def test_probe_fingerprints():
    failed = [name for name, ok in _checks() if not ok]
    assert not failed, failed


if __name__ == "__main__":
    checks = _checks()
    for name, ok in checks:
        print(("ok  " if ok else "FAIL"), name)
    passed = sum(ok for _, ok in checks)
    print(f"\n{passed}/{len(checks)} checks passed")
    sys.exit(0 if passed == len(checks) else 1)
