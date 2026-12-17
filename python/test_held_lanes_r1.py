"""Windows retries a denied rename for a bounded time. No sealed temporary file should remain."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import time
import types

from risen_learning import held_lanes


def _a_path(monkeypatch, tmp_path):
    """A held path's key and name, its folder in `tmp_path`: the fake secure store, no engine."""
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    k = held_lanes.key()
    lane = types.SimpleNamespace(client=types.SimpleNamespace(_t=types.SimpleNamespace(url="u"), session="s"),
                                 token="t", idea="i")
    return k, held_lanes.place(k, lane), lane


def test_r1_a_rename_refused_once_as_access_denied_is_tried_again(monkeypatch, tmp_path):
    """ on Windows the first write of a run came back WinError 5 on the rename, once;
    tried again within the bound, the path is written and no sealed copy stays beside it."""
    k, name, _ = _a_path(monkeypatch, tmp_path)
    real, calls = os.replace, []

    def flaky(a, b):
        calls.append(a)
        if len(calls) == 1:
            raise PermissionError(13, "Access is denied")
        return real(a, b)

    monkeypatch.setattr(held_lanes, "_WINDOWS", True)
    monkeypatch.setattr(held_lanes.os, "replace", flaky)
    held_lanes.save(k, name, {"aimer": b"a", "tag": "t"}, None)
    record, _ = held_lanes.load(k, name)
    assert len(calls) == 2 and record == {"aimer": b"a", "tag": "t"}
    assert sorted(p.name for p in (tmp_path / "lanes").iterdir()) == [f"{name}.lane"]


def test_r1_a_rename_always_refused_leaves_no_sealed_copy(monkeypatch, tmp_path):
    """Refused every time: the refusal comes as it came, within the bound, and its sealed .tmp is gone."""
    import pytest

    k, name, _ = _a_path(monkeypatch, tmp_path)
    monkeypatch.setattr(held_lanes, "_WINDOWS", True)
    monkeypatch.setattr(held_lanes.os, "replace", lambda a, b: (_ for _ in ()).throw(PermissionError(13, "denied")))
    start = time.monotonic()
    with pytest.raises(PermissionError):
        held_lanes.save(k, name, {"aimer": b"a", "tag": "t"}, None)
    assert time.monotonic() - start < 2.0
    assert not list((tmp_path / "lanes").glob("*.tmp")) and not (tmp_path / "lanes" / f"{name}.lane").exists()


def test_r1_another_refusal_is_not_tried_again(monkeypatch, tmp_path):
    """Only an access denied on Windows is tried again; elsewhere, or another error, once."""
    import pytest

    k, name, _ = _a_path(monkeypatch, tmp_path)
    calls = []
    monkeypatch.setattr(held_lanes, "_WINDOWS", False)
    monkeypatch.setattr(held_lanes.os, "replace", lambda a, b: calls.append(a) or (_ for _ in ()).throw(PermissionError(13, "denied")))
    with pytest.raises(PermissionError):
        held_lanes.save(k, name, {"aimer": b"a", "tag": "t"}, None)
    assert len(calls) == 1 and not list((tmp_path / "lanes").glob("*.tmp"))


def test_r1_erasing_a_path_takes_the_sealed_copies_left_beside_it(monkeypatch, tmp_path):
    """A sealed .tmp a crash left behind goes with its path; another path's stays."""
    k, name, lane = _a_path(monkeypatch, tmp_path)
    held_lanes.save(k, name, {"aimer": b"a", "tag": "t"}, None)
    d = tmp_path / "lanes"
    (d / f"{name}.0a0b0c0d.tmp").write_bytes(b"sealed")
    (d / "another.0a0b0c0d.tmp").write_bytes(b"sealed")
    assert held_lanes.ask(lane, "erase", {}) == {"erased": 1}
    assert sorted(p.name for p in d.iterdir()) == ["another.0a0b0c0d.tmp"]
