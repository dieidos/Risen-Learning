"""`use_map`: the Map of the code, its replay and its Â« what if Â» (to 174, 176, 179).

    map = use_map                        # the Map (this name hides Python's own `map`)
    print(map)                             # the modules, their flows, the Choices that wait
    print(map.simulate())                  # duplicate, contradiction, silo; then what is new; `.code` 0, 1 or 2
    print(map.anticipate(without=to_csv))  # the Map without the trials to_csv ran in: nothing is written
    print(map.simulate.prove(client))    # each silo proven by the engine, or still Â« to look at Â»

`use_map()` opens the run's Board at the root of the git repository, wherever the program starts, where
`.risen-learning/` lives; the team is the folder's name, and the trial opens and closes with the run.
**The door**: with a sign-in kept on this machine (`risen-learning login`), `use_map`
opens its Board at the team's door, the one that sign-in reaches; with none, without a door, as before. The door is
asked only when the run needs it (a raised hand's precedent, a held function's caller), never a sign-in; without a
network, a raised hand is Silence and a held function stays held.

A `Board` opened by hand (`with Board("team", who=â€¦, door=â€¦):`) is used instead. Its readings, the second level, are
parameters: `focus=` what surrounds an Idea (its thread, or with `level=` the Map around it),
`at=` the Map committed at a revision, `level=` `"module"` or `"function"`, `change=` one change, its Choices and whether it may merge.

**The replay's code**: 0, everything holds; 1, a rule is broken (a duplicate, a contradiction), which
the agent corrects alone; 2, a Choice waits for a person. 1 and 2 block the merge; 3 says the code could not be read,
so nothing is said. What was not checked (no trial) does
not close it, and a silo not proven is Â« to look at Â», never Â« useless Â»: it closes nothing until the
engine proves it.

**The engine proves the silos** (; cahier Â§ 8.5.7, usage 4): `simulation.prove(client)`
presents the Map's call graph to the engine in one held request, on the developer's own space, and nothing of it stays
there. Every node is a number drawn for that request alone (never a token, a name, a path or a value); an edge is a
pair of them, walked by a run or deduced from the index. For each function the Map says never reached, the engine
answers one word: `sure`, nothing of the graph reaches it, the silo is **proven** and the agent takes it out alone;
`to_see`, only deduced calls reach it, it stays **to look at**; `raised_hand`, a walked call reaches it, it is **not a
silo** and the Map's word is wrong. A silo the engine did not answer for stays to look at. One request, twelve silos
at most: the others stay to look at, and it is said.

**The engine, asked on its own**: with a sign-in kept on this machine, `map.simulate` asks the same
proof itself, and presents the trials as games — each trial a game, each probed call a step (its move a number drawn
for the request, its result's shape in ten numbers), won when the trial ended without an error — so that the engine says
which earlier trial the last one looks like, and proposes trials to play (named here, never played). At most one
request of each kind, within `ENGINE_WAIT`; past the engine's bounds nothing is sent, and it is said. What the engine
says is to look at: `.code` does not change unless `prove(client)` was asked by hand. `map.anticipate()` presents the
trials it keeps to the engine the same way; the Map it redraws never leaves. Without a sign-in kept, nothing is asked.
"""

from __future__ import annotations

import atexit
import json
import os
import pathlib
import sys
import time

from . import map_files, probe
from .ideas import _open, _session, _trial
from .transport import within_due

__all__ = ["use_map", "Map", "Simulation", "prove_silos"]

#: The three rules, in the order the replay says them.
THREE = ("duplicate", "contradiction", "silo")
#: The ledger of the last run, kept on this machine for `risen-learning map anticipate`. Never committed.
LAST_RUN = "last-run.json"
#: The rules' findings of the last simulation, kept on this machine: ids and tokens, never a name.
FINDINGS = "findings.json"

_opened: "list" = []  # the Board `use_map()` opened itself, closed at the end of the run


def _root(start: "str | os.PathLike" = ".") -> pathlib.Path:
    """The root of the git repository around `start`, else `start` itself."""
    top = (probe._core().git(["rev-parse", "--show-toplevel"], start) or b"").decode("utf-8", "replace").strip()
    return pathlib.Path(top or start).resolve()


