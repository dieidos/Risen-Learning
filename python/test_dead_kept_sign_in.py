"""a kept sign-in the door refuses is erased, and nothing else is. No network.

A kept sign-in whose refresh token the door refuses (`invalid_grant`, HTTP 400: unknown, expired, revoked) stayed in
the keychain: every start of a client that says nothing (a game's server) ended on UNAUTHORIZED, until a `logout` by
hand. It is erased now, under the lock, and only while it still holds the token that was sent. A cut, a 5xx,
another refusal or an unreadable answer keep it. The error said does not change. Never the real secure store."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import socket
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from risen_learning import Client, kept_sign_in, oauth

CLIENT = "risen-learning-personal"


class Door:
    """A token endpoint that answers what it is told: (status, body bytes), or None to cut the connection."""

    def __init__(self, answer):
        self.answer, self.seen = answer, []
        door = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                door.seen.append(self.rfile.read(int(self.headers["Content-Length"])).decode())
                if door.answer is None:
                    self.connection.shutdown(socket.SHUT_RDWR)  # a cut: no answer at all
                    return
                status, raw = door.answer
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

            def log_message(self, *a):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.endpoint = f"http://127.0.0.1:{self.server.server_address[1]}"

    def close(self):
        self.server.shutdown()


@pytest.fixture
def chain(monkeypatch, tmp_path):
    store: dict = {}
    no_real_keychain.fake_keyring(store)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    return store


def _keep(store, endpoint, refresh, access=""):
    name = kept_sign_in.account(endpoint, CLIENT)
    store[(kept_sign_in.service(name), name)] = json.dumps({"client_id": CLIENT, "refresh": refresh, "access": access})


def _kept(store, endpoint):
    name = kept_sign_in.account(endpoint, CLIENT)
    raw = store.get((kept_sign_in.service(name), name))
    return json.loads(raw) if raw else None


def _current(endpoint, refresh="r0"):
    return oauth.Tokens("a0", refresh, CLIENT, endpoint + "/token")


REFUSED = (400, b'{"error": "invalid_grant", "error_description": "refresh token unknown"}')


def test_the_door_refusing_the_refresh_token_erases_the_kept_sign_in(chain):
    door = Door(REFUSED)
    _keep(chain, door.endpoint, "r0", "a0")
    with pytest.raises(oauth.LoginError) as e:
        kept_sign_in.renewed_kept(door.endpoint, _current(door.endpoint), oauth.renewed)
    door.close()
    assert e.value.code == "invalid_grant"  # the error said is the door's, as before
    assert _kept(chain, door.endpoint) is None and len(door.seen) == 1


@pytest.mark.parametrize("answer", [
    (503, b'{"error": "temporarily_unavailable"}'),  # the door cannot answer now
    None,  # a cut
    (400, b'{"error": "invalid_client"}'),  # another refusal: not the token's
    (400, b"<html>bad gateway</html>"),  # unreadable
    (401, b'{"error": "invalid_grant"}'),  # invalid_grant without its 400: no refusal
    (200, b'{"error": "invalid_grant"}'),
], ids=["503", "cut", "invalid_client", "unreadable", "401-invalid_grant", "200-invalid_grant"])
def test_anything_but_the_door_s_refusal_keeps_the_kept_sign_in(chain, answer):
    door = Door(answer)
    _keep(chain, door.endpoint, "r0", "a0")
    with pytest.raises(Exception) as e:  # a cut is the transport's own error, as before
        kept_sign_in.renewed_kept(door.endpoint, _current(door.endpoint), oauth.renewed)
    door.close()
    assert not oauth.refused_by_the_door(e.value)
    assert _kept(chain, door.endpoint) == {"client_id": CLIENT, "refresh": "r0", "access": "a0"}


def test_an_entry_another_process_renewed_meanwhile_is_kept(chain):
    endpoint = "https://ai.example.test"
    _keep(chain, endpoint, "r0", "a0")

    def refused_while_another_renews(t):
        assert t.refresh == "r0"
        _keep(chain, endpoint, "r1", "a1")  # another process, past the lock's wait, kept its renewal meanwhile
        raise oauth.LoginError("invalid_grant", "refresh token unknown")

    with pytest.raises(oauth.LoginError):
        kept_sign_in.renewed_kept(endpoint, _current(endpoint), refused_while_another_renews)
    assert _kept(chain, endpoint)["refresh"] == "r1"  # only the entry that holds the token sent


def test_the_token_compared_is_the_one_sent_from_a_fresher_entry(chain):
    endpoint = "https://ai.example.test"
    _keep(chain, endpoint, "r5")  # another process kept a refresh token alone: the renewal starts from it
    sent = []

    def refused(t):
        sent.append(t.refresh)
        raise oauth.LoginError("invalid_grant", "refresh token unknown")

    with pytest.raises(oauth.LoginError):
        kept_sign_in.renewed_kept(endpoint, _current(endpoint), refused)
    assert sent == ["r5"] and _kept(chain, endpoint) is None


def test_without_a_keychain_nothing_is_erased_nor_kept(monkeypatch, tmp_path):
    no_real_keychain.fake_keyring(None)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    door = Door(REFUSED)
    with pytest.raises(oauth.LoginError):
        kept_sign_in.renewed_kept(door.endpoint, _current(door.endpoint), oauth.renewed)
    door.close()  # renewed as it is, nothing to erase


def test_a_sign_in_kept_by_its_refresh_token_alone_and_refused_is_erased_then_asked_anew(chain, monkeypatch):
    monkeypatch.setattr(oauth, "_terminal", lambda stream: stream is sys.stdin)  # a person at the terminal
    door = Door(REFUSED)
    _keep(chain, door.endpoint, "r0")
    monkeypatch.setattr(oauth, "discover", lambda endpoint: {"token_endpoint": door.endpoint + "/token"})
    asked = []

    def device_login(meta, say, client_id=None, **_):
        asked.append(_kept(chain, door.endpoint))  # erased before the new sign-in is asked
        said.append("(the code to type)")
        return oauth.Tokens("a9", "r9", client_id, meta["token_endpoint"])

    said = []
    monkeypatch.setattr(oauth, "device_login", device_login)
    client = Client.login(door.endpoint, say=said.append)
    door.close()
    assert asked == [None] and client._tokens.access == "a9"
    # said before the code to type
    assert said[0] == "The kept sign-in was refused by the door: sign in again." and said[-2] == "(the code to type)"
    assert said[-1].startswith("Kept on this machine:"), "the kept sign-in says what will leave"
    assert _kept(chain, door.endpoint)["refresh"] == "r9"  # the new sign-in, kept
