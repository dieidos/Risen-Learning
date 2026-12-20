"""with a sign-in kept on this machine, `map.simulate` presents the silos to the
engine on its own: one request, within `ENGINE_WAIT`, Silence otherwise; the code never changes meaning. No network:
the engine is `test_silo_proof.Engine`, the sign-in a stand-in. Never the real secure store."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import re
import time

import pytest

from risen_learning import client, mapping
from risen_learning.ideas import Board, use_idea
from risen_learning.mapping import Simulation
from test_code import shop
from test_dead_kept_sign_in import _keep, chain  # noqa: F401 — the fixture
from test_silo_proof import Engine


@pytest.fixture
def shop_board(tmp_path):
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board, board.trial("two lines"):
        total([1, 2])
    return board


@pytest.fixture
def kept(monkeypatch):
    """A sign-in kept here, and the process's Client not yet looked for."""
    monkeypatch.setattr(client, "_kept_sign_in_here", lambda endpoint=None: True)
    monkeypatch.setattr(mapping, "_ENGINE", None)
    made = []

    def give(engine):
        monkeypatch.setattr(client, "_kept_client", lambda endpoint=None: made.append(1) or engine)
        return made

    return give


def test_without_a_kept_sign_in_nothing_is_asked(shop_board, monkeypatch):
    monkeypatch.setattr(client, "_kept_sign_in_here", lambda endpoint=None: False)
    monkeypatch.setattr(client, "_kept_client", lambda endpoint=None: pytest.fail("a Client looked for"))
    simulation = Simulation(shop_board, shop_board._draw())
    assert len(simulation.silo) == 1 and simulation.proven == [] and simulation.code == 0


def test_with_one_the_silo_is_proven_and_the_code_does_not_move(shop_board, kept):
    engine = Engine()
    kept(engine)
    simulation = Simulation(shop_board, shop_board._draw())
    said = str(simulation)
    assert len(engine.asked) == 1, "one request"
    assert len(simulation.proven) == 1 and simulation.silo == [] and "proven by the engine" in said
    assert simulation.code == 0, "G4: the engine asked on its own never changes the code"
    assert simulation.prove(Engine()).code == 1, "asked by hand, as before"


def test_one_client_per_process_and_silence_within_the_wait(shop_board, kept, monkeypatch):
    class Slow(Engine):
        def request(self, req):
            time.sleep(5)
            return super().request(req)

    made = kept(Slow())
    monkeypatch.setattr(mapping, "ENGINE_WAIT", 0.3)
    start = time.monotonic()
    first = Simulation(shop_board, shop_board._draw())
    second = Simulation(shop_board, shop_board._draw())
    assert time.monotonic() - start < 2, "G2: never past the wait"
    assert made == [1], "G2: one attempt per process"
    assert first.proven == [] and len(first.silo) == 1 and first.code == second.code == 0


def test_a_slow_graph_and_no_game_request_after_the_wait(three_trials, kept, monkeypatch):
    """one deadline for the graph and the games; past it, no request starts, even in the background."""
    class SlowGraph(Games):
        def request(self, req):
            if req.get("type") == "graph":
                time.sleep(0.6)
            return super().request(req)

    engine = SlowGraph()
    kept(engine)
    monkeypatch.setattr(mapping, "ENGINE_WAIT", 0.3)
    simulation = Simulation(three_trials, three_trials._draw())
    time.sleep(1.0)  # the graph's thread has ended by now: had it gone on, the game request would be here
    assert len(engine.asked) == 1 and engine.games == [], "no game request past the wait"
    assert simulation.code == 0 and "the engine" not in str(simulation)


def test_past_the_deadline_no_request_starts_on_the_wire():
    from risen_learning import transport

    transport.DUE.at = time.monotonic() - 1
    try:
        with pytest.raises(transport.TransportError):
            transport.Transport("https://door.test", None)._post({"jsonrpc": "2.0"})
    finally:
        del transport.DUE.at
    assert transport.within_due(5.0) == 5.0, "unset elsewhere: nothing changes"


def test_a_refusal_is_silence_and_its_text_is_never_said(shop_board, kept):
    class Refusing:
        context = "personal"

        def request(self, req):
            raise RuntimeError("SECRET-TEXT of the engine's refusal")

    kept(Refusing())
    simulation = Simulation(shop_board, shop_board._draw())
    assert "SECRET-TEXT" not in str(simulation) and len(simulation.silo) == 1 and simulation.code == 0


def test_check_never_fails_a_green_run_because_of_the_engine(shop_board, kept):
    """G4, as `pytest --probes=check` reads it: the code the engine leaves is the code without it."""
    kept(Engine())
    asked = Simulation(shop_board, shop_board._draw()).code
    mapping._ENGINE = False
    alone = Simulation(shop_board, shop_board._draw()).code
    assert asked == alone == 0


