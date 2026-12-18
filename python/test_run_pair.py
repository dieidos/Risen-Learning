"""Last run and verdicts are a pair. Never infer test success from a successful function call."""

import no_real_keychain  # noqa: F401,I001
import json
import threading
from types import SimpleNamespace

import pytest

from risen_learning import Board, map_files, probe, use_idea
from risen_learning.__main__ import main
from risen_learning.ideas import _open, _session
from risen_learning.mapping import _trial_games
from risen_learning.project import last_run


@use_idea
def add_one(value):
    return value + 1


def play(root, failed):
    with Board("pair", root=root, observe=False) as board:
        try:
            with board.trial("failed" if failed else "passed"):
                assert add_one(1) == (3 if failed else 2)
        except AssertionError:
            assert failed


@pytest.mark.parametrize("save", [False, True])
def test_interrupted_pair_is_never_a_win(tmp_path, monkeypatch, save):
    previous, opened = _session.get(), tuple(_open)
    play(tmp_path, False)
    real = map_files.put

    def stop(path, data):
        real(path, data)
        if path.name == "last-run.json":
            raise InterruptedError

    with monkeypatch.context() as m:
        m.setattr(map_files, "put", stop)
        with pytest.raises(InterruptedError):
            play(tmp_path, True)
    assert _session.get() is previous
    assert tuple(_open) == opened
    messages = []
    assert main(["map", str(tmp_path)] + (["--save"] if save else []), say=messages.append) == 3
    assert "CONTEXT_MALFORMED" in " ".join(messages)
    play(tmp_path, True)
    b = Board("pair", root=tmp_path, observe=False)
    last_run(b)
    assert b._verdicts == {"failed": False}


@pytest.mark.parametrize("bad", [None, "[]", "[[1,true],[1,false]]", "[[true,true]]", "[[1,1]]", "bad"])
def test_missing_or_damaged_verdict_is_unknown(tmp_path, bad):
    play(tmp_path, True)
    b = Board("pair", root=tmp_path, observe=False)
    path = b.dir / "verdicts.json"
    if bad is None:
        path.rename(b.dir / "aside")
    else:
        path.write_text(bad, encoding="utf-8")
    assert "unknown" in last_run(b)
    assert _trial_games(b)[0] is None


def test_no_lock_preserves_run(tmp_path, monkeypatch, capsys):
    play(tmp_path, False)
    core = probe._core()
    fake = SimpleNamespace(**{k: getattr(core, k) for k in dir(core) if not k.startswith("__")})
    fake.take_lock = lambda path, wait: SimpleNamespace(held=False, release=lambda: None)
    monkeypatch.setattr(probe, "_core", lambda: fake)
    play(tmp_path, True)
    b = Board("pair", root=tmp_path, observe=False)
    assert "unknown" in last_run(b)
    assert _trial_games(b)[0] is None
    assert b.passages()[0]["trial"] == "failed"
    assert json.loads((b.dir / "verdicts.json").read_bytes()) == [[1, False]]
    assert "does not support file locks" in capsys.readouterr().err


def test_reader_waits_for_both_files(tmp_path, monkeypatch):
    play(tmp_path, False)
    b = Board("pair", root=tmp_path, observe=False)
    middle, resume = threading.Event(), threading.Event()
    real = map_files.put

    def pause(path, data):
        real(path, data)
        if path.name == "last-run.json":
            middle.set()
            assert resume.wait(4)

    monkeypatch.setattr(map_files, "put", pause)
    writer = threading.Thread(target=play, args=(tmp_path, True))
    writer.start()
    assert middle.wait(4)
    threading.Timer(0.1, resume.set).start()
    last_run(b)
    writer.join(4)
    assert b._verdicts == {"failed": False}
