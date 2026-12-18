"""What the SDK says when it refuses: an unreadable Map, a merge that forgot one file, a held call, no service.

Run: `pytest test_refusals.py`. No indexer runs and nothing reaches a network.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import sys
import threading
import time

import pytest

from risen_learning import Board, Held, use_choice, use_idea
from risen_learning.__main__ import main


def twice(x):
    return x * 2


def double(x):
    return x + x


@pytest.mark.parametrize("save", [False, True])
@pytest.mark.parametrize("filename, why", [("salt", "SALT_MALFORMED"), ("map.json", "MAP_MALFORMED"),
                                           ("map.aimer", "FILE_REFUSED"), ("last-run.json", "CONTEXT_MALFORMED")])
def test_unreadable_reference_returns_three(tmp_path, capsys, filename, why, save):
    a = use_idea(twice)
    with Board("t", root=tmp_path) as board, board.trial("single"):
        a(4)
        board._save_map()
    folder = tmp_path / ".risen-learning"
    bad = folder / filename
    bad.write_bytes(b"<<<<bad")
    before = {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}
    messages = []
    command = ["map", str(tmp_path), "--save"] if save else ["map", "simulate", str(tmp_path)]
    assert main(command, say=messages.append) == 3
    assert len(messages) == 1 and "Map unavailable" in messages[0] and "<<<<bad" not in messages[0]
    assert filename in messages[0] and why in messages[0], "the file, and why"
    assert before == {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}


MAP_FILES = ("salt", "map.json", "map.aimer")


def two_functions_saved_then_one_run(folder):
    """A Map of `twice` and `double`, committed; then a run of `double` alone, as a colleague's machine keeps it."""
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=folder) as board, board.trial("both"):
        a(4), b(5)
        board._save_map()
    with Board("t", root=folder) as board, board.trial("one"):
        b(5)
    return folder / ".risen-learning"


def saved(folder):
    return [(folder / name).read_bytes() for name in ("map.json", "map.aimer", "salt")]


def contents(folder):
    return {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file() and p.name != "save.lock"}


@pytest.mark.parametrize("command", [["map"], ["map", "--save"], ["map", "simulate"],
                                     ["map", "anticipate", "--only", "one"]])
@pytest.mark.parametrize("missing, code", [
    (["map.json"], "MAP_MALFORMED"), (["salt"], "SALT_MALFORMED"), (["salt", "map.json"], "SALT_MALFORMED"),
    (["salt", "map.aimer"], "SALT_MALFORMED")])
def test_a_saved_map_that_lost_a_file_is_refused_and_left_as_it_is(tmp_path, command, missing, code):
    """0.1.1 wrote a smaller Map over the saved one, or drew another salt, and said « Saved », code 0."""
    folder = two_functions_saved_then_one_run(tmp_path)
    for name in missing:
        (folder / name).unlink()
    before, messages = contents(folder), []
    assert main([*command[:2], str(tmp_path), *command[2:]], say=messages.append) == 3
    assert before == contents(folder), "nothing written, no salt drawn"
    assert len(messages) == 1 and code in messages[0] and "from git" in messages[0] and "unexpected" not in messages[0]
    assert all(name in messages[0] for name in missing if name != "map.aimer"), "the files to restore first"
    with pytest.raises(ValueError, match=f"{code}$"):
        Board("t", root=tmp_path)
    assert before == contents(folder)


@pytest.mark.parametrize("missing", ["map.json", "salt"])
def test_lines_kept_under_another_name_still_say_a_map_was_saved(tmp_path, missing):
    """Lines an earlier version wrote, or a merge tool set aside: `map.json` gone, what is left is no new project."""
    folder = two_functions_saved_then_one_run(tmp_path)
    (folder / "map.aimer").rename(folder / "map.older")
    (folder / missing).unlink()
    before, messages = contents(folder), []
    assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3
    assert before == contents(folder) and missing in messages[0] and "from git" in messages[0]


def saved_functions(folder):
    return len(json.loads((folder / "map.json").read_text(encoding="utf-8"))["ideas"])


def test_two_agents_never_save_over_each_other(tmp_path):
    """Two Boards open on the same Map, and each adds a function. 0.1.1 kept the last one alone, and said « Saved »."""
    def one(x):
        return x + 1

    def two(x):
        return x + 2

    with Board("t", root=tmp_path) as board, board.trial("first"):
        use_idea(twice)(4)
        board._save_map()
    folder = tmp_path / ".risen-learning"
    a, b = Board("t", root=tmp_path), Board("t", root=tmp_path)
    with a, a.trial("a"):
        use_idea(one)(3)
    a._save_map()
    a._save_map()  # its own save is what it knows: again is fine
    with b, b.trial("b"):
        use_idea(two)(3)
    before = contents(folder)
    with pytest.raises(ValueError, match="nothing was saved.*ACTS_MOVED$"):
        b._save_map()
    assert before == contents(folder) and saved_functions(folder) == 2
    again = Board("t", root=tmp_path)  # what the refusal says to do: the tests again, then the save
    with again, again.trial("b"):
        use_idea(two)(3)
    again._keep_run()
    assert main(["map", str(tmp_path), "--save"]) in (0, 1, 2)
    assert saved_functions(folder) == 3, "both agents' functions"


