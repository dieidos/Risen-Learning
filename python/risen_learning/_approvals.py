"""What a person decided, as the team's door says it: whether a held call may run, and what was answered to a raised hand.

Read at the door, kept in this process's memory alone, never on the disk:
- a yes serves `HOLDS_S` at most, counted from the question to the door: no call prolongs it, no option changes it, and the
  computer's sleep does not hide it (two clocks, the first one past ends it). Then it is read again; a door that does not
  answer holds the call, the earlier yes never serves in its place;
- a no, an absence and an error are never kept for a held call: the next one reads the door again;
- a yes is the point's, this Board's, the function's as it is now and the signed-in person's: a `logout`, another
  person's sign-in or another code of the function ends it;
- one reading at a time for a point: the calls that wait share its answer.
A call already started is not stopped.
"""

from __future__ import annotations

import concurrent.futures
import re
import threading
import time
from typing import Callable

#: How long a yes serves without being read again, in seconds. A constant: no variable, no option.
HOLDS_S = 30.0
_CODE = re.compile(r"[A-Z][A-Z0-9_]{1,40}")
#: Moves at each `logout` and at each sign-in of another person: no yes read before serves after.
_signed = [0]


def person_changed() -> None:
    """The person signed in here is no longer the one the kept answers were read for."""
    _signed[0] += 1


def renewed_for(before: str, after: str) -> None:
    """A renewal may have found another person's sign-in on this machine."""
    from .post import claims

    if claims(before or "").get("sub") != claims(after or "").get("sub"):
        person_changed()


def _now() -> "tuple[float, float]":
    return time.monotonic(), time.time()


def _fresh(at: "tuple[float, float, int]") -> bool:
    (steady, wall), signed = at[:2], at[2]
    now = _now()
    return signed == _signed[0] and 0 <= now[0] - steady < HOLDS_S and 0 <= now[1] - wall < HOLDS_S


class _NotAnswered(Exception):
    """The door sent a refusal or an error in the place of its answer."""

    def __init__(self, code):
        super().__init__()
        self.code = code


def _ideas(answer) -> dict:
    if isinstance(answer, dict) and ("refused" in answer or "error" in answer):
        raise _NotAnswered(answer.get("refused"))
    ideas = answer.get("ideas") if isinstance(answer, dict) else None
    return ideas if isinstance(ideas, dict) else {}


class Approvals:
    """The answers of one Board's door."""

    def __init__(self, door: "Callable[[dict], dict] | None"):
        self._door = door
        self._lock = threading.Lock()
        self._yes: dict = {}  # point -> (when, the function's code) of a yes
        self._asking: dict = {}  # (point, code) -> the reading under way, and the thread that makes it
        self._hands: "dict[str, str]" = {}  # point -> "yes" or "no", for the raised hands
        self._hands_at = None  # when they were last read
        self._hands_lock = threading.RLock()

    # ------------------------------------------------------------------------------------------------- a held call

    def reason(self, point: str, code=None) -> "str | None":
        """None when every Idea of the point is open now; why the call is held otherwise (closed by default)."""
        if self._door is None:
            return "no approval service (door=)"
        with self._lock:
            kept = self._yes.get(point)
            if kept is not None and kept[1] == code and _fresh(kept[0]):
                return None
            self._yes.pop(point, None)
            reading, reader = self._asking.get((point, code), (None, None))
            mine = reading is None
            if mine:
                reading, reader = self._asking[point, code] = concurrent.futures.Future(), threading.get_ident()
        if not mine:
            if reader == threading.get_ident():  # the door itself called the held function
                return "the approval service is being asked"
            return reading.result()
        said = "the approval service did not answer"
        try:
            said = self._read(point, code)
        finally:
            with self._lock:
                del self._asking[point, code]
            reading.set_result(said)
        return said

    def _read(self, point: str, code) -> "str | None":
        signed = _signed[0]
        at = (*_now(), signed)
        try:
            ideas = _ideas(self._door({"type": "read", "point": point}))
        except Exception as e:  # an error, a silent door, a rate limit: held, and only its name is said, never its text
            name = getattr(e, "code", None)
            name = name if isinstance(name, str) and _CODE.fullmatch(name) else type(e).__name__.lstrip("_")
            return f"the approval service did not answer ({name})"
        if not ideas:
            return "nobody has let this caller in yet"
        closed = sorted(i for i, v in ideas.items() if not (isinstance(v, dict) and v.get("open") is True))
        if closed:
            return f"not open under Idea {', '.join(closed)}"
        if signed != _signed[0]:
            return "the sign-in changed while the approval service was read"
        with self._lock:
            self._yes[point] = at, code
        return None

    def let_in(self, point: str) -> bool:
        """The door's last answer at this point was a yes."""
        return point in self._yes

    # --------------------------------------------------------------------------------------------- the raised hands

    def hands(self, points: "Callable[[], set[str]]") -> "dict[str, str]":
        """What a person decided at the raised hands' points, read again past `HOLDS_S`. Anything but a yes or a no is
        Silence, and refuses nothing. A door that does not answer: a yes becomes Silence, a no stays until it answers."""
        with self._hands_lock:
            if self._door is None or (self._hands_at is not None and _fresh(self._hands_at)):
                return self._hands
            before, now, signed = self._hands, {}, _signed[0]
            self._hands_at = (*_now(), signed)  # one reading at a time, a door that raises a hand included
            self._hands = {p: said for p, said in before.items() if said == "no"}  # an earlier yes does not serve meanwhile
            for point in sorted(points()):
                try:
                    ideas = _ideas(self._door({"type": "read", "point": point}))
                except Exception:  # noqa: BLE001 — no network, a silent door
                    if before.get(point) == "no":
                        now[point] = "no"
                    continue
                opened = [isinstance(v, dict) and v.get("open") for v in ideas.values()]
                if any(o is False for o in opened):
                    now[point] = "no"
                elif opened and all(o is True for o in opened):
                    now[point] = "yes"
            self._hands = now
            return now

    def decided(self, point: str) -> bool:
        """A yes or a no was read at this raised hand's point."""
        return point in self._hands
