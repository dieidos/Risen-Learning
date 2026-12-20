"""A call refused for speed (HTTP 429, TOO_FAST) is waited out and sent again; a refusal keeps its name; a personal
client names its own paths (`context: "personal"`). No network: the transport is a stand-in.

    python -m pytest -q test_waits.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import sys

import pytest

from risen_learning import Client, RisenLearningError
from risen_learning import client as client_module
from risen_learning.transport import RateLimited, TransportError


def text(body: dict, error: bool = False) -> dict:
    return {"content": [{"type": "text", "text": json.dumps(body) if isinstance(body, dict) else body}],
            "isError": error}


@pytest.fixture
def slept(monkeypatch):
    waits = []
    monkeypatch.setattr(client_module.time, "sleep", waits.append)
    return waits


def stand_in(c: Client, answers: list):
    sent = []

    def call(tool, arguments):
        sent.append((tool, arguments))
        a = answers.pop(0)
        if isinstance(a, Exception):
            raise a
        return a

    c._t.call = call
    return sent


def test_http_429_waits_what_the_door_says_then_sends_again(slept):
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    sent = stand_in(c, [RateLimited("7"), RateLimited(None), text({"ok": True, "ack": {"seq": 1}})])
    assert c.write({"type": "read"})["ack"]["seq"] == 1
    assert slept == [7.0, 2.0] and len(sent) == 3


def test_a_retry_after_that_is_not_finite_seconds_is_not_taken(slept):
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    stand_in(c, [RateLimited("inf"), RateLimited("nan"), RateLimited("Wed, 21 Oct 2026 07:28:00 GMT"),
                 text({"ok": True, "ack": {"seq": 1}})])
    assert c.write({"type": "read"})["ack"]["seq"] == 1
    assert slept == [1.0, 2.0, 4.0]


def test_waits_are_bounded_and_the_refusal_is_named(slept):
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1", max_waits=2)
    stand_in(c, [RateLimited(None)] * 3)
    with pytest.raises(RisenLearningError) as e:
        c.write({"type": "read"})
    assert e.value.code == "TOO_FAST" and slept == [1.0, 2.0]


@pytest.mark.parametrize("said, code", [("ACCESS_REFUSED", "ACCESS_REFUSED"),
                                        ("SESSION_NOT_ATTACHED: attach it first", "SESSION_NOT_ATTACHED"),
                                        ("something went wrong", "REFUSED")])
def test_a_refusal_keeps_its_name(said, code):
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    stand_in(c, [text(said, error=True)])
    with pytest.raises(RisenLearningError) as e:
        c.read()
    assert e.value.code == code


def test_a_personal_client_names_its_own_paths(monkeypatch, tmp_path):
    # a personal path is held on this machine — a stand-in secure store, a stand-in lanes folder
    from test_held_lanes import fake_keyring

    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    for name in ("keyring", "keyring.backends", "keyring.backends.fail"):
        monkeypatch.delitem(sys.modules, name, raising=False)
    fake_keyring({})
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1", context="personal")
    from risen_learning import _held_wire

    answer = {"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p", "tag": "t"}
    blob = base64.b64encode(_held_wire.write([(b"HLAN", b"A")])).decode()
    result = text({"ok": True, "answer": answer})
    result["content"].append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME,
                                                               "blob": blob}})
    sent = stand_in(c, [result, text({"ok": True, "answer": {k: v for k, v in answer.items() if k != "tag"}})])
    assert c.lane("honest", "riemann").seal(verb_id=6, outcome=1).acts == 1
    request = json.loads(sent[0][1]["content"])
    assert request == {"type": "seal", "token": "honest", "idea": "riemann", "verb_id": 6, "outcome": 1,
                       "held": True, "context": "personal"}
    assert "aimer" not in sent[0][1], "a new path carries no bytes: no container"
    c.lane("honest", "riemann").read()
    assert json.loads(sent[1][1]["content"])["tag"] == "t"
    assert _held_wire.read(base64.b64decode(sent[1][1]["aimer"])) == [(b"HLAN", b"A")]


@pytest.mark.parametrize("code", ["TRANSPORT", "SESSION", "PROTOCOL"])
def test_the_wire_fails_by_its_name_as_in_typescript_and_rust(code):
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    stand_in(c, [TransportError("the wire", code)])
    with pytest.raises(RisenLearningError) as e:
        c.read()
    assert e.value.code == code


def test_one_wait_is_never_longer_than_a_minute_or_so(slept):
    c = Client()
    played = iter([RisenLearningError("TOO_FAST", "429: too many calls", 86400.0), ({"ok": True}, {})])

    def once(*_):
        said = next(played)
        if isinstance(said, Exception):
            raise said
        return said

    c._call_once = once
    assert c._calling("write", {}) == ({"ok": True}, {}) and slept == [65.0]