def test_the_login_that_keeps_the_sign_in_says_what_will_leave(monkeypatch, tmp_path):
    """one fixed line, said by the gesture that keeps the sign-in; none when it is not kept here."""
    import sys

    import no_real_keychain
    from risen_learning import Client, oauth

    store: dict = {}
    no_real_keychain.fake_keyring(store)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    monkeypatch.setattr(oauth, "_terminal", lambda stream: stream is sys.stdin)
    monkeypatch.setattr(oauth, "discover", lambda endpoint: {"token_endpoint": "https://door.example/token"})
    monkeypatch.setattr(oauth, "device_login", lambda meta, say, client_id=None, **_: oauth.Tokens(
        "a1", "r1", client_id, meta["token_endpoint"]))
    said: list = []
    Client.login("https://door.example", say=said.append)
    assert said.count(client.ENGINE_SENDS) == 1 and "never a value" in client.ENGINE_SENDS
    said.clear()
    Client.login("https://door.example", say=said.append)  # found kept: said once, at the gesture, not at each start
    assert client.ENGINE_SENDS not in said


# ------------------------------------------------------------------------------ B: the trials as games

GAME_KEYS = {"type", "context", "moves", "present", "games"}


class Games(Engine):
    """The door's `game` lane, checking each request as `personal_game.checked` does (its closed list, its bounds),
    answering as the engine does: the engine's analogue (a kept game, after a full window) and one proposal; `graph` as
    before."""

    def __init__(self):
        super().__init__()
        self.games = []

    def request(self, req):
        if req.get("type") != "game":
            return super().request(req)
        small = lambda v, below: isinstance(v, int) and not isinstance(v, bool) and 0 <= v < below  # noqa: E731
        assert set(req) == GAME_KEYS and req["context"] == "personal"
        moves, games = req["moves"], req["games"]
        assert small(moves, 257) and moves >= 1 and 1 <= len(games) <= 32
        refs = [g["ref"] for g in games]
        assert len(set(refs)) == len(refs) and req["present"] in refs
        assert all(set(g) == {"ref", "steps"} and re.fullmatch(r"[0-9a-f]{32}", g["ref"]) for g in games)
        steps = [s for g in games for s in g["steps"]]
        assert len(steps) <= 256 and sum(len(s["moves"]) for s in steps) <= 256
        for s in steps:
            assert set(s) == {"moves", "shape", "won"} and isinstance(s["won"], bool)
            assert 1 <= len(s["moves"]) and all(small(m, moves) for m in s["moves"])
            assert len(s["shape"]) == 10 and all(small(n, 256) for n in s["shape"])
        self.games.append(req)
        other = next(r for r in refs if r != req["present"])
        trial = next(g for g in games if g["ref"] == other)
        win = next((i for i, step in enumerate(trial["steps"][2:], 1) if step["won"]), None)
        anticipation = {"word": "analogue", "game": other, "at": 2, "won": win is not None}
        if win:
            anticipation["in"] = win
        return {"anticipation": anticipation,
                "simulation": {"episodes": 1, "lesson": 1, "proposals": [{"moves": [0], "seen": False, "won": False}]}}


@pytest.fixture
def three_trials(tmp_path):
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board:
        with board.trial("two lines"):
            [total([1, 2]) for _ in range(3)]
        with pytest.raises(ZeroDivisionError), board.trial("a broken line"):
            [total([3]) for _ in range(3)]
            raise ZeroDivisionError
        with board.trial("one line"):
            [total([4]) for _ in range(3)]
    return board


def test_the_trials_go_as_games_drawn_anew_each_request(three_trials, kept):
    """B1: the moves' numbering, the refs and the games' order are drawn for each request; the verdict on the last
    step only; the present game is the last trial."""
    engine = Games()
    kept(engine)
    Simulation(three_trials, three_trials._draw())
    mapping._ENGINE = None
    Simulation(three_trials, three_trials._draw())
    a, b = engine.games
    assert {g["ref"] for g in a["games"]}.isdisjoint(g["ref"] for g in b["games"]), "refs drawn anew"
    for req in (a, b):
        assert len(req["games"]) == 3
        for g in req["games"]:
            assert all(s["won"] is False for s in g["steps"][:-1]), "won is said at the last step alone"
        assert sorted(g["steps"][-1]["won"] for g in req["games"]) == [False, True, True], "the broken trial is lost"
    seen = set()
    for _ in range(12):
        (req, _, _), _ = mapping._trial_games(three_trials)
        seen.add(tuple(g["steps"][-1]["won"] for g in req["games"]))
    assert len(seen) > 1, "the games' order is drawn: the lost one is not always in the same place"
    said = str(Simulation(three_trials, three_trials._draw()))
    assert "The last trial looks like" in said and "The engine proposes 1 trial(s)" in said and "plays none" in said


def test_nothing_of_a_trial_crosses_but_numbers(three_trials, kept):
    engine = Games()
    kept(engine)
    Simulation(three_trials, three_trials._draw())
    assert len(engine.games) == 1
    _check_trial_payload(engine.games[0])


