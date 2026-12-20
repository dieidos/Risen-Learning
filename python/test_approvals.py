"""A yes is read again at the team's door: what a person withdrew stops the agent, and an outage never lets a call run
."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import threading
import time

import pytest

from risen_learning import use_choice, use_idea
from risen_learning import _approvals
from risen_learning.choice import ChoiceRefused
from risen_learning.ideas import Held
from risen_learning.team_board import Board


class Door:
    """The team's door: `says` is "yes", "no", "none", "down" or "silent" (the service answers that it could not read)."""

    def __init__(self, says):
        self.says, self.asked, self.wait = says, 0, 0.0

    def __call__(self, req):
        self.asked += 1
        says = self.says
        time.sleep(self.wait)
        if says == "down":
            raise ConnectionError("a text of the network")
        if says == "silent":
            return {"refused": "ENGINE_SILENT", "why": "a text of the service"}
        return {"ideas": {} if says == "none" else {"5": {"open": says == "yes"}}}


class Clock:
    def __init__(self):
        self.steady, self.wall = 1000.0, 5000.0

    def pass_(self, seconds):
        self.steady, self.wall = self.steady + seconds, self.wall + seconds


@pytest.fixture
def clock(monkeypatch):
    clock = Clock()
    monkeypatch.setattr(_approvals, "_now", lambda: (clock.steady, clock.wall))
    return clock


@use_choice
def pay(amount):
    return f"paid {amount}"


def outcome():
    try:
        return pay(1)
    except Held as e:
        return str(e).rsplit(": ", 1)[1]


def board(tmp_path, door):
    return Board("t", root=tmp_path, who="agent-a", door=door, observe=False)


def test_a_withdrawn_yes_stops_the_call_after_thirty_seconds(tmp_path, clock):
    door = Door("yes")
    with board(tmp_path, door):
        assert outcome() == "paid 1"
        door.says = "no"
        for _ in range(2):  # a call never prolongs it
            clock.pass_(14.9)
            assert outcome() == "paid 1"
        assert door.asked == 1
        clock.pass_(0.3)
        assert outcome() == "not open under Idea 5"


def test_a_service_that_could_not_read_is_said_as_such(tmp_path, clock):
    with board(tmp_path, Door("silent")):
        assert outcome() == "the approval service did not answer (ENGINE_SILENT)"
    with board(tmp_path, lambda _req: {"error": "a text of the service"}):
        assert outcome() == "the approval service did not answer (NotAnswered)"


@pytest.mark.parametrize("first", ["no", "none", "down", "silent"])
def test_what_is_no_yes_is_never_kept(tmp_path, clock, first):
    door = Door(first)
    with board(tmp_path, door):
        assert outcome() != "paid 1"
        door.says = "yes"
        assert outcome() == "paid 1"


def test_the_thirty_seconds_start_when_the_door_is_asked(tmp_path, clock):
    door = Door("yes")
    slow = lambda req: (clock.pass_(20), door(req))[1]  # noqa: E731 — it takes twenty seconds to answer
    with board(tmp_path, slow):
        assert outcome() == "paid 1"
        clock.pass_(11)
        outcome()
        assert door.asked == 2


def test_an_earlier_yes_never_serves_in_place_of_an_answer(tmp_path, clock):
    door = Door("yes")
    with board(tmp_path, door):
        assert outcome() == "paid 1"
        door.says = "down"
        clock.pass_(31)
        assert outcome() == "the approval service did not answer (ConnectionError)"  # its name, never its text
        door.says = "yes"
        assert outcome() == "paid 1"


def test_the_computers_sleep_does_not_hide_the_time(tmp_path, clock):
    door = Door("yes")
    with board(tmp_path, door):
        for steady, wall in ((0, 7200), (31, 0), (0, -60)):  # asleep; a clock set back while it ran; set back
            assert outcome() == "paid 1"
            before, door.says = door.asked, "no"
            clock.steady, clock.wall = clock.steady + steady, clock.wall + wall
            assert outcome() != "paid 1" and door.asked == before + 1
            door.says = "yes"


def test_a_sign_out_or_another_person_ends_every_yes(tmp_path, clock):
    from risen_learning import Client

    door = Door("yes")
    with board(tmp_path, door):
        assert outcome() == "paid 1"
        door.says = "none"
        Client(endpoint="http://127.0.0.1:9").logout()
        assert outcome() == "nobody has let this caller in yet"
        door.says = "yes"
        assert outcome() == "paid 1"
        door.says = "none"
        _approvals.renewed_for("h.eyJzdWIiOiJhIn0.s", "h.eyJzdWIiOiJiIn0.s")
        assert outcome() != "paid 1"


def test_another_code_of_the_function_ends_the_yes(tmp_path, clock, monkeypatch):
    door = Door("yes")
    with board(tmp_path, door):
        assert outcome() == "paid 1"
        door.says = "no"
        monkeypatch.setattr(pay.goal, "__code__", (lambda amount: "paid twice").__code__)
        assert outcome() == "not open under Idea 5"


def test_the_calls_that_wait_share_one_reading(tmp_path, clock):
    door = Door("yes")
    approvals = _approvals.Approvals(door)
    assert approvals.reason("p") is None
    door.says, door.wait, door.asked = "down", 0.2, 0
    clock.pass_(31)
    got = []
    threads = [threading.Thread(target=lambda: got.append(approvals.reason("p"))) for _ in range(5)]
    [t.start() for t in threads]
    [t.join() for t in threads]
    assert door.asked == 1 and len(got) == 5 and all(said for said in got), "held, never by the earlier yes"


def test_the_raised_hands_are_read_again_too(tmp_path, clock):
    @use_idea
    def ask(x):
        use_choice("keep it?")
        return "done"

    with board(tmp_path, None) as first:
        ask(1)
        first.save_outbox()
    door = Door("yes")
    with board(tmp_path, door) as again:
        assert ask(1) == "done" and not [c for c in again._choices() if c.nature == "raised_hand"]
        door.says = "no"
        clock.pass_(31)
        with pytest.raises(ChoiceRefused):
            ask(1)
        door.says = "down"
        clock.pass_(31)
        with pytest.raises(ChoiceRefused):  # an outage does not undo a no
            ask(1)
        door.says = "silent"
        clock.pass_(31)
        with pytest.raises(ChoiceRefused):  # nor does a service that could not read
            ask(1)
        door.says = "yes"
        clock.pass_(31)
        assert ask(1) == "done"
        door.says = "down"
        clock.pass_(31)
        assert ask(1) == "done", "Silence refuses nothing"
        assert [c for c in again._choices() if c.nature == "raised_hand"], "and the hand is raised again"


def test_no_yes_is_written_on_the_disk(tmp_path, clock):
    with board(tmp_path, Door("yes")):
        assert outcome() == "paid 1"
    written = b"".join(p.read_bytes() for p in (tmp_path / ".risen-learning").rglob("*") if p.is_file())
    assert b"open" not in written and b"yes" not in written