def _board():
    """The Board in use: one opened by hand, else the one `use_map()` opened, else a new one at the git root."""
    from .team_board import Board

    session = _session.get() or (_open[-1] if _open else None)
    if isinstance(session, Board):
        return session
    root = _root()
    from .project import survey

    found = [r for r, _ in survey(root)[0]] or [root]
    board = Board(root.name, root=root, code=[str(r) for r in found], door=_kept_door())
    board.__enter__()
    name = pathlib.Path(sys.argv[0] or "run").name
    trial = _trial.set(name)  # the trial follows the run
    board._run_trial = name  # each call from the outside is a trial of its own
    _opened.append((board, trial))
    atexit.register(_close)
    return board


class _KeptDoor:
    """The team's door of the sign-in kept here: the Client is made at the first request, not before, so
    a run that asks nothing of the door sends nothing. Without it (none kept any more, refused, no network), each
    request fails: a raised hand is Silence, a held function stays held."""

    _TRIED = object()  # tried, and no sign-in: kept for the Board's life, never tried again at each point
    _AGAIN_S = 30.0  # tried, and no answer: not tried again at each point either, only once this time has passed

    def __init__(self):
        self._client = self._failed_at = None

    def request(self, req: dict) -> dict:
        from .client import RisenLearningError, _kept_client

        if self._failed_at is not None and time.monotonic() - self._failed_at >= self._AGAIN_S:
            self._client = self._failed_at = None
        if self._client is None:
            try:
                self._client = _kept_client() or self._TRIED
            except Exception:  # noqa: BLE001 — no network, a door that does not answer: nothing, for now
                self._client, self._failed_at = self._TRIED, time.monotonic()
        if self._failed_at is not None:
            raise RisenLearningError("TRANSPORT", "the sign-in kept on this machine could not be used: the service did not answer")
        if self._client is self._TRIED:
            raise RisenLearningError("NO_KEPT_SIGN_IN", "no sign-in kept on this machine: risen-learning login")
        try:
            return self._client.request(req)
        except Exception:
            if getattr(self._client, "_tokens", ...) is None:  # a logout, said by the renewal: not tried again
                self._client = self._TRIED
            raise


def _kept_door():
    """The door of `use_map`'s Board: the kept sign-in's, or none. Looked for on this machine alone."""
    from .client import _kept_sign_in_here

    return _KeptDoor() if _kept_sign_in_here() else None


def _close() -> None:
    while _opened:
        board, trial = _opened.pop()
        try:
            _trial.reset(trial)
        except ValueError:
            pass  # set inside another context (`asyncio.run`), which ended with it; the run is still kept
        board.__exit__(None, None, None)  # it keeps the run


def use_map(*, focus=None, at: "str | None" = None, level: "str | None" = None, change: "str | None" = None):
    """The Map. With no reading, the live Map of this run; with one, what it reads."""
    board = _board()
    if focus is None and at is None and level is None and change is None:
        return Map(board)
    return board._draw(focus=focus, at=at, level=level, change=change)


class Map:
    """The Map of the run: drawn again each time it is read, from the passages so far."""

    def __init__(self, board):
        self._board = board

    def _drawn(self):
        return self._board._draw()

    def __str__(self) -> str:
        return str(self._drawn())

    @property
    def lines(self) -> str:
        """The Map in Dieidos lines, judged by the Language."""
        return self._drawn().lines

    @property
    def facts(self) -> dict:
        """What the Map knows: fingerprints and tokens, never a value or a name."""
        return self._drawn().facts

    def simulate(self) -> "Simulation":
        """The Map replayed against the committed one: the three rules, then what is new; its `code`, 0, 1 or 2."""
        return Simulation(self._board, self._drawn())

    def anticipate(self, *, only=None, without=None):
        """The Map of some trials only — trial labels, or probed functions standing for the trials they ran in.
        Would it give the same without this piece? Nothing is written, and nothing is taken out of the code."""
        if only is None and without is None:
            raise TypeError("anticipate: only= or without=")
        said = ", ".join(_said(x) for x in _items(without if only is None else only))
        title = f"Anticipated before an agent acts, {'without' if only is None else 'only'} {said} (nothing is written)"
        return _anticipated(self._board, self._board._draw(only=only, without=without, title=title), only, without)


def _items(what) -> list:
    return list(what) if isinstance(what, (list, tuple, set, frozenset)) else [what]


