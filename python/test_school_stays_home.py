"""A school stays on the person's disk (what the SDK needs stays with the person; only what serves the
Wall goes to the NodeHost). No path of the SDK can write a school at the post: its routes name no school, any other
route is refused before anything is sent, and a school declared, asked for advice and taught sends the post nothing —
its `.aimer` is the held file on this machine."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json

import pytest

from risen_learning import Ask, Client, Moment, RisenLearningError, School, _held_wire, held_lanes, post
from test_held_lanes import fake_keyring
import _lesson_key

SCHOOL_WORDS = ("school", "aimer", "trail")


class RecordingPost(post.Post):
    """A post that answers every route and records every call, and every body it would send."""

    def __init__(self):
        super().__init__("http://127.0.0.1:1", "k" * 64)
        self.calls: list = []

    def _proven(self) -> None:  # no entry to prove: the stand-in is the entry
        pass

    def _send(self, route, body, bearer):
        self.calls.append((route, json.dumps(body or {}).encode()))
        return {"post": "stand-in", "entry_version": post.ENTRY_VERSION, "firm": "p-" + "0" * 24, "routes": list(post.ROUTES)}


def test_the_post_s_routes_name_no_school():
    assert not [r for r in post.ROUTES if r.startswith(SCHOOL_WORDS)], post.ROUTES


@pytest.mark.parametrize("route", ["school/put", "aimer/put", "trail/put", "school", "store/school", "core/poste/aimer/put"])
def test_a_route_out_of_routes_is_refused_route_unknown_and_nothing_is_sent(route):
    p = RecordingPost()
    with pytest.raises(RisenLearningError) as e:
        p.call(route, {"aimer": "QUlNUg=="}, "token")
    assert e.value.code == "ROUTE_UNKNOWN" and p.calls == []


def test_a_school_s_gestures_send_the_post_nothing_and_keep_its_aimer_on_disk(tmp_path, monkeypatch):
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    fake_keyring({})
    p = RecordingPost()
    client = no_real_keychain.signed_client(token="t", session="notes", context="personal").use_post(p)
    states = []

    def request_held(req, wire, session=None):  # the door and the engine's school, stood in
        chunks = _held_wire.read(wire) if wire is not None else []
        if req["type"] == "deliberate":
            return {"advice": ["silence"], "audit_failed": False, "deadline": False}, None
        n = held_lanes.school_counter(chunks[0][1]) + 1 if chunks else 0
        state = b"DSS4\x01" + n.to_bytes(8, "big") + b"a school's sealed state" * 2
        states.append(state)
        back = [(b"SST4", state)] + ([(b"SLE4", _lesson_key.signed_lesson(n, b"a day"))] if n else [])
        return {"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p", "rectified": [], "sealed": True}, _held_wire.write(back)

    client._request_held = request_held
    _lesson_key.use_test_lesson_key()  # the stand-in signs with the test key, in this process alone
    school = client.trail("my-school")
    school.write(outcome=School(("food", "near"), (2, 5), 1))
    school.deliberate(acts=[Ask(0, (0.5, 0.5), (2, 5))])
    school.write(outcome=[Moment(0, (0.5, -1), 5, (2, 5), 1.0, "lived")])

    assert [r for r, _ in p.calls if not r.startswith("token/")] == [], p.calls
    for _, body in p.calls:
        assert not any(marker in body for marker in (b"SST4", b"SLE4", b"DSS4", b"DSL4", b"AIMR"))
        assert not any(s in body for s in states)
    (kept,) = tmp_path.glob("*.lane")
    plain = held_lanes._core().open_at_rest(held_lanes.key(), kept.stem, kept.read_bytes())
    assert [k for k, _ in _held_wire.read(plain)] == [b"SST4", b"SLE4"], "the school's .aimer is on this disk"
    assert _held_wire.read(plain)[0][1] == states[-1]
