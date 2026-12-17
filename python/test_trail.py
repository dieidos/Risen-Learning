"""The data scientists' door: its parameters, no Verb, no Idea, on the wire and held.

The door is a stand-in that answers as the engine's contract does; the end-to-end replay waits for trinity and the
engine to read a trail without a Verb (step (b) of question 14).
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import os

import pytest

from risen_learning import PARAMETERS, Client, RisenLearningError, Trail
from risen_learning import _held_wire
from test_held_lanes import Door, bytes_free, engine_boundary, fake_keyring

WORDS = {"codes": {"results": "to_see"}, "acts": 1, "fingerprint": "p"}
HELD_FIELDS = ("held", "aimer", "tag", "context")


def _lane_aimer() -> str:
    import json
    from pathlib import Path

    lane = json.loads((Path(__file__).parents[1] / "vectors" / "vectors-v1.json").read_text())["trust_lane"]
    return base64.b64encode(bytes.fromhex(lane["aimer_hex"])).decode()


@pytest.fixture
def wire(tmp_path, monkeypatch):
    """A client with no context: a trail is personal all the same (S8), held here; `asked` is what crossed, less the
    held bytes."""
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    fake_keyring({})
    asked, aimer = [], _lane_aimer()

    def request(req, session=None):
        assert req.get("context") == "personal", "a trail's context is implicit: personal"
        asked.append({k: v for k, v in req.items() if k not in HELD_FIELDS})
        if req["type"] == "write" or (req["type"] == "decide" and "erratum" in req):
            return {**WORDS, "aimer": aimer, "tag": "t"}
        if req["type"] == "decide" and "receipt" in req:
            return {"valid": True}
        if req["type"] == "decide":
            return {"state": "served", "receipt": {"version": 4}, "public": "k"}
        if req["type"] == "deliberate":
            return {"state": "served"}
        if req.get("add") is not None or req.get("drop"):
            return {**WORDS, "after": {"results": "sure"}}
        return WORDS

    client = no_real_keychain.signed_client(token="t", session="notes")
    client.request = request  # a receipt to verify is no held gesture: it goes as a request
    client._request_held = engine_boundary(request)
    return client, asked


def test_twelve_parameters_in_five_gestures():
    assert sum(len(k) for k in PARAMETERS.values()) == 12
    assert PARAMETERS["read"] == ("hypothesis", "omissions") and PARAMETERS["administration"][2] == "trail"
    assert PARAMETERS["decide"] == ("receipt", "erratum")  # a school's `moment` is its own, outside the twelve
    for words in PARAMETERS.values():
        assert not {"verb_id", "idea", "action", "colour"} & set(words)


def test_the_wire_names_the_trail_and_never_a_verb_or_an_idea(wire):
    client, asked = wire
    trail = client.trail("isolating-prover")
    trail.write(outcome=1, confidence=1.0)
    trail.read()
    w = trail.read(hypothesis=[1, -1], omissions=range(3))
    assert trail.deliberate(fingerprint="f", acts=2) == "served"
    assert trail.decide()["receipt"] == {"version": 4}
    assert trail.decide(receipt={"version": 4}) == {"valid": True}
    assert asked[0] == {"type": "write", "trail": "isolating-prover", "outcome": 1, "confidence": 1.0}
    assert asked[2] == {"type": "read", "trail": "isolating-prover", "drop": [0, 1, 2],
                        "add": [{"outcome": 1}, {"outcome": -1}]}
    assert w.after == {"results": "sure"}
    assert asked[3] == {"type": "deliberate", "trail": "isolating-prover", "fingerprint": "f", "acts": 2}
    assert asked[4] == {"type": "decide", "trail": "isolating-prover"}
    assert asked[5] == {"type": "decide", "receipt": {"version": 4}}
    for req in asked:
        assert not {"verb_id", "idea", "token"} & set(req)
        for a in req.get("add", []):
            assert set(a) == {"outcome"}


def test_an_erratum_names_a_rank_and_the_right_outcome(wire):
    client, asked = wire
    assert client.trail("t").decide(erratum=(4, -1)).rectified is None, "said only when the engine says it"
    assert asked[-1] == {"type": "decide", "trail": "t", "erratum": {"rank": 4, "outcome": -1}}


@pytest.mark.parametrize("gesture", [
    lambda t: t.write(outcome=2), lambda t: t.write(outcome=True), lambda t: t.write(outcome=1, confidence=1.5),
    lambda t: t.read(hypothesis=[0, 3]), lambda t: t.decide(erratum=(-1, 1)),
    lambda t: t.decide(receipt={}, erratum=(0, 1)),
])
def test_a_malformed_gesture_is_refused_before_the_door(wire, gesture):
    client, asked = wire
    with pytest.raises(RisenLearningError) as e:
        gesture(client.trail("t"))
    assert e.value.code == "INVALID_REQUEST" and asked == []


def test_a_trail_has_a_name():
    with pytest.raises(RisenLearningError):
        Trail(no_real_keychain.signed_client(token="t"), "")


class TrailDoor(Door):
    """The held engine, for a trail: an act is its outcome alone."""

    def __call__(self, req, session=None):
        sent = dict(req)
        if req["type"] == "write":
            req = {**req, "type": "seal", "verb_id": "o"}
        elif req["type"] == "decide" and "erratum" in req:
            req = {**req, "type": "seal", "verb_id": "o", "outcome": req["erratum"]["outcome"]}
        answer = super().__call__(req)
        self.asked[-1] = sent  # what crossed, not the stand-in's reading of it
        return answer


def test_a_personal_trail_is_held_here_and_forgotten_here(tmp_path, monkeypatch):
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    fake_keyring({})
    door, crossed = TrailDoor(), []
    client = no_real_keychain.signed_client(token="t", context="personal", session="notes")
    client._request_held = engine_boundary(door, crossed)
    trail = client.trail("alice-trail")
    assert trail.write(outcome=1).acts == 1
    assert trail.write(outcome=-1).acts == 2
    sent, wire = crossed[-1]
    assert sent["held"] is True and sent["trail"] == "alice-trail" and "verb_id" not in sent and "idea" not in sent
    assert bytes_free(sent) and _held_wire.read(wire) == [(b"HLAN", b"o:1;")]
    assert sent["tag"] == door.tag(base64.b64encode(b"o:1;").decode())
    assert trail.decide(erratum=(0, -1)).acts == 3, "the erratum is a sealed act, kept as a write is"
    files = [f for f in os.listdir(tmp_path) if f.endswith(".lane")]
    assert len(files) == 1 and "alice" not in files[0]
    assert trail.forget() == 1 and trail.forget() == 0
    assert not [f for f in os.listdir(tmp_path) if f.endswith(".lane")]


def test_a_trail_is_personal_without_a_context(wire):
    client, _ = wire
    assert client.context is None and client.trail("t").forget() == 0, "held here: nothing to forget yet"


def test_a_personal_trail_reads_its_table_here(tmp_path, monkeypatch):
    """Question 19: `trail.read()` carries the table, read on this machine from the held bytes by the shared core."""
    import json
    from pathlib import Path

    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    fake_keyring({})
    lane = json.loads((Path(__file__).parents[1] / "vectors" / "vectors-v1.json").read_text())["trust_lane"]
    aimer = base64.b64encode(bytes.fromhex(lane["aimer_hex"])).decode()
    asked = []

    def door(req, session=None):
        asked.append(req["type"])
        return {**WORDS, "aimer": aimer, "tag": "t"}

    client = no_real_keychain.signed_client(token="t", context="personal", session="notes")
    client._request_held = engine_boundary(door)
    trail = client.trail("bob-trail")
    assert trail.read().to_dicts() == [], "a trail not held yet has no acts"
    trail.write(outcome=1)
    r = trail.read()
    assert asked == ["read", "write", "read"], "the table adds no request"
    assert r.codes == WORDS["codes"] and r.acts == 1
    rows = r.to_dicts()
    assert [t["rank"] for t in rows] == list(range(len(lane["trace_rows"])))
    assert [t["outcome"] for t in rows] == [x[3] for x in lane["trace_rows"]]
    out = tmp_path / "trail.csv"
    assert r.to_csv(str(out)) == len(rows)
    assert out.read_text().splitlines()[:2] == ["# trail-table/1", "rank,outcome,confidence,rectifies"]


def test_the_table_needs_no_context(wire):
    client, _ = wire
    trail = client.trail("t")
    trail.write(outcome=1)
    assert trail.read().to_dicts(), "the table is read here, the client given no context"