def _said(item) -> str:
    return item if isinstance(item, str) else getattr(item, "__name__", repr(item))


class Simulation:
    """What the replay finds: the three rules (`duplicate`, `contradiction`, `silo`), then what is new (`new`)."""

    def __init__(self, board, drawn):
        self._board, self._drawn = board, drawn
        found = {word: [c for c in drawn.choices if c.replay == word] for word in THREE}
        self.duplicate, self.contradiction, self.silo = (found[w] for w in THREE)
        self.new = drawn.new
        self.unread = board.code_unread()
        self.trials = bool(drawn.facts.get("ideas"))
        self._doors = bool((drawn.facts.get("code") or {}).get("doors"))  # a silo is what no door reaches
        self._accepted: list[str] = []
        self.corrected = [] if self.unread else _corrected(board, [*self.duplicate, *self.contradiction, *self.silo],
                                                           self.trials, self._accepted)
        self.proven: list = []  # silos the engine proved: nothing of the graph reaches them
        self.not_silo: list = []  # silos a walked call reaches: the Map's Â« never reached Â» was wrong
        self.proof: "str | None" = None  # why no proof was asked, when none was
        self._engine_said: "list[str]" = []  # what the engine said of the trials, in the local names
        self._asked = False  # the proof asked by hand (`prove`): only then may it change the code
        _engine_reads(self)  # with a sign-in kept here, the engine is asked, in transit; else nothing

    def prove(self, client) -> "Simulation":
        """The silos presented to the engine (`prove_silos`): each proven, still to look at, or not a silo."""
        self._proved(prove_silos(client, self._drawn.facts, self.silo))
        self._asked = True
        return self

    def _proved(self, found: dict) -> None:
        proven, reached = set(found["proven"]), set(found["not_silo"])
        self.proven += [c for c in self.silo if c.id in proven]
        self.not_silo += [c for c in self.silo if c.id in reached]
        self.silo = [c for c in self.silo if c.id not in proven | reached]
        self.proof = found["unasked"]

    @property
    def code(self) -> int:
        """0, everything holds; 1, a rule is broken, the agent corrects it alone; 2, a Choice waits for a person;
        3, the code could not be read, so nothing is said. A silo not proven closes nothing."""
        if self.unread:
            return 3
        # a proven silo, the agent takes it out alone (160) — when the proof was asked by hand: the engine asked on its
        # own never changes what the code means, and never fails a green run
        if self.duplicate or self.contradiction or (self.proven and self._asked):
            return 1
        return 2 if self.new else 0

    def lines(self) -> "list[str]":
        """The replay, line by line: each rule, then what is new, each finding with where it lies."""
        keys = self._board._code_names or {}
        out = []

        def said(c) -> str:
            key = keys.get(c.subject[0]) if c.subject else None
            return f"    - {c}" + (f"\n        at {key}" if key else "")

        if self.unread:
            out.append(f"  Not replayed: the code of {', '.join(self.unread)} was not read; index it, then replay.")
        for word in THREE:
            found = getattr(self, word)
            if word == "silo" and self.proven:
                out.append(f"  silo: {len(self.proven)} proven by the engine, to take out")
                out += [said(c) for c in self.proven]
            if word == "silo" and self.not_silo:
                out.append(f"  not a silo: {len(self.not_silo)}, a walked call reaches it (the Map said never reached)")
                out += [said(c) for c in self.not_silo]
            if found and word == "silo":
                out.append(f"  silo: {len(found)} to look at, not proven: nothing is taken out"
                           + (f" ({self.proof})" if self.proof else ""))
            elif found:
                out.append(f"  {word}: {len(found)}, to correct")
            elif word == "silo" and (self.proven or self.not_silo):
                continue
            elif word != "silo" and not self.trials:  # two results compared, a changed one: only trials say it
                out.append(f"  {word}: not checked. It takes trials run under the probes; the code alone does not say it.")
            elif word == "silo" and not self._doors:  # without a door, nothing was checked: never « none »
                out.append("  silo: not checked. It takes a door, named in .risen-learning/doors or accepted with map --accept.")
            else:
                out.append(f"  {word}: none" + ("" if self.trials else ", in what the code says of itself"))
            out += [said(c) for c in found]
        if self._accepted:
            out.append(f"  Accepted in the Map: {len(self._accepted)}")
            out += [f"    - {said}" for said in self._accepted]
        if self.corrected:
            out.append(f"  Corrected since the last simulation: {len(self.corrected)}")
            out += [f"    - {said}" for said in self.corrected]
        out += self._engine_said  # the engine, when the engine was asked: to look at, never a rule
        out.append(f"  New, to decide: {len(self.new)}" if self.new else "  Nothing new to decide.")
        out += [said(c) for c in self.new]
        return out

    def __str__(self) -> str:
        return "\n".join([f"Simulation of {self._board.team}: what changed since the committed Map", *self.lines()])


