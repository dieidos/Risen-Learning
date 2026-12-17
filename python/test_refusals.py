"""What the SDK says when it refuses: an unreadable Map, a merge that forgot one file, a held call, no service.

Run: `pytest test_refusals.py`. No indexer runs and nothing reaches a network.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json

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
