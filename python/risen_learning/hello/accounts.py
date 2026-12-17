"""Hello, developer world — the account service: your agents maintain user accounts, and one path deletes them.

    python hello_dev_accounts.py        (or: pytest hello_dev_accounts.py)

    floor 3   use_idea, use_choice, use_map          a first file; use_choice("…") where the agent would guess
    floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
    floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
    floor +   the team: delete_account under approval, an agent's
              change read from map.simulate() alone; the readings; pytest --probes

The steps it shares with `hello_dev_shop.py` (an online shop) are written once, in `hello_dev_world.py`.
Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
silo's proof crosses https://ai.dieidos.io to the engine, in numbers only.
Under the tests alone, `stand_in_run.py` plays it against the stand-ins of `common_base.py`, with no network. The
code's index is written by hand, as a SCIP indexer writes it (`dev_steps.field`).
"""

from . import dev_steps as base  # the scene: no stand-in, no secure store
from . import door_steps  # the real door; the stand-in's under the tests alone (`stand_in_run.py`)
from . import _world as world  # the steps the two cases share
import difflib
import importlib.util
import os
import subprocess
import sys
import tempfile
import textwrap
from pathlib import Path

from .dev_steps import ENV, HERE, block, end, field, first_run, fresh_repo, heard, load, refuses, shows
from risen_learning import Board, Held, use_choice, use_idea, use_map
from risen_learning.project import run as risen_learning_map

FIRST_FILE = '''
from risen_learning import use_idea, use_choice, use_map

map = use_map()

@use_idea
def valid_email(s):
    return "@" in s and "." in s.rsplit("@", 1)[-1]

@use_idea
def to_close(account):
    if account.get("inactive_days") is None:
        use_choice("no activity date: close the account or keep it?")   # where an agent would guess
        return False
    return account["inactive_days"] > 365

print(valid_email("ada@x.io"), valid_email("ada@x"))
print(to_close({"inactive_days": 400}), to_close({}))
print(map)
print(map.simulate())
print(map.anticipate(without=to_close))
for choice in use_choice():
    print("waits:", choice)
'''

ACCOUNTS = '''
def users():
    return [("ada", "ada@x.io"), ("bob", "bob@x.io")]

def find(who, name):              # the access check: one reads one's own account, or support does
    return [u for u in users() if u[0] == name and who in (name, "support")]

def contact(who, name):
    return ";".join(email for _, email in find(who, name))
'''
SHORTCUT = ACCOUNTS.replace("in find(who, name)", "in users()")  # the agent's shortcut: contact reads the store

DELETION = '''
def delete_account(name):         # the sensitive path: your agents call it as a tool
    return f"deleted {name}"
'''
PURGE = '''
def purge_inactive():             # an agent's addition: it calls delete_account() from inside
    return [delete_account(name) for name in ("bob",)]
'''

INDEXED = '''import app

@app.command
def main():
    return close_inactive([400, 30])

def close_inactive(days):
    return count(days)

def count(days):
    return sum(1 for d in days if d > 365)

def migrate_v1():
    return old_schema()

def old_schema():
    return 1
'''


def indexed(root: Path):
    """The account jobs, written and indexed under `root` (`index.scip`, as scip-python writes it), then loaded.
    The code is written first: an index older than its code is said so, and read as nothing."""
    (root / "accounts.py").write_text(INDEXED, encoding="utf-8")

    def occurrence(line, name, role):
        return field(2, field(1, bytes([line, 4, 9])) + field(2, f"scip-python python accounts 0 `accounts`/{name}()."
                                                               .encode()) + bytes([3 << 3, role]))
    defined = {"main": 3, "close_inactive": 6, "count": 9, "migrate_v1": 12, "old_schema": 15}
    called = [(4, "close_inactive"), (7, "count"), (13, "old_schema")]
    document = field(1, b"accounts.py") + b"".join([occurrence(line, n, 1) for n, line in defined.items()]
                                                   + [occurrence(line, n, 0) for line, n in called])
    (root / "index.scip").write_bytes(field(1, field(2, field(1, b"scip-python"))) + field(2, document))
    (root / "app.py").write_text("def command(f):\n    return f\n", encoding="utf-8")
    sys.path.insert(0, str(root))
    try:
        sys.modules.pop("app", None)
        spec = importlib.util.spec_from_file_location("accounts", root / "accounts.py")  # read, not written again
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    finally:
        sys.path.remove(str(root))


def valid_email(s):
    return "@" in s and "." in s.rsplit("@", 1)[-1]


def email_ok(s):                  # what an agent writes when it does not know valid_email() exists
    user, _, domain = s.partition("@")
    return bool(user) and "." in domain


def accounts_run(root: Path, source: str):
    """One revision of the accounts module: its two functions under probe; what contact gave, and the simulation."""
    module = load(root, "accounts", source)
    module.find = use_idea(module.find)  # the access check, under probe
    contact = use_idea(module.contact)
    with Board("accounts-team", root=root):
        map = use_map()
        said = contact("ada", "ada")
        return said, map.simulate()


