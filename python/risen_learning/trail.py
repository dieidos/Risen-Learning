"""The data scientists' door (decided on): a trail, four gestures, two parameters
each, and four parameters to come in — twelve in all.

    rl = Client.login()
    trail = rl.trail("isolating-prover")

    trail.write(outcome=1, confidence=1.0)               # Write      : one act
    trail.read()                                         # Read       : sure, to_see, silence
    trail.read().to_pandas()                             #              its acts as a table, read here (also to_arrow, to_csv)
    trail.read(hypothesis=[1] * 12, omissions=range(95))  #              « what if »: nothing is written
    trail.deliberate(fingerprint=f, acts=100)            # Deliberate : is this fingerprint the trail's?
    r = trail.decide()                                   # Decide     : the signed receipt, with its state and public key
    trail.decide(receipt=r["receipt"])                   #              a receipt presented, verified
    trail.decide(erratum=(rank, outcome))                #              an act rectified by a sealed act

A school is a trail whose first writing is its declaration, one sense a parameter:

    school = rl.trail("my-school")
    school.write(outcome=School(axes=[…], actions=[1, 2, 3], seats=1))  # opens it: axes named, its Actions, the reward
    school.write(outcome=[Moment(seat=0, traits=[…], action=2, allowed=[1, 2, 3], reward=1.0, origin="iris"), …])
                                                                         # a lived day (1 to 600 moments) teaches it
    school.deliberate(acts=[Ask(seat=0, traits=[…], allowed=[1, 2, 3]), …])  # advice (1 to 1 920): an Action or None
    school.decide(moment=Ask(seat=0, traits=[…], allowed=[1, 2, 3], lived=[Moment(…), …]))  # the school decides it

An Action is numbered 1 to 12, as the Language lowers it: the declaration lists the school's Actions, ascending, each
once; a moment's Action, the Actions it allows and the advice are among them.

Its block is kept beside the trail's file, encrypted like it, and goes with every gesture on it.
    trail.forget()                                       # the file on this machine, deleted: no key

A trail carries neither a Verb nor an Idea (the engine infers them from the rest) nor a colour: only
outcomes, and the engine's words on them. The notebook (`session`) is what an Idea was: a work, and the trails that walk
in it. The engine's answers keep their names (`fingerprint`, `acts`, `receipt`).

On the wire, a trail's requests carry the four gestures themselves (`write`, `read`, `deliberate`, `decide`), the key going
 with them (`decide` with `receipt` or `erratum`), and the
trail named by `trail` (no `token`, no `idea`, no `verb_id`). The lanes with a Verb keep their own names.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Iterable

from .client import Reading, RisenLearningError, Transmission, WhatIf, _because, _reading

#: The Security's bounds on a school (and its review): checked here first, so the refusal is named.
#: Advice: 1 920 moments, the minute's rate, the door's and the engine's one limit.
SCHOOL_MAX_ADVICE = 1920
SCHOOL_MAX_DAY = 600
SCHOOL_MAX_TRAITS = 64
#: The Actions a school may declare, numbered as the Language lowers them: the twelve Actions.
SCHOOL_ACTIONS = 12
from .traces import Traces

#: The twelve parameters, by gesture (the grid decided on); the README and the tests read it. A school's `moment` is its own.
PARAMETERS = {
    "write": ("outcome", "confidence"),
    "read": ("hypothesis", "omissions"),
    "deliberate": ("acts", "fingerprint"),
    "decide": ("receipt", "erratum"),
    "administration": ("token", "session", "trail", "endpoint"),
}


#: The schema of a trail's table, as `traces-codes/1` names the Traces'.
TABLE_SCHEMA = "trail-table/1"
#: A trail is personal (S8): its `context` is implicit, whatever the client's; it is held on this machine.
PERSONAL = "personal"
TABLE_COLUMNS = ["rank", "outcome", "confidence", "rectifies"]


@dataclass
class TrailReading(Reading):
    """A trail's words, and its acts as a table: read on this machine from the held file (a personal trail), by the
    shared core; nothing more is sent. `to_dicts`, `to_arrow`, `to_pandas`, `to_csv`, as the Traces."""
    table: Traces | None = None

    def _held(self) -> Traces:
        if self.table is None:
            raise RisenLearningError("NOT_HELD", "only a personal trail is held here; its table is read on this machine")
        return self.table

    def to_dicts(self) -> list[dict]:
        return self._held().to_dicts()

    def to_arrow(self):
        return self._held().to_arrow()

    def to_pandas(self):
        return self._held().to_pandas()

    def to_csv(self, path: str) -> int:
        return self._held().to_csv(path)

    def __str__(self) -> str:
        """What `print(trail.read())` shows: the word, the acts, the fingerprint; never a Verb or an Idea."""
        lines = [f"Trail: {self.acts} act{'s' if self.acts != 1 else ''}"]
        lines += [f"  {name}: {word}" for name, word in sorted(self.codes.items())]
        for name in sorted(self.codes):
            source = self.sources(name)
            if source:
                lines.append(f"    because: {', '.join(map(str, source))}")
        if self.rectified:
            lines.append(f"  rectified: {', '.join(map(str, self.rectified))}")
        lines.append(f"  fingerprint: {self.fingerprint}")
        return "\n".join(lines)


@dataclass(frozen=True)
class School:
    """A school's declaration, its first writing: the axes its traits are read on, its Actions (numbered 1 to 12,
    ascending, each once), its seats; `shared_reward` when the seats share one reward; `advise_everywhere` when it
    advises a moment it does not know (else it is silent there)."""
    axes: tuple
    actions: tuple
    seats: int = 1
    shared_reward: bool = False
    advise_everywhere: bool = False


@dataclass(frozen=True)
class Moment:
    """A moment lived: at `seat`, with these `traits` (1 to 64 numbers in [-1, 1]), the `action` taken among the
    `allowed` ones, its `reward`, its `origin`; `towards`, the traits it is observed towards, if any. `decided`: the
    move the school decided (`decide(moment=…)`), played and come back; it has no origin of its own."""
    seat: int
    traits: tuple
    action: int
    allowed: tuple
    reward: float
    origin: str = ""
    towards: tuple | None = None
    decided: bool = False


@dataclass(frozen=True)
class Ask:
    """A moment to advise (`deliberate(acts=[…])`) or to decide (`decide(moment=…)`): at `seat`, with these `traits`,
    among the `allowed` Actions. With `decide`, `lived` carries the moments lived since the last call (one call a
    step); `governed` is a game master's trail's alone."""
    seat: int
    traits: tuple
    allowed: tuple
    lived: tuple = ()
    governed: bool = False


@dataclass
class Advice:
    """A school's advice on a list of moments: one case per moment, an Action's number (1 to 12) or None (silence). `audit_failed`
    says a silence is a failure, not « I do not know »; `deadline` that the advice was not given in time."""
    advice: list
    audit_failed: bool = False
    deadline: bool = False

    def __iter__(self):
        return iter(self.advice)

    def __len__(self) -> int:
        return len(self.advice)


def _traits(t) -> list[float]:
    t = list(t) if isinstance(t, (list, tuple)) else []
    if not 1 <= len(t) <= SCHOOL_MAX_TRAITS or any(
            isinstance(x, bool) or not isinstance(x, (int, float)) or not -1 <= x <= 1 for x in t):
        raise RisenLearningError("INVALID_REQUEST", f"traits are 1 to {SCHOOL_MAX_TRAITS} numbers in [-1, 1]")
    return [float(x) for x in t]


def _is_action(x) -> bool:
    return not isinstance(x, bool) and isinstance(x, int) and 1 <= x <= SCHOOL_ACTIONS


def _action(x) -> int:
    if not _is_action(x):
        raise RisenLearningError("INVALID_REQUEST", f"an Action is numbered 1 to {SCHOOL_ACTIONS}, not {x!r}")
    return x


def _gestures(g) -> list[int]:
    g = list(g) if isinstance(g, (list, tuple)) else []
    if not g or len(set(g)) != len(g) or not all(_is_action(x) for x in g):
        raise RisenLearningError("INVALID_REQUEST", f"the allowed Actions are distinct numbers 1 to {SCHOOL_ACTIONS}, at least one")
    return g


def _actions(a) -> list[int]:
    """The declaration's Actions: 1 to 12 numbers from 1 to 12, ascending, each once."""
    a = list(a) if isinstance(a, (list, tuple)) else None
    if not a or not all(_is_action(x) for x in a) or any(x >= y for x, y in zip(a, a[1:])):
        raise RisenLearningError("INVALID_REQUEST", f"a declaration's Actions are numbered 1 to {SCHOOL_ACTIONS} (ascending, each once)")
    return a


