"""The eight words: recording calls and requesting a decision.

Run: `pytest test_words.py`. No indexer runs and nothing reaches a network: the team's door is a stand-in.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import os
import subprocess
import sys
import textwrap
from importlib.metadata import entry_points

import pytest

from risen_learning import Board, ChoiceRefused, Held, use_choice, use_idea, use_map
from risen_learning.__main__ import main

HERE = os.path.dirname(os.path.abspath(__file__))
# the plugin, unless pip registered it already (an installed or editable risen-learning loads it by its entry point)
PLUGIN = [] if any(e.name == "risen-learning" for e in entry_points(group="pytest11")) else ["-p", "risen_learning.pytest_plugin"]


class Door:
    """The team's door: what a person decided at each point (`{"6": {"open": True}}`), or nothing."""

    def __init__(self, decided=None, fail=False):
        self.decided, self.fail, self.asked = dict(decided or {}), fail, []

    def __call__(self, request):
        self.asked.append(request["point"])
        if self.fail:
            raise OSError("no network")
        return {"ideas": self.decided.get(request["point"], {})}


def ship(order):
    if order.get("country") is None:
        use_choice("no country: which tax applies?")
    return f"shipped {order['id']}"


# three words

EXAMPLE = '''
from risen_learning import use_idea, use_choice, use_map

map = use_map()

@use_idea
def total(lines):
    return round(sum(q * p for q, p in lines), 2)

@use_idea
def to_csv(order):
    if order.get("country") is None:
        use_choice("no country: which tax applies?")
    return f"total;{total(order['lines'])}"

to_csv({"lines": [(3, 1.5)], "country": "FR"})
to_csv({"lines": [(1, 4.0)]})

print(map.simulate())
print(map.anticipate(without=to_csv))
for choice in use_choice():
    print(choice)
'''


def test_r68_three_words_are_enough(tmp_path):
    """The § 3.7 example, without a Board: use_map() opens the run at the git root, and closes it with the run."""
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    deep = tmp_path / "src" / "shop"
    deep.mkdir(parents=True)
    (deep / "app.py").write_text(EXAMPLE, encoding="utf-8")
    env = {**os.environ, "PYTHONPATH": HERE, "PYTHONUTF8": "1"}
    out = subprocess.run([sys.executable, "app.py"], cwd=deep, capture_output=True, text=True, env=env, encoding="utf-8")
    assert out.returncode == 0, out.stderr
    said = out.stdout
    assert f"Simulation of {tmp_path.name}" in said, "the team is the name of the repository's folder"
    assert "duplicate: none" in said and "contradiction: none" in said
    assert "silo: not checked" in said and "silo: none" not in said, "no door: nothing was checked, never « none »"
    assert "raised hand: to_csv: no country: which tax applies?" in said
    assert "Anticipated before an agent acts, without to_csv (nothing is written)" in said
    assert (tmp_path / ".risen-learning" / "salt").is_file(), "at the root of the repository, wherever it starts"
    assert (tmp_path / ".risen-learning" / "last-run.json").is_file(), "the run is kept, for map anticipate"
    assert not (deep / ".risen-learning").exists()


def test_use_map_first_called_under_asyncio_keeps_the_run(tmp_path):
    """Defect D.1: a first `use_map` inside `asyncio.run` opened the run in the task's context; at the exit,
    the reset in another context raised, and the run was lost. It is kept now."""
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "app.py").write_text(
        "import asyncio\n"
        "from risen_learning import use_idea, use_map\n"
        "def total(n):\n    return n * 2\n"
        "total = use_idea(total)\n"
        "async def main():\n    use_map()\n    total(3)\n"
        "asyncio.run(main())\n",
        encoding="utf-8",
    )
    env = {**os.environ, "PYTHONPATH": HERE, "PYTHONUTF8": "1"}
    out = subprocess.run([sys.executable, "app.py"], cwd=tmp_path, capture_output=True, text=True, env=env, encoding="utf-8")
    assert out.returncode == 0 and "ValueError" not in out.stderr, out.stderr
    assert (tmp_path / ".risen-learning" / "last-run.json").is_file(), "the run is kept"


