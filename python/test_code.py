""" in Python: the Map reads the code, its altitude, and its past.

Run: `python test_code.py` or `pytest`. The index is written by hand, as a SCIP indexer writes it.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import subprocess
import sys
import time

import pytest

from dev_steps import shop  # the code's index, written by hand: shared with the Hello Worlds
from risen_learning.ideas import Board, use_idea

def natures(board):
    return [c.nature for c in board._choices()]


def test_what_nothing_reaches(tmp_path):
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board, board.trial("two lines"):
        total([1, 2])
    dead = [str(c) for c in board._choices() if c.nature == "never_reached"]
    assert len(dead) == 1 and "reaches old " in dead[0], "a chain opens one Choice, at its head, named on this screen"
    assert "Nothing reaches: old, older" in str(board._draw(level="function"))
    assert "Nothing reaches" not in str(board._draw())
    written = board._save_map()
    assert "old" not in (written / "map.json").read_text(encoding="utf-8"), "no name in the files"
    assert natures(board) == [], "committed: silence"


def test_an_index_that_is_missing_or_old_is_said(tmp_path):
    module = shop(tmp_path)
    late = time.time() + 60
    os.utime(tmp_path / "shop.py", (late, late))
    with Board("shop-team", root=tmp_path) as board:
        use_idea(module.total)([1])
    assert "older than the code" in str(board._draw())
    assert "never_reached" not in natures(board), "an old index says nothing"
    (tmp_path / "index.scip").unlink()
    assert "no index.scip" in str(Board("shop-team", root=tmp_path)._draw())


def test_an_index_with_its_digests_is_judged_by_what_the_files_hold(tmp_path):
    """ (F.2): an index committed with its digests holds after a clone, whatever the files' dates."""
    from risen_learning import code as _code

    module = shop(tmp_path)
    sums = _code.write_sum(tmp_path).read_text(encoding="utf-8").splitlines()
    assert sums[0].endswith("  shop.py") and sums[1] == f"{_code.SEEN}  app.py", "app.py: seen, not read by the index"
    late = time.time() + 60
    os.utime(tmp_path / "shop.py", (late, late))  # a clone dates the files as it likes
    with Board("shop-team", root=tmp_path) as board:
        use_idea(module.total)([1])
    assert "older than the code" not in str(board._draw()), "same content: the index holds"
    written = (tmp_path / "shop.py").read_bytes()
    lf = written.replace(b"\r\n", b"\n")
    for clone in (lf, lf.replace(b"\n", b"\r\n")):  # a clone writes LF or CRLF, as its system likes
        (tmp_path / "shop.py").write_bytes(clone)
        assert "older than the code" not in str(Board("shop-team", root=tmp_path)._draw()), "line endings: same code"
    (tmp_path / "shop.py").write_bytes(written)
    with open(tmp_path / "shop.py", "a", encoding="utf-8") as f:
        f.write("\n# changed\n")
    assert "older than the code" in str(Board("shop-team", root=tmp_path)._draw()), "changed content: write it again"


def test_a_file_come_since_or_gone_makes_the_index_old(tmp_path):
    """Verification of (F2): beside its digests, a module an agent adds, or a file the index read that is gone,
    makes the index old: never left out of the Map, never a silo of a function that is no more."""
    from risen_learning import code as _code

    shop(tmp_path)
    _code.write_sum(tmp_path)
    held = lambda: isinstance(_code.source(tmp_path, [tmp_path]), tuple)
    assert held(), "as written: the index holds"
    for kept in ("node_modules", ".venv", "build"):  # tools, environments, builds: never code come since
        (tmp_path / kept).mkdir()
        (tmp_path / kept / "x.py").write_text("x = 1\n", encoding="utf-8")
    (tmp_path / "notes.txt").write_text("not code\n", encoding="utf-8")
    assert held(), "neither a tool's folder nor another language"
    (tmp_path / "legacy.py").write_text("def migrate():\n    return 1\n", encoding="utf-8")
    assert "older than the code" in _code.source(tmp_path, [tmp_path]), "a module come since: write it again"
    (tmp_path / "legacy.py").unlink()
    assert held()
    shop_py = (tmp_path / "shop.py").read_bytes()
    (tmp_path / "shop.py").unlink()
    assert "older than the code" in _code.source(tmp_path, [tmp_path]), "a file the index read, gone: write it again"
    (tmp_path / "shop.py").write_bytes(shop_py)
    assert held()


