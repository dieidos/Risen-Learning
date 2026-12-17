"""`use_idea`: a probe on a function. The function works exactly as before; each call leaves a passage.

    from risen_learning.ideas import Session, use_idea, result

    total = use_idea(total)                 # nothing to name: the Idea is the function itself

    with Session(salt) as session:          # the probes write only inside a session
        with session.trial("two lines"):
            total(order)
    session.passages()                      # what the probes kept: fingerprints and shapes, never a value

A passage keeps the fingerprint of what went in and of what came out, their shapes, how the call ended, and which
passage called it. It stays on this machine and seals nothing (see `core/src/ledger.rs`). Outside a session a
probed function is the plain function.

`Session` is the local half of the team's `Board`, without the door. Most code never opens either: `use_map()` opens
the run's Board itself.

The wrapping is the one of the first prototypes (their `mean(goal)` gave `impact`, and the goal holds a `result` handle):

| Prototype                                  | Here                                                              |
|--------------------------------------------|-------------------------------------------------------------------|
| `goal`, the function                       | `idea.goal`                                                       |
| `mean(goal)`, the wrapper                  | `use_idea(goal)`                                                  |
| `impact(*args)`, the wrapped call          | `idea.impact(*args)`; calling the Idea is calling its impact      |
| `result`, the goal's last argument         | `result()`, called from inside the function                       |
| `hook.setArgs(key, args)`                  | `idea.args`: the last call's arguments, in memory only            |
| `{function, return}`                       | the Idea itself, and `idea.result`: its last passage              |
| `IdeasProvider`, the context               | `Session`, carried by the context of the call                     |

**The sign and the second run.** Inside a probed function, `result()` is the handle the prototypes passed as the last
argument. In the first run it makes the *sign* (« run me again ») and gives nothing. The function never runs itself
again: the outside does, with the same arguments, and in that second run `result()` gives what the first run
returned. The caller receives the first run's return, as in the prototypes. A function that never calls `result()`
runs once.

    def goal(value, added):
        addition = result()                 # nothing in the first run; the first return in the second
        print(addition == added)            # False, then True
        return value * 2

The handle is not an argument: the function keeps its own signature, and a function that knows nothing of probes is
untouched. There is no `ideaKey` either: the Idea is the function, nothing is named.

The second run is made only inside a trial (`session.trial(...)`): run twice, a function has its effects twice.
Outside a trial the sign is kept on the passage, and nothing runs again.

**The Map, the Choices.** `use_map()` opens the run's Board at the root of the git repository: it knows the team's
committed Map, kept under `.risen-learning/` (`salt`, `map.json`, `map.aimer`: commit them with the code).

    map = use_map()                         # the Map (this name hides Python's own `map`)
    total(order)
    print(map.simulate())                   # duplicate, contradiction, silo; then what is new
    for choice in use_choice():             # the Choices that wait, to read: they are decided in the AI tool
        print(choice)

`risen-learning map --save` alone makes what is seen now known. « New » means « new since the
committed Map », never « validated ». Names appear on this screen only, from memory: the files hold
tokens and fingerprints, never a name or a value. `Board(...)`, the second level, names the team, who calls and the
team's door (`door=`): `with Board("shop-team", who=…, door=client):`, and `use_map()` uses it.

**What a door reaches.** On Python 3.12 or later, a Board also observes the functions *without* a probe that run
while a probe is the innermost one running (`sys.monitoring`): those functions are the door's module. A door that
reaches a function of another door's module, without passing through that door, is a « bypassed check » (code 1).
Only the code under `code=` is observed (by default the repository, `root=`); a function is known there by its file,
relative to that folder, and its qualified name. Below 3.12 the probes work, and the Map says that the calls around
them were not observed.

An Idea is known by its function's module and qualified name. Every lambda of one function has the same name: a
lambda is also known by the line it is written on, so two lambdas on one line are one Idea. To keep an Idea when the
code around it moves, give it a named function.
"""