@map_files.one_at_a_time
def _corrected(board, found: list, trials: bool, accepted: list[str]) -> "list[str]":
    """What the agent corrected since the last simulation: a finding of the rules then, gone now. A
    duplicate or a contradiction is said gone only when trials ran (without them, it was not checked, and stays kept).
    The findings are kept in `.risen-learning/findings.json`, on this machine: ids, natures and tokens, never a name."""

    from .team_board import _NATURE_SAYS, Choice

    folder = pathlib.Path(board.dir)
    path = folder / FINDINGS
    try:
        before = json.loads(map_files.local(path) or "[]")
    except (OSError, ValueError):
        before = []
    now = {c.id for c in found}

    def named(token: str) -> str:  # an Idea taken out of the code, or not run this time, has no name here
        name = board.name(token)
        return "an Idea no longer run" if name == token else name

    gone, kept = [], []
    for f in before:
        if f.get("id") in now:
            continue
        if f.get("replay") != "silo" and not trials:
            kept.append(f)  # not checked this time
            continue
        c = Choice(f["id"], f["nature"], "", tuple(f.get("subject", ())), (), None, None, f.get("replay"))
        target = accepted if f.get("accepted") is True else gone
        target.append(_NATURE_SAYS[c.nature](c, named) if c.nature in _NATURE_SAYS else c.nature)
    if folder.is_dir():
        map_files.ignore_local(folder)
        kept += [{"id": c.id, "nature": c.nature, "replay": c.replay, "subject": list(c.subject)} for c in found]
        map_files.put(path, json.dumps(kept, indent=1, sort_keys=True) + "\n")
    return gone


# ------------------------------------------------------------------------------------- the engine proves the silos

def silo_requests(facts: dict, unreached: list) -> "tuple[list[dict], list[dict]]":
    pairs = json.loads(probe._core().prepare("graph", json.dumps([facts, unreached])))
    return [req for req, _ in pairs], [dict(enumerate(order)) for _, order in pairs]


def prove_silos(client, facts: dict, silos: list) -> dict:
    """The silos the Map says never reached, presented to the engine, on the developer's own space.
    â†’ `{"proven": [Choice ids], "to_look_at": [ids], "not_silo": [ids], "unasked": None | why}`. A silo of another
    nature (a pruning), or one the engine gave no word for, stays to look at: nothing is taken out without a proof."""
    from .client import RisenLearningError

    out = {"proven": [], "to_look_at": [c.id for c in silos], "not_silo": [], "unasked": None}
    head = {c.subject[0]: c.id for c in silos if c.nature == "never_reached" and c.subject}
    if not head:
        return out
    if getattr(client, "context", None) != "personal":
        raise RisenLearningError("NOT_HELD", "a call graph is presented by its own developer, on their own space")
    requests, numberings = silo_requests(facts, list(head))
    req, order = (requests[0], list(numberings[0].values())) if requests else (None, [])
    got = client.request(req) if req else None
    data = [req, order, got, list(head.items()), out["to_look_at"]]
    reply = probe._core().reply("graph", json.dumps(data))
    if reply is None:
        raise RisenLearningError("OUT_REFUSED", "the engine's answer is not the one asked for")
    return json.loads(reply)


# ------------------------------------------------------------- the engine, asked on its own (;)

#: How long a simulation waits for the engine, everything included (the sign-in found, the graph, the games): past it,
#: the local Map is what is said, as without a network.
ENGINE_WAIT = 8.0
#: The kept sign-in's Client, looked for once per process: `None` not yet, `False` none or not yet arrived.
_ENGINE: "object | None" = None