def test_a_flow_the_code_leads_to(tmp_path):
    module = shop(tmp_path)
    total, add = use_idea(module.total), use_idea(module.add)
    with Board("shop-team", root=tmp_path, observe=False, who="alice") as board:
        total([1, 2])  # its own `add` carries no probe: nobody sees it called
        add([1])
    assert "not observed: total → add" in str(board._draw())
    around = board._draw(focus=add, level="module")
    assert around.choices and all(board.idea(add.key) in c.subject for c in around.choices)
    with pytest.raises(ValueError):
        board._draw(level="line")


def test_a_renamed_idea_keeps_its_history(tmp_path):
    with Board("shop-team", root=tmp_path, revision="r1") as first, first.trial("two lines"):
        use_idea(shop(tmp_path).total)([1, 2])
    first._save_map()
    with Board("shop-team", root=tmp_path, revision="r2") as second, second.trial("two lines"):
        use_idea(shop(tmp_path, "sum_up").sum_up)([1, 2])
    assert natures(second) == ["renamed"]
    assert "seems to be sum_up now" in str(second._choices()[0])
    second._save_map()
    assert natures(second) == []


def test_the_past_is_read_back_and_nothing_runs(tmp_path):
    def git(*args):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                        "-c", f"core.hooksPath={tmp_path / 'none'}", *args], cwd=tmp_path, check=True, capture_output=True)
    total = use_idea(shop(tmp_path).total)
    with Board("shop-team", root=tmp_path) as board:
        total([1, 2])
    board._save_map()
    git("init", "-q")
    git("add", "-A")
    git("commit", "-q", "-m", "r1")
    with board:
        total([3])
    board._save_map()
    before = len(board.passages())
    past = board._draw(at="HEAD")
    assert past.facts["ideas"] == {board.idea(total.key): 1} and len(board.passages()) == before
    assert "as committed at HEAD" in str(past)
    with pytest.raises(LookupError):
        board._draw(at="v9")


def test_who_triggered_it(tmp_path):
    total = use_idea(shop(tmp_path).total)
    users = iter(["c7", None])
    for board in (Board("t", root=tmp_path, who="alice"), Board("t", root=tmp_path, who="alice", by="agent"),
                  Board("t", root=tmp_path, who=lambda: next(users))):
        with board:
            total([1])
        yielded = board.passages()[0]
        assert (yielded["who"], yielded["by"]) in {("alice", "developer"), ("alice", "agent"), ("c7", "user")}
    with board:
        total([1])
    assert "who" not in board.passages()[1], "a call no end user is behind"


def test_several_repositories(tmp_path):
    for name in ("shop", "billing"):
        (tmp_path / name).mkdir()
        shop(tmp_path / name)
    board = Board("t", root=tmp_path, code=[tmp_path / "shop", tmp_path / "billing"])
    assert len(board._draw().facts["code"]["repositories"]) == 2
    assert natures(board) == ["never_reached", "never_reached"], "one in each repository"



def test_an_index_that_is_not_one_is_said(tmp_path):
    (tmp_path / "index.scip").write_bytes(b"\xff\xff")
    board = Board("t", root=tmp_path)
    assert "index.scip is refused (INDEX_MALFORMED)" in str(board._draw())
    board._save_map()
    with pytest.raises(LookupError):
        board._draw(at="--output=x")


if __name__ == "__main__":
    sys.exit(pytest.main([__file__, "-q"]))