from __future__ import annotations

import asyncio
import contextlib
import contextvars
import functools
import inspect
import json
import sys
import threading

from . import probe

__all__ = ["Session", "Board", "Map", "Simulation", "Choice", "ChoiceRefused", "Thread", "Held", "Idea", "use_idea",
           "use_choice", "use_map", "result"]

_session: contextvars.ContextVar["Session | None"] = contextvars.ContextVar("risen_learning_session", default=None)
_parent: contextvars.ContextVar["int | None"] = contextvars.ContextVar("risen_learning_parent", default=None)
_trial: contextvars.ContextVar["str | None"] = contextvars.ContextVar("risen_learning_trial", default=None)
_run: contextvars.ContextVar["_Run | None"] = contextvars.ContextVar("risen_learning_run", default=None)
_open: list["Session"] = []  # a thread started inside a session has no context of its own: it writes to the last one opened


class Held(RuntimeError):
    """A held function that did not run for this caller: `use_choice(function)` holds it until a person lets the
    caller in, in the AI tool."""


class _Run:
    """One run of a probed function: what `result()` and the observer need to know from the inside."""

    __slots__ = ("session", "passage", "second", "first_return", "signalled", "goal", "reached", "edges", "key")

    def __init__(self, session, passage, second=False, first_return=None, goal=None):
        self.session, self.passage, self.second, self.first_return = session, passage, second, first_return
        self.signalled = False
        self.goal = goal  # the code object of the probed function itself: its own run is its passage, not a reach
        self.reached: set[str] = set()
        self.edges: set = set()  # (caller key or None, callee key): each call observed once per passage


from .observer import _OWN, _Observer  # noqa: E402,F401  (after _run, which it reads)

_observer = _Observer(_run)


def _climb(session, passage: int, frame) -> None:
    """Keeps the real call stack above a passage that has just started, when its Board observes.
    Without `sys.monitoring` (Python before 3.12), nothing is kept and the Map says « non relevé »."""
    if isinstance(session, Board) and session in _observer.boards and _observer.observing():
        keys = _observer.climb(frame, session)
        if keys:
            session._climb(passage, keys)


def result():
    """The handle of the prototypes, from inside a probed function.

    In the first run: makes the sign (« run me again ») and returns None. In the second run: returns what the first
    run returned. Outside a probed call in a session: None, and nothing happens.
    """
    run = _run.get()
    if run is None:
        return None
    if run.second:
        return run.first_return
    if not run.signalled:
        run.session._signal(run.passage)
        run.signalled = True
    return None


