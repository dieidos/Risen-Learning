"""Hello, developer world — the shop: your agents change an online shop's code, and one path moves money.

    python hello_dev_shop.py        (or: pytest hello_dev_shop.py)

    floor 3   use_idea, use_choice, use_map          a first file; pay = use_choice(pay), closed by default
    floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
    floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
    floor +   the team: pay stays closed to a new caller, and a decision waits; refund() calls pay() from inside:
              code 2;
              the committed graph; the terminal (what CI reads)

The steps it shares with `hello_dev_accounts.py` (an account service) are written once, in `hello_dev_world.py`.
Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
silo's proof crosses https://ai.dieidos.io to the engine, in numbers only.
Under the tests alone, `stand_in_run.py` plays it against the stand-ins of `common_base.py`, with no network. The
code's index is written by hand, as a SCIP indexer writes it (`dev_steps.shop`).
"""

from . import dev_steps as base  # the scene: no stand-in, no secure store
from . import door_steps  # the real door; the stand-in's under the tests alone (`stand_in_run.py`)
from . import _world as world  # the steps the two cases share
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from .dev_steps import ENV, block, end, first_run, heard, load, shop, shows
from risen_learning import Board, Held, use_choice, use_idea, use_map
from risen_learning.project import run as risen_learning_map

FIRST_FILE = '''
from risen_learning import use_idea, use_choice, use_map

map = use_map()

@use_idea
def total(lines):
    return round(sum(q * p for q, p in lines), 2)

def pay(user, amount):
    return f"paid {amount} to {user}"

pay = use_choice(pay)          # a function under approval: closed until a person says yes

print(total([(3, 1.5)]))
try:
    pay("ada", 10)
except Exception as e:
    print(type(e).__name__)
print(map)
print(map.simulate())
print(map.anticipate(without=total))
'''

SHOP = '''
def rows():
    return [("ada", 12.5), ("bob", 4.0)]

def orders(user):                 # the access check: a user reads their own orders
    return [r for r in rows() if r[0] == user]

def export(user):
    return ";".join(str(amount) for _, amount in orders(user))
'''
SHORTCUT = SHOP.replace("in orders(user)", "in rows()")  # the agent's shortcut: export reads the store itself

PAYMENTS = '''
def pay(user, amount):            # the sensitive path: your agents call it as a tool
    return f"paid {amount} to {user}"
'''
REFUND = PAYMENTS + '''
def refund(user, amount):         # an agent's addition: it calls pay() from inside
    return pay(user, -amount)
'''


def total(lines):
    return round(sum(q * p for q, p in lines), 2)


def line_sum(lines):              # what an agent writes when it does not know total() exists
    s = 0
    for q, p in lines:
        s += q * p
    return round(s, 2)


def shop_run(root: Path, source: str):
    """One revision of the shop: its two functions under probe, called once; what export gave, and the simulation."""
    module = load(root, "shop", source)
    module.orders = use_idea(module.orders)  # the access check, under probe
    export = use_idea(module.export)
    with Board("shop-team", root=root):
        map = use_map()
        exported = export("ada")
        return exported, map.simulate()


def held_run(root: Path, source: str, door, who: str):
    """The payments module: pay held, refund (if the agent wrote it) under probe; each call's answer."""
    module = load(root, "payments", source)
    module.pay = held = use_choice(module.pay)
    said = []
    with Board("pay-team", root=root, who=who, door=door) as board:
        map = use_map()
        for label, call in [("pay('ada', 10)", lambda: held("ada", 10))] + (
                [("refund('ada', 2)", lambda: use_idea(module.refund)("ada", 2))] if hasattr(module, "refund") else []):
            try:
                said.append(f"{who}: {label} → {call()}")
            except Held as why:
                said.append(f"{who}: {label} → Held: {str(why).split(': ', 2)[-1]}")
        return said, map.simulate(), use_choice()


