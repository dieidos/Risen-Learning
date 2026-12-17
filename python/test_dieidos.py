"""The Dieidos face of the client: the pangram's round trip, the keyboard form, the refusals by name,
the receipt's lines, the bound requests — against the vectors every reader reads. No network.

    python test_dieidos.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import html
import json
import pathlib
import sys
import time

try:
    import dieidos  # noqa: F401 — the native Dieidos module, optional for the client
except ImportError:
    _WHY = ("needs the native Dieidos module (the Language's python binding, built with maturin: "
            "`pip install maturin`, then `pip install` its folder)")
    if __name__ == "__main__":
        print(f"skipped: {_WHY}")
        sys.exit(0)
    import pytest

    pytest.skip(_WHY, allow_module_level=True)

from risen_learning import Transmission
from risen_learning import dieidos as dd

VECTORS = json.loads(
    (pathlib.Path(__file__).resolve().parents[1] / "dieidos" / "vectors" / "dieidos-v3.json").read_text(encoding="utf-8")
)


def test_pangram_round_trip():
    text = VECTORS["pangram"]["glyph"]
    b = dd.parse(text)
    assert b.to_dieidos() == text
    assert dd.parse(b.to_dieidos()) == b, "lines → block → lines"


def test_every_block_round_trips():
    for name, text in VECTORS["blocks"].items():
        b = dd.parse(text)
        assert b.to_dieidos() == text, name
        assert dd.parse(b.to_dieidos()) == b, name


def test_an_old_raised_hand_is_read_as_to_see_and_never_written():
    """7.0.0 (« Mains levées »): `main-levée(2,4)` is READ as `à-voir(2,4)`, source `refused`, never written."""
    for a in VECTORS["aliases"]:
        b = dd.parse(a["read"])
        assert b.to_dieidos() == a["written"], b.to_dieidos()
        assert dd.parse(a["keyboard"]).to_dieidos() == a["written"]
        assert "main-levée" not in b.to_dieidos() and "raised_hand" not in b.to_dieidos("keyboard")


def test_keyboard_form():
    g, k = VECTORS["pangram"]["glyph"], VECTORS["pangram"]["keyboard"]
    assert dd.parse(g).to_dieidos("keyboard") == k
    assert dd.parse(k).to_dieidos() == g
    assert dd.parse(k) == dd.parse(g)


def test_refusals_are_exceptions_by_name():
    for r in VECTORS["refusals"]:
        try:
            dd.parse(r["text"])
        except dd.Refused as e:
            assert e.code == r["code"], (r, e)
            assert e.line >= 1
        else:
            raise AssertionError(f"accepted: {r}")


def test_the_receipt_writes_its_seal_alone():
    t = Transmission({"state": "served", "receipt": {"version": 4, "seal": "AB12" * 8, "kid": "ed25519-0a1b2c3d4e5f6a7b"}, "public": "ab" * 32})
    assert t["receipt"]["version"] == 4, "the raw answer, unchanged"
    lines = t.receipt.to_dieidos()
    assert lines == f"[service] [empreinte {'ab12' * 8}] [clé ed25519-0a1b2c3d4e5f6a7b]\n", lines
    assert dd.parse(lines).to_dieidos() == lines
    # a v6 receipt names its signer `signer_id`: it is drawn the same; a `kid` beside it is not read
    v6 = Transmission({"state": "served", "receipt": {"version": 6, "seal": "AB12" * 8, "signer_id": "ed25519-0a1b2c3d4e5f6a7b",
                                                      "kid": "ed25519-ffffffffffffffff"}})
    assert v6.receipt.to_dieidos() == lines


def test_the_receipt_writes_the_lines_it_carries():
    raw = {"state": "served", "receipt": {}, "dieidos": VECTORS["pangram"]["glyph"]}
    lines = Transmission(raw).receipt.to_dieidos()
    for m in ("cœur", "trinity", "moteur", "cabinet"):
        assert m not in lines, (m, lines)
    assert "[vous → service] [équipe c]" in lines


def test_the_receipt_writes_its_facts():
    root = pathlib.Path(__file__).resolve().parents[1] / "dieidos" / "vectors" / "receipt-facts"
    for name, plain in (("pangram", True), ("no-signer", False)):
        doc = json.loads((root / f"{name}.json").read_text(encoding="utf-8"))
        t = Transmission({"state": "served", "receipt": {}, "facts": doc})
        lines = t.receipt.to_dieidos()
        assert lines.startswith("[service]") and "cœur" not in lines, lines
        assert bool(t.receipt._facts()["verified"]) == plain, name
        assert dd.parse(lines).to_dieidos() == lines, name


def test_a_notebook_cell_shows_the_lines():
    b = dd.parse(VECTORS["pangram"]["glyph"])
    cell = b._repr_html_()
    assert cell.startswith("<pre") and cell.endswith("</pre>") and "<svg" not in cell
    assert html.unescape(cell.split(">", 1)[1].rsplit("</pre>", 1)[0]) == b.to_dieidos(), "the lines, escaped"
    t = Transmission({"state": "served", "receipt": {}, "dieidos": "[service]   (Y)a <>t1:3 (T)i\n"})
    assert t.receipt._repr_html_().startswith("<pre") and "<svg" not in t.receipt._repr_html_()


def test_a_listening_shows_its_lines_in_its_cell():
    import types

    shown = []

    class Cell:
        def update(self, h):
            shown.append(h)

    fake = types.ModuleType("IPython.display")
    fake.HTML = lambda s: s
    fake.display = lambda h, display_id=False: Cell()
    sys.modules.setdefault("IPython", types.ModuleType("IPython"))
    saved = sys.modules.get("IPython.display")
    sys.modules["IPython.display"] = fake
    try:
        answers = iter([{"dieidos": "[service]   (Y)a <>t1:3 (T)i\n", "rank": 1},
                        {"dieidos": "[service]   (Y)a <>t2:3 (T)i\n", "rank": 2}])

        class Door:
            author = "h"

            def request(self, req, session=None):
                return next(answers, {"rank": 2})

        b = dd._Bound(Door())
        lst = b.listen("? <>? (T)i", bound=5, within="2s")
        j = lst.show()
        assert len(shown) == 2 and all("<pre" in h and "<svg" not in h for h in shown), "one cell, updated at each step"
        assert [line["body"]["Edge"]["edge"]["id"]["Given"] for line in j.lines()] == ["t1", "t2"]
        assert j.verified == [1, 2]
    finally:
        if saved is None:
            sys.modules.pop("IPython.display", None)
        else:
            sys.modules["IPython.display"] = saved


def test_a_listening_waits_on_a_step_with_nothing_new():
    # the local door: a step with nothing new is `{"facts": {"receipts": []}, "rank": null}`
    steps = iter([{"facts": {"receipts": []}, "rank": None},
                  {"dieidos": "[service]   (Y)a <>t1:3 (T)i\n", "rank": 1}])
    sent = []

    class Door:
        author = "h"

        def request(self, req, session=None):
            sent.append(req)
            return next(steps, {"facts": {"receipts": []}, "rank": None})

    lst = dd._Bound(Door()).listen("? <>? (T)i", bound=5, within="2s")
    start = time.monotonic()
    got = [b.to_dieidos() for b in lst]
    assert got == ["[service]   Ⓨa ⇆t1:3 Ⓣi\n"] and lst.rank == 1, "an empty step yields nothing, keeps the rank"
    assert ["after" in r for r in sent[:2]] == [False, False], "no rank before the first line: rank 0 is not skipped"
    assert sent[2]["after"] == 1 and len(sent) <= 4, "an empty step waits before asking again"
    assert time.monotonic() - start >= 1.0


def test_a_board_s_journal_comes_with_the_cabinet_s_words():
    # on the cabinet's door, dd.journal(board=…): the keeper's facts and the cabinet's lexicon
    facts = json.loads((pathlib.Path(__file__).resolve().parents[1] / "dieidos" / "vectors" / "receipt-facts"
                        / "pangram.json").read_text(encoding="utf-8"))
    sent = []

    class Door:
        author = "h"

        def request(self, req, session=None):
            sent.append(req)
            return {"facts": facts, "rank": 9, "lexicon": {"3": "réviser"}}

    j = dd._Bound(Door()).journal(board="tableau-equipe")
    assert sent == [{"type": "dieidos", "op": "journal", "board": "tableau-equipe"}]
    assert j.lexicon == {3: "réviser"}


def test_the_door_answers_in_facts():
    root = pathlib.Path(__file__).resolve().parents[1] / "dieidos" / "vectors" / "receipt-facts"
    facts = json.loads((root / "pangram.json").read_text(encoding="utf-8"))

    class Door:
        author = "h"

        def request(self, req, session=None):
            return {"facts": facts, "rank": 7}

    b = dd._Bound(Door())
    got = b.request("ask", "[vous -> service]   ? <>? (T)i")
    t = Transmission({"state": "served", "receipt": {}, "facts": facts})
    assert got.to_dieidos() == t.receipt.to_dieidos(), "the door's facts and transmit's: the same lines"
    assert b.journal().to_dieidos() == got.to_dieidos()


def test_the_door_refuses_by_name():
    class Door:
        author = "h"

        def __init__(self):
            self.sent = []

        def request(self, req, session=None):
            self.sent.append(req)
            return {"refused": "OFFER_REFUSED"}

    d = Door()
    b = dd._Bound(d)
    try:
        b.request("write", "[vous -> service]   (Y)tokw <>:8 (T)i +h")
        raise AssertionError("a refusal must be raised")
    except dd.Refused as e:
        assert e.code == "OFFER_REFUSED"
    try:
        b.journal(token="tokw", idea="i")
    except dd.Refused:
        pass
    assert d.sent[-1] == {"type": "dieidos", "op": "journal", "token": "tokw", "idea": "i"}


def test_journal_at_and_diff():
    j = dd.Journal(json.loads(json.dumps(dd.parse(VECTORS["blocks"]["scenario"])._data)))
    assert len(j.at(3).lines()) == 3
    assert len(j.diff(5, 7).lines()) == 2


class FakeClient:
    author = "h"

    def __init__(self):
        self.sent = []

    def request(self, req, session=None):
        self.sent.append(req)
        if req.get("op") == "write":
            return {"dieidos": "[service]   (Y)a <>t9:3 (T)i +h\n"}
        if req.get("op") == "ask":
            return {"dieidos": "[service -> vous]   (Y)a <>t1:3 (T)i -]s =2\n"}
        if req.get("op") == "journal":
            return {"dieidos": VECTORS["blocks"]["public"]}
        return {}


def test_bound_requests_are_judged_before_sent():
    c = FakeClient()
    b = dd._Bound(c)
    answer = b.ask("? <>? (T)i")
    assert c.sent[-1] == {"type": "dieidos", "op": "ask", "lines": "[vous -> service]   ? <>? (T)i"}
    assert "⇆t1:3" in answer.to_dieidos()
    try:
        b.ask("? <>? (T)i %")
    except dd.Refused as e:
        assert e.code == "LINE_REFUSED"
    else:
        raise AssertionError("an ill-formed request was sent")
    assert len(c.sent) == 1, "nothing sent when the grammar refuses"
    lst = b.listen("? <>? (T)i", bound=50, within="10min")
    assert lst._q == "[vous ~> service <=50/10min]   ? <>? (T)i"
    p = b.parse("[vous -> service]   (Y)a <>:3 (T)i").proposals[0]
    written = p.validate()
    assert c.sent[-1]["lines"] == "[vous -> service]   (Y)a <>:3 (T)i +h\n"
    assert "✓h" in written.to_dieidos()
    assert len(b.journal().lines()) == 2


def test_a_proposal_is_refused_or_withdrawn_by_name_beside_validate():
    c = FakeClient()
    b = dd._Bound(c)
    p = b.parse("[vous -> service]   (Y)a <>:3 (T)i").proposals[0]
    p.refuse()
    assert c.sent[-1]["lines"] == "[vous -> service]   (Y)a <>:3 (T)i -h\n"
    p.withdraw(by="lead")
    assert c.sent[-1]["lines"] == "[vous -> service]   (Y)a <>:3 (T)i 0lead\n"
    try:
        dd.parse("[vous -> service]   (Y)a <>:3 (T)i").proposals[0].refuse()
    except dd.Refused as e:
        assert e.code == "LINE_REFUSED"
    else:
        raise AssertionError("a proposal without a client was measured")


if __name__ == "__main__":
    failed = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print(f"ok    {name}")
            except Exception as e:  # noqa: BLE001
                failed += 1
                print(f"FAIL  {name}: {e!r}")
    sys.exit(1 if failed else 0)
