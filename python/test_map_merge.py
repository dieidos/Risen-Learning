"""A git merge of two saved Maps: both sides are joined, and what each changed in its own way is said.

Run: `pytest test_map_merge.py`. Real git, in throwaway folders; nothing reaches a network.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json

import pytest

from risen_learning import Board
from risen_learning.__main__ import main
from test_refusals import a_run, contents, one, twice, two, two_functions_saved_then_one_run


def git_in(folder):
    import subprocess

    def git(*args):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "core.autocrlf=false", *args],
                              cwd=folder, capture_output=True, text=True)
    git("init", "-q", "-b", "main")
    return git


def two_branches(root, git):
    for branch, fn in (("mine", one), ("theirs", two)):
        git("checkout", "-q", "-b", branch, "main")
        a_run(root, fn)
        assert main(["map", str(root), "--save"]) == 0
        git("add", "-A"), git("commit", "-qm", branch)
    assert "CONFLICT" in git("merge", "mine").stdout


def ideas_of(folder):
    return json.loads((folder / "map.json").read_text(encoding="utf-8"))["ideas"]


def test_a_git_merge_of_two_saved_maps_keeps_both(tmp_path, capsys):
    """Two people on two branches each saved the Map: `map --save` joins the two sides git kept, counting once what both
    started from."""
    folder, git, messages = tmp_path / ".risen-learning", git_in(tmp_path), []
    a_run(tmp_path, twice)
    assert main(["map", str(tmp_path), "--save"]) == 0
    start = ideas_of(folder)
    git("add", "-A"), git("commit", "-qm", "start")
    two_branches(tmp_path, git)
    assert main(["map", "simulate", str(tmp_path)], say=messages.append) == 3 and "joins both sides" in messages[-1]
    capsys.readouterr()
    assert main(["map", str(tmp_path), "--save"]) == 0
    assert "Joined both sides" in capsys.readouterr().out
    assert len(ideas_of(folder)) == 3 and ideas_of(folder).items() >= start.items()
    a_run(tmp_path, twice, one, two)
    assert main(["map", "simulate", str(tmp_path)]) == 0, "nothing is new: both sides are there"
    git("add", ".risen-learning")
    assert git("commit", "-qm", "merged").returncode == 0


GIVES = {"start": 4, "mine": 8, "theirs": 12}


def price(x):
    return GIVES["now"]


def price_run(root, gives, *more):
    GIVES["now"] = gives
    a_run(root, price, *more)


@pytest.mark.parametrize("last", ["mine", "theirs"])
@pytest.mark.parametrize("how", ["merge", "rebase"])
@pytest.mark.parametrize("changed, apart, kept", [
    (("mine", "theirs"), 1, "start"), (("mine",), 0, "mine"), (("theirs",), 0, "theirs")])
def test_results_the_two_branches_changed_apart_are_said_and_never_chosen(tmp_path, capsys, changed, apart, kept, how, last):
    """The same function and input: 4 at the start, 8 on one branch, 12 on the other. Whatever run is kept here."""
    folder, git, seen = tmp_path / ".risen-learning", git_in(tmp_path), {}

    def result():
        point = Board("t", root=tmp_path)._ledger.idea(f"{price.__module__}.{price.__qualname__}")
        return next(out for idea, _, out in json.loads((folder / "map.json").read_text(encoding="utf-8"))["results"] if idea == point)

    price_run(tmp_path, GIVES["start"])
    assert main(["map", str(tmp_path), "--save"]) == 0
    seen["start"] = result()
    git("add", "-A"), git("commit", "-qm", "start")
    for branch, more in (("mine", one), ("theirs", two)):
        git("checkout", "-q", "-b", branch, "main")
        price_run(tmp_path, GIVES[branch if branch in changed else "start"], more)
        assert main(["map", str(tmp_path), "--save"]) in (0, 1)
        seen[branch] = result() if branch in changed else None
        git("add", "-A"), git("commit", "-qm", branch)
    price_run(tmp_path, GIVES[last])  # the run kept here was made on one side: it decides nothing
    assert "CONFLICT" in git(how, "mine").stdout
    capsys.readouterr()
    assert main(["map", str(tmp_path), "--save"]) == apart
    said = capsys.readouterr().out
    assert ("Both sides changed 1 result" in said) == bool(apart) and "Joined both sides" in said
    assert result() == seen[kept] and len(ideas_of(folder)) == 3
    price_run(tmp_path, GIVES["mine"])
    assert main(["map", "simulate", str(tmp_path)]) == (0 if kept == "mine" else 1), "the merged code's result is compared"


def test_a_merge_needs_neither_a_manifest_nor_a_last_run(tmp_path):
    folder, git = tmp_path / ".risen-learning", git_in(tmp_path)
    a_run(tmp_path, twice)
    assert main(["map", str(tmp_path), "--save"]) == 0
    git("add", "-A"), git("commit", "-qm", "start")
    two_branches(tmp_path, git)
    for name in ("last-run.json", "outbox.json", "trials.json", "verdicts.json", "findings.json"):
        (folder / name).unlink(missing_ok=True)
    assert main(["map", str(tmp_path), "--save"]) == 0 and len(ideas_of(folder)) == 3


def test_a_git_merge_of_two_maps_started_apart_keeps_one_side_then_the_tests_add_the_other(tmp_path, capsys):
    folder, git, messages = tmp_path / ".risen-learning", git_in(tmp_path), []
    git("commit", "-qm", "start", "--allow-empty")
    two_branches(tmp_path, git)
    assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3 and "Merge two Maps" in messages[-1]
    assert git("checkout", "--ours", "--", ".risen-learning/").returncode == 0
    a_run(tmp_path, one, two)
    assert main(["map", str(tmp_path), "--save"]) == 0 and len(ideas_of(folder)) == 2
    git("add", ".risen-learning")
    assert git("commit", "-qm", "merged").returncode == 0


def test_a_marked_map_git_does_not_hold_in_conflict_is_still_refused(tmp_path):
    folder, messages = two_functions_saved_then_one_run(tmp_path), []
    text = (folder / "map.json").read_text(encoding="utf-8")
    (folder / "map.json").write_text(f"<<<<<<< a\n{text}\n=======\n{text}\n>>>>>>> b\n", encoding="utf-8")
    before = contents(folder)
    assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3
    assert "not a Map" in messages[-1] and before == contents(folder)
