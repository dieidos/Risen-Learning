"""`pytest --probes` (decided): each test is a trial, the Map after the summary; idle without the option.

Run: `python test_pytest_plugin.py` or `pytest`. Each run below is a pytest of its own, in a subprocess, as a user's.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import sys
from importlib.metadata import entry_points

import pytest

pytest_plugins = ["pytester"]

# the plugin, unless pip registered it already: an installed (or editable) risen-learning loads it by its entry
# point, and naming it again with -p registers it twice
PLUGIN = [] if any(e.name == "risen-learning" for e in entry_points(group="pytest11")) else ["-p", "risen_learning.pytest_plugin"]


@pytest.fixture(autouse=True)
def these_sources(monkeypatch):
    """Each pytest of its own loads risen_learning from these sources, never a copy installed elsewhere."""
    here = os.path.dirname(os.path.abspath(__file__))
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join(filter(None, [here, os.environ.get("PYTHONPATH")])))

SHOP = '''
from risen_learning.ideas import use_idea

@use_idea
def price(lines):
    return round(sum(q * p for q, p in lines), 2)

@use_idea
def to_csv(lines):
    return f"total;{price(lines)}"
'''

TESTS = '''
from shop import to_csv

def test_two_lines():
    assert to_csv([(3, 1.5), (1, 4.0)]) == "total;8.5"
'''


def run(pytester, *args):
    return pytester.runpytest_subprocess(*PLUGIN, "-p", "no:cacheprovider", *args)


def shop(pytester):
    pytester.makepyfile(shop=SHOP, test_shop=TESTS)
    pytester.makeini("[pytest]\nrisen_learning_team = shop-team\npythonpath = .\n")


def test_without_the_option_nothing_changes(pytester):
    shop(pytester)
    result = run(pytester)
    result.assert_outcomes(passed=1)
    # pytest's header names every installed plugin; past it, the plugin says nothing
    assert not [x for x in result.outlines if "risen-learning" in x and not x.startswith("plugins:")]
    assert not (pytester.path / ".risen-learning").exists()


def test_each_test_is_a_trial_and_the_map_follows_the_summary(pytester):
    shop(pytester)
    result = run(pytester, "--probes")
    result.assert_outcomes(passed=1)
    said = result.stdout.str()
    assert "Map of shop-team" in said and "Simulation of shop-team" in said and "new call: to_csv" in said
    assert result.ret == 0 and (pytester.path / ".risen-learning" / "last-run.json").is_file()
    assert (pytester.path / ".risen-learning" / ".gitignore").read_text(encoding="utf-8").split() == ["last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"]


def test_check_fails_a_green_run_only_when_the_replay_does_not_hold(pytester):
    from risen_learning import project

    shop(pytester)
    pytester.path.joinpath("pyproject.toml").write_text("", encoding="utf-8")
    assert run(pytester, "--probes=check").ret == 1  # nothing committed yet: the first flow is new (code 2)
    assert "--probes=save" not in run(pytester, "--help").stdout.str()  # map --save is the one way
    said = []
    code = project.run(str(pytester.path), do_index=False, save=True, say=said.append)  # the code is not indexed here
    assert code == 2 and (pytester.path / ".risen-learning" / "map.json").is_file(), said  # the trials are saved
    assert any(l.startswith("Saved. ") and "in your AI tool: exit 2." in l for l in said), said  # gêne 10: said after the save
    again = run(pytester, "--probes=check")
    assert again.ret == 0 and "Nothing new to decide" in again.stdout.str()


def test_the_map_is_kept_at_the_git_root_and_said_when_pytest_s_root_differs(pytester):
    import subprocess

    subprocess.run(["git", "init", "-q", str(pytester.path)], check=True)  # a scratch repository, in pytest's tmp
    sub = pytester.path / "service"
    sub.mkdir()
    sub.joinpath("shop.py").write_text(SHOP, encoding="utf-8")
    sub.joinpath("test_shop.py").write_text(TESTS, encoding="utf-8")
    sub.joinpath("pytest.ini").write_text("[pytest]\npythonpath = .\n", encoding="utf-8")
    result = run(pytester, "--probes", "--rootdir", str(sub), str(sub))
    result.assert_outcomes(passed=1)
    assert (pytester.path / ".risen-learning" / "last-run.json").is_file()  # gêne 3: the git root, as use_map()
    assert not (sub / ".risen-learning").exists()
    assert "The Map is kept at the git root" in result.stdout.str() and "not in pytest's root" in result.stdout.str()

def test_a_failing_test_keeps_its_own_exit(pytester):
    shop(pytester)
    pytester.makepyfile(test_more="def test_red():\n    assert False\n")
    assert run(pytester, "--probes=check").ret == 1


def test_a_saved_map_that_lost_a_file_stops_the_run_in_one_line(pytester):
    shop(pytester)
    folder = pytester.mkdir(".risen-learning")
    (folder / "map.aimer").write_bytes(b"a saved Map")
    result = run(pytester, "--probes")
    assert result.ret == 3 and "INTERNALERROR" not in result.stdout.str() + result.stderr.str()
    assert "Restore from git" in result.stderr.str() and [p.name for p in folder.iterdir()] == ["map.aimer"]


if __name__ == "__main__":
    import pytest

    sys.exit(pytest.main([__file__, "-q"]))
