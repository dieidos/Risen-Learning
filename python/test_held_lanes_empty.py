"""Only a missing key permits creation. An empty or malformed entry must never be overwritten.
The fake credential store distinguishes a missing entry (None) from an empty string."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import pytest

from risen_learning import held_lanes
from risen_learning.client import RisenLearningError
from test_held_lanes import _SlowChain


def test_d2_an_entry_present_but_empty_is_refused_by_name_and_nothing_drawn_over_it(monkeypatch, tmp_path):
    """add. 8, D2: `keyring` answers None for no entry and "" for an entry present and empty — the empty
    one is refused by name, never taken for absent, and nothing is written over it."""
    from risen_learning import kept_sign_in

    for present in ("", "not a key", "CD" * 32, "cd" * 31):
        chain = _SlowChain()
        chain.kept = present
        monkeypatch.setattr(kept_sign_in, "system_keyring", lambda: chain)
        monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
        with pytest.raises(RisenLearningError) as said:
            held_lanes.key()
        assert said.value.code == "SECURE_STORE_UNAVAILABLE" and "present but unread" in str(said.value), present
        assert chain.sets == 0 and chain.kept == present, "nothing drawn over it"


def test_d2_an_empty_or_other_value_is_never_written(monkeypatch):
    written = []
    chain = type("Chain", (), {"set_password": lambda self, s, a, v: written.append(v)})()
    for value in ("", "a" * 63, "A" * 64, None):
        with pytest.raises(RisenLearningError) as said:
            held_lanes._write_key(chain, value)
        assert said.value.code == "SECURE_STORE_UNAVAILABLE"
    held_lanes._write_key(chain, "ab" * 32)
    assert written == ["ab" * 32], "a drawn key alone"