def test_a_map_first_saved_by_another_agent_meanwhile_is_kept(tmp_path):
    a, b = Board("t", root=tmp_path), Board("t", root=tmp_path)
    for board, fn in ((a, twice), (b, double)):
        with board, board.trial("one"):
            use_idea(fn)(3)
    a._save_map()
    with pytest.raises(ValueError, match="ACTS_MOVED$"):
        b._save_map()


def test_the_command_says_when_another_agent_saved_meanwhile(tmp_path, monkeypatch, capsys):
    from risen_learning import project

    folder, messages, report, other = two_functions_saved_then_one_run(tmp_path), [], project.report, {}

    def slow(*a):  # the Map is read and shown, not saved yet: another agent saves now
        known = json.loads((folder / "map.json").read_text(encoding="utf-8"))
        (folder / "map.json").write_text(json.dumps({**known, "other": 1}), encoding="utf-8")
        other["map"] = (folder / "map.json").read_bytes()
        return report(*a)

    monkeypatch.setattr(project, "report", slow)
    assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3
    assert (folder / "map.json").read_bytes() == other["map"] and "Saved" not in capsys.readouterr().out
    assert len(messages) == 1 and "another agent" in messages[0] and "ACTS_MOVED" in messages[0]


def test_a_save_in_progress_is_waited_for_then_refused_whatever_its_age(tmp_path, monkeypatch, capsys):
    """Another process holds the lock and never lets go, as one the system suspended; then it dies."""
    import os
    import subprocess
    import sys

    from risen_learning import map_files

    monkeypatch.setattr(map_files, "WAIT", 200)
    folder, messages = two_functions_saved_then_one_run(tmp_path), []
    hold = "import sys, time; from risen_learning import _core; held = _core.take_lock(sys.argv[1], 0); print('held', flush=True); time.sleep(600)"
    other = subprocess.Popen([sys.executable, "-c", hold, str(folder / "save.lock")], stdout=subprocess.PIPE, text=True)
    try:
        assert other.stdout.readline() == "held\n"
        os.utime(folder / "save.lock", (1, 1))
        before = saved(folder)
        assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3
        assert before == saved(folder) and "another save is in progress" in messages[-1] and "changed" not in messages[-1]
    finally:
        other.kill()
        other.wait()
    assert main(["map", str(tmp_path), "--save"]) == 0, "the system released the lock with the process"
    capsys.readouterr()


def test_a_salt_replaced_before_the_save_stops_it(tmp_path):
    folder = two_functions_saved_then_one_run(tmp_path)
    board = Board("t", root=tmp_path)
    with board, board.trial("one"):
        use_idea(twice)(5)
    (folder / "salt").write_text("ab" * 32, encoding="utf-8")
    before = contents(folder)
    with pytest.raises(ValueError, match="salt changed.*ACTS_MOVED$"):
        board._save_map()
    assert before == contents(folder)


def test_a_map_and_the_salt_of_another_one_are_refused_at_the_opening(tmp_path):
    folder, messages = two_functions_saved_then_one_run(tmp_path), []
    (folder / "salt").write_text("ab" * 32, encoding="utf-8")
    before = contents(folder)
    with pytest.raises(ValueError, match="not the one map.json was saved with.*SALT_MALFORMED$"):
        Board("t", root=tmp_path)
    for action in ([], ["simulate"]):
        assert main(["map", *action, str(tmp_path), *([] if action else ["--save"])], say=messages.append) == 3
        assert "same commit" in messages[-1]
    assert before == contents(folder)


def test_a_map_saved_before_0_1_2_says_no_salt_and_still_opens(tmp_path):
    folder = two_functions_saved_then_one_run(tmp_path)
    saved = json.loads((folder / "map.json").read_text(encoding="utf-8"))
    assert len(saved.pop("salt_mark")) == 16
    (folder / "map.json").write_text(json.dumps(saved), encoding="utf-8")
    assert main(["map", str(tmp_path), "--save"]) == 0
    assert json.loads((folder / "map.json").read_text(encoding="utf-8")).get("salt_mark"), "said from the next save on"


def one(x):
    return x + 1


def two(x):
    return x + 2


def a_run(root, *fns):
    board = Board("t", root=root)
    with board, board.trial("run"):
        for fn in fns:
            use_idea(fn)(3)
    board._keep_run()


