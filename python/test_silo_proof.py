"""1.v in Python: the engine proves the silos.

Run: `python test_silo_proof.py` or `pytest`. The engine is played here by `Engine`, which checks each request as the
door does (`personal_graph.graph_checked`: its closed list, nothing else) and answers as `graph.rs` does.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import re
from collections import deque

import pytest

from risen_learning.client import RisenLearningError
from risen_learning.ideas import Board, use_idea
from risen_learning.mapping import Simulation, prove_silos, silo_requests
from test_code import shop

KEYS = {"type", "context", "ref", "nodes", "edges", "entries", "unreached", "deduced"}


class Engine:
    """The door and the engine's `graph` lane, as they answer: reachability in memory, nothing kept."""

    context = "personal"

    def __init__(self):
        self.asked = []

    def request(self, req: dict) -> dict:
        assert set(req) == KEYS and req["type"] == "graph" and req["context"] == "personal"
        assert re.fullmatch(r"[0-9a-f]{32}", req["ref"])
        n = req["nodes"]
        assert all(isinstance(x, int) and not isinstance(x, bool) for e in req["edges"] for x in e)
        assert all(0 <= x < n for e in req["edges"] for x in e) and len({tuple(e) for e in req["edges"]}) == len(req["edges"])
        assert req["entries"] and not set(req["entries"]) & set(req["unreached"]) and len(req["unreached"]) <= 12
        assert all(0 <= d < len(req["edges"]) for d in req["deduced"])
        self.asked.append(req)
        deduced = set(req["deduced"])

        def reached(walk):
            out, nxt = set(req["entries"]), {}
            for i, (a, b) in enumerate(req["edges"]):
                if walk(i):
                    nxt.setdefault(a, []).append(b)
            queue = deque(out)
            while queue:
                for m in nxt.get(queue.popleft(), []):
                    if m not in out:
                        out.add(m)
                        queue.append(m)
            return out

        walked, every = reached(lambda i: i not in deduced), reached(lambda i: True)
        word = lambda u: "raised_hand" if u in walked else "to_see" if u in every else "sure"  # noqa: E731
        return {"ref": req["ref"], "verdicts": [{"node": u, "word": word(u)} for u in req["unreached"]]}


class Choice:
    def __init__(self, id, nature, token):
        self.id, self.nature, self.subject = id, nature, (token,)


def facts(**more):
    """A Map's facts: main → total walked; total → add deduced; `old` and `lone` alone; `twin` reached by a walk."""
    out = {"graph": [["main", "total", 1], ["main", "twin", 1]], "flows": [], "callers": [],
           "code": {"places": {"iTotal": "total"}, "deduced": [["iTotal", "add"]], "unreached": ["old", "lone", "add", "twin"]}}
    out.update(more)
    return out


def test_each_silo_gets_the_engines_word():
    engine = Engine()
    silos = [Choice("c-old", "never_reached", "old"), Choice("c-add", "never_reached", "add"),
             Choice("c-twin", "never_reached", "twin"), Choice("c-prune", "pruning", "total")]
    found = prove_silos(engine, facts(), silos)
    assert found["proven"] == ["c-old"], "nothing of the graph reaches it: proven"
    assert found["not_silo"] == ["c-twin"], "a walked call reaches it: the Map's word was wrong"
    assert found["to_look_at"] == ["c-add", "c-prune"], "only a deduced call reaches it, or another nature: to look at"
    assert found["unasked"] is None and len(engine.asked) == 1


def test_nothing_names_anything():
    requests, numberings = silo_requests(facts(), ["old", "add"])
    sent = repr(requests)
    for name in ("old", "add", "total", "main", "twin", "lone", "iTotal"):
        assert f"'{name}'" not in sent, "only numbers cross, and a ref drawn for this request"
    assert sorted(numberings[0].values()) == sorted({"main", "total", "twin", "add", "old"})