def _wrong(what: str, sense: str) -> RisenLearningError:
    return RisenLearningError("INVALID_REQUEST", f"{what}: {sense}")


def _declaration(s: "School") -> list:
    """A School, as the wire writes a declaration: `[axes, actions, seats, "own"|"shared", "known"|"any"]`."""
    if not isinstance(s.axes, (list, tuple)) or not s.axes or isinstance(s.seats, bool) or not isinstance(s.seats, int) \
            or s.seats < 1 or not isinstance(s.shared_reward, bool) or not isinstance(s.advise_everywhere, bool):
        raise _wrong("a School", "axes named (at least one), seats 1 or more, shared_reward and advise_everywhere True or False")
    return [[str(a) for a in s.axes], _actions(s.actions), s.seats, "shared" if s.shared_reward else "own",
            "any" if s.advise_everywhere else "known"]


def _lived(m, i: int) -> list:
    """A Moment, as the wire writes a lived moment: `[seat, traits, action, allowed, reward, origin(towards)]`."""
    if not isinstance(m, Moment):
        raise _wrong(f"moment {i}", "a lived moment is a Moment(seat, traits, action, allowed, reward, origin)")
    if not isinstance(m.decided, bool) or not isinstance(m.origin, str) or m.origin.startswith("⟂") \
            or bool(m.origin) == m.decided:
        raise _wrong(f"moment {i}", "an origin (a text), or decided=True for the move the school decided, not both")
    origin = "⟂decided" if m.decided else m.origin
    return ([int(m.seat), _traits(m.traits), _action(m.action), _gestures(m.allowed), float(m.reward), origin]
            + ([] if m.towards is None else [_traits(m.towards)]))


