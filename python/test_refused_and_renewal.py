"""two defects the bench met through the door, and their fixes. No network.

- A school's refusal carries its HTTP status (`{"refused": "SCHOOL_RATE", "status": 429}`): it is raised by its name,
  never read as an answer (a decide refused that way was a KeyError on `codes`).
- Two threads of one process that meet the same expired token renew it once: the refresh token is single-use, and a
  second renewal was refused (« the session ended: Client.login() again »). So do two `Client`s of one kept sign-in
  (the lock is per door and sign-in, for the whole process).
- A token close to its end is renewed before the call: a door that refuses an expired token closes the
  connection on a large body unread, and the client saw a cut, never the 401 that renews.
- A call cut on the wire (TRANSPORT) is never sent again: a Decide may have been recorded."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import threading
import time

import pytest

from risen_learning import Client, RisenLearningError, oauth
from risen_learning.client import _answer


@pytest.mark.parametrize("name, status", [("SCHOOL_RATE", 429), ("SCHOOL_BUSY", 409)])
def test_a_school_refusal_is_raised_by_its_name(name, status):
    with pytest.raises(RisenLearningError) as e:
        _answer({"type": "answer", "reply_to": 3, "refused": name, "status": status})
    assert e.value.code == name and str(status) in e.value.message


def test_a_refusal_alone_keeps_its_words_and_an_answer_is_never_raised():
    with pytest.raises(RisenLearningError) as e:
        _answer({"refused": "LANE_NOT_YOURS"})
    assert e.value.code == "LANE_NOT_YOURS" and e.value.message == "the door refuses this lane"
    assert _answer({"refused": "LANE_NOT_YOURS"}, named=False) == {"refused": "LANE_NOT_YOURS"}
    answered = {"codes": {}, "acts": 1, "fingerprint": "p", "refused": "x"}
    assert _answer(answered) == answered


def test_two_threads_on_an_expired_token_renew_it_once(monkeypatch):
    c = no_real_keychain.signed_client(token="old", endpoint="http://127.0.0.1:1", context="personal")
    c._tokens = oauth.Tokens("old", "r1", "risen-learning-personal", "http://127.0.0.1:1/token")
    valid = {"refresh": "r1", "renewals": 0}

    def renewed(tokens):  # the issuer: a refresh token serves once, then it is spent
        time.sleep(0.1)
        if tokens.refresh != valid["refresh"]:
            raise oauth.LoginError("refresh token already used")
        valid["refresh"], valid["renewals"] = "r2", valid["renewals"] + 1
        return oauth.Tokens("new", "r2", tokens.client_id, tokens.token_endpoint)

    def wire(tool, arguments):
        if c._t.access_token == "old":
            time.sleep(0.05)  # both threads are in flight on the old token
            raise RisenLearningError("UNAUTHORIZED", "401")
        return {"content": [{"type": "text", "text": "{}"}]}

    monkeypatch.setattr(oauth, "renewed", renewed)
    monkeypatch.setattr(c, "_wire", wire)
    monkeypatch.setattr(c, "_keep_token", lambda: None)
    errors = []

    def call():
        try:
            c._call_once("blackboard_write", {})
        except Exception as exc:  # noqa: BLE001 — collected and asserted
            errors.append(exc)

    threads = [threading.Thread(target=call) for _ in range(2)]
    for t in threads:
        t.start()
    for t in threads:
        t.join(10)
    assert errors == [] and valid["renewals"] == 1 and c._t.access_token == "new"


def _jwt(exp: float) -> str:
    part = lambda d: base64.urlsafe_b64encode(json.dumps(d).encode()).rstrip(b"=").decode()  # noqa: E731
    return f"{part({'alg': 'EdDSA'})}.{part({'exp': exp})}.sig"


def _issuer(start: str):
    state = {"refresh": "r1", "renewals": 0, "kept": None}

    def renewed(tokens):
        time.sleep(0.05)
        if tokens.refresh != state["refresh"]:
            raise oauth.LoginError("refresh token already used")
        fresh = oauth.Tokens(_jwt(time.time() + 3600), "r2", tokens.client_id, tokens.token_endpoint)
        state.update(refresh="r2", renewals=state["renewals"] + 1, kept=fresh)
        return fresh

    return state, renewed


def test_a_token_near_its_end_is_renewed_before_the_call(monkeypatch):
    near = _jwt(time.time() + 3)
    c = no_real_keychain.signed_client(token=near, endpoint="http://127.0.0.1:1", context="personal")
    c._tokens = oauth.Tokens(near, "r1", "risen-learning-personal", "http://127.0.0.1:1/token")
    state, renewed = _issuer(near)
    carried = []
    monkeypatch.setattr(oauth, "renewed", renewed)
    monkeypatch.setattr(c, "_keep_token", lambda: None)
    monkeypatch.setattr(c, "_wire", lambda tool, a: carried.append(c._t.access_token) or {"content": []})
    c._call_once("blackboard.write", {})
    assert state["renewals"] == 1 and carried == [state["kept"].access], "the call carried the renewed token"
    c._call_once("blackboard.write", {})
    assert state["renewals"] == 1, "a token far from its end is not renewed again"


@pytest.mark.parametrize("token", ["opaque-token", "a.b.c", _jwt(time.time() + 3600)])
def test_no_early_renewal_without_a_near_exp(monkeypatch, token):
    c = no_real_keychain.signed_client(token=token, endpoint="http://127.0.0.1:1", context="personal")
    c._tokens = oauth.Tokens(token, "r1", "risen-learning-personal", "http://127.0.0.1:1/token")
    monkeypatch.setattr(oauth, "renewed", lambda t: pytest.fail("renewed early"))
    monkeypatch.setattr(c, "_wire", lambda tool, a: {"content": []})
    c._call_once("blackboard.write", {})


def test_two_clients_of_one_sign_in_renew_it_once(monkeypatch):
    from risen_learning import kept_sign_in

    state, renewed = _issuer("old")
    clients = []
    for _ in range(2):
        c = no_real_keychain.signed_client(token="old", endpoint="http://127.0.0.1:2", context="personal")
        c._tokens = oauth.Tokens("old", "r1", "risen-learning-personal", "http://127.0.0.1:2/token")
        clients.append(c)

        def wire(tool, arguments, c=c):
            if c._t.access_token == "old":
                time.sleep(0.05)
                raise RisenLearningError("UNAUTHORIZED", "401")
            return {"content": []}

        monkeypatch.setattr(c, "_wire", wire)
        monkeypatch.setattr(c, "_keep_token", lambda: None)
    monkeypatch.setattr(oauth, "renewed", renewed)
    monkeypatch.setattr(kept_sign_in, "fresher",  # the kept sign-in: what the other client renewed, if it did
                        lambda endpoint, current: state["kept"] if state["kept"] and state["kept"].refresh != current.refresh else None)
    errors = []

    def call(c):
        try:
            c._call_once("blackboard.write", {})
        except Exception as exc:  # noqa: BLE001 — collected and asserted
            errors.append(exc)

    threads = [threading.Thread(target=call, args=(c,)) for c in clients]
    for t in threads:
        t.start()
    for t in threads:
        t.join(10)
    assert errors == [] and state["renewals"] == 1
    assert all(c._t.access_token == state["kept"].access for c in clients)


def test_a_cut_on_the_wire_is_never_sent_again(monkeypatch):
    c = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal", max_waits=8)
    sent = []

    def wire(tool, arguments):
        sent.append(tool)
        raise RisenLearningError("TRANSPORT", "the connection ended before a response was received")

    monkeypatch.setattr(c, "_wire", wire)
    with pytest.raises(RisenLearningError) as e:
        c.call("blackboard.write", content="decide")
    assert e.value.code == "TRANSPORT" and sent == ["blackboard.write"]