def test_under_use_map_each_outside_call_is_a_trial(tmp_path):
    """ (defect D.3): under `use_map`, each call from the outside is a trial, and what it calls belongs to
    it: `anticipate(without=g)` keeps the call of `f` alone, instead of an empty Map."""
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "app.py").write_text("import json\nfrom risen_learning import use_idea, use_map\ndef f(n):\n    return n + 1\ndef g(n):\n    return f(n) * 2\nf = use_idea(f)\ng = use_idea(g)\nm = use_map()\nf(1)\ng(2)\nprint(json.dumps(sorted(set(p.get('trial') for p in m._board.passages()))))\nprint(json.dumps(m.anticipate(without=g).facts['ideas']))\n", encoding="utf-8")
    env = {**os.environ, "PYTHONPATH": HERE, "PYTHONUTF8": "1"}
    out = subprocess.run([sys.executable, "app.py"], cwd=tmp_path, capture_output=True, text=True, env=env, encoding="utf-8")
    assert out.returncode == 0, out.stderr
    trials, kept = (json.loads(x) for x in out.stdout.splitlines()[-2:])
    assert trials == ["app.py 1", "app.py 2"], trials
    assert len(kept) == 1 and list(kept.values()) == [1], "without g: the one call of f from the outside"


# simulate and anticipate

def twice(x):
    return x * 2


def double(x):
    return x + x


def test_r69_the_replay_says_the_three_rules_then_what_is_new(tmp_path):
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        map = use_map()
        a(3), b(3)
        replayed = map.simulate()
        assert [c.nature for c in replayed.duplicate] == ["duplicate"]
        assert replayed.contradiction == [] and replayed.silo == []
        assert replayed.code == 1, "a rule broken: the agent corrects it alone"
        said = str(replayed)
        assert said.index("duplicate: 1, to correct") < said.index("contradiction") < said.index("silo")
        assert said.index("silo") < said.index("Nothing new to decide."), "the rules, then what is new"
        before = sorted(p.name for p in (tmp_path / ".risen-learning").iterdir())
        supposed = map.anticipate(without=b)
        assert "Anticipated before an agent acts, without double (nothing is written)" in str(supposed)
        assert list(supposed.facts["ideas"].values()) == [] or b.key not in str(supposed.facts)
        assert sorted(p.name for p in (tmp_path / ".risen-learning").iterdir()) == before, "nothing is written"
        assert map.anticipate(only="doubles").facts == map.facts
        assert map.anticipate(without="double").facts == supposed.facts, "a function's short name stands for its trials"
        with pytest.raises(TypeError):
            map.anticipate()
        # the readings: focus= what surrounds an Idea, level= module or function
        assert "double" in str(use_map(focus=b)) and "Nothing reaches" not in str(use_map(level="module"))
        with pytest.raises(ValueError, match="level"):
            use_map(level="line")
    assert use_choice() == [], "a finding of the rules is never a Choice"
    # what stays on this machine is named in .gitignore, even in one the team wrote first
    ignore = tmp_path / ".risen-learning" / ".gitignore"
    ignore.write_text("own-line\n", encoding="utf-8")
    board.save_outbox()
    assert ignore.read_text(encoding="utf-8").splitlines() == ["own-line", "last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"]


# alone, then together

def test_r33_the_raised_hand_opens_a_choice_and_the_code_goes_on(tmp_path):
    runs = []

    @use_idea
    def pack(order):
        runs.append(order)
        assert use_choice("the customer's address") is None, "it gives nothing back"
        return "packed"

    with Board("t", root=tmp_path) as board:
        assert pack(1) == "packed"
        waiting = use_choice()
    assert runs == [1], "it blocks nothing and runs nothing again"
    assert [c.nature for c in waiting] == ["raised_hand"]
    assert str(waiting[0]) == "raised hand: pack: the customer's address (new: no Map committed yet)"
    assert "address" not in str(board.outbox()), "the words stay on this screen"
    assert use_choice("outside a probed call") is None, "outside a probed function, nothing to raise a hand from"


