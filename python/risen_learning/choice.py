"""`use_choice`: the moment the agent passes to cooperation.

Up to it, the agent codes alone, in the code. Where several ways on are possible, it leaves the code for the shared
Board: if a precedent says it is safe, it goes on alone; otherwise it raises its hand, and a Choice opens before the
people and the other agents. A person decides it, in the AI tool, never from the code.

`use_choice` reads its argument:

    use_choice("no country: which tax applies?")   # inside a probed function: the raised hand
    to_csv = use_choice(to_csv)                    # a function: held until a person lets its caller in
    use_choice()                                   # nothing: the Choices that wait, to read

**The raised hand gives nothing back**: with a precedent that says yes, the code goes on and no Choice
opens; with none (Silence), a Choice opens and the code goes on; with a precedent that says no, `ChoiceRefused` is
raised, with the source of the refusal. The precedents are read when the Board opens, again after 30 seconds, and kept in
memory only; without a network it is Silence, so nothing is refused wrongly. The words stay on this screen:
the files and the Wall see only their fingerprint, unless a person lets them.
"""

from __future__ import annotations

from .ideas import Idea, _open, _run, _session, use_idea

__all__ = ["use_choice", "ChoiceRefused"]

#: The mark a raised hand leaves on its passage, and the nature of the Choice it opens.
RAISED_HAND = "raised_hand"


class ChoiceRefused(RuntimeError):
    """A person already said no to this raised hand: the call stops here. `source` is the point the
    precedent was read at, the same on every machine of the team; the agent reads it, and the Choice in the AI tool."""

    def __init__(self, message: str, source: str):
        super().__init__(message)
        self.source = source


def use_choice(what=None):
    """The raised hand (words), the held function (a function), or the Choices that wait (nothing)."""
    if what is None:
        session = _session.get() or (_open[-1] if _open else None)
        from .team_board import Board

        if not isinstance(session, Board):
            return []
        return [c for c in session._choices() if c.replay is None]
    if isinstance(what, str):
        _raise_hand(what)
        return None
    if callable(what):
        idea: Idea = use_idea(what)
        idea.held = True
        return idea
    raise TypeError(f"use_choice: words, a function, or nothing; not {type(what).__name__}")


def _raise_hand(words: str) -> None:
    run = _run.get()
    if run is None or run.second:
        return  # outside a probed call there is no passage to raise a hand from; a second run raised it already
    session, about = run.session, f"{RAISED_HAND}:{words}"
    with session._lock:
        point = session._ledger.mark_point(run.key, about)
    said = session._precedent(point)
    if said == "yes":
        return  # a person said yes to this very hand: the agent goes on alone
    if said == "no":
        name = session.name(session.idea(run.key))
        raise ChoiceRefused(f"refused: a person said no to {name} going on here ({words}); read the Choice at point "
                            f"{point} in the AI tool", point)
    session._mark(run.passage, RAISED_HAND, about, words)