def test_doors_named_from_the_code(tmp_path):
    """The Hello World's Map: the doors the team names, read from the code alone; nothing runs."""
    shop(tmp_path)
    (tmp_path / ".risen-learning").mkdir()
    (tmp_path / ".risen-learning" / "doors").write_text(
        "# where we read the shop\nshop.py:main\nshop.py:add  # the sum\nshop.py:gone\n", encoding="utf-8")
    drawn = str(Board("shop-team", root=tmp_path)._draw())
    assert "Doors, from the code: add, main" in drawn
    assert "Modules, from the code: main ⊃ total" in drawn, "what a door reaches, until another door"
    assert "Flows the code leads to, not observed: main → add" in drawn
    assert "Doors the code does not know: shop.py:gone" in drawn
    assert "not observed here" not in drawn, "nothing ran: nothing to observe"


def test_the_map_command(tmp_path):
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")  # before the index: an index older is written again
    shop(tmp_path)
    (tmp_path / ".risen-learning").mkdir()
    (tmp_path / ".risen-learning" / "doors").write_text("shop.py:main\nshop.py:add\n", encoding="utf-8")
    env = {**os.environ, "PYTHONUTF8": "1", "PYTHONPATH": os.path.dirname(os.path.abspath(__file__))}
    out = subprocess.run([sys.executable, "-m", "risen_learning", "map", str(tmp_path)], capture_output=True, text=True,
                         env=env, encoding="utf-8")
    assert out.returncode in (0, 1, 2), out.stderr
    assert out.stdout.startswith(f"Project {tmp_path.name}") and f"Map of {tmp_path.name}" in out.stdout
    assert "main → add" in out.stdout and "Simulation:" in out.stdout
    assert not (tmp_path / ".risen-learning" / "map.json").exists(), "the command writes no Map"


def test_a_doors_file_from_a_clone_is_read_as_untrusted(tmp_path):
    """A doors file comes with the repository: no hidden character printed back, bounded in lines and bytes."""
    from risen_learning import code
    shop(tmp_path)
    rl = tmp_path / ".risen-learning"
    rl.mkdir()
    long = "x" * (code.DOOR_CHARS + 1)
    many = "".join(f"shop.py:f{i}\n" for i in range(code.DOORS_MAX + 10))
    (rl / "doors").write_text(f"shop.py:main\nshop.py:g\u202eone\nshop.py:\x1b[31mred\n{long}\n{many}", encoding="utf-8")
    drawn = str(Board("shop-team", root=tmp_path)._draw())
    assert "\u202e" not in drawn and "\x1b" not in drawn and long not in drawn
    assert f"shop.py:f{code.DOORS_MAX - 2}" in drawn and f"shop.py:f{code.DOORS_MAX - 1}" not in drawn
    (rl / "doors").write_text("shop.py:main\n" + "#" * code.DOORS_BYTES, encoding="utf-8")
    assert "Doors, from the code" not in str(Board("shop-team", root=tmp_path)._draw()), "too large: not read"


def test_the_doors_of_a_text_are_the_same_in_the_three_languages():
    """The same text gives the same doors in Python, TypeScript and Rust (`test/code.ts`, `src/code.rs`)."""
    from risen_learning import code
    wide = "\U0001d465" * code.DOOR_CHARS
    text = f"a:b\r\nc:d x\ne:f؜\ng:h⁠\nk:l\rm:n\n  i:j \t# note\n{wide}\n{wide}x\n"
    assert code.door_lines(text) == ["a:b", "i:j", wide]


DOORS_MAIN = "shop.py:main" + chr(10)


def test_a_code_not_read_is_never_nothing_new(tmp_path, capsys, monkeypatch):
    """The CI's question: an old index must never read « nothing holds »; `map simulate` says 3 then, 2 on a Choice."""
    from risen_learning import project
    from risen_learning.__main__ import main
    tried = []
    monkeypatch.setattr(project, "index", lambda root, lang, say: tried.append(root) or False)  # no indexer here
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    shop(tmp_path)
    (tmp_path / ".risen-learning").mkdir()
    (tmp_path / ".risen-learning" / "doors").write_text(DOORS_MAIN, encoding="utf-8")
    assert main(["map", str(tmp_path), "--save"]) in (0, 2), "a silo not proven closes nothing; the Map is saved"
    assert (tmp_path / ".risen-learning" / "map.json").is_file()
    assert main(["map", "simulate", str(tmp_path)]) == 0, "everything holds: 0"
    (tmp_path / ".risen-learning" / "doors").write_text(DOORS_MAIN + "shop.py:add" + chr(10), encoding="utf-8")
    assert main(["map", "simulate", str(tmp_path)]) == 2, "a door named by the agent is a Choice, for a person"
    out = capsys.readouterr().out
    assert "door named: add is a door since the committed Map" in out and "Choices that wait: 1" in out
    assert not tried, "a read index is not written again"
    late = time.time() + 60
    os.utime(tmp_path / "shop.py", (late, late))
    assert main(["map", "simulate", str(tmp_path)]) == 3, "an old index: written again first, and here it cannot be"
    out = capsys.readouterr().out
    assert tried and "Simulation: not given" in out and "everything holds" not in out
    assert main(["map", str(tmp_path), "--save"]) == 3, "never a Map saved without its code"