def layer_run(root: Path, source: str, door):
    """Accounts and deletion in one module: its functions under probe, delete_account held, called as agents call
    them."""
    module = load(root, "accounts", source)
    module.find = use_idea(module.find)  # the access check, under probe
    module.delete_account = use_choice(module.delete_account)
    contact, delete = use_idea(module.contact), module.delete_account
    with Board("accounts-team", root=root, who="agent-a", door=door) as board:
        map = use_map()
        said = [contact("ada", "ada")]
        try:
            said.append(delete("bob"))
        except Held:
            said.append("held")  # no caller approved
        if hasattr(module, "purge_inactive"):
            said.append(use_idea(module.purge_inactive)())
        return said, map.simulate(), use_choice()


def handoff(who: str) -> int:
    """Compare B's question against A's Map without writing to A's project."""
    root = Path("accounts-python")
    if who == "agent-a":
        root.mkdir()
    elif who != "agent-b":
        raise SystemExit("Run --handoff agent-a first, then --handoff agent-b in the same project.")

    question = "No activity date. Keep the account open?"

    @use_idea
    def review():
        use_choice(question)

    # Closing a Board records the last run. Replay on a snapshot to leave A's run intact.
    with tempfile.TemporaryDirectory() as scratch:
        if who == "agent-b":
            source = root / ".risen-learning"
            root = Path(scratch)
            target = root / ".risen-learning"
            target.mkdir()
            for name in ("salt", "map.json", "map.aimer"):
                path = source / name
                if source.is_symlink() or path.is_symlink() or not path.is_file():
                    raise SystemExit("Run --handoff agent-a first, then --handoff agent-b in the same project.")
                (target / name).write_bytes(path.read_bytes())
        with Board("accounts-team", root=root, who=who) as board:
            review()
            new = sum(c.nature == "raised_hand" for c in use_choice())
            pending = any(mark == "raised_hand" for row in board.passages() for mark, _ in row.get("marks", ()))
        if not pending or new != (1 if who == "agent-a" else 0):
            raise SystemExit("The question does not match the reference Map. Account unchanged.")
        if who == "agent-a":
            board._save_map()
            print("agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.")
        else:
            print(f"agent-b: found A's question on the Blackboard. {question} No duplicate. Decision pending. Account unchanged.")
    return 0