def test_the_choices_leave_for_the_plugin_with_the_run(tmp_path):
    """a raised hand reaches the AI tool with no call of the developer's: the run that ends writes
    the outbox the plugin reads, without the words or a name; a run that opens none empties it."""
    outbox = tmp_path / ".risen-learning" / "outbox.json"

    @use_idea
    def refund(amount):
        if amount > 400:
            use_choice("refund above the limit: who approves?")
        return amount

    with Board("t", root=tmp_path):
        refund(480)
    posted = json.loads(outbox.read_text(encoding="utf-8"))
    assert [p["choice"]["nature"] for p in posted] == ["raised_hand"], posted
    assert "limit" not in outbox.read_text(encoding="utf-8") and "refund" not in outbox.read_text(encoding="utf-8")
    assert "outbox.json" in (tmp_path / ".risen-learning" / ".gitignore").read_text(encoding="utf-8").split()
    with Board("t", root=tmp_path):
        refund(10)  # no hand raised this time: the earlier one stays, for its precedent is read there
    assert [p["choice"]["nature"] for p in json.loads(outbox.read_text(encoding="utf-8"))] == ["raised_hand"]
    hand = json.loads(outbox.read_text(encoding="utf-8"))[0]["choice"]["point"]
    with Board("t", root=tmp_path) as board:
        refund(480)
        board._save_map()  # `map --save` commits the Map; it decides no raised hand
    assert [p["choice"]["point"] for p in json.loads(outbox.read_text(encoding="utf-8"))] == [hand], "still to decide"
    with Board("t", root=tmp_path, door=Door({hand: {"6": {"open": True}}})):
        refund(10)  # a person said yes, in the AI tool; the committed Map holds the hand and reads its precedent now
    assert json.loads(outbox.read_text(encoding="utf-8")) == [], "decided and committed: nothing left to post"


def test_use_map_opens_at_the_kept_sign_in_s_door(tmp_path, monkeypatch):
    """: with a sign-in kept on this machine, `use_map` opens its Board at that door; the
    door is asked only when the run needs it, never a sign-in; with none kept, no door, as before."""
    import no_real_keychain
    from risen_learning import client, kept_sign_in, mapping, oauth

    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(mapping, "_root", lambda: tmp_path)
    store: dict = {}
    no_real_keychain.fake_keyring(store)
    assert mapping._kept_door() is None, "no sign-in kept: no door"
    name = kept_sign_in.account(client.door(), oauth.fixed_client_id(None))
    store[(kept_sign_in.service(name), name)] = "{}"
    made, asked = [], []

    class Team:  # the Client of the kept sign-in: the door says « no » at every point
        def request(self, req):
            asked.append(req)
            return {"ideas": {"6": {"open": False}}}

    monkeypatch.setattr(client, "_kept_client", lambda: made.append(1) or Team())

    @use_idea
    def refund(amount):
        if amount > 400:
            use_choice("refund above the limit: who approves?")
        return amount

    def run(amount):
        try:
            board = mapping._board()
            assert isinstance(board._door.__self__, mapping._KeptDoor), "the kept sign-in's door"
            return refund(amount)
        finally:
            mapping._close()

    assert run(10) == 10 and made == [] and asked == [], "nothing asked of the door: no Client, nothing sent"
    assert run(480) == 480, "no precedent known yet: the hand is raised, the code goes on"
    assert made == [] and asked == []
    with pytest.raises(ChoiceRefused):
        run(480)  # its point is in the outbox now: read once at the door, a « no »
    assert made == [1] and [r["type"] for r in asked] == ["read"] and set(asked[0]) == {"type", "point"}

    monkeypatch.setattr(client, "_kept_client", lambda: None)  # kept, then refused or gone: Silence, never a sign-in
    assert run(480) == 480

    def offline():
        made.append(1)
        raise OSError("no network")

    monkeypatch.setattr(client, "_kept_client", offline)  # tried once for the Board, not at each point
    made.clear()
    board = mapping._board()
    try:
        for point in ("0" * 16, "1" * 16, "2" * 16):
            with pytest.raises(Exception, match="TRANSPORT|NO_KEPT_SIGN_IN"):
                board._door({"type": "read", "point": point})
    finally:
        mapping._close()
    assert made == [1], "one try for the Board's life"


def test_an_outbox_written_with_names_keeps_no_word_after_the_next_run(tmp_path):
    """a Choice kept from an earlier outbox is made again from its expected fields alone, its words in
    the plain form: the words `save_outbox(names=True)` wrote, and any field added by hand, never reach the plugin."""
    outbox = tmp_path / ".risen-learning" / "outbox.json"

    @use_idea
    def refund(amount):
        if amount > 400:
            use_choice("refund above the limit: who approves?")
        return amount

    with Board("t", root=tmp_path) as board:
        refund(480)
    entries = json.loads(outbox.read_text(encoding="utf-8"))
    entries[0]["content"] = "refund above the limit: who approves?"  # as `save_outbox(names=True)` writes it
    entries[0]["choice"]["note"] = "added by hand"
    bad = json.loads(json.dumps(entries[0]))
    bad["choice"]["id"], bad["choice"]["content"] = "not an id", "secret words"
    outbox.write_text(json.dumps(entries + [bad]), encoding="utf-8")
    with Board("t", root=tmp_path):
        refund(10)  # raises nothing: the earlier hand is kept
    text = outbox.read_text(encoding="utf-8")
    assert "limit" not in text and "added by hand" not in text and "secret" not in text, text
    kept = json.loads(text)
    assert len(kept) == 1 and set(kept[0]["choice"]) <= {"id", "nature", "point", "trial", "trial_end"}
    assert kept[0]["content"].endswith(f"(point {kept[0]['choice']['point']})"), kept[0]["content"]


