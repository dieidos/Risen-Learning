"""Hello, developer world: the eight words, floor by floor, on a minimal file — the base of the two cases.

    python hello_dev_world.py        (or: pytest hello_dev_world.py)

    floor 3   use_idea, use_choice, use_map          a first file; send = use_choice(send), closed by default
    floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
    floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
    floor +   the team: send stays closed to a new caller, and a decision waits; the committed graph

The two cases play the same steps on real code: `hello_dev_shop.py` (one path moves money) and
`hello_dev_accounts.py` (one path deletes accounts). Each step they share is written once, here.
Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
silo's proof crosses https://ai.dieidos.io to the engine, in numbers only.
Under the tests alone, `stand_in_run.py` plays it against the stand-ins of `common_base.py`, with no network. The
code's index is written by hand, as a SCIP indexer writes it (`dev_steps.shop`).
"""

from . import dev_steps as base  # the scene: no stand-in, no secure store
from . import door_steps  # the real door; the stand-in's under the tests alone (`stand_in_run.py`)
import sys
import tempfile
from pathlib import Path

from .dev_steps import block, end, first_run, fresh_repo, heard, lines_of, load, refuses, shop, shows
from risen_learning import Board, Held, use_choice, use_idea, use_map
from risen_learning.project import run as risen_learning_map

FIRST_FILE = '''
from risen_learning import use_idea, use_choice, use_map

map = use_map()

@use_idea
def price(qty, unit):
    return qty * unit

def send(amount):
    return f"sent {amount}"

send = use_choice(send)        # a function under approval: closed until a person says yes

print(price(2, 3))
try:
    send(6)
except Exception as e:
    print(type(e).__name__)
print(map)
print(map.simulate())
print(map.anticipate(without=price))
'''

NOTES = '''
def store():
    return [("ada", "a"), ("bob", "b")]

def mine(user):                   # the access check: one reads one's own notes
    return [r for r in store() if r[0] == user]

def read(user):
    return ";".join(text for _, text in mine(user))
'''
SHORTCUT = NOTES.replace("in mine(user)", "in store()")  # the agent's shortcut: read goes to the store itself

SENDING = '''
def send(amount):                 # the sensitive path: your agents call it as a tool
    return f"sent {amount}"
'''


def price(qty, unit):
    return qty * unit


def times(qty, unit):             # what an agent writes when it does not know price() exists
    return unit * qty


# the steps the two cases share: each prints the same lines, whatever the case —

def wrapped(said: str, first: list, seen: tuple, fn, args: tuple, answer) -> None:
    """use_idea: the first file printed `first`; the wrapped `fn` answers `args` as `fn` itself, raises the same."""
    @base.step("use_idea: a wrapped function behaves the same — same return, same exception")
    def _():
        assert said.splitlines()[:len(first)] == first
        shows(*seen)
        probed = use_idea(fn)
        assert probed(*args) == fn(*args) == answer
        refuses(lambda: probed(None), TypeError)


def closed(said: str, line: int, title: str, seen: str) -> None:
    """use_choice(fn): with no approval service and no caller declared, the call is Held."""
    @base.step(title)
    def _():
        assert said.splitlines()[line] == "Held"
        shows(seen)


def kept(repo: Path, folder: str, values: tuple, searched: str) -> None:
    """use_map(): the graph is kept at the git root; none of `values` is written in it."""
    @base.step("use_map(): the call graph, kept at the git root — never a value, never a string of your code")
    def _():
        held = repo / ".risen-learning"
        assert (held / "salt").is_file() and not (repo / "src" / folder / ".risen-learning").exists()
        written = "".join(p.read_text(encoding="utf-8", errors="replace") for p in held.iterdir() if p.is_file())
        assert not any(v in written for v in values)
        shows(f".risen-learning/: {', '.join(sorted(p.name for p in held.iterdir()))}",
              f"searched in them: {searched} — none found")


def simulated(said: str) -> None:
    base.floor("floor 5 — map.simulate and map.anticipate")
    base.code("""
print(map.simulate())
""")

    @base.step("map.simulate(): the three rules in order, then the new calls; exit code 0 to 3")
    def _():
        assert "duplicate: none" in said and "contradiction: none" in said and "silo: not checked" in said
        shows(*block(said, "Simulation of", "Anticipated"))


def anticipated(said: str, name: str, until: str | None = None, also=None) -> None:
    """map.anticipate(without=`name`): the run replayed without it; `also`, if given, runs inside the step."""
    base.code(f"""
print(map.anticipate(without={name}))
""")

    @base.step("map.anticipate(without=…): the run replayed without one function; nothing is written")
    def _():
        assert f"Anticipated before an agent acts, without {name} (nothing is written)" in said
        shows(*block(said, "Anticipated", until))
        if also:
            also()


