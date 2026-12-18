"""The Board (local half), the Map and the Choices, against the vectors every language reads. No network.

    python test_board_local.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import pathlib
import sys
import tempfile

from risen_learning import probe
from risen_learning.ideas import Board, use_choice, use_idea

VECTORS = json.loads(
    (pathlib.Path(__file__).resolve().parents[1] / "vectors" / "probe-map-v1.json").read_text(encoding="utf-8")
)


def played(steps):
    ledger = probe._core().Ledger(VECTORS["salt"])
    for s in steps:
        if s["do"] == "observe":
            ledger.observe(s["id"], s["key"])
        elif s["do"] == "enter":
            ledger.enter(s["key"], json.dumps(s["input"]), json.dumps(s["context"]))
        else:
            ledger.leave(s["id"], s["state"], json.dumps(s["output"]))
    return ledger


# a small shop, as a coding agent might have left it
def load_order(n):
    return {"lines": [("pen", n, 1.5), ("notebook", 1, 4.0)]}


def total(order):
    return round(sum(q * p for _, q, p in order["lines"]), 2)


def format_amount(x):
    return f"{x:.2f}"


def format_total(x):
    return f"{x:.2f}"


def to_csv(order):
    first, again = total(order), total(order)  # repeated work, as agents leave it
    return f"total;{format_amount(first)};{format_total(again)}"


def _checks():
    out = []
    check = lambda name, ok: out.append((name, bool(ok)))  # noqa: E731
    core = probe._core()

    # the binding says what the core says
    d1, d2 = VECTORS["day1"], VECTORS["day2"]
    first = played(d1["steps"])
    facts1 = first.facts_json("r1")
    check("the facts of day 1", json.loads(facts1) == d1["facts"])
    check("the Choices of day 1, against no Map", json.loads(first.choices_json(None, "r1")) == d1["choices"])
    check("the lines of the Map", core.lines(facts1) == d1["lines"])
    check("every line is decided Dieidos", all(v[1] == "D" for v in json.loads(core.judge(d1["lines"]))))
    check("the thread, by the fingerprints alone", json.loads(first.thread_json(2)) == d1["thread"]["is"])
    second = played(d2["steps"])
    check("the Choices of day 2, against the committed Map", json.loads(second.choices_json(facts1, "r2")) == d2["choices"])
    check("the merged Map", json.loads(core.merged(facts1, second.facts_json("r2"))) == d2["merged"])
    try:
        core.merged("{}", facts1)
        refused = ""
    except ValueError as e:
        refused = str(e)
    check("a committed Map that is not one is refused by name", refused == "MAP_MALFORMED")

    # the Board, on a real repository folder
    p_load, p_total, p_amount, p_ftotal, p_csv = map(use_idea, (load_order, total, format_amount, format_total, to_csv))
    g = globals()
    saved = {k: g[k] for k in ("total", "format_amount", "format_total")}
    g.update(total=p_total, format_amount=p_amount, format_total=p_ftotal)
    try:
        with tempfile.TemporaryDirectory() as repo:
            with Board("shop-team", root=repo, who="alice", revision="r1") as board:
                with board.trial("two lines"):
                    p_csv(p_load(3))
                day1 = board._draw()
                open1, waiting1 = board._choices(), use_choice()
            salt = (pathlib.Path(repo) / ".risen-learning" / "salt").read_text(encoding="utf-8").strip()
            check("the salt is made once, in the repository", len(salt) == 64)
            natures = sorted(c.nature for c in open1)
            check("day 1: everything is new", natures == sorted(
                ["first_caller", "first_caller", "first_flow", "first_flow", "first_flow", "duplicate", "repeated_work"]))
            check("use_choice() gives what waits for a person; the rules' findings are the agent's", sorted(
                c.nature for c in waiting1) == ["first_caller", "first_caller", "first_flow", "first_flow", "first_flow"])
            check("a Choice is read in plain words on this screen",
                  any(str(c) == "duplicate: format_amount and format_total give the same results "
                                "(seen: no Map committed yet)" for c in open1))
            check("the Map reads in names on this screen", "to_csv → total" in str(day1) and "New, to decide: 5" in str(day1))
            check("the Map's lines hold tokens, never a name", "total" not in day1.lines and day1.lines.startswith("[sdk] [voix i"))
            thread = str(board._draw(focus=p_csv))
            check("the thread of the export: it comes from the loaded order", thread == "to_csv#1 <- load_order#1")

            board._save_map()
            files = sorted(f.name for f in (pathlib.Path(repo) / ".risen-learning").iterdir())
            check("the committed Map is two files beside the salt; the last run and the outbox stay out of git", files == [
                ".gitignore", "last-run.json", "map.aimer", "map.json", "outbox.json", "salt", "save.lock", "trials.json", "verdicts.json"])
            files = ["map.aimer", "map.json", "salt"]
            text = "".join((pathlib.Path(repo) / ".risen-learning" / f).read_bytes().decode("utf-8", "replace") for f in files)
            check("nothing in the files is a name or a value", not any(w in text for w in ("total", "pen", "notebook", "alice")))
            check("once saved, nothing is new any more", board._choices() == [] and use_choice() == [])

            # a line of the committed Map touched by hand is refused by its name
            lines_file = pathlib.Path(repo) / ".risen-learning" / "map.aimer"
            kept_lines = lines_file.read_bytes()
            fewer = json.loads((lines_file.parent / "map.json").read_text(encoding="utf-8"))
            fewer["flows"] = fewer["flows"][:-1]
            for touched, name in ((kept_lines.replace(b"[sdk.", b"[sdk ", 1), "FILE_REFUSED"),
                                  (bytes(probe._core().map_file(json.dumps(fewer))), "MAP_LINES_EDITED")):
                lines_file.write_bytes(touched)
                try:
                    Board("shop-team", root=repo)
                    said = ""
                except ValueError as e:
                    said = str(e)
                check(f"a hand-touched line is refused ({name})",
                      said.endswith(name))
            lines_file.write_bytes(kept_lines)

            # day 2: an agent changes total, and runs the export itself
            def total_with_discount(order):
                return round(sum(q * p for _, q, p in order["lines"]) * 0.9, 2)

            p_total.fn = total_with_discount
            with Board("shop-team", root=repo, who="agent-a", revision="r2", change="pr-7") as board2:
                with board2.trial("two lines"):
                    p_csv(p_load(3))
                open2 = board2._choices()
            says = sorted(str(c) for c in open2)
            check("day 2: only what is new — the new caller and the changed result", says == sorted([
                "new caller: agent-a runs load_order (new since r1)",
                "new caller: agent-a runs to_csv (new since r1)",
                "changed result: total now returns something else, in « two lines » (seen since r1)",
            ]))
            check("the Choices of a change", len(board2._choices(change="pr-7")) == 3 and board2._choices(change="pr-8") == [])
            check("the same Choice has the same id on every machine",
                  {c.id for c in open2} == {c.id for c in Board("shop-team", root=repo)._choices()} | {c.id for c in open2})
    finally:
        g.update(saved)
        p_total.fn = total
    check("outside a Board, use_choice() has nothing to say", use_choice() == [])

    # around the probes: what a door reaches without a probe, and the bypassed check (Python 3.12+)
    from risen_learning import ideas
    here = pathlib.Path(__file__).resolve().parent
    p_door, p_export = use_idea(priced), use_idea(export)
    with tempfile.TemporaryDirectory() as repo:
        with Board("shop-team", root=repo, code=here, who="dev-1", revision="r1") as board:
            with board.trial("observed"):
                p_door(3)
                p_export(3)
        seen = board._draw()
        says = [str(c) for c in board._choices()]
        check("a door's module: what it reaches without a probe",
              board.observed and "Modules: priced ⊃ lines_sum" in str(seen))
        check("a bypassed check opens a Choice",
              "bypassed check: export reaches lines_sum without passing through priced (seen: no Map committed yet)" in says)
        try:
            board._save_map()
            refused = None
        except ValueError as e:
            refused = str(e)
        check("a bypass never enters the Map: the save is refused by name", refused == "BYPASS_NOT_SAVED"
              and not (pathlib.Path(repo) / ".risen-learning" / "map.json").exists())
        with Board("shop-team", root=repo, code=here, revision="r2") as again:
            with again.trial("observed"):
                p_door(3)
                p_export(3)
        check("nothing was saved: the same bypass is shown again",
              [c for c in again._choices() if c.nature == "bypassed_door"] != [])

    # the Map of some trials only, compared, with nothing written
    with tempfile.TemporaryDirectory() as repo:
        with Board("shop-team", root=repo, code=here) as two:
            with two.trial("pricing"):
                p_door(3)
            with two.trial("export"):
                p_export(3)
        count = len(two.passages())
        only_pricing, no_export = two._draw(only="pricing"), two._draw(without=p_export)
        check("only=: the Map of one trial", list(only_pricing.facts["ideas"].values()) == [1]
              and not [c for c in only_pricing.choices if c.nature == "bypassed_door"])
        check("without= a probed function: the trials it ran in are left out",
              only_pricing.facts == no_export.facts)
        check("the whole run still shows the bypass", [c for c in two._choices() if c.nature == "bypassed_door"])
        check("nothing was written", len(two.passages()) == count
              and not (pathlib.Path(repo) / ".risen-learning" / "map.json").exists())
    available = ideas._Observer.available
    ideas._Observer.available = staticmethod(lambda: False)
    try:
        with tempfile.TemporaryDirectory() as repo:
            with Board("shop-team", root=repo, code=here) as old:
                p_door(3)
            check("below 3.12 the probes work, and the Map says the calls were not observed",
                  not old.observed and "not observed here" in str(old._draw()))
    finally:
        ideas._Observer.available = staticmethod(available)
    return out


def lines_sum(n):
    return n * 1.5


def priced(n):
    return round(lines_sum(n) * 1.2, 2)


def export(n):
    return f"subtotal;{lines_sum(n)}"  # goes round the pricing door


def test_board_local():
    failed = [name for name, ok in _checks() if not ok]
    assert not failed, failed


if __name__ == "__main__":
    checks = _checks()
    for name, ok in checks:
        print(("ok  " if ok else "FAIL"), name)
    passed = sum(ok for _, ok in checks)
    print(f"\n{passed}/{len(checks)} checks passed")
    sys.exit(0 if passed == len(checks) else 1)
