"""the SDK's side: the held call (`use_choice(function)`) read at the team's door, and the outbox for the plugin. The door is a
stand-in that answers in the agreed form.

    python test_b2.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import sys
import tempfile

from risen_learning.ideas import Board, Held, use_choice, use_idea


def pay(amount):
    return f"paid {amount}"


class Door:
    """The team's door, as the plugin and the engine serve it: a point is open when a person, not its author, has said
    yes on the Wall. Here, the decisions are a dict."""

    def __init__(self):
        self.open: dict[str, dict] = {}
        self.asked: list[dict] = []
        self.fail = False
        self.everyone = False

    def request(self, req):
        self.asked.append(req)
        if self.fail:
            raise RuntimeError("ENGINE_SILENT")
        if self.everyone:
            return {"ideas": {"6": {"open": True}}}
        return {"ideas": self.open.get(req["point"], {})}


def _checks():
    out = []
    check = lambda name, ok: out.append((name, bool(ok)))  # noqa: E731
    p_pay = use_choice(pay)  # held: it runs only for a caller a person let in
    door = Door()

    with tempfile.TemporaryDirectory() as repo:
        try:
            Board("t", root=repo, **{"hold": "caller"})
            raised = None
        except TypeError as e:
            raised = e
        check("the Board holds nothing any more: the hold is use_choice(function)", raised is not None)
        check("use_choice(function) gives the held Idea, which calls as the function", p_pay.held and p_pay.goal is pay)
        try:
            p_pay(1)
            alone = ""
        except Held as e:
            alone = str(e)
        check("a held function, no Map open: held", "no Map is open" in alone)

        # an agent calls pay for the first time: held, and its « first caller » Choice opens
        with Board("t", root=repo, who="agent-a", door=door) as board:
            try:
                p_pay(10)
                held = ""
            except Held as e:
                held = str(e)
            check("a first caller is held until the team lets it in",
                  held == "held: pay does not run for agent-a: nobody has let this caller in yet")
            choices = board._choices()
            caller = [c for c in choices if c.nature == "first_caller"]
            check("the held call opens its « first caller » Choice", len(caller) == 1)
            check("the door is asked the Choice's own point, and only that",
                  door.asked == [{"type": "read", "point": caller[0].point}])
            check("a held call leaves a cancelled passage, nothing else",
                  [p["state"] for p in board.passages()] == ["cancelled"])
            box = board.outbox()
        check("the outbox: the plugin's form, without a name", box == [{
            "content": f"a first caller of an Idea of the code (point {caller[0].point})",
            "choice": {"id": caller[0].id, "nature": "first_caller", "point": caller[0].point,
                       "trial": box[0]["choice"]["trial"], "trial_end": True}}])
        check("a trial's rank is an integer, a UTC millisecond", isinstance(box[0]["choice"]["trial"], int)
              and box[0]["choice"]["trial"] > 1_700_000_000_000)

        # a person, not the author, says yes on the Wall: the point opens under its Idea
        door.open[caller[0].point] = {"6": {"open": True}}
        with Board("t", root=repo, who="agent-a", door=door) as board:
            check("once let in, the call runs", p_pay(10) == "paid 10")
            check("the door is read once per point and run", sum(1 for a in door.asked if a["point"] == caller[0].point) == 2)
            p_pay(11)
            check("…and not again in the same run", sum(1 for a in door.asked if a["point"] == caller[0].point) == 2)

        # one Idea of the point closed, a silent door, no who=: held
        door.open[caller[0].point] = {"6": {"open": True}, "13": {"open": False}}
        for label, make in (
            ("an Idea not open", lambda: Board("t", root=repo, who="agent-a", door=door)),
            ("no door", lambda: Board("t", root=repo, who="agent-a")),
            ("no caller", lambda: Board("t", root=repo, door=door)),
        ):
            with make():
                try:
                    p_pay(1)
                    ran = True
                except Held:
                    ran = False
            check(f"held by default: {label}", not ran)
        door.fail = True
        with Board("t", root=repo, who="agent-a", door=door):
            try:
                p_pay(1)
                said = ""
            except Held as e:
                said = str(e)
        check("held by default: a silent door", said.endswith("the approval service did not answer (RuntimeError)"))

        # inside a probed function, the hold does not ask again: a caller is the outside's
        door.fail, door.everyone = False, True

        def checkout(amount):
            return p_pay(amount)

        p_checkout = use_choice(checkout)
        with Board("t", root=repo, who="agent-b", door=door) as board:
            before = len(door.asked)
            check("an inner call runs under the outer call's admission", p_checkout(5) == "paid 5")
            inner = [p for p in board.passages() if p["idea"] == board.idea(p_pay.key)]
        check("only a call from the outside asks the door", len(door.asked) == before + 1 and len(inner) == 1)
        door.everyone = False

        # save_outbox: the files the AI tool reads; ranks kept and increasing
        p_pay = use_idea(pay)  # the same function, not held
        with Board("t", root=repo, who="dev-1", revision="r1") as board:
            with board.trial("checkout"):
                p_pay(1)
            first = board.save_outbox()
            ranks1 = json.loads((board.dir / "trials.json").read_text(encoding="utf-8"))
            again = board.outbox()
        box = json.loads(first.read_text(encoding="utf-8"))
        check("save_outbox writes the outbox beside the Map", first.name == "outbox.json" and box and
              all(set(e["choice"]) <= {"id", "nature", "point", "trial", "trial_end"} for e in box))
        check("the trial's label never leaves", "checkout" not in first.read_text(encoding="utf-8")
              and "checkout" in ranks1)
        check("a trial keeps its rank from one outbox to the next",
              {e["choice"]["trial"] for e in again} == {ranks1["checkout"]})
        named = Board("t", root=repo, who="dev-1")
        with named:
            with named.trial("next"):
                p_pay(2)
            words = [e["content"] for e in named.outbox(names=True)]
            ranks2 = named._pending_ranks
        check("names=True puts this screen's names in the words", any("pay" in w for w in words))
        check("a new trial's rank is greater than every rank before it", ranks2["next"] > ranks1["checkout"])
    return out


def test_b2():
    failed = [name for name, ok in _checks() if not ok]
    assert not failed, failed


if __name__ == "__main__":
    checks = _checks()
    for name, ok in checks:
        print(("ok  " if ok else "FAIL"), name)
    passed = sum(ok for _, ok in checks)
    print(f"\n{passed}/{len(checks)} checks passed")
    sys.exit(0 if passed == len(checks) else 1)