def unwritten(original, copy, args: tuple, trial: str) -> None:
    """map.anticipate writes nothing: `.risen-learning/` is the same before and after."""
    root = fresh_repo()
    a, b = use_idea(original), use_idea(copy)
    with Board("team", root=root) as board, board.trial(trial):
        map = use_map()
        a(*args), b(*args)
        before = sorted(p.name for p in (root / ".risen-learning").iterdir())
        assert f"without {copy.__name__}" in str(map.anticipate(without=b))
        assert sorted(p.name for p in (root / ".risen-learning").iterdir()) == before


def duplicates(snippet: str, original, copy, args: tuple, trial: str) -> None:
    """An agent's copy of `original`: code 1; the agent keeps `original` alone: code 0."""
    base.floor("floor 8 — the three rules, each broken once by an agent")
    base.scene()
    heard("“My agent redoes what exists.”")
    base.code(snippet)

    @base.step("Duplicates are caught.  (code 1: the agent keeps one, alone; then code 0)")
    def _():
        root = fresh_repo()
        a, b = use_idea(original), use_idea(copy)
        with Board("team", root=root) as board, board.trial(trial):
            a(*args), b(*args)
            replayed = use_map().simulate()
            assert [c.nature for c in replayed.duplicate] == ["duplicate"] and replayed.code == 1
        with Board("team", root=root) as board, board.trial(trial):
            a(*args)
            again = use_map().simulate()
            assert again.code == 0 and len(again.corrected) == 1
        shows(f"an agent adds {copy.__name__}(), which answers like {original.__name__}():",
              *block(str(replayed), "  duplicate:", "  contradiction:"),
              f"  code {replayed.code}",
              f"the agent keeps {original.__name__}() alone; map.simulate():",
              *[f"  {line}" for line in lines_of(again, "duplicate:", "Corrected")],
              f"  code {again.code}")


def contradiction(snippet: str, run, sources: tuple, prefix: str, reaches: str, called: str, values: tuple,
                  told: str, restore=None) -> None:
    """An agent goes round the access check: what `run` gave before and after, and code 1.
    `run(root, source)` plays one revision and returns (what the call gave, the simulation)."""
    base.scene()
    heard("“Tests pass, the code drifts.”")
    base.code(snippet)

    @base.step("Contradictions are flagged.  (an agent skipped the access check: code 1)")
    def _():
        root = Path(tempfile.mkdtemp(prefix=prefix))
        before, _ = run(root, sources[0])
        risen_learning_map(str(root), save=True, say=lambda line: None)  # `risen-learning map --save`
        reference = (root / ".risen-learning/map.json").read_bytes() if restore else None
        after, replayed = run(root, sources[1])
        assert "bypassed_door" in [c.nature for c in replayed.contradiction] and replayed.code == 1, str(replayed)
        assert reaches in str(replayed)
        assert (before, after) == values
        shows(f"an agent rewrites {reaches.split()[0]}() to read the store itself; nothing fails:",
              f"  {called} was {before!r}, is now {after!r} — {told}",
              *block(str(replayed), "  contradiction:", "  silo:"),
              f"  code {replayed.code}")
        if restore:
            shows(restore(root, reference))


def engine_door():
    """The engine's door for the silo proof, on your own space (`Client.login(context="personal")`); the stand-in's,
    under the tests."""
    if door_steps.STAND_IN:
        import common_base

        return common_base.SiloEngine()
    return door_steps.sign_in("hello-dev", context="personal")


def asked(door) -> list:
    """What crossed to the engine: as the stand-in read it, or as this run recorded it on the real door."""
    return door.asked if door_steps.STAND_IN else door_steps.ASKED


def silo(snippet: str, entry, args: tuple, team: str, trial: str, unsaid: str, first: tuple = ()) -> None:
    """What nothing reaches: « to look at » (code 0) until the engine proves it (code 1); only numbers cross.
    `entry(root)` writes and indexes the code under `root` and gives the function the tests call."""
    heard("“Code that nothing calls anymore.”")
    base.code(snippet)

    @base.step("Silos are flagged.  (« to look at » until the engine proves it; proven, the agent takes it out)")
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-silo-"))
        engine = engine_door()
        probed = use_idea(entry(root))
        with Board(team, root=root) as board, board.trial(trial):
            probed(*args)
            current = use_map()
            replayed = current.simulate()
            current.anticipate(only=trial)
            assert [c.nature for c in replayed.silo + replayed.proven] == ["never_reached"] and replayed.code == 0, str(replayed)
            seen = block(str(replayed), "  silo:", "  ")[:2]
            replayed.prove(engine)
            assert replayed.silo == [] and len(replayed.proven) == 1 and replayed.code == 1, str(replayed)
            assert unsaid not in repr(asked(engine)), "only numbers cross"
            shows(*first, *[line.strip() for line in seen], "  code 0: automatic advice does not block the merge",
                  "the engine proves it (only numbers cross):",
                  *[f"  {line}" for line in lines_of(replayed, "silo:", "Proven", "proven")],
                  f"  code {replayed.code}")


