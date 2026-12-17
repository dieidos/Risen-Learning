"""A question recorded on the Blackboard is still open when another agent recognises it."""
import no_real_keychain  # noqa: F401
import json
from pathlib import Path

import pytest

import hello_dev_accounts as accounts
import hello_dev_shop as shop


def test_accounts_replays_one_open_question_without_login(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(accounts.door_steps, "sign_in", lambda *_: pytest.fail("unexpected sign-in"))
    with pytest.raises(SystemExit):
        accounts.handoff("agent-b")
    assert accounts.handoff("agent-a") == 0
    state = Path("accounts-python/.risen-learning")
    saved = {p.name: p.read_bytes() for p in state.iterdir() if p.is_file()}
    assert len([m for m in json.loads(saved["map.json"])["marks"] if m[0] == "raised_hand"]) == 1
    for _ in range(2):
        assert accounts.handoff("agent-b") == 0
        output = capsys.readouterr().out
        assert "Blackboard. No activity date. Keep the account open?" in output
        assert "No duplicate. Decision pending. Account unchanged." in output
        assert {p.name: p.read_bytes() for p in state.iterdir() if p.is_file()} == saved

    with pytest.raises(FileExistsError):
        accounts.handoff("agent-a")
    # Same files, different project identity. B must not claim to recognise A's question.
    salt = state / "salt"
    salt.write_text("0" * len(salt.read_text().strip()))
    with pytest.raises((SystemExit, ValueError)):
        accounts.handoff("agent-b")


def test_shop_keeps_the_same_reference(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    assert shop.handoff("agent-a") == 0
    reference = Path("shop-python/.risen-learning/map.json")
    before = reference.read_bytes()
    assert shop.handoff("agent-b") == 0
    assert reference.read_bytes() == before
    result = capsys.readouterr().out
    assert "12.5;4.0" in result and "no contradiction (code 0)" in result


def test_draw_iris_without_sign_in(tmp_path, monkeypatch):
    import sys
    import xml.etree.ElementTree as ET
    import hello_dts_iris as iris

    def unexpected_login(*args, **kwargs):
        pytest.fail("Drawing must not sign in")

    monkeypatch.setattr(iris.Client, "login", unexpected_login)
    monkeypatch.chdir(tmp_path)
    for name, args in [("composed.svg", []), ("custom.svg", ["6.1", "2.8", "4.7", "1.2"])]:
        monkeypatch.setattr(sys, "argv", ["iris", "--draw", *args, "--out", name])
        assert iris.main() == 0
        assert ET.parse(name).getroot().tag.endswith("}svg")
    assert Path("custom.svg").read_bytes() != Path("composed.svg").read_bytes()
    monkeypatch.setattr(sys, "argv", ["iris", "--ask", "nan", "2.8", "4.7", "1.2"])
    with pytest.raises(SystemExit) as exc:
        iris.main()
    assert exc.value.code == 2

@pytest.mark.parametrize("case,rows,expected", [
    ("iris", [[[1], 0, 1], [[1], 0, 0], [[1], 0, -1], [[0.5], 0, 1], [[1], 4, -1]],
     "1 correct, 2 wrong, 1 silent"),
    ("har", [[[1], 0, 1], [[0.66], 0, -1]], "checks: day 2."),
    ("har", [[[1], 0, 1], [[1], 0, 1]], "checks: none."),
])
def test_review_only_checked_results(case, rows, expected):
    import door_steps
    assert expected in door_steps.review(case, {"lesson": rows})
    with pytest.raises(ValueError):
        door_steps.review("iris" if case == "har" else "har", {"lesson": rows})


def test_scan_handles_concurrent_forget(tmp_path, monkeypatch):
    import door_steps

    gone = tmp_path / "forgotten.lane"
    gone.write_bytes(b"encrypted")
    (tmp_path / "visible.lane").write_bytes(b"AIMR")
    read = Path.read_bytes

    def forget_before_read(path):
        if path == gone:
            path.unlink()
        return read(path)

    monkeypatch.setattr(Path, "read_bytes", forget_before_read)
    assert door_steps.shown_in_clear(tmp_path, ("example",)) == ["visible.lane"]
    (tmp_path / "unreadable.lane").mkdir()
    with pytest.raises(OSError):
        door_steps.shown_in_clear(tmp_path, ("example",))
