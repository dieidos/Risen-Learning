"""`Client.traces` against a stand-in cabinet's door (no network) —: the request
`traces` written, one page per answer in `write`'s own result, every page followed; codes only; the door's refusals
come back by their names; the table at the developer's, `to_csv` always, `to_arrow` with the optional extra.

    python test_traces.py
"""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import sys
import tempfile
from datetime import date, datetime

from risen_learning import Client, RisenLearningError, Traces
from risen_learning.traces import instant_ms

COLUMNS = ["seq", "rank", "sealed_at", "op", "id", "agent_id", "idea_id", "verb_id", "action"]
LINES = [[s, s, 1_000 * s, "put", f"tr-{s:016x}", "ag-00000000000000aa", "26", "9", "intention"] for s in range(7)]


def cabinet(page_answers=None, refuse=None):
    """A cabinet's door: `write` answers in its own result, as `mcp.dieidos.io` does; what was asked is kept."""
    asked = []
    c = no_real_keychain.signed_client("token-of-the-direction", endpoint="http://127.0.0.1:9")

    def write(req, session=None):
        asked.append(dict(req))
        if refuse:
            return {"ok": True, "answer": {"refused": refuse}}
        after, page = req.get("after"), req["page"]
        rest = [r for r in LINES if after is None or r[0] > after]
        served = rest[:page]
        nxt = served[-1][0] if len(rest) > page else None
        answer = {"type": "answer", "schema": "traces-codes/1", "columns": COLUMNS, "rows": served, "next": nxt}
        return {"ok": True, "answer": (page_answers or {}).get(after, answer)}

    c.write = write
    return c, asked


def main() -> int:
    checks = []

    def check(name, ok):
        checks.append((name, bool(ok)))

    c, asked = cabinet()
    t = c.traces(page=3)
    check("every page followed, every line once, in order", [r["seq"] for r in t] == list(range(7)))
    check("the request is `traces`, one page each, after the last seq served",
          [(a["type"], a.get("after"), a["page"]) for a in asked] == [("traces", None, 3), ("traces", 2, 3), ("traces", 5, 3)])
    check("a Traces: its length, its schema, its columns", len(t) == 7 and t.schema == "traces-codes/1" and t.columns == COLUMNS)
    check("codes only: no field the core does not serve", all(set(r) == set(COLUMNS) for r in t))

    c, asked = cabinet()
    c.traces(sealed_before="2026-11-01T00:00:00Z")
    check("an ISO instant crosses as UTC milliseconds", asked[0]["sealed_before"] == 1_793_491_200_000)
    c, asked = cabinet()
    c.traces()
    check("no instant, no field", "sealed_before" not in asked[0])
    check("instants: int, naive datetime (UTC), date, offset",
          instant_ms(5) == 5 and instant_ms(datetime(1970, 1, 1, 0, 0, 2)) == 2_000
          and instant_ms(date(1970, 1, 2)) == 86_400_000
          and instant_ms("1970-01-01T01:00:00+01:00") == 0 and instant_ms(None) is None)
    try:
        instant_ms(True)
        bad = False
    except TypeError:
        bad = True
    check("a bool is not an instant", bad)

    for code in ("TRACES_DIRECTION_ONLY", "TRACES_ON_THE_POST"):
        c, _ = cabinet(refuse=code)
        try:
            c.traces()
            got = None
        except RisenLearningError as e:
            got = e.code
        check(f"the door's refusal comes back by its name: {code}", got == code)

    stuck = {"type": "answer", "schema": "traces-codes/1", "columns": COLUMNS, "rows": LINES[:3], "next": 2}
    c, _ = cabinet(page_answers={2: stuck})
    try:
        c.traces(page=3)
        moved = True
    except RisenLearningError as e:
        moved = e.code != "ENGINE"
    check("pages that do not move forward are refused, never looped", not moved)

    t = Traces(COLUMNS, LINES[:2] + [[None, 9, None, "put", None, None, None, None, None]])
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "t.csv")
        n = t.to_csv(path)
        text = open(path, encoding="utf-8").read().splitlines()
    check("to_csv: the schema first, the header, empty for a null", n == 3 and text[0] == "# traces-codes/1"
          and text[1] == ",".join(COLUMNS) and text[4].startswith(",9,,put"))
    try:
        import pyarrow  # noqa: F401

        table = t.to_arrow()
        check("to_arrow: typed integers, nulls kept, the schema in the metadata",
              table.num_rows == 3 and str(table.schema.field("seq").type) == "int64"
              and table.column("seq").null_count == 1 and table.schema.metadata[b"schema"] == b"traces-codes/1")
    except ImportError:
        try:
            t.to_arrow()
            said = False
        except ImportError as e:
            said = "risen-learning[arrow]" in str(e)
        check("to_arrow without pyarrow says which extra to install", said)

    width = max(len(n) for n, _ in checks)
    for name, ok in checks:
        print(f"{'ok ' if ok else 'FAIL'}  {name.ljust(width)}")
    failed = sum(1 for _, ok in checks if not ok)
    print(f"\n{len(checks) - failed}/{len(checks)} checks passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())


def test_a_32_bit_confidence_is_written_as_its_shortest_decimal(tmp_path):
    """Essai DS,: 0.8 kept as a 32-bit float came out 0.800000011920929 in the CSV. Only the text changes."""
    import struct

    from risen_learning.traces import _cell

    kept = struct.unpack("<f", struct.pack("<f", 0.8))[0]
    assert kept != 0.8 and _cell(kept) == 0.8
    assert _cell(1.0) == 1.0 and _cell(1) == 1 and _cell("a") == "a"
    assert _cell(0.1 + 0.2) == 0.1 + 0.2, "a value that is no 32-bit float is written as it is"
    path = tmp_path / "c.csv"
    Traces(["confidence"], [[kept], [0.1 + 0.2], [1]]).to_csv(str(path))
    assert path.read_text(encoding="utf-8").splitlines()[2:] == ["0.8", "0.30000000000000004", "1"],         "the same text as TypeScript and Rust"