def _day(moments, room: int = 0) -> list:
    if not isinstance(moments, (list, tuple)):
        raise _wrong("a day", "a list of Moment")
    if len(moments) + room > SCHOOL_MAX_DAY:
        raise _wrong("a day", f"at most {SCHOOL_MAX_DAY} moments, not {len(moments) + room}")
    return [_lived(m, i) for i, m in enumerate(moments)]


def _asked(a, i: int) -> list:
    if not isinstance(a, Ask):
        raise _wrong(f"moment {i}", "a moment to advise is an Ask(seat, traits, allowed)")
    if a.lived or a.governed:
        raise _wrong(f"moment {i}", "lived and governed go with decide(moment=…) alone")
    return [int(a.seat), _traits(a.traits), _gestures(a.allowed)]


def _advice(a: dict, allowed: list) -> Advice:
    """The advice an answer carries, or the engine's refusal."""
    if "advice" not in a:
        raise RisenLearningError("ENGINE", str(a.get("error") or a.get("refused") or "no advice"))
    advice = a["advice"]
    if not isinstance(advice, list) or not all(c is None or c == "silence" or _is_action(c) for c in advice):
        raise RisenLearningError("ENGINE", f"advice out of the Actions: each case is a silence or numbered 1 to {SCHOOL_ACTIONS}")
    if len(advice) != len(allowed) or any(
        c not in (None, "silence") and c not in choices for c, choices in zip(advice, allowed)
    ):
        raise RisenLearningError("ENGINE", "expected one allowed Action or silence per moment")
    return Advice([None if c == "silence" else c for c in advice], bool(a.get("audit_failed")), bool(a.get("deadline")))


