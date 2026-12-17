"""`use_idea` and the ledger of passages, against the vectors every language reads. No network.

    python test_ideas.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import asyncio
import json
import pathlib
import sys
import threading

from risen_learning import probe
from risen_learning.ideas import Session, result, use_idea

VECTORS = json.loads(
    (pathlib.Path(__file__).resolve().parents[1] / "vectors" / "probe-passages-v1.json").read_text(encoding="utf-8")
)
SALT = VECTORS["salt"]


def play(ledger, step) -> str:
    """One step of the vectors on a core ledger; a refusal comes back by its name."""
    try:
        if step["do"] == "enter":
            ledger.enter(step["key"], json.dumps(step["input"]), json.dumps(step["context"]))
        elif step["do"] == "signal":
            ledger.signal(step["id"])
        else:
            ledger.leave(step["id"], step["state"], json.dumps(step["output"]) if "output" in step else None)
    except ValueError as e:
        return str(e)
    return ""


def load_order(raw):
    return {"lines": list(raw["lines"])}


def total(order, rate=0.2):
    return round(sum(q * p for _, q, p in order["lines"]) * (1 + rate), 2)


def to_csv(order):
    if not order["lines"]:
        raise ValueError("an empty order has no export")
    return f"total;{total(order)}"


def _checks():
    out = []
    check = lambda name, ok: out.append((name, bool(ok)))  # noqa: E731

    # the binding plays the vectors as the core does
    ledger = probe._core().Ledger(SALT)
    check("the scenario's steps pass", all(play(ledger, s) == "" for s in VECTORS["steps"]))
    check("the ledger says what the vectors say", json.loads(ledger.to_json()) == VECTORS["ledger"])
    for r in VECTORS["refusals"]:
        check(f"refused by its name: {r['name']}", play(ledger, r) == r["refused"])
    check("the refusals wrote nothing", json.loads(ledger.to_json()) == VECTORS["ledger"])
    check("an Idea's token is the same in every language",
          all(ledger.idea(key) == token for key, token in VECTORS["ideas"].items()))

    # the probed function is the function
    order = {"lines": [("pen", 3, 1.5), ("notebook", 1, 4.0)]}
    plain_total, plain_csv = total(order), to_csv(order)
    p_load, p_total, p_csv = use_idea(load_order), use_idea(total), use_idea(to_csv)
    check("outside a session, a probed function is the plain function", p_total(order) == plain_total)
    check("a probe keeps the function's name and signature",
          p_total.__name__ == "total" and str(__import__("inspect").signature(p_total)) == "(order, rate=0.2)")
    check("probing twice is probing once", use_idea(p_total) is p_total)

    globals()["total"] = p_total  # to_csv now reaches total through its probe
    try:
        with Session(SALT, who="u1", revision="r1") as session:
            with session.trial("two lines"):
                loaded = p_load({"lines": order["lines"]})
                check("the same return", p_csv(loaded) == plain_csv and loaded == order)
                try:
                    p_csv({"lines": []})
                    raised = None
                except ValueError as e:
                    raised = e
                check("the same exception", raised is not None and str(raised) == "an empty order has no export")
            p_total(order, rate=0.1)
            p_total(order, 0.1)
        ps = session.passages()
        check("every call left one passage", [p["rank"] for p in ps] == [1, 1, 1, 2, 2, 3] and len({p["id"] for p in ps}) == 6)
        by = {p["id"]: p for p in ps}
        check("a passage knows its caller among the probes", by[3].get("parent") == 2 and "parent" not in by[2])
        check("what was raised is kept as the output of a failed passage",
              by[4]["state"] == "failed" and by[4]["output_shape"] == "o" and by[1]["state"] == "done")
        check("the trial and who are kept, and end with their block",
              by[2]["trial"] == "two lines" and by[2]["who"] == "u1" and by[2]["revision"] == "r1" and "trial" not in by[5])
        check("f(x, rate=0.1) and f(x, 0.1) are one input", by[5]["input"] == by[6]["input"] != by[3]["input"])
        text = json.dumps(ps)
        check("nothing was named, nothing was kept in clear",
              not any(word in text for word in ("total", "to_csv", "load_order", "pen", "notebook", "empty order")))
        check("the Idea is an opaque token", by[3]["idea"] == session.idea(p_total.key) and len(by[3]["idea"]) == 16)
        # the prototypes' shape: use_idea(goal) gives impact, and a result comes back
        check("use_idea of an Idea is the Idea; its impact is its call",
              use_idea(p_total) is p_total and p_total.goal is p_total.fn
              and p_total.impact(order) == plain_total)
        check("the result is the last passage of the Idea", p_total.result == by[6] and use_idea(load_order).result is None)
        check("the last call's arguments are kept in memory, for the outside to re-execute",
              p_total.args == ((order,), {}) and "pen" not in json.dumps(p_total.result))

        # two calls at the same time are two passages, each with its own caller
        barrier = threading.Barrier(2)

        def slow(n):
            barrier.wait(timeout=5)
            return p_total({"lines": [("pen", n, 1.0)]})

        p_slow = use_idea(slow)
        with Session(SALT) as threaded:
            threads = [threading.Thread(target=p_slow, args=(n,)) for n in (1, 2)]  # plain threads: no context handed over
            [t.start() for t in threads]
            [t.join() for t in threads]
        ps = threaded.passages()
        outer = {p["id"]: p for p in ps if p["idea"] == threaded.idea(p_slow.key)}
        inner = [p for p in ps if p["idea"] == threaded.idea(p_total.key)]
        check("two simultaneous calls are two passages", len(outer) == 2 and len(inner) == 2)
        check("each inner passage has its own caller",
              {p["parent"] for p in inner} == set(outer) and all(outer[p["parent"]]["input"] != p["input"] for p in inner))

        # async: the same, and a cancelled call is cancelled
        async def fetch(n):
            await asyncio.sleep(0.01 * n)
            return p_total({"lines": [("pen", n, 1.0)]})

        async def forever():
            await asyncio.sleep(60)

        p_fetch, p_forever = use_idea(fetch), use_idea(forever)

        async def scene():
            results = await asyncio.gather(p_fetch(2), p_fetch(1))
            task = asyncio.ensure_future(p_forever())
            await asyncio.sleep(0.01)
            task.cancel()
            try:
                await task
            except asyncio.CancelledError:
                pass
            return results

        with Session(SALT) as tasks:
            results = asyncio.run(scene())
        ps = tasks.passages()
        fetches = {p["id"]: p for p in ps if p["idea"] == tasks.idea(p_fetch.key)}
        inner = [p for p in ps if p["idea"] == tasks.idea(p_total.key)]
        check("an async function returns the same", results == [2.4, 1.2])
        check("two tasks at once: each inner passage under its own task",
              len(fetches) == 2 and {p["parent"] for p in inner} == set(fetches))
        check("a cancelled call is a cancelled passage",
              [p["state"] for p in ps if p["idea"] == tasks.idea(p_forever.key)] == ["cancelled"])
        # the sign and the second run: the prototype `1 - useIdea.py`, without the extra argument
        seen = []

        def goal(value, added):
            addition = result()  # nothing in the first run; the first return in the second
            seen.append(addition == added)
            return value * 2

        async def agoal(value):
            seen.append(result())
            return value + 1

        def quiet(value):
            return value * 2

        p_goal, p_agoal, p_quiet = use_idea(goal), use_idea(agoal), use_idea(quiet)
        check("outside a session the handle gives nothing and nothing runs again",
              p_goal(5, 10) == 10 and seen == [False] and result() is None)
        seen.clear()
        with Session(SALT) as signs:
            with signs.trial("the sign"):
                returned = p_goal(5, 10)
                p_quiet(5)
                areturned = asyncio.run(p_agoal(1))
            outside = p_goal(5, 10)  # no trial: the sign is kept, nothing runs again
        ps = signs.passages()
        goals = [p for p in ps if p["idea"] == signs.idea(p_goal.key)]
        check("the function ran twice, and found its first return in the second run", seen[:2] == [False, True])
        check("the caller receives the first run's return", returned == 10 and outside == 10)
        check("two passages: the first made the sign, the second runs it again",
              goals[0].get("signalled") is True and goals[1].get("again") == goals[0]["id"]
              and "signalled" not in goals[1] and goals[0]["input"] == goals[1]["input"])
        check("a function that makes no sign runs once",
              len([p for p in ps if p["idea"] == signs.idea(p_quiet.key)]) == 1)
        check("an async function too: second run, first return found",
              areturned == 2 and seen[2:4] == [None, 2]
              and [p.get("again") is not None for p in ps if p["idea"] == signs.idea(p_agoal.key)] == [False, True])
        check("outside a trial the sign is kept and nothing runs again",
              len(goals) == 3 and goals[2].get("signalled") is True and seen[4:] == [False])
        check("the result of the Idea is its last run", p_goal.result == goals[2])
    finally:
        globals()["total"] = total
    return out


def test_ideas():
    failed = [name for name, ok in _checks() if not ok]
    assert not failed, failed


if __name__ == "__main__":
    checks = _checks()
    for name, ok in checks:
        print(("ok  " if ok else "FAIL"), name)
    passed = sum(ok for _, ok in checks)
    print(f"\n{passed}/{len(checks)} checks passed")
    sys.exit(0 if passed == len(checks) else 1)
