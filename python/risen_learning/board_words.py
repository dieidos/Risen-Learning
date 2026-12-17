"""What a Board says: a Choice's words (`_PLAIN`, `_NATURE_SAYS`), a Choice, what the Map drew (`Drawn`), and where
a result comes from (`Thread`). Moved out of team_board.py on, at its 500-line limit; team_board.py
re-exports them."""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .team_board import Board

#: The forms of a Choice kept from an earlier outbox: its id and its point, nothing else.
_ID, _POINT = re.compile(r"^[0-9a-f]{32}$"), re.compile(r"^[0-9a-f]{16}$")
_PLAIN = {  # a Choice's words without any name: what leaves by default
    "first_flow": "first flow between two Ideas of the code",
    "bypassed_door": "a door of the code gone round",
    "first_caller": "a first caller of an Idea of the code",
    "changed_trial": "a trial that now gives something else",
    "duplicate": "two Ideas of the code that give the same results",
    "repeated_work": "one Idea run twice for one result",
    "renamed": "an Idea of the code that seems to have changed its name",
    "never_reached": "a function no entry and no trial reaches",
    "door_named": "a function named a door since the committed Map",
    "door_gone": "a door of the committed Map no longer on it",
    "pruning": "trials that give the same without some of the code",
    "raised_hand": "an Idea of the code that raised its hand: it does not go on alone",
}

_NATURE_SAYS = {
    "first_flow": lambda c, n: f"new call: {n(c.subject[0])} → {n(c.subject[1])}",
    "first_caller": lambda c, n: f"new caller: {n(c.subject[1])} runs {n(c.subject[0])}",
    "changed_trial": lambda c, n: (f"changed result: {n(c.subject[0])} now returns something else, in « {c.trial} »"
                                   if c.trial else f"changed result: {n(c.subject[0])} now returns something else"),
    "duplicate": lambda c, n: "duplicate: {} and {} give the same results".format(*sorted(map(n, c.subject))),
    "repeated_work": lambda c, n: f"repeated work: {n(c.subject[0])} runs twice on one input for one result",
    "bypassed_door": lambda c, n: (f"bypassed check: {n(c.subject[0])} reaches {n(c.subject[1])} "
                                   f"without passing through {n(c.subject[2])}"),
    # an Idea that left the code has no name here any more: names are never written
    "renamed": lambda c, n: f"renamed: an Idea of the committed Map seems to be {n(c.subject[1])} now",
    "never_reached": lambda c, n: f"never reached: no entry and no trial reaches {n(c.subject[0])}",
    "door_named": lambda c, n: f"door named: {n(c.subject[0])} is a door since the committed Map, so what it reaches is its own module now",
    "door_gone": lambda c, n: f"door gone: {n(c.subject[0])} was a door of the committed Map and is no longer one",
    "raised_hand": lambda c, n: f"raised hand: {n(c.subject[0])}: {n(c.subject[1])}",
    "pruning": lambda c, n: ("pruning: without {}, trials give the same (compared on {} calls from the outside)"
                             .format(", ".join(sorted(map(n, c.subject))), len(c.thread))),
}


@dataclass(frozen=True)
class Choice:
    """Something the Map sees since the committed one. With a `replay` (`duplicate`, `contradiction`, `silo`), it is a
    finding of the replay, which the agent corrects alone; without, it is new, for a person to decide
    in the AI tool. Read it, never decide it here. `id` is the same on every machine of the team; `thread` the passages
    that opened it."""

    id: str
    nature: str
    point: str
    subject: tuple
    thread: tuple
    trial: str | None
    since: str | None
    replay: "str | None" = None
    _names: object = None

    def __str__(self) -> str:
        name = self._names or (lambda token: token)
        new = "new" if self.replay is None else "seen"
        when = f"{new} since {self.since}" if self.since else f"{new}: no Map committed yet"
        return f"{_NATURE_SAYS[self.nature](self, name)} ({when})"