def _outcome(value) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value not in (-1, 0, 1):
        raise RisenLearningError("INVALID_REQUEST", f"an outcome is -1, 0 or 1, not {value!r}")
    return value


class Trail:
    """One trail of acts, personal whatever the client's context (S8): held on this machine (`held_lanes`)."""

    def __init__(self, client, name: str):
        if not isinstance(name, str) or not name:
            raise RisenLearningError("INVALID_REQUEST", "a trail is named by a non-empty text")
        # `token` and `idea` name the held file (`held_lanes.place`): the trail's name, and no Idea
        self.client, self.name, self.token, self.idea = client, name, name, ""

    def _req(self, kind: str, **fields) -> dict:
        return {"type": kind, "trail": self.name, **fields, "context": PERSONAL}

    def _ask(self, kind: str, **fields) -> dict:
        from . import held_lanes

        return held_lanes.ask(self, kind, fields)

    # ── Write ────────────────────────────────────────────────────────────────────────────
    def write(self, outcome, confidence: float | None = None) -> Reading:
        """One act: its outcome (-1, 0, 1) and, if you have one, your confidence in it. The answer is the new words.
        On a school: a `School` declares it (its first writing), a list of `Moment` is a day lived, that teaches it."""
        if isinstance(outcome, (School, list, tuple)):
            if confidence is not None:
                raise _wrong("confidence", "it goes with an act's outcome, never with a school")
            day = _declaration(outcome) if isinstance(outcome, School) else _day(outcome)
            return _reading(self._ask("decide", receipt=day))  # the wire's form of today: nothing changes there
        fields: dict = {"outcome": _outcome(outcome)}
        if confidence is not None:
            if isinstance(confidence, bool) or not isinstance(confidence, (int, float)) or not 0 <= confidence <= 1:
                raise RisenLearningError("INVALID_REQUEST", f"a confidence is between 0 and 1, not {confidence!r}")
            fields["confidence"] = float(confidence)
        return _reading(self._ask("write", **fields))

    # ── Read ─────────────────────────────────────────────────────────────────────────────
    def read(self, hypothesis: Iterable[int] | None = None, omissions: Iterable[int] | None = None) -> TrailReading | WhatIf:
        """The trail's words, and (a personal trail) its acts as a table: `.to_pandas()`, `.to_arrow()`, `.to_csv()`. With `hypothesis` (outcomes supposed after the last act) or `omissions` (the ranks of acts
        left out), a « what if »: a hypothesis less its omissions, the words before and after, nothing written."""
        if hypothesis is None and omissions is None:
            words = _reading(self._ask("read"))
            from . import held_lanes

            lines = held_lanes.table(self)
            table = Traces(TABLE_COLUMNS, [[t[c] for c in TABLE_COLUMNS] for t in lines], TABLE_SCHEMA)
            return TrailReading(**vars(words), table=table)
        fields: dict = {"drop": [int(r) for r in (omissions or [])]}
        if hypothesis is not None:
            fields["add"] = [{"outcome": _outcome(o)} for o in hypothesis]
        a = self._ask("read", **fields)
        return WhatIf(a["codes"], a["after"], a.get("emerged", []), a["acts"], a["fingerprint"],
                      _because(a.get("because")), _because(a.get("because_after")))

    # ── Deliberate ───────────────────────────────────────────────────────────────────────
    def deliberate(self, fingerprint: str | None = None, acts=None):
        """With a fingerprint (64 hex): is it the trail's (at `acts` acts)? The door's word: `confronted` (the same
        suite), `not-confronted` (it differs) or `absent` (no trail). On a school, `acts` a list of `Ask` (1 to 1 920):
        its advice, an [`Advice`]; nothing is written."""
        if fingerprint is not None:
            if not isinstance(fingerprint, str):
                raise _wrong("fingerprint", "64 hex; the moments to advise go in acts=[Ask(…), …]")
            if acts is not None and (isinstance(acts, bool) or not isinstance(acts, int)):
                raise _wrong("acts", "with a fingerprint, a number of acts")
            extra = {} if acts is None else {"acts": acts}
            return self._ask("deliberate", fingerprint=fingerprint, **extra)["state"]
        if not isinstance(acts, (list, tuple)) or not 1 <= len(acts) <= SCHOOL_MAX_ADVICE:
            raise _wrong("acts", f"a fingerprint to compare, or 1 to {SCHOOL_MAX_ADVICE} Ask to advise")
        asked = [_asked(a, i) for i, a in enumerate(acts)]
        return _advice(self._ask("deliberate", fingerprint=asked), [row[2] for row in asked])

    # ── Decide ───────────────────────────────────────────────────────────────────────────
    def decide(self, receipt: dict | None = None, erratum: tuple[int, int] | None = None, moment: "Ask | None" = None):
        """Without a parameter, the door's answer: the trail's signed receipt in its `["receipt"]` (and its public
        key). With `receipt`, that receipt verified (`decide(receipt=answer["receipt"])`, never the whole answer:
        refused RECEIPT_MALFORMED): the door's answer. With `erratum=(rank, outcome)`, the act at `rank` rectified by a sealed act: it stays written
        and visible, and stops counting; the right outcome counts at the end. On a school, `moment=Ask(…)`: the school
        decides that moment (after the moments `lived` since the last call), an [`Advice`] of one case. One parameter
        at a time."""
        if sum(x is not None for x in (receipt, erratum, moment)) > 1:
            raise _wrong("decide", "one parameter at a time: receipt, erratum or moment")
        if moment is not None:
            if not isinstance(moment, Ask):
                raise _wrong("moment", "an Ask(seat, traits, allowed, lived=[Moment, …])")
            if not isinstance(moment.governed, bool):
                raise _wrong("governed", "True or False")
            day = _day(moment.lived, room=1) + [[int(moment.seat), _traits(moment.traits), _gestures(moment.allowed),
                                                 "⟂governed" if moment.governed else "⟂decided"]]
            return _advice(self._ask("decide", receipt=day), [day[-1][2]])
        if receipt is not None and not isinstance(receipt, dict):
            raise _wrong("receipt", "a receipt to verify (a dict); a school is written: write(outcome=School(…))")
        if receipt is not None:
            return self.client.request({"type": "decide", "receipt": dict(receipt), "context": PERSONAL})
        if erratum is not None:
            rank, outcome = erratum
            if isinstance(rank, bool) or not isinstance(rank, int) or rank < 0:
                raise RisenLearningError("INVALID_REQUEST", f"an erratum names an act's rank (0 or more), not {rank!r}")
            return _reading(self._ask("decide", erratum={"rank": rank, "outcome": _outcome(outcome)}))
        a = self._ask("decide")
        if a.get("state") != "served":
            raise RisenLearningError("ENGINE", f"the trail was not transmitted: {a.get('state')}")
        t = Transmission(a, self.client)
        t.kept = self.client.receipts._keep(a)
        return t

    # ── no parameter ────────────────────────────────────────────────────────────────
    def forget(self) -> int:
        """Delete the trail's file on this machine (the engine keeps nothing): 1 if there was one, else 0."""
        from . import held_lanes

        return held_lanes.ask(self, "erase", {})["erased"]
