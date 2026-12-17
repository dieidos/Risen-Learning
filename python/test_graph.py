"""The probe on a node of the graph: from one probed function, the Map holds what
leads to it and what it leads to, run, not deduced; a recursion folds into one node; the order is upstream first."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import importlib.util
import json
import pathlib
import sys
import tempfile
import textwrap

import pytest

from risen_learning import _core, use_idea
from risen_learning.ideas import Board, _Observer

SHOP = textwrap.dedent('''
    def main():
        return handler(3)

    def handler(n):
        return total(n)

    def total(n):
        return tax(n) + walk(n)

    def tax(n):
        return rate() * n

    def rate():
        return 2

    def walk(n):
        return visit(n) if n > 0 else 0

    def visit(n):
        return walk(n - 1) + 1
''')


@pytest.mark.skipif(not _Observer.available(), reason="the calls around the probes are read from Python 3.12")
def test_one_probe_maps_upstream_and_downstream():
    with tempfile.TemporaryDirectory() as code, tempfile.TemporaryDirectory() as repo:
        path = pathlib.Path(code) / "shop_graph.py"
        path.write_text(SHOP, encoding="utf-8")
        spec = importlib.util.spec_from_file_location("shop_graph", path)
        shop = importlib.util.module_from_spec(spec)
        sys.modules["shop_graph"] = shop
        spec.loader.exec_module(shop)
        try:
            shop.total = use_idea(shop.total)  # one probe, on one node
            with Board("graph-team", root=repo, code=code) as board:
                with board.trial("one call"):
                    assert shop.main() == 3 * 2 + 3
            facts = json.loads(board._ledger.facts_json(None, None))
            ledger = board._ledger
            key = lambda name: f"shop_graph.py:{name}"  # noqa: E731
            token = lambda name: ledger.idea(key(name))  # noqa: E731
            idea = ledger.idea(shop.total.key)
            around = json.loads(_core.around(json.dumps(facts), idea))
            assert around["upstream"] == [token("main"), token("handler")], "upstream, from the entry"
            assert set(around["downstream"]) == {token(n) for n in ("tax", "rate", "walk", "visit")}, "down to the end"
            assert sorted(around["cycles"]) == [sorted([token("walk"), token("visit")])], "the recursion is one node"
            graph = [(a, b) for a, b, _ in facts["graph"]]
            assert (token("tax"), token("rate")) in graph, "a call under an unprobed function is an edge"
            assert (token("main"), token("handler")) in graph and (token("handler"), idea) in graph
            lines = _core.lines(json.dumps(facts))
            assert lines.index(f"i{token('main')}") < lines.index(f"i{idea}") < lines.index(f"i{token('rate')}"), \
                "the lines go upstream to downstream"
            seen = str(board._draw(focus=shop.total))
            assert "Upstream, from the entry: main → handler" in seen, seen
            assert "Downstream, in order: " in seen, seen
            down = seen.split("Downstream, in order: ")[1].splitlines()[0].split(", ")
            assert down.index("tax") < down.index("rate"), "downstream in order: tax before what it calls"
            assert any(c in seen for c in ("walk ⇄ visit", "visit ⇄ walk")), seen
            assert "Graph run: 7 functions" in str(board._draw()), str(board._draw())
        finally:
            sys.modules.pop("shop_graph", None)