def test_r70_alone_then_together(tmp_path):
    p_ship = use_idea(ship)
    # no precedent: the Choice opens, the code goes on; the plugin reads it from the outbox
    with Board("t", root=tmp_path) as board:
        assert p_ship({"id": 1}) == "shipped 1"
        hand = next(c for c in use_choice() if c.nature == "raised_hand")
        board.save_outbox()
    # a person said yes, in the AI tool: the agent goes on alone, no Choice opens
    yes = Door({hand.point: {"6": {"open": True}}})
    with Board("t", root=tmp_path, door=yes):
        assert p_ship({"id": 2}) == "shipped 2"
        assert [c for c in use_choice() if c.nature == "raised_hand"] == []
        p_ship({"id": 3})
    assert yes.asked == [hand.point], "the precedents are read once, when the run opens"
    # a person said no: the call is refused, with the source of the refusal
    no = Door({hand.point: {"6": {"open": False}}})
    with Board("t", root=tmp_path, door=no):
        with pytest.raises(ChoiceRefused) as refused:
            p_ship({"id": 4})
    assert refused.value.source == hand.point
    assert p_ship({"id": 5, "country": "FR"}) == "shipped 5", "a call that raises no hand runs"
    # no network: Silence, nothing refused
    with Board("t", root=tmp_path, door=Door(fail=True)):
        assert p_ship({"id": 6}) == "shipped 6"
        assert [c.nature for c in use_choice()] == ["raised_hand"]
    # deliberating, or undecided: as without a precedent
    with Board("t", root=tmp_path, door=Door()):
        assert p_ship({"id": 7}) == "shipped 7"


def test_r70_the_held_function(tmp_path):
    def delete_account(user):
        return f"deleted {user}"

    held = use_choice(use_idea(delete_account))  # `@use_choice` above `@use_idea`
    assert held.held and held.goal is delete_account
    with pytest.raises(Held):
        held("ada")  # no Map open: nobody can be let in
    with Board("t", root=tmp_path, who="agent-a"):
        with pytest.raises(Held):
            held("ada")  # no door: held by default
        point = next(c.point for c in use_choice() if c.nature == "first_caller")
    let_in = Door({point: {"6": {"open": True}}})
    with Board("t", root=tmp_path, who="agent-a", door=let_in):
        assert held("ada") == "deleted ada"


def test_r70_the_rules_are_a_finding_with_an_exit_code_and_open_no_choice(tmp_path):
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        a(4), b(4)
        assert [c.nature for c in board._choices() if c.replay] == ["duplicate"]
        assert all(e["choice"]["nature"] != "duplicate" for e in board.outbox()), "the plugin never sees a finding"
        assert use_map().simulate().code == 1


def test_saved_finding_is_accepted_once_not_corrected(tmp_path, capsys):
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        a(4), b(4)
    assert main(["map", str(tmp_path), "--save"]) == 1
    saved = capsys.readouterr().out
    assert "Saved to" in saved and "Accepted in the Map: 1" in saved
    assert main(["map", "simulate", str(tmp_path)]) == 0
    report = capsys.readouterr().out
    assert "Accepted in the Map: 1" in report and "Corrected since" not in report
    assert main(["map", "simulate", str(tmp_path)]) == 0
    assert "Accepted in the Map" not in capsys.readouterr().out