def _check_trial_payload(request):
    # Only these two identifier positions can contain a random hex substring such as "add".
    refs = [game["ref"] for game in request["games"]]
    assert request["present"] in refs
    assert all(isinstance(ref, str) and re.fullmatch(r"[0-9a-f]{32}", ref) for ref in refs)
    sent = repr({**request, "present": None, "games": [{**game, "ref": None} for game in request["games"]]})
    for word in ("two lines", "broken", "one line", "total", "add", "ZeroDivision"):
        assert word not in sent


def test_trial_checks_exempt_only_valid_game_references():
    ref = "0" * 29 + "add"
    game = {"ref": ref, "steps": []}
    request = {"present": ref, "games": [game]}
    _check_trial_payload(request)
    with pytest.raises(AssertionError):
        _check_trial_payload({"present": "broken", "games": [{"ref": "broken"}]})
    with pytest.raises(AssertionError):
        _check_trial_payload({**request, "games": [{**game, "steps": [{"ref": ref}]}]})
    with pytest.raises(AssertionError):
        _check_trial_payload({**request, "name": "add"})


def test_beyond_the_bounds_nothing_is_sent_and_it_is_said(tmp_path, kept, monkeypatch):
    """B3: past 32 trials, nothing is sent, never a selection; one fixed line."""
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board:
        for n in range(33):
            with board.trial(f"t{n}"):
                total([n])
    engine = Games()
    kept(engine)
    said = str(Simulation(board, board._draw()))
    assert engine.games == []
    assert "The engine was not asked: 33 trials, " in said and "at most 32 trials and 256 steps" in said


def test_the_verdicts_kept_here_are_a_rank_and_a_bit(three_trials):
    """B2: `.risen-learning/verdicts.json`, out of git, replaced at each run: ranks and bits, nothing else."""
    import json

    path = three_trials._keep_run().parent / "verdicts.json"
    assert json.loads(path.read_text(encoding="utf-8")) == [[1, True], [2, False], [3, True]]
    assert "verdicts.json" in (path.parent / ".gitignore").read_text(encoding="utf-8")
    text = path.read_text(encoding="utf-8")
    assert not any(w in text for w in ("two lines", "broken", "one line", "Zero")), "no label, no message"
    three_trials._lose("two lines")
    three_trials._keep_run()
    assert json.loads(path.read_text(encoding="utf-8")) == [[1, False], [2, False], [3, True]], "replaced at each run"


def test_a_call_from_the_outside_is_won_when_it_ends_without_an_error(tmp_path):
    """Under `use_map`, each call from the outside is a trial: won when it ended without an error."""
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board:
        with board.trial("fine"):
            total([1])
        with board.trial("broken"):
            try:
                total(None)
            except TypeError:
                pass  # caught by the caller: the call itself ended on an error
        board._verdicts.clear()  # as if no trial block had said it
        assert board._won("fine") is True and board._won("broken") is False


def test_anticipate_asks_the_engine_of_the_trials_kept_and_the_map_stays_here(three_trials, kept):
    """C: the trials the anticipation keeps are presented as games; the Map redrawn never leaves."""
    from risen_learning.mapping import Map

    engine = Games()
    kept(engine)
    anticipated = str(Map(three_trials).anticipate(without="one line"))
    assert len(engine.games) == 1 and len(engine.games[0]["games"]) == 2, "the trials it keeps, and those alone"
    assert "The last trial looks like" in anticipated
    assert "nodes" not in engine.games[0] and engine.asked == [], "no graph for an anticipation"


def test_the_moves_are_numbered_anew_for_each_request():
    """B1 (A3 likewise): a probed function's number is drawn for one request alone, apart from the graph's."""

    class Six:
        def _won(self, label, passages=None):
            return True

        def passages(self):
            return [{"trial": "a", "idea": f"i{n}", "output_shape": "i"} for n in range(6)]

    seen = {tuple(s["moves"][0] for s in mapping._trial_games(Six())[0][0]["games"][0]["steps"]) for _ in range(20)}
    assert len(seen) > 1


def test_the_real_kept_client_presents_the_silo_then_the_games(three_trials, chain, monkeypatch):
    """The Client the Map makes of the kept sign-in, not a stand-in: its graph is presented, and the games after it."""
    from risen_learning import kept_sign_in, oauth

    endpoint = client.door()
    _keep(chain, endpoint, "r0", "a0")
    monkeypatch.setattr(oauth, "discover", lambda e: {"token_endpoint": e + "/token"})
    monkeypatch.setattr(client.Client, "post", None, raising=False)
    monkeypatch.setattr(mapping, "_ENGINE", None)
    engine = Games()
    monkeypatch.setattr(client.Client, "request", lambda self, req, session=None: engine.request(req))
    assert kept_sign_in.load(endpoint, oauth.fixed_client_id(None), {"token_endpoint": endpoint + "/token"})
    simulation = Simulation(three_trials, three_trials._draw())
    assert len(engine.asked) == 1 and len(engine.games) == 1, "one graph, one set of games"
    assert len(simulation.proven) == 1 and simulation.silo == []