def _engine_client():
    """The Client of the sign-in kept here, made once per process; `None` without one. Never a sign-in asked."""
    global _ENGINE
    if _ENGINE is None:
        _ENGINE = False
        from .client import _kept_client

        try:
            within_due(ENGINE_WAIT)
            _ENGINE = _kept_client() or False
            if _ENGINE:
                _ENGINE.context = "personal"  # the Map's requests are the developer's own; this Client serves them alone
        except Exception:  # noqa: BLE001 — no network, a door that does not answer: none, for this process
            _ENGINE = False
    return _ENGINE or None


def _within(work, wait: float):
    """`work()` in a thread of its own, waited for `wait` seconds at most; its result, else `None`. Whatever it raises
    is kept here: its text is never said."""
    import threading

    from . import transport

    box: list = []
    due = time.monotonic() + wait

    def run():  # one deadline for the whole work; past it, no request starts, none waits longer
        transport.DUE.at = due
        try:
            box.append(work())
        except Exception:  # noqa: BLE001 — Silence: the local Map is what is said
            pass

    t = threading.Thread(target=run, name="risen-learning-request", daemon=True)
    t.start()
    t.join(wait)
    return box[0] if box else None


def _engine_reads(simulation) -> None:
    """with a sign-in kept on this machine, the silos the Map says never reached are presented to the
    engine (`graph`), at most one request, within `ENGINE_WAIT`. Without a sign-in kept, nothing is asked, and nothing
    is said; an engine that does not answer in time, or refuses, is Silence: the local Map is what is said."""
    from .client import _kept_sign_in_here

    if simulation.unread or not _kept_sign_in_here():
        return
    silos = [c for c in simulation.silo if c.nature == "never_reached" and c.subject]
    games, why = _trial_games(simulation._board)
    if why:
        simulation._engine_said.append(f"  {why}")  # B3: nothing sent beyond the bounds, and said
    found: dict = {}

    def ask():  # one budget for both: the graph, then the games; what arrived in time is what is said
        client = _engine_client()
        if client is None:
            return
        if silos:
            within_due(ENGINE_WAIT)
            found["graph"] = prove_silos(client, simulation._drawn.facts, simulation.silo)
        if games:
            within_due(ENGINE_WAIT)  # a slow graph: past the wait, no game request starts
            found["game"] = _games_said(simulation._board, client.request(games[0]), *games[1:], request=games[0])

    _within(ask, ENGINE_WAIT)
    if isinstance(found.get("graph"), dict):
        simulation._proved(found["graph"])
    simulation._engine_said += found.get("game") or []


def _trial_games(board, labels=None):
    passages = [p for p in board.passages() if p.get("trial") is not None]
    rows = [(p["trial"], p["idea"], p.get("output_shape") or "") for p in passages
            if labels is None or p["trial"] in labels]
    labels_seen = {r[0] for r in rows}
    if labels_seen.intersection(getattr(board, "_unknown_verdicts", ())):
        return None, "Trial verdicts unknown. Run the tests again before asking for advice."
    verdicts = {t: board._won(t, passages) for t in labels_seen}
    return json.loads(probe._core().prepare("game", json.dumps([rows, verdicts])))


def _games_said(board, got, by_ref: dict, by_number: list, request=None) -> "list[str]":
    data = [got, by_ref, [board.name(t) for t in by_number], request]
    return json.loads(probe._core().reply("game", json.dumps(data)) or "[]")


def _anticipated(board, drawn, only, without):
    """`map.anticipate()`: the Map redrawn here, and nothing of it leaves; with a sign-in kept on this machine, the
    trials kept are presented to the engine as games, within `ENGINE_WAIT`."""

    from .client import _kept_sign_in_here

    drawn._engine_said = []
    if not _kept_sign_in_here():
        return drawn
    chosen = json.loads(board._selection(only, without))
    every = list(dict.fromkeys(p["trial"] for p in board.passages() if p.get("trial") is not None))
    labels = [t for t in (every if chosen["with"] is None else chosen["with"]) if t not in set(chosen["without"])]
    games, why = _trial_games(board, labels)
    if why:
        drawn._engine_said.append(f"  {why}")
    if not games:
        return drawn
    said: list = []

    def ask():
        client = _engine_client()
        if client is not None:
            within_due(ENGINE_WAIT)
            said.extend(_games_said(board, client.request(games[0]), *games[1:], request=games[0]))

    _within(ask, ENGINE_WAIT)
    drawn._engine_said += said
    return drawn
