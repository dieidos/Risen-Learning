"""Windows retries a denied rename for a bounded time. No sealed temporary file should remain."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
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
    clock = types.SimpleNamespace(now=0.0)
    attempts = []
    denied = PermissionError(13, "denied")

    def wait(seconds):
        assert 0 < seconds <= 0.04
        assert clock.now < 5.0, "no further wait after the retry deadline"
        clock.now += seconds

    def refuse(a, b):
        attempts.append(clock.now)
        raise denied

    monkeypatch.setattr(held_lanes, "_WINDOWS", True)
    monkeypatch.setattr(held_lanes, "time", types.SimpleNamespace(monotonic=lambda: clock.now, sleep=wait))
    monkeypatch.setattr(held_lanes, "random", types.SimpleNamespace(uniform=lambda low, high: high))
    monkeypatch.setattr(held_lanes.os, "replace", refuse)
    with pytest.raises(PermissionError) as error:
        held_lanes.save(k, name, {"aimer": b"a", "tag": "t"}, None)
    assert error.value is denied
    assert attempts[0] == 0 and len(attempts) > 1
    assert 5.0 <= attempts[-1] <= 5.04
    assert not list((tmp_path / "lanes").glob("*.tmp")) and not (tmp_path / "lanes" / f"{name}.lane").exists()


def test_r1_a_denied_update_preserves_the_previous_sealed_file(monkeypatch, tmp_path):
    import pytest

    k, name, _ = _a_path(monkeypatch, tmp_path)
    held_lanes.save(k, name, {"aimer": b"first", "tag": "t"}, None)
    lane = tmp_path / "lanes" / f"{name}.lane"
    previous = lane.read_bytes()

    def refuse(a, b):
        raise PermissionError(13, "denied")

    monkeypatch.setattr(held_lanes, "_WINDOWS", True)
    monkeypatch.setattr(held_lanes, "_REPLACE_WAIT", 0.0)
    monkeypatch.setattr(held_lanes.os, "replace", refuse)
    with pytest.raises(PermissionError):
        held_lanes.save(k, name, {"aimer": b"second", "tag": "t"}, previous)
    assert lane.read_bytes() == previous
    assert not list(lane.parent.glob("*.tmp"))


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