def committed(fn, args: tuple, trial: str) -> None:
    """Once `risen-learning map --save` is committed, use_choice() says only what is new: a caller never seen."""
    base.code("""
$ risen-learning map --save      # then commit .risen-learning/
use_choice()                     # from now on, only what is new
""")

    @base.step("the committed graph: once saved, only new callers are reported")
    def _():
        root = fresh_repo()
        a = use_idea(fn)
        with Board("team", root=root, who="dev-1", revision="r1") as board, board.trial(trial):
            a(*args)
        board._save_map()
        with Board("team", root=root, who="dev-1", revision="r2") as board, board.trial(trial):
            a(*args)
            assert use_choice() == []
        with Board("team", root=root, who="agent-a", revision="r2") as board, board.trial(trial):
            a(*args)
            new = use_choice()
            assert [c.nature for c in new] == ["first_caller"]
        shows("dev-1 again: nothing to decide", f"agent-a, a caller never seen: {new[0]}")


# the minimal file —

def notes_run(root: Path, source: str):
    """One revision of the notes: the access check under probe, read called once; what it gave, and the simulation."""
    module = load(root, "notes", source)
    module.mine = use_idea(module.mine)  # the access check, under probe
    read = use_idea(module.read)
    with Board("notes-team", root=root):
        map = use_map()
        return read("ada"), map.simulate()


def send_run(root: Path, door, who: str):
    """send held, called once by `who`: its answer, and the Choices still waiting."""
    module = load(root, "sending", SENDING)
    held = use_choice(module.send)
    with Board("send-team", root=root, who=who, door=door) as board:
        try:
            said = f"{who}: send(6) → {held(6)}"
        except Held as why:
            said = f"{who}: send(6) → Held: {str(why).split(': ', 2)[-1]}"
        return said, use_choice()


def journey() -> int:
    base.choose_floors(sys.argv[1:])
    print("Hello, developer world — the eight words on a minimal file")
    door_steps.tell("numbered call graphs, trial result shapes and verdicts with a saved sign-in. "
                    "No values, names or code. Each simulation sends at most one graph and one set of trials. "
                    "Anticipation sends at most one set of trials. One explicit graph proof.", 64)
    repo, said = first_run(FIRST_FILE, "minimal")

    base.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph")
    base.code("""
@use_idea
def price(qty, unit): ...
price(2, 3)                      # 6, as before
""")
    wrapped(said, ["6"], ("price(2, 3) → 6",), price, (4, 5), 20)
    base.code("""
send = use_choice(send)
send(6)                          # Held: nobody approved a caller yet
""")
    closed(said, 1, "send = use_choice(send): closed by default — no approval service, no caller declared: Held",
           "send(6) → Held")
    base.code("""
map = use_map()                  # kept in .risen-learning/, at the git root
""")
    kept(repo, "minimal", ("sent 6", "qty * unit"), "« sent 6 », « qty * unit »")

    simulated(said)
    anticipated(said, "price", also=lambda: unwritten(price, times, (2, 3), "an order"))

    duplicates("""
times = use_idea(times)          # an agent's copy of price()
map.simulate().code              # 1; once the agent keeps price() alone, 0
""", price, times, (2, 3), "an order")
    contradiction("""
mine = use_idea(mine)            # the access check
# the agent's change: read() goes to store() itself, not mine(user)
map.simulate().contradiction     # bypassed check, code 1
""", notes_run, (NOTES, SHORTCUT), "hello-dev-notes-", "read reaches store without passing through mine",
                  "read('ada')", ("a", "a;b"), "bob's note, read by ada")
    silo("""
replayed = map.simulate()        # silo: to look at, code 0
replayed.prove(client)           # proven by the engine: code 1
""", lambda root: shop(root).total, ([1, 2],), "shop-team", "two lines", "old")

    base.floor("floor + — the team")
    base.scene()
    heard('send = use_choice(send), called by who="agent-a" — declared by the code, not an identity')
    base.code("""
with Board("send-team", root=".", who="agent-a"):
    send(6)                      # Held: a decision waits
""")

    @base.step("A sensitive function stays closed to a new caller: Held, and a decision waits.")
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-send-"))
        said, waiting = send_run(root, None, "agent-a")
        assert "Held" in said
        caller = next(c for c in waiting if c.nature == "first_caller")
        shows(said, f"  a decision waits — {caller}")

    committed(price, (2, 3), "an order")

    return end("The eight words on a minimal file; the two cases play them on a shop and on an account service.")


def test_the_journey_holds_end_to_end():
    base.holds_end_to_end(__file__)


if __name__ == "__main__":
    sys.exit(journey())