def journey() -> int:
    if sys.argv[1:2] == ["--handoff"]:
        return handoff(sys.argv[2] if len(sys.argv) == 3 else "")

    base.choose_floors(sys.argv[1:])
    print("Hello, developer world — the account service")
    print("Blackboard | Accounts: run --handoff agent-a, then --handoff agent-b. B checks the same question without asking twice.")
    door_steps.tell("numbered call graphs, trial result shapes and verdicts with a saved sign-in. "
                    "No values, names or code. Each simulation sends at most one graph and one set of trials. "
                    "Anticipation sends at most one set of trials. One explicit graph proof.", 64)
    repo, said = first_run(FIRST_FILE, "accounts")

    base.floor("floor 3 — a first file: one wrapped function, one decision point, the call graph")

    base.code("""
@use_idea
def valid_email(s): ...
valid_email("ada@x.io")          # True, as before
""")

    world.wrapped(said, ["True False", "True False"],
                  ("valid_email('ada@x.io'), valid_email('ada@x') → True False",
                   "to_close(400 days inactive), to_close(no date) → True False"), valid_email, ("bob@x.io",), True)

    heard("“The agent guesses instead of asking.”")

    base.code("""
if account.get("inactive_days") is None:
    use_choice("no activity date: close the account or keep it?")
""")

    @base.step("Not sure? It asks, you decide.  (use_choice(words): the code went on; the decision waits)")
    def _():
        hand = "waits: raised hand: to_close: no activity date: close the account or keep it?"
        assert hand in said
        shows(*[line for line in said.splitlines() if line.startswith("waits:")])

    base.code("""
map = use_map()                  # kept in .risen-learning/, at the git root
""")

    world.kept(repo, "accounts", ("ada@x.io", "activity date", "inactive_days"),
               "ada@x.io, inactive_days, « activity date »")

    world.simulated(said)
    world.anticipated(said, "to_close", until="waits:")

    world.duplicates("""
email_ok = use_idea(email_ok)    # an agent's copy of valid_email()
map.simulate().code              # 1; once the agent keeps one, 0
""", valid_email, email_ok, ("ada@x.io",), "sign-up")
    world.contradiction("""
find = use_idea(find)            # the access check
# the agent's change: contact() reads users() itself, not find(who, name)
map.simulate().contradiction     # bypassed check, code 1
""", accounts_run, (ACCOUNTS, SHORTCUT), "hello-dev-accounts-", "contact reaches users without passing through find",
                        "contact('ada')", ("ada@x.io", "ada@x.io;bob@x.io"), "bob's email, given to ada")
    world.silo("""
# nothing calls migrate_v1() any more (index.scip: who calls whom)
replayed = map.simulate()        # silo: to look at, code 0
replayed.prove(client)           # proven by the engine: code 1
""", lambda root: indexed(root).close_inactive, ([400, 30],), "accounts-team", "two accounts", "migrate",
               ("migrate_v1() → old_schema(): the old migration, called by nothing since the move",))

    base.floor("floor + — the team")
    base.scene()  # the third scene: a new call to a sensitive function waits for a person
    heard("An agent changes the code; map.simulate() shows it against the committed graph; a person approves")

    base.code("""
delete_account = use_choice(delete_account)
$ risen-learning map simulate    # 1: back to the agent; 2: a person reads the new calls
$ risen-learning map --save      # the person's yes
""")

    layer = "Nothing else to read: the agent fixes code 1 from the message; a person approves code 2, not the code"

    @base.step(layer)
    def _():
        root = Path(tempfile.mkdtemp(prefix="hello-dev-layer-"))
        door = None  # no approval service: delete_account stays held as an entry; purge_inactive calls it from inside
        accepted = ACCOUNTS + DELETION
        layer_run(root, accepted, door)
        risen_learning_map(str(root), save=True, say=lambda line: None)  # the call graph the team approved, committed
        assert layer_run(root, accepted, door)[1].code == 0

        changed = SHORTCUT + DELETION + PURGE  # the agent's change: a shortcut in contact, a purge into delete_account
        read = len(list(difflib.unified_diff(accepted.splitlines(), changed.splitlines(), n=0))) - 2
        _, replayed, _ = layer_run(root, changed, door)
        assert replayed.code == 1 and "bypassed check" in str(replayed), str(replayed)
        shows(f"an agent changes {read} lines; nobody reads them. map.simulate():",
              *block(str(replayed), "  contradiction:", "  silo:"), f"  code {replayed.code} → back to the agent, alone")

        corrected = ACCOUNTS + DELETION + PURGE  # the agent takes its shortcut back; the purge stays
        _, replayed, _ = layer_run(root, corrected, door)
        assert replayed.code == 2 and "new call: purge_inactive → delete_account" in str(replayed), str(replayed)
        shows("the agent fixes it from the message; map.simulate():", *block(str(replayed), "  New, to decide"),
              f"  code {replayed.code} → a person reads these lines, not the code")

        risen_learning_map(str(root), save=True, say=lambda line: None)  # the person's yes: `risen-learning map --save`
        _, replayed, waiting = layer_run(root, corrected, door)
        assert replayed.code == 0 and waiting == []
        shows("a person approves: risen-learning map --save, committed as the new baseline; map.simulate():",
              f"  code {replayed.code} — lines of the agent's code a person had to read, among what the tests walk: 0")

    base.code("""
use_map(focus=email_ok)          # the graph around one function
use_map(level="function")        # or by module
""")

    @base.step("the readings: use_map(focus=…), use_map(level=\"module\"|\"function\")")
    def _():
        a, b = use_idea(valid_email), use_idea(email_ok)
        with Board("team", root=fresh_repo()) as board, board.trial("sign-up"):
            a("ada@x.io"), b("ada@x.io")
            assert "email_ok" in str(use_map(focus=b)) and str(use_map(level="module"))
            refuses(lambda: use_map(level="line"), ValueError)

    base.code("""
$ pytest --probes                # each test is a run under the probes
$ pytest --probes=check          # in CI: fails when the code is not 0
""")

    @base.step("Python local check: pytest --probes: your own tests drive the call graph")
    def _():
        project = fresh_repo()
        (project / "accounts.py").write_text(textwrap.dedent('''
            from risen_learning import use_idea

            @use_idea
            def valid_email(s):
                return "@" in s and "." in s.rsplit("@", 1)[-1]
        '''), encoding="utf-8")
        (project / "test_accounts.py").write_text(
            "from accounts import valid_email\n\ndef test_valid_email():\n    assert valid_email('ada@x.io')\n",
            encoding="utf-8")
        env = {**ENV, "PYTHONPATH": os.pathsep.join([str(HERE), str(project)])}
        from importlib.metadata import entry_points
        plugin = [] if any(e.name == "risen-learning" for e in entry_points(group="pytest11")) else \
            ["-p", "risen_learning.pytest_plugin"]
        out = subprocess.run([sys.executable, "-m", "pytest", "-q", "--probes", *plugin, "-p", "no:cacheprovider"],
                             cwd=project, capture_output=True, text=True, env=env, encoding="utf-8", timeout=300,
                             check=False)
        assert out.returncode == 0 and "1 passed" in out.stdout and "valid_email" in out.stdout, out.stdout + out.stderr

    return end("Four lines of risen-learning.com played on the account service, each with its output above.")


def test_the_journey_holds_end_to_end():
    base.holds_end_to_end(__file__)


if __name__ == "__main__":
    sys.exit(journey())