def test_c2_the_finding_says_what_the_agent_corrected(tmp_path):
    """ (C.2): the next simulation says what the agent corrected; the findings stay here, without a name."""
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        a(4), b(4)
        first = use_map().simulate()
        assert first.code == 1 and first.corrected == []
    kept = (tmp_path / ".risen-learning" / "findings.json").read_text(encoding="utf-8")
    assert "twice" not in kept and "double" not in kept and "doubles" not in kept, "ids and tokens, never a name"
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        a(4)  # the agent kept one of the two
        second = use_map().simulate()
        assert second.code == 0
        # still probed in this process (b), so named on this screen; a new process that no longer probes it says
        # « an Idea no longer run » (test_a_removed_idea_is_not_named)
        assert len(second.corrected) == 1 and second.corrected[0] == "duplicate: double and twice give the same results"
        assert "Corrected since the last simulation: 1" in str(second)
    with Board("t", root=tmp_path) as board, board.trial("doubles"):
        a(4)
        assert use_map().simulate().corrected == [], "said once"
    with Board("t", root=tmp_path) as board:
        a, b = use_idea(twice), use_idea(double)
        with board.trial("doubles"):
            a(5), b(5)
        use_map().simulate()
    with Board("t", root=tmp_path) as board:
        assert use_map().simulate().corrected == [], "no trial ran: a duplicate is not checked, so not said corrected"
    assert "findings.json" in (tmp_path / ".risen-learning" / ".gitignore").read_text(encoding="utf-8")


# the terminal

SHOP = textwrap.dedent('''
    from risen_learning import use_idea

    @use_idea
    def price(lines):
        return round(sum(q * p for q, p in lines), 2)

    @use_idea
    def to_csv(lines):
        return f"total;{price(lines)}"
''')
TESTS = textwrap.dedent('''
    from shop import to_csv

    def test_two_lines():
        assert to_csv([(3, 1.5), (1, 4.0)]) == "total;8.5"
''')


def test_r71_the_terminal_says_what_the_code_says(tmp_path, capsys):
    (tmp_path / "shop.py").write_text(SHOP, encoding="utf-8")
    (tmp_path / "test_shop.py").write_text(TESTS, encoding="utf-8")
    env = {**os.environ, "PYTHONPATH": os.pathsep.join([HERE, str(tmp_path)])}
    tested = subprocess.run([sys.executable, "-m", "pytest", *PLUGIN, "--probes", "-q", "-p", "no:cacheprovider"], cwd=tmp_path,
                            capture_output=True, text=True, env=env, encoding="utf-8")
    assert tested.returncode == 0, tested.stdout
    assert main(["map", str(tmp_path)]) == 2, "a Choice waits: the first flow, for a person"
    said = capsys.readouterr().out
    assert "Trials: the run of" in said and "Simulation:" in said
    assert said.index("Simulation:") < said.index("Choices that wait: 1") and "AI tool" in said
    assert main(["map", "simulate", str(tmp_path)]) == 2
    assert "Doors proposed" not in capsys.readouterr().out
    assert main(["map", str(tmp_path), "--save"]) == 2 and (tmp_path / ".risen-learning" / "map.json").is_file()
    assert main(["map", "simulate", str(tmp_path)]) == 0, "everything holds"
    capsys.readouterr()
    assert main(["map", "anticipate", str(tmp_path), "--without", "shop.to_csv"]) == 0
    said = capsys.readouterr().out
    assert "Anticipated before an agent acts, without shop.to_csv (the run of" in said and "Ideas (passages): none" in said
    with pytest.raises(SystemExit) as usage:
        main(["map", "anticipate", str(tmp_path)])
    assert usage.value.code == 2
    for gone in (["project", str(tmp_path)], ["map", str(tmp_path), "--check"], ["map", str(tmp_path), "--index"]):
        with pytest.raises(SystemExit):
            main(gone)


def test_a_removed_idea_is_not_named(tmp_path):
    """A function taken out of the code is not probed in the next process: the screen does not name it."""
    import subprocess
    import sys
    run = """
import no_real_keychain, sys
from risen_learning import Board, use_idea, use_map
def twice(x): return x * 2
def double(x): return x + x
root = sys.argv[1]
if sys.argv[2] == "both":
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=root) as board, board.trial("doubles"):
        a(4), b(4); use_map().simulate()
else:
    a = use_idea(twice)
    with Board("t", root=root) as board, board.trial("doubles"):
        a(4); print(use_map().simulate().corrected)
"""
    env = {**__import__("os").environ, "PYTHONUTF8": "1"}
    subprocess.run([sys.executable, "-c", run, str(tmp_path), "both"], check=True, env=env)
    out = subprocess.run([sys.executable, "-c", run, str(tmp_path), "one"], check=True, env=env, capture_output=True,
                         text=True, encoding="utf-8").stdout
    assert "an Idea no longer run and twice" in out and "double" not in out, out