def test_a_map_opened_between_the_two_files_of_a_save_is_waited_for(tmp_path, monkeypatch):
    import subprocess
    import sys

    from risen_learning import map_files, probe

    folder = two_functions_saved_then_one_run(tmp_path)
    before = (folder / "map.aimer").read_bytes()
    a_run(tmp_path, one)
    assert main(["map", str(tmp_path), "--save"]) == 0
    after = (folder / "map.aimer").read_bytes()
    (tmp_path / "after").write_bytes(after)
    assert before != after
    (folder / "map.aimer").write_bytes(before)  # map.json is written, map.aimer not yet
    with monkeypatch.context() as patient:  # a save slower than the wait: said as it is, not as a Map that changed
        patient.setattr(map_files, "WAIT", 100)
        slow = probe._core().take_lock(folder / "save.lock", 0)
        with pytest.raises(ValueError, match="another save is in progress.*ACTS_MOVED"):
            Board("t", root=tmp_path)
        slow.release()
    with pytest.raises(ValueError, match="MAP_LINES_EDITED"):
        Board("t", root=tmp_path)  # a save that stopped there is refused, as before
    ends = ("import sys, time, shutil; from risen_learning import _core; held = _core.take_lock(sys.argv[1] + '/save.lock', 0); "
            "print('held', flush=True); time.sleep(1); shutil.copyfile(sys.argv[2], sys.argv[1] + '/map.aimer'); held.release()")
    other = subprocess.Popen([sys.executable, "-c", ends, str(folder), str(tmp_path / "after")], stdout=subprocess.PIPE, text=True)
    assert other.stdout.readline().strip() == "held"
    Board("t", root=tmp_path)
    assert other.wait(30) == 0


@pytest.mark.skipif(sys.platform != "win32", reason="only Windows refuses to replace an open file")
@pytest.mark.parametrize("name", ["last-run.json", "trials.json", "outbox.json", "verdicts.json"])
def test_a_local_file_another_program_reads_for_a_while_does_not_stop_a_run(tmp_path, name):
    a_run(tmp_path, one)
    reader = open(tmp_path / ".risen-learning" / name, "rb")  # noqa: SIM115 — closed by the timer
    timer = threading.Timer(0.8, reader.close)
    timer.start()
    a_run(tmp_path, two)
    timer.join()
    assert reader.closed


def test_the_local_files_are_written_one_agent_at_a_time(tmp_path):
    """While another agent writes them, a file can look absent: waited for, never read as empty then written over."""
    from risen_learning import map_files, probe

    def asks(x):
        use_choice("Refund twice?")
        return x
    a_run(tmp_path, asks)
    main(["map", str(tmp_path), "--save"])
    outbox = tmp_path / ".risen-learning" / "outbox.json"
    assert b"raised_hand" in outbox.read_bytes()
    absent = threading.Event()

    def another_agent():
        held = probe._core().take_lock(outbox.with_name("save.lock"), 0)
        outbox.rename(outbox.with_name("aside"))
        absent.set()
        time.sleep(0.5)
        outbox.with_name("aside").rename(outbox)
        held.release()
    other = threading.Thread(target=another_agent)
    other.start()
    assert absent.wait(5)
    a_run(tmp_path, two)
    other.join()
    assert "raised_hand" in outbox.read_text(encoding="utf-8"), "the question that waits is still there"
    assert map_files.local(outbox) and map_files.local(outbox.with_name("none.json")) is None


def test_a_disk_without_locks_is_said(tmp_path, monkeypatch, capsys):
    from types import SimpleNamespace

    from risen_learning import probe

    folder = two_functions_saved_then_one_run(tmp_path)
    core = SimpleNamespace(**{name: getattr(probe._core(), name) for name in dir(probe._core()) if not name.startswith("__")})
    core.take_lock = lambda path, wait: SimpleNamespace(held=False, release=lambda: None)
    monkeypatch.setattr(probe, "_core", lambda: core)
    assert main(["map", str(tmp_path), "--save"]) == 0 and saved_functions(folder) == 2
    assert "does not support file locks" in capsys.readouterr().err


def test_agents_saving_at_once_lose_nothing(tmp_path):
    """Six processes, one function each, saved at once; refused, each opens the Map again."""
    import subprocess
    import sys

    agent = """
import sys
import no_real_keychain
from risen_learning import Board, use_idea
name, root = sys.argv[1:]
fn = lambda x: x + int(name)
fn.__qualname__ = fn.__name__ = "f" + name
while True:
    try:
        board = Board("t", root=root, observe=False)
        with board, board.trial(name):
            use_idea(fn)(1)
        board._save_map()
        break
    except (ValueError, OSError) as e:  # another agent is writing the Map, or wrote it
        if not any(code in str(e) for code in ("ACTS_MOVED", "MAP_LINES_EDITED", "MAP_MALFORMED", "FILE_REFUSED")):
            raise
"""
    Board("t", root=tmp_path, observe=False)  # the salt, drawn once
    agents = [subprocess.Popen([sys.executable, "-c", agent, str(n), str(tmp_path)]) for n in range(6)]
    assert [a.wait(120) for a in agents] == [0] * 6
    assert saved_functions(tmp_path / ".risen-learning") == 6