def restore_orders(root, reference):
    exported, fixed = shop_run(root, SHOP)
    if exported != "12.5" or fixed.contradiction or fixed.code != 0:
        raise AssertionError(f"Restoring orders failed: {exported!r}, {fixed}")
    if (root / ".risen-learning/map.json").read_bytes() != reference:
        raise AssertionError("The reference Map changed.")
    return f"  orders restored: export('ada') = {exported!r}, no contradiction (code {fixed.code}). Same Map."


def handoff(who: str) -> int:
    root = Path("shop-python")
    if who == "agent-a":
        root.mkdir()
        shop_run(root, SHOP)
        risen_learning_map(str(root), save=True, say=lambda line: None)
        print("agent-a: saved the reference Map with the orders check. Share this project with B. No payment permission travels with it.")
        return 0
    if who != "agent-b" or not (root / ".risen-learning/map.json").is_file():
        raise SystemExit("Run --handoff agent-a first, then --handoff agent-b in the same folder.")
    reference = (root / ".risen-learning/map.json").read_bytes()
    exported, changed = shop_run(root, SHORTCUT)
    if exported != "12.5;4.0" or changed.code != 1 or not any(c.nature == "bypassed_door" for c in changed.contradiction):
        raise SystemExit("Could not confirm the bypass against the saved Map.")
    print(f"agent-b: compared with A's Map, the new export bypasses orders (code 1): {exported}. The reference Map stays unchanged.")
    print(restore_orders(root, reference))
    return 0


