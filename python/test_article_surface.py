"""Check the SDK calls used to reproduce a signed evaluation.

Exercise sign-in, renewal, trail reads, omissions, hypotheses, receipts and error handling
with local doubles. No request goes to the live engine or the real credential store.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json

import pytest

import risen_learning
from risen_learning import Client, RisenLearningError, oauth
from risen_learning import __main__ as cli
from risen_learning.client import Lane
from risen_learning.oauth import LoginError
from test_held_lanes import engine_boundary, fake_keyring
from test_trail import _lane_aimer

URL = "https://ai.dieidos.io"
ANSWERS = {
    "seal": {"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p1"},
    "read": {"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p1"},
    "what_if": {"codes": {"results": "sure"}, "after": {"results": "to_see"}, "emerged": [], "acts": 1, "fingerprint": "p2"},
    "transmit": {"state": "served", "receipt": {"version": 4, "kid": "k"}, "public": "ab" * 32},
    "confront": {"state": "same"},
}


def tokens(access="a1", refresh="r1"):
    return oauth.Tokens(access=access, refresh=refresh, client_id="risen-learning-personal",
                        token_endpoint=f"{URL}/token", resource=URL)


@pytest.fixture
def door(monkeypatch):
    """The lanes' requests and the writes, recorded and answered here; a personal path never reaches the secure store."""
    asked = []

    def ask(lane, kind, **fields):
        asked.append((lane.token, lane.idea, kind, fields))
        if kind == "read" and ("drop" in fields or "add" in fields):
            return ANSWERS["what_if"]
        return ANSWERS[kind]

    monkeypatch.setattr(Lane, "_ask", ask)
    monkeypatch.setattr(Client, "call", lambda self, tool, **a: asked.append((tool, a)) or {"ok": True, "answer": {"verified": True}})
    monkeypatch.setattr(Client, "_keep_token", lambda self: None)
    monkeypatch.setattr(oauth, "discover", lambda url, *a, **k: {"token_endpoint": f"{url}/token", "resource": url})
    monkeypatch.setattr(oauth, "device_login", lambda meta, say, client_id=None: tokens())
    return asked


def test_the_client_signs_in_as_the_article_does(door):
    c = Client.login(endpoint=URL, session="riemann-1", context="personal", client_id="risen-learning-personal")
    assert c.session == "riemann-1" and c.context == "personal"
    assert c._tokens.access == "a1", "the article reads the private attribute `_tokens.access`"
    again = no_real_keychain.signed_client(token="a1", endpoint=URL, session="riemann-1", context="personal")
    assert again.session == "riemann-1" and again.context == "personal"


def test_renewed_is_importable_and_renews(monkeypatch):
    from risen_learning.oauth import renewed

    monkeypatch.setattr(oauth, "_json", lambda url, form: {"access_token": "a2", "token_type": "Bearer"})
    fresh = renewed(tokens())
    assert fresh.access == "a2" and fresh.refresh == "r1", "the refresh token is kept when none is given back"


def test_the_receipt_is_verified_by_a_write(door):
    c = no_real_keychain.signed_client(token="a1", endpoint=URL, session="riemann-1", context="personal")
    c.write({"context": "personal", "type": "verify", "receipt": {"version": 4}})
    tool, args = door[-1]
    assert tool == risen_learning.TOOLS["write"]
    assert json.loads(args["content"]) == {"context": "personal", "type": "verify", "receipt": {"version": 4}}


RUN = "r1"


@pytest.fixture
def trail_door(tmp_path, monkeypatch):
    """The engine's door for a trail, answered here as `engine_door.py`'s Hands read it; the trails are held in
    `tmp_path`, the secure store is a stand-in."""
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    fake_keyring({})
    asked, aimer = [], _lane_aimer()
    words = {"codes": {"results": "sure"}, "acts": 100, "fingerprint": "p1"}

    def request(self, req, session=None):
        asked.append(req)
        kind = req["type"]
        if kind == "write":
            return {**words, "aimer": aimer, "tag": "t"}
        if kind == "read" and ("drop" in req or "add" in req):
            return {**words, "after": {"results": "to_see"}, "emerged": []}
        if kind == "decide" and "receipt" in req:
            return {"verified": True, "reason": None, "signer_id": "k", "signer_is_engine_in_service": True, "seal": "p1", "outcomes": []}
        if kind == "decide":
            return {"state": "served", "receipt": {"version": 5, "kid": "k"}, "public": "ab" * 32}
        if kind == "deliberate":
            return {"state": "served" if req["trail"].startswith("honest") else "differs"}
        return words

    monkeypatch.setattr(Client, "request", request)
    held = engine_boundary(lambda req: request(None, req))  # a held gesture: the held wire, then the same door
    monkeypatch.setattr(Client, "_request_held", lambda self, req, wire, session=None: held(req, wire, session))
    return asked