@pytest.mark.parametrize("missing", [[], ["map.aimer"]])
def test_a_saved_map_that_can_be_written_again_keeps_every_function(tmp_path, missing):
    folder = two_functions_saved_then_one_run(tmp_path)
    saved = contents(folder)
    for name in missing:
        (folder / name).unlink()
    assert main(["map", str(tmp_path), "--save"]) == 0
    assert json.loads(saved["map.json"])["ideas"].keys() == json.loads((folder / "map.json").read_bytes())["ideas"].keys()
    assert (folder / "salt").read_bytes() == saved["salt"]
    assert main(["map", "simulate", str(tmp_path)]) == 0


def test_a_new_map_starts_once_its_three_files_are_gone(tmp_path):
    """The way out the refusal names. The last run, kept out of git, was made under the salt that is gone."""
    folder = two_functions_saved_then_one_run(tmp_path)
    for name in MAP_FILES:
        (folder / name).unlink()
    before, messages = contents(folder), []
    assert main(["map", str(tmp_path), "--save"], say=messages.append) == 3
    assert "last-run.json" in messages[0] and "CONTEXT_MALFORMED" in messages[0] and before == contents(folder)
    with Board("t", root=tmp_path) as board, board.trial("anew"):
        use_idea(twice)(4)
    assert main(["map", str(tmp_path), "--save"]) == 0
    assert main(["map", "simulate", str(tmp_path)]) == 0


def test_an_unexpected_error_is_not_blamed_on_the_files(tmp_path, monkeypatch):
    from risen_learning import project

    monkeypatch.setattr(project, "survey", lambda folder: int("a value of the project"))
    messages = []
    assert main(["map", "simulate", str(tmp_path)], say=messages.append) == 3
    assert "unexpected ValueError at test_refusals.py" in messages[0] and "a value of the project" not in messages[0]


def test_a_merge_that_forgot_the_lines_is_repaired_with_save(tmp_path, capsys):
    """A merge takes the colleague's `map.json` and leaves `map.aimer` behind. The simulation says what to do
    (code 3); `map --save` writes `map.aimer` again and keeps the colleague's call."""
    a, b = use_idea(twice), use_idea(double)
    with Board("t", root=tmp_path) as board, board.trial("mine"):
        a(4)
        board._save_map()
    folder = tmp_path / ".risen-learning"
    mine, behind = (folder / "last-run.json").read_bytes(), (folder / "map.aimer").read_bytes()
    with Board("t", root=tmp_path) as board, board.trial("theirs"):
        a(4), b(5)
        board._save_map()
    theirs = json.loads((folder / "map.json").read_text(encoding="utf-8"))
    assert (folder / "map.aimer").read_bytes() != behind
    (folder / "map.aimer").write_bytes(behind)
    (folder / "last-run.json").write_bytes(mine)  # this machine never ran the colleague's call

    with pytest.raises(ValueError, match="MAP_LINES_EDITED$"):
        Board("t", root=tmp_path)
    before = {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}
    messages = []
    assert main(["map", "simulate", str(tmp_path)], say=messages.append) == 3
    assert len(messages) == 1 and "one changed without the other" in messages[0] and "risen-learning map --save" in messages[0]
    assert before == {p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()}

    assert main(["map", str(tmp_path), "--save"]) == 0
    assert "Saved to .risen-learning/" in capsys.readouterr().out
    saved = json.loads((folder / "map.json").read_text(encoding="utf-8"))
    assert saved["ideas"].keys() == theirs["ideas"].keys()
    assert main(["map", "simulate", str(tmp_path)]) == 0


def test_a_held_call_without_who_names_nobody(tmp_path):
    with Board("t", root=tmp_path, observe=False, door=lambda req: {}):
        with pytest.raises(Held) as held:
            use_choice(use_idea(twice))(4)
    assert str(held.value) == "held: twice does not run: no caller (who=) to read the door for"


def test_login_without_a_service_says_so_in_one_line(monkeypatch, capsys):
    import urllib.error

    from risen_learning import __main__ as command

    def cut(*a, **k):
        raise urllib.error.URLError(ConnectionRefusedError(10061, "refused"))

    monkeypatch.setattr(command.Client, "login", cut)
    assert main(["login"]) == 1
    said = capsys.readouterr().err
    assert said.startswith("TRANSPORT: the sign-in service cannot be reached") and said.count("\n") == 1