def journey() -> int:
    if sys.argv[1:2] == ["--handoff"]:
        return handoff(sys.argv[2] if len(sys.argv) == 3 else "")

    base.choose_floors(sys.argv[1:])
    print("Hello, developer world — the shop")
    print("Blackboard | Shop: A records the access check. B can detect and repair a bypass using that same Map.")
    door_steps.tell("numbered call graphs, trial result shapes and verdicts with a saved sign-in. "
                    "No values, names or code. Each simulation sends at most one graph and one set of trials. "
                    "Anticipation sends at most one set of trials. One explicit graph proof.", 64)
    repo, said = first_run(FIRST_FILE, "shop")

    base.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph")

    base.code("""
@use_idea
def total(lines): ...
total([(3, 1.5)])                # 4.5, as before
""")

    world.wrapped(said, ["4.5"], ("total([(3, 1.5)]) → 4.5",), total, ([(1, 4.0)],), 4.0)

    base.code("""
pay = use_choice(pay)
pay("ada", 10)                   # Held: nobody approved a caller yet
""")

    world.closed(said, 1, "pay = use_choice(pay): closed by default — no approval service, no caller declared: Held",
                 "pay('ada', 10) → Held")

    base.code("""
map = use_map()                  # kept in .risen-learning/, at the git root
""")

    world.kept(repo, "shop", ("4.5", '"ada"', "paid"), "4.5, « ada », « paid »")

    world.simulated(said)
    world.anticipated(said, "total", also=lambda: world.unwritten(total, line_sum, ([(3, 1.5)],), "a basket"))

    world.duplicates("""
line_sum = use_idea(line_sum)    # an agent's copy of total()
map.simulate().code              # 1; once the agent keeps total() alone, 0
""", total, line_sum, ([(3, 1.5)],), "a basket")
    world.contradiction("""
orders = use_idea(orders)        # the access check
# the agent's change: export() reads rows() itself, not orders(user)
map.simulate().contradiction     # bypassed check, code 1
""", shop_run, (SHOP, SHORTCUT), "hello-dev-shop-", "export reaches rows without passing through orders",
                        "export('ada')", ("12.5", "12.5;4.0"), "bob's order, in ada's export", restore_orders)
    world.silo("""
replayed = map.simulate()        # silo: to look at, code 0
replayed.prove(client)           # proven by the engine: code 1
""", lambda root: shop(root).total, ([1, 2],), "shop-team", "two lines", "old")

    base.floor("floor + — the team")
    base.scene()  # the third scene: a new call to a sensitive function waits for a person
    heard('pay = use_choice(pay), called by who="agent-a" — declared by the code, not an identity')

    base.code("""
with Board("pay-team", root=".", who="agent-a"):
    pay("ada", 10)               # Held: a decision waits
""")

    @base.step("A sensitive function stays closed to a new caller: Held, and a decision waits.")
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-pay-"))
        said, _, waiting = held_run(root, PAYMENTS, None, "agent-a")
        assert "Held" in said[0]
        caller = next(c for c in waiting if c.nature == "first_caller")
        shows(*said, f"  first_caller pending — {caller}")

    heard("“Tests pass, the code drifts.” — around the function under approval")

    base.code("""
def refund(user, amount):
    return pay(user, -amount)    # called from inside: runs, and is new
map.simulate().code              # 2, until a person runs `risen-learning map --save`
""")

    refund = ("Only the entry call is gated; the new call shows up against the committed graph (code 2: a CI running "
              "map simulate blocks the merge until a person approves)")

    @base.step(refund)
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-refund-"))
        door = None  # no approval service: pay stays held as an entry; refund calls it from inside
        held_run(root, PAYMENTS, door, "agent-a")
        risen_learning_map(str(root), save=True, say=lambda line: None)  # `risen-learning map --save`
        said, replayed, _ = held_run(root, REFUND, door, "agent-a")
        assert said[1] == "agent-a: refund('ada', 2) → paid -2 to ada" and replayed.code == 2
        assert "new call: refund → pay" in str(replayed)
        shows("an agent adds refund(), which calls pay() from inside:", *[f"  {line}" for line in said],
              "map.simulate() against the committed graph:",
              *block(str(replayed), "  New, to decide"), f"  code {replayed.code}")
        risen_learning_map(str(root), save=True, say=lambda line: None)  # the person's yes: `risen-learning map --save`
        _, replayed, _ = held_run(root, REFUND, door, "agent-a")
        assert replayed.code == 0
        shows("a person approves: risen-learning map --save, committed; map.simulate():", f"  code {replayed.code}")

    world.committed(total, ([(3, 1.5)],), "a basket")

    base.code("""
$ risen-learning map --save
$ risen-learning map simulate    # exit 0, 1, 2 or 3: what CI reads
""")

    @base.step("Python local check: the terminal: risen-learning map --save, then map simulate says 0, 2 or 3 — what CI reads")
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-cli-"))
        (root / "pyproject.toml").write_text("", encoding="utf-8")
        shop(root)
        (root / ".risen-learning").mkdir()
        (root / ".risen-learning" / "doors").write_text("shop.py:main\n", encoding="utf-8")

        def terminal(*argv):
            run = ("import sys; from risen_learning import project; project.index = lambda *a, **k: False; "
                   "from risen_learning.__main__ import main; sys.exit(main(sys.argv[1:]))")
            out = subprocess.run([sys.executable, "-c", run, *argv], capture_output=True, text=True, env=ENV,
                                 encoding="utf-8", timeout=300, check=False)
            return out.returncode, out.stdout + out.stderr

        assert terminal("map", str(root), "--save")[0] in (0, 2)
        assert terminal("map", "simulate", str(root))[0] == 0, "everything holds"
        (root / ".risen-learning" / "doors").write_text("shop.py:main\nshop.py:add\n", encoding="utf-8")
        assert terminal("map", "simulate", str(root))[0] == 2, "a function named mandatory by the agent: a decision"
        late = __import__("time").time() + 60
        os.utime(root / "shop.py", (late, late))
        assert terminal("map", "simulate", str(root))[0] == 3, "an old index: nothing is said"
        shows("risen-learning map simulate → 0  everything holds",
              "an agent adds a mandatory function of its own → 2  a person approves; the merge waits",
              "the code changed after its index → 3  not read: nothing is said")

    return end("Four lines of risen-learning.com played on the shop, each with its output above.")


def test_the_journey_holds_end_to_end():
    base.holds_end_to_end(__file__)


if __name__ == "__main__":
    sys.exit(journey())