def test_the_door_signs_in_once_then_finds_the_kept_sign_in(monkeypatch):
    """`engine_door.client`: `Client.login(session=…)`, no endpoint, no client id; the second Hand finds the first's
    sign-in kept, and is asked nothing."""
    fake_keyring({})
    monkeypatch.setattr(oauth, "discover", lambda url, *a, **k: {"token_endpoint": f"{url}/token", "resource": url})
    monkeypatch.setattr(oauth, "device_login", lambda meta, say, client_id=None: tokens())
    first = Client.login(session=f"riemann-{RUN}", say=lambda *_: None)
    assert first.session == f"riemann-{RUN}" and first._tokens.access == "a1"

    def asked_again(*a, **k):
        raise AssertionError("the kept sign-in serves the next Hand")

    monkeypatch.setattr(oauth, "device_login", asked_again)
    again = Client.login(session=f"riemann-{RUN}")
    assert again._tokens.access == "a1"


def test_the_three_hands_and_the_verifier(trail_door):
    c = no_real_keychain.signed_client(token="a1", session=f"riemann-{RUN}")
    honest, altered = c.trail(f"honest-{RUN}"), c.trail(f"altered-{RUN}")
    # 1_First_Hand/write.py
    for n in range(3):
        honest.write(outcome=1)
        altered.write(outcome=-1 if n == 1 else 1)
    # 2_Second_Hand/decide.py
    t = honest.decide()
    receipt = t["receipt"]
    assert (receipt.get("kid"), receipt.get("version")) == ("k", 5), "the receipt is read as a dict"
    r = honest.read()
    assert {"codes": r.codes, "acts": r.acts, "fingerprint": r.fingerprint} == {"codes": {"results": "sure"}, "acts": 100,
                                                                               "fingerprint": "p1"}
    # 3_Third_Hand/read_and_deliberate.py
    keep_5 = honest.read(omissions=range(0, 95))
    add_12 = altered.read(hypothesis=[1] * 12)
    assert (keep_5.after, keep_5.acts) == ({"results": "to_see"}, 100) and add_12.after == {"results": "to_see"}
    assert honest.deliberate(fingerprint=r.fingerprint, acts=r.acts) == "served"
    assert altered.deliberate(fingerprint=r.fingerprint, acts=r.acts) == "differs"
    # 2_Second_Hand/verify_sdk.py
    a = c.trail("riemann-verify").decide(receipt=receipt)
    assert "refused" not in a and a.get("verified") is True and a.get("signer_is_engine_in_service") is True
    kinds = [q["type"] for q in trail_door]
    assert kinds == ["write"] * 6 + ["decide", "read", "read", "read", "deliberate", "deliberate", "decide"]
    assert trail_door[8]["drop"] == list(range(0, 95)) and trail_door[9]["add"] == [{"outcome": 1}] * 12
    for q in trail_door:
        assert not {"verb_id", "idea", "token"} & set(q), "a trail names no Verb, no Idea"


def test_the_errors_the_door_catches(trail_door):
    """`engine_door.run`: without a secure store, `RisenLearningError` with the code `SECURE_STORE_UNAVAILABLE`, and
    nothing sent; `LoginError` is importable from `risen_learning.oauth`."""
    assert issubclass(LoginError, Exception)
    fake_keyring(None)
    with pytest.raises((RisenLearningError, LoginError)) as e:
        no_real_keychain.signed_client(token="a1", session=f"riemann-{RUN}").trail(f"honest-{RUN}").read()
    assert getattr(e.value, "code", None) == "SECURE_STORE_UNAVAILABLE" and trail_door == []