class Drawn:
    """The Map of a Board at one moment: its Dieidos lines (judged by the Language), its facts, and what it sees since
    the committed Map (`choices`: the findings of the three rules, then what is new)."""

    def __init__(self, board: "Board", facts: dict, lines: str, choices: list, depth: str = "module", at=None,
                 title: "str | None" = None):
        self.facts, self.lines, self.choices = facts, lines, choices
        self._board, self._depth, self._at, self._title = board, depth, at, title
        self._engine_said: "list[str]" = []  # what the engine said of the trials kept, when asked

    @property
    def new(self) -> list:
        """What is new, for a person to decide: the Choices no rule reads."""
        return [c for c in self.choices if c.replay is None]

    def __str__(self) -> str:
        return "\n".join(self.map_lines() + self._engine_said + self.new_lines())

    def map_lines(self) -> "list[str]":
        """The Map itself: its Ideas, flows, modules and doors, and what could not be seen."""
        name = self._board.name
        ideas = ", ".join(f"{name(t)} ({n})" for t, n in sorted(self.facts["ideas"].items(), key=lambda kv: name(kv[0])))
        flows = "; ".join(f"{name(a)} → {name(b)}" for a, b, _ in self.facts["flows"]) or "none"
        head = self._title or f"Map of {self._board.team}" + (f", as committed at {self._at}" if self._at else "")
        out = [head, f"  Ideas (passages): {ideas or 'none'}", f"  Flows: {flows}"]
        if "upstream" in self.facts:  # the Map around one function: upstream first, then downstream
            out.append("  Upstream, from the entry: " + (" → ".join(map(name, self.facts["upstream"])) or "nothing run"))
            out.append("  Downstream, in order: " + (", ".join(map(name, self.facts["downstream"])) or "nothing run"))
        elif self.facts.get("graph"):
            nodes = {t for a, b, _ in self.facts["graph"] for t in (a, b)}
            calls = len(self.facts["graph"])
            out.append(f"  Graph run: {len(nodes)} function{'s' * (len(nodes) != 1)}, {calls} call{'s' * (calls != 1)}, "
                       "upstream to downstream")
        cycles = self.facts.get("cycles") or []
        if cycles:
            out.append("  Cycles, each one node: " + "; ".join(" ⇄ ".join(map(name, c)) for c in cycles))
        modules = {}
        for function, door in self.facts.get("modules", {}).items():
            modules.setdefault(name(door), []).append(name(function))
        if modules:
            out.append("  Modules: " + "; ".join(f"{d} ⊃ {', '.join(sorted(fs))}" for d, fs in sorted(modules.items())))
        code = self.facts.get("code") or {}
        if code.get("doors"):
            out.append("  Doors, from the code: " + ", ".join(sorted(map(name, code["doors"]))))
            drawn = {}
            for function, door in code.get("modules", {}).items():
                drawn.setdefault(name(door), set()).add(name(function))
            if drawn:
                out.append("  Modules, from the code: " + "; ".join(
                    f"{d} ⊃ {', '.join(sorted(fs))}" for d, fs in sorted(drawn.items())))
        seen = {(a, b) for a, b, _ in self.facts["flows"]}
        deduced = sorted(f"{name(a)} → {name(b)}" for a, b in code.get("deduced", []) if (a, b) not in seen)
        if deduced:
            out.append("  Flows the code leads to, not observed: " + "; ".join(deduced))
        if self._depth == "function" and code.get("unreached"):
            out.append("  Nothing reaches: " + ", ".join(sorted(map(name, code["unreached"]))))
        if self._at:
            return out
        out += [f"  Code of {said}." for said in self._board._unread]
        if self._board._unknown_doors:
            out.append("  Doors the code does not know: " + ", ".join(self._board._unknown_doors))
        if not self._board.observed and self.facts["ideas"] and not self.facts.get("graph"):  # a run read back, observed
            out.append("  Calls around the probes: not observed here (Python 3.12 or later observes them).")
        return out

    def new_lines(self) -> "list[str]":
        """What is new, for a person to decide; or why nothing is."""
        if self._at:
            return []
        out = []
        new = self.new
        nothing = ("  Nothing new to decide." if self.choices else "  Nothing new since the committed Map."
                   ) if self._board._known is not None else (
            "  No Map committed yet: `risen-learning map --save`, then commit it, so that only what comes next is new.")
        if self._board.code_unread():  # never « nothing new » on a code that was not read
            nothing = "  Nothing can be said new: the code was not read (above). Index it again, then read the Map."
        out.append(f"  New, to decide: {len(new)}" if new else nothing)
        out += [f"    - {c}" for c in new]
        return out


class Thread:
    """Where a result comes from, by the fingerprints alone: the passages whose outputs went into it."""

    def __init__(self, tree: dict, name):
        self.tree, self._name = tree, name

    def __str__(self) -> str:
        def say(node):
            here = f"{self._name(node['idea'])}#{node['rank']}"
            froms = [say(f) for f in node["from"]]
            if not froms:
                return here
            inner = " + ".join(f"({f})" if " <- " in f else f for f in froms)
            return f"{here} <- {inner}"
        return say(self.tree)