def _dump(tree) -> str:
    return json.dumps(tree, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


class Session:
    """Where the probes write: one ledger of passages, on this machine.

    `salt` is the repository's salt (hex, 16 bytes or more). `who` is a code for who runs this (never a name), and `by`
    says whether it is a `"developer"` or an `"agent"`; a function as `who` reads the end user of the application at each
    call. `revision` and `change` say which code is under trial.
    """

    def __init__(self, salt: str, *, who=None, by: str = "developer", revision: str | None = None,
                 change: str | None = None):
        if by not in ("developer", "agent"):
            raise ValueError(f'by: "developer" or "agent", not {by!r}')
        self._user, who = (who, None) if callable(who) else (None, who)
        self._by = by
        self._ledger = probe._core().Ledger(salt)
        self._lock = threading.RLock()  # the ledger is one object: one writer at a time
        # each trial's verdict, by its label: won when it ended without an error
        self._verdicts: dict[str, bool] = {}
        self._facts = {k: v for k, v in (("who", who), ("revision", revision), ("change", change)) if v is not None}
        self._token = None
        self._names: dict[str, str] = {}  # Idea or caller token -> its key or code: in memory only, for this screen
        self._words: dict[str, str] = {}  # what a mark is about, token -> words: in memory only too
        if who is not None:
            self._names[self._ledger.who(who)] = who

    def __enter__(self) -> "Session":
        self._token = _session.set(self)
        _open.append(self)
        return self

    def __exit__(self, *exc) -> None:
        try:
            _session.reset(self._token)
        except ValueError:
            pass  # entered inside another context (`asyncio.run`), which ended with it
        _open.remove(self)

    @contextlib.contextmanager
    def trial(self, label: str):
        """The passages made inside belong to this trial (a test, a run). It is won when it ends without an error."""
        token = _trial.set(label)
        lost = False
        try:
            yield self
        except BaseException:
            lost = True
            raise
        finally:
            _trial.reset(token)
            self._verdicts[label] = self._verdicts.get(label, True) and not lost

    def _won(self, label: str, passages: "list | None" = None) -> bool:
        """Whether this trial was won: its verdict when one was given (a `trial` block, a test), else whether its calls
        from the outside each ended without an error (`use_map`)."""
        if label in self._verdicts:
            return self._verdicts[label]
        own = [p for p in (self.passages() if passages is None else passages) if p.get("trial") == label]
        ids = {p.get("id") for p in own}
        return bool(own) and all(p.get("state") == "done" for p in own if p.get("parent") not in ids)

    def _lose(self, label: str) -> None:
        """This trial ended on an error its runner caught (a failed test): lost."""
        self._verdicts[label] = False

    def idea(self, key: str) -> str:
        """The opaque token of an Idea, from its key."""
        return self._ledger.idea(key)

    def passages(self) -> list[dict]:
        """What the probes kept, in the order the calls started."""
        with self._lock:
            return json.loads(self._ledger.to_json())

    def _caller(self) -> "str | None":
        """Who makes a call now: the code given once, or the end user read at this call."""
        if self._user is None:
            return self._facts.get("who")
        user = self._user()
        return None if user is None else str(user)

    def _enter(self, key: str, tree, parent: int | None, again: int | None = None) -> int:
        context = dict(self._facts)
        if (who := self._caller()) is not None:
            context.update(who=who, by="user" if self._user is not None else self._by)
        if (trial := _trial.get()) is not None:
            context["trial"] = self._outside_trial(trial, parent, again)
        if parent is not None:
            context["parent"] = parent
        if again is not None:
            context["again"] = again
        with self._lock:
            if key not in self._names.values():
                self._names[self._ledger.idea(key)] = key
            passage = self._ledger.enter(key, _dump(tree), _dump(context))
            if "trial" in context:
                self._remember_outside(passage, context["trial"])
            return passage

    def _outside_trial(self, trial: str, parent: "int | None", again: "int | None") -> str:
        """under the run `use_map` opened, each call from the outside is a trial of its own,
        `<run> <n>`, and what it calls belongs to it; `map.anticipate(without=f)` then compares these trials. Any other
        trial (a `board.trial`, a test) is kept as it is."""
        if trial != getattr(self, "_run_trial", None):
            return trial
        with self._lock:
            known = self._outside_of = getattr(self, "_outside_of", {})
            if parent is not None or again is not None:
                return known.get(parent if parent is not None else again, trial)
            n = len(set(known.values())) + 1
            return f"{trial} {n}"

    def _remember_outside(self, passage: int, trial: str) -> None:
        if hasattr(self, "_outside_of") and trial != getattr(self, "_run_trial", None):
            self._outside_of[passage] = trial

    def _mark(self, passage: int, mark: str, about: str, words: str) -> None:
        with self._lock:
            self._words[self._ledger.idea(about)] = words
            self._ledger.mark(passage, mark, about)

    def _admit(self, idea: "Idea", tree) -> None:
        """A held function, in a session without a team: nobody can let a caller in."""
        raise Held(f"held: {self.name(self.idea(idea.key))} runs only for a caller a person let in, on a team's Board")

    def _precedent(self, point: str) -> "str | None":
        """What a person decided at this point, read once at the start of the run: "yes", "no", or None (Silence).
        A session without a team has no precedent."""
        return None


    def name(self, token: str) -> str:
        """The short name of an Idea seen in this session, for this screen only; its token otherwise."""
        if token in self._words:
            return self._words[token]
        key = self._names.get(token)
        if key is None:  # probed in this process, not run this time: its token is found from its key, here only
            key = next((k for k in list(_PROBED) if self._ledger.idea(k) == token), None)
            if key is not None:
                self._names[token] = key
        return key.rsplit(":", 1)[-1].rsplit(".", 1)[-1] if key else token

    def _leave(self, passage: int, state: str, tree=None) -> None:
        with self._lock:
            self._ledger.leave(passage, state, None if tree is None else _dump(tree))

    def _signal(self, passage: int) -> None:
        with self._lock:
            self._ledger.signal(passage)

    def _observe_call(self, passage: int, caller: "str | None", key: str) -> None:
        with self._lock:
            for k in (caller, key):
                if k is not None:
                    self._names.setdefault(self._ledger.idea(k), k)
            try:
                self._ledger.observe_call(passage, caller, key)
            except ValueError:
                pass  # the passage has ended: a late call is not the door's

    def _climb(self, passage: int, keys: list) -> None:
        with self._lock:
            for k in keys:
                self._names.setdefault(self._ledger.idea(k), k)
            try:
                self._ledger.climb(passage, keys)
            except ValueError:
                pass

    def _observe(self, passage: int, key: str) -> None:
        with self._lock:
            token = self._ledger.idea(key)
            self._names.setdefault(token, key)
            try:
                self._ledger.observe(passage, key)
            except ValueError:
                pass  # the passage has ended: a late call is not the door's


#: The keys of every function probed in this process, to name an Idea a run did not reach. Memory only, never written.
_PROBED: set = set()


class Idea:
    """A probed function: call it as the function. `.goal` is the function itself; `.key` what names it here."""

    def __init__(self, fn):
        self.goal = fn
        self.fn = fn  # the same, under its plain name
        self.args = None  # the last call's (args, kwargs): in memory only, never written
        self._last = None  # (session, passage id) of the last run made inside a session
        self.key = f"{getattr(fn, '__module__', '?')}.{getattr(fn, '__qualname__', type(fn).__qualname__)}"
        if self.key.endswith("<lambda>") and hasattr(fn, "__code__"):
            # every lambda of one function has the same name: it is also known by the line it is written on
            self.key += f"@{fn.__code__.co_firstlineno}"
        _PROBED.add(self.key)
        functools.update_wrapper(self, fn)
        self.held = False  # `use_choice(function)`: a call from the outside runs only for a caller let in
        try:
            self._signature = inspect.signature(fn)
        except (TypeError, ValueError):
            self._signature = None
        self._is_async = inspect.iscoroutinefunction(fn)
        self.method = False  # a method once an instance has bound it (`__get__`): a staticmethod never is

    def _input(self, args, kwargs):
        """What went in, as a sequence in the order of the parameters: `f(1, b=2)` and `f(1, 2)` are one input."""
        if kwargs and self._signature is not None:
            try:
                bound = self._signature.bind(*args, **kwargs)
            except TypeError:
                bound = None  # the call itself will say so
            if bound is not None and not any(
                p.kind in (p.VAR_KEYWORD, p.VAR_POSITIONAL) for p in self._signature.parameters.values()
            ):
                return probe.tree(list(bound.arguments.values()))
        return probe.tree(list(args) if not kwargs else [list(args), kwargs])

    @property
    def result(self) -> "dict | None":
        """The last passage of this Idea: what the probe kept of its last run. None before any call in a session."""
        if self._last is None:
            return None
        session, passage = self._last
        return session.passages()[passage - 1]

    def __call__(self, *args, **kwargs):
        return self.impact(*args, **kwargs)

    def impact(self, *args, **kwargs):
        """The wrapped call: the goal runs as it would, its passage is kept; on its sign, the outside runs it again."""
        self.args = (args, kwargs)
        session = _session.get() or (_open[-1] if _open else None)
        if session is None:
            if self.held:
                raise Held(f"held: {self.key} runs only for a caller a person let in, and no Map is open (use_map())")
            return self.fn(*args, **kwargs)
        parent = _parent.get()
        tree = self._input(args, kwargs)
        if isinstance(session, Board):
            session._place(self)
        if parent is None and self.held:
            session._admit(self, tree)  # a call from the outside runs only for a caller the team has let in
        if self._is_async:
            return self._impact_async(session, tree, parent, args, kwargs)
        goal = getattr(self.fn, "__code__", None)
        first = _Run(session, session._enter(self.key, tree, parent), goal=goal)
        _climb(session, first.passage, sys._getframe(1))
        returned = self._once(first, args, kwargs)
        if first.signalled and _trial.get() is not None:
            # the outside runs the goal again; inside, `result()` now gives the first return
            second = _Run(session, session._enter(self.key, tree, parent, again=first.passage), True, returned, goal)
            self._once(second, args, kwargs)
        return returned


    def _once(self, run: _Run, args, kwargs):
        self._last = (run.session, run.passage)
        run.key = self.key  # the Idea's key: where a raised hand is (and what an effect is authorised for)
        tokens = _parent.set(run.passage), _run.set(run)
        try:
            returned = self.fn(*args, **kwargs)
        except BaseException as raised:
            run.session._leave(run.passage, "failed", probe.tree(raised))
            raise
        else:
            run.session._leave(run.passage, "done", probe.tree(returned))
            return returned
        finally:
            _parent.reset(tokens[0])
            _run.reset(tokens[1])

    async def _impact_async(self, session: Session, tree, parent, args, kwargs):
        goal = getattr(self.fn, "__code__", None)
        first = _Run(session, session._enter(self.key, tree, parent), goal=goal)
        _climb(session, first.passage, sys._getframe(1))
        returned = await self._once_async(first, args, kwargs)
        if first.signalled and _trial.get() is not None:
            second = _Run(session, session._enter(self.key, tree, parent, again=first.passage), True, returned, goal)
            await self._once_async(second, args, kwargs)
        return returned

    async def _once_async(self, run: _Run, args, kwargs):
        self._last = (run.session, run.passage)
        run.key = self.key  # the Idea's key: where a raised hand is (and what an effect is authorised for)
        tokens = _parent.set(run.passage), _run.set(run)
        try:
            returned = await self.fn(*args, **kwargs)
        except asyncio.CancelledError:
            run.session._leave(run.passage, "cancelled")
            raise
        except BaseException as raised:
            run.session._leave(run.passage, "failed", probe.tree(raised))
            raise
        else:
            run.session._leave(run.passage, "done", probe.tree(returned))
            return returned
        finally:
            _parent.reset(tokens[0])
            _run.reset(tokens[1])

    def __get__(self, instance, owner=None):
        """A probe on a method: the instance is its first input."""
        if instance is None:
            return self
        self.method = True
        return functools.partial(self, instance)

    def __repr__(self) -> str:
        return f"<Idea of {self.key}>"


def use_idea(fn) -> Idea:
    """Put a probe on a function. Give the function, nothing else: no name, no verb, no key."""
    return fn if isinstance(fn, Idea) else Idea(fn)


# The team's Board lives in `team_board.py`, the Choice and the Map in `choice.py` and `mapping.py` (the file-length
# rule); re-exported so the public names stay here.
from .team_board import Board, Choice, Thread  # noqa: E402  (after Session, which it extends)
from .choice import ChoiceRefused, use_choice  # noqa: E402
from .mapping import Map, Simulation, use_map  # noqa: E402