def test_one_request_numbered_anew_holds_twelve_and_says_the_others():
    many = {f"f{i:02}": None for i in range(30)}
    asked, _ = silo_requests(facts(), list(many))
    assert [len(r["unreached"]) for r in asked] == [12], "one request: the others stay to look at"
    again, _ = silo_requests(facts(), list(many))
    assert asked[0]["ref"] != again[0]["ref"], "a ref for each request"
    assert asked[0]["edges"] != again[0]["edges"] or asked[0]["unreached"] != again[0]["unreached"], \
        "the numbering is drawn each time"
    engine = Engine()
    found = prove_silos(engine, facts(), [Choice(f"c-{t}", "never_reached", t) for t in many])
    assert len(engine.asked) == 1 and found["unasked"] == "18 beyond the engine's 12 per request: not presented"
    assert len(found["proven"]) == 12 and len(found["to_look_at"]) == 18, "the twelve presented get a word, not the rest"


def test_the_edges_leave_in_a_drawn_order_within_each_group():
    """Security: the edges' order is the facts' order, which may echo the files'; each group is drawn anew."""
    chain = [[f"w{i:02}", f"w{i + 1:02}", 1] for i in range(20)]
    more = {"graph": chain, "code": {"places": {}, "deduced": [[f"w{i:02}", f"d{i:02}"] for i in range(10)], "unreached": []}}
    seen = []
    for _ in range(2):
        (req,), (numbering,) = silo_requests(facts(**more), ["old"])
        named = [(numbering[a], numbering[b]) for a, b in req["edges"]]
        assert req["deduced"] == list(range(20, 30)), "the deduced stay one range of indices"
        assert sorted(named[:20]) == sorted((a, b) for a, b, _ in chain), "the walked come first, all of them"
        assert all(b.startswith("d") for _, b in named[20:]), "then the deduced, all of them"
        seen.append(req["edges"])
        seen.append(named)
    assert seen[0] != seen[2], "two requests of the same graph never carry the same list of edges"
    assert seen[1] != seen[3], "nor the same order of edges, read back in the code's names"
    assert seen[1][:20] != sorted(seen[1][:20]) or seen[3][:20] != sorted(seen[3][:20]), "the facts' order does not leave"


def test_without_an_entry_nothing_is_presented():
    engine = Engine()
    bare = {"graph": [], "flows": [], "callers": [], "code": {"places": {}, "deduced": [], "unreached": ["old"]}}
    found = prove_silos(engine, bare, [Choice("c-old", "never_reached", "old")])
    assert found["proven"] == [] and found["to_look_at"] == ["c-old"] and found["unasked"] and engine.asked == []


def test_only_on_the_developers_own_space():
    class Firm(Engine):
        context = "firm"

    with pytest.raises(RisenLearningError):
        prove_silos(Firm(), facts(), [Choice("c-old", "never_reached", "old")])


def test_an_answer_to_another_request_is_refused():
    class Wrong(Engine):
        def request(self, req):
            return {**super().request(req), "ref": "0" * 32}

    with pytest.raises(RisenLearningError):
        prove_silos(Wrong(), facts(), [Choice("c-old", "never_reached", "old")])


def test_the_shop_simulated_then_proven(tmp_path):
    """End to end on a written index: `old` heads a chain nothing reaches; the engine proves it, the code says 1."""
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board, board.trial("two lines"):
        total([1, 2])
    simulation = Simulation(board, board._draw())
    assert [c.nature for c in simulation.silo] == ["never_reached"] and simulation.code == 0, "not proven: closes nothing"
    before = str(simulation)
    assert "to look at, not proven" in before
    engine = Engine()
    simulation.prove(engine)
    said = str(simulation)
    assert simulation.silo == [] and len(simulation.proven) == 1 and simulation.code == 1, said
    assert "silo: 1 proven by the engine, to take out" in said and "old" in said
    assert "old" not in repr(engine.asked), "the name stays here"


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-q"]))