def test_a_function_without_a_file_is_never_in_the_code():
    """`<frozen ntpath>` (os.path, called while a probe runs) has no file: never a function of the repository."""
    from risen_learning.ideas import _observer
    code = next(c for c in compile("def f():\n    pass\n", "<frozen ntpath>", "exec").co_consts if hasattr(c, "co_name"))
    assert _observer._key(code, [os.path.join(os.getcwd(), "")]) is None


def test_a_salt_from_a_clone_is_read_as_untrusted(tmp_path):
    """The salt comes with the repository: bounded, never through a linked folder (a junction on Windows), owner-only
    on Unix when made."""
    from risen_learning.team_board import SALT_BYTES
    big = tmp_path / "big" / ".risen-learning"
    big.mkdir(parents=True)
    (big / "salt").write_text("ab" * SALT_BYTES, encoding="utf-8")
    with pytest.raises(OSError, match="at most"):
        Board("t", root=big.parent)
    fresh = tmp_path / "fresh"
    fresh.mkdir()
    Board("t", root=fresh)
    if os.name == "posix":
        assert (fresh / ".risen-learning" / "salt").stat().st_mode & 0o777 == 0o600
    away, repo = tmp_path / "away", tmp_path / "repo"
    away.mkdir()
    repo.mkdir()
    (away / "salt").write_text("00" * 32 + "\n", encoding="utf-8")
    try:
        (repo / ".risen-learning").symlink_to(away, target_is_directory=True)
    except OSError:
        if os.name != "nt":
            raise
        import _winapi  # a junction: no right needed, and not a link to `is_symlink`
        _winapi.CreateJunction(str(away), str(repo / ".risen-learning"))
    with pytest.raises(OSError, match="a link"):
        Board("t", root=repo)


def test_a_doors_file_that_is_a_link_is_not_read(tmp_path):
    shop(tmp_path)
    (tmp_path / ".risen-learning").mkdir()
    secret = tmp_path / "elsewhere.txt"
    secret.write_text("shop.py:main\nTOKEN=not-for-the-screen\n", encoding="utf-8")
    try:
        (tmp_path / ".risen-learning" / "doors").symlink_to(secret)
    except OSError:
        pytest.skip("this system does not let a test make a link")
    drawn = str(Board("shop-team", root=tmp_path)._draw())
    assert "TOKEN" not in drawn and "Doors, from the code" not in drawn


def test_a_doors_folder_that_leads_outside_is_not_read(tmp_path):
    """`.risen-learning` itself a link, or a junction on Windows: its doors are outside the repository, not read."""
    from risen_learning import code
    away, repo = tmp_path / "away", tmp_path / "repo"
    away.mkdir()
    repo.mkdir()
    (away / "doors").write_text("shop.py:main\n", encoding="utf-8")
    try:
        (repo / ".risen-learning").symlink_to(away, target_is_directory=True)
    except OSError:
        if os.name != "nt":
            raise
        import _winapi
        _winapi.CreateJunction(str(away), str(repo / ".risen-learning"))
    named = []
    ledger = type("Ledger", (), {"door": lambda self, door: named.append(door) or True})()
    assert code.doors(ledger, repo / ".risen-learning") == [] and named == []
    assert code.doors(ledger, away) == [] and named == ["shop.py:main"], "the same file, in its own folder, is read"
