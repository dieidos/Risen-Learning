"""`RISEN_LEARNING_URL`, the SDK's one setting for another door, and what follows the door:
the address checked before any call, the server's addresses on its issuer's origin, a kept sign-in that never goes to
another door, the door said with the code, the at-rest secret and the held paths' folder per door. A stand-in secure store
(a dict that records every read and write) and a stand-in door on the loopback; no network.

    python -m pytest test_door_setting.py
"""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import hashlib
import json
import threading
import urllib.parse
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from risen_learning import Client, held_lanes, kept_sign_in, oauth
from risen_learning.client import DEFAULT_ENDPOINT, door
from test_held_lanes import engine_boundary, fake_keyring


class SpyStore(dict):
    """A secure store that records every account read or written."""

    def __init__(self):
        super().__init__()
        self.touched = []

    def get(self, k, default=None):
        self.touched.append(("read", k))
        return super().get(k, default)

    def __setitem__(self, k, v):
        self.touched.append(("write", k))
        super().__setitem__(k, v)


def _door(foreign_token_endpoint: bool = False):
    """A stand-in door and authorisation server on one loopback origin: the device grant answers `bench-at` at once."""
    seen = {"auth": [], "paths": []}

    class H(BaseHTTPRequestHandler):
        def _send(self, status, body, headers=None):
            data = json.dumps(body).encode()
            self.send_response(status)
            for k, v in (headers or {}).items():
                self.send_header(k, v)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def _note(self):
            seen["auth"].append(self.headers.get("Authorization"))
            seen["paths"].append(self.path)

        def do_GET(self):  # noqa: N802
            self._note()
            base = f"http://127.0.0.1:{self.server.server_address[1]}"
            if self.path == "/.well-known/oauth-protected-resource":
                return self._send(200, {"resource": f"{base}/mcp", "authorization_servers": [base]})
            if self.path == "/.well-known/oauth-authorization-server":
                token = "https://elsewhere.test/token" if foreign_token_endpoint else f"{base}/token"
                return self._send(200, {"issuer": base, "token_endpoint": token,
                                        "device_authorization_endpoint": f"{base}/device_authorization"})
            return self._send(404, {})

        def do_POST(self):  # noqa: N802
            self._note()
            raw = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
            if self.path == "/device_authorization":
                return self._send(200, {"device_code": "d", "user_code": "BCDF-GHJK", "interval": 0, "expires_in": 60,
                                        "verification_uri": "http://127.0.0.1/device"})
            if self.path == "/token":
                return self._send(200, {"access_token": "bench-at", "token_type": "Bearer"})
            if self.path == "/mcp":
                body = json.loads(raw)
                if self.headers.get("Authorization") != "Bearer bench-at":
                    return self._send(401, {"error": "invalid_token"})
                if body.get("method") == "initialize":
                    return self._send(200, {"jsonrpc": "2.0", "id": body["id"], "result": {}}, {"mcp-session-id": "s"})
                if body.get("method") == "tools/call":
                    text = json.dumps({"entries": [], "count": 0})
                    return self._send(200, {"jsonrpc": "2.0", "id": body["id"],
                                            "result": {"content": [{"type": "text", "text": text}]}})
                return self._send(202, {})
            return self._send(404, {})

        def log_message(self, *_a):
            pass

    srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, f"http://127.0.0.1:{srv.server_address[1]}", seen


# ── (a) the address, checked before any call ─────────────────────────────────────────────────────────────────────

@pytest.mark.parametrize("url", ["http://localhost:18835", "http://example.test", "ftp://127.0.0.1:1",
                                 "https://u:p@example.test", "https://example.test/mcp", "https://example.test/?a=1",
                                 "https://example.test/#x", "http://127.0.0.2:1", "not an address", "http://[::1"])
def test_a_a_door_not_https_nor_the_loopback_in_digits_is_refused_by_name(monkeypatch, url):
    monkeypatch.setenv("RISEN_LEARNING_URL", url)
    with pytest.raises(oauth.LoginError) as e:
        Client()
    assert e.value.code == "DOOR_REFUSED"


@pytest.mark.parametrize("url,origin", [("https://Staging.Example.test/", "https://staging.example.test"),
                                        ("https://example.test:443", "https://example.test"),
                                        ("http://127.0.0.1:18835", "http://127.0.0.1:18835"),
                                        ("http://[::1]:18835/", "http://[::1]:18835")])
def test_a_https_or_the_loopback_in_digits_is_the_door(monkeypatch, url, origin):
    monkeypatch.setenv("RISEN_LEARNING_URL", url)
    assert door() == origin and Client()._endpoint == origin


def test_a_unset_or_given_the_door_is_unchanged(monkeypatch):
    monkeypatch.delenv("RISEN_LEARNING_URL", raising=False)
    assert door() == DEFAULT_ENDPOINT
    monkeypatch.setenv("RISEN_LEARNING_URL", "http://127.0.0.1:1")
    assert door("https://given.example.test") == "https://given.example.test"  # an `endpoint` given wins


def test_a_refused_before_any_call(monkeypatch):
    srv, url, seen = _door()
    try:
        monkeypatch.setenv("RISEN_LEARNING_URL", url.replace("127.0.0.1", "localhost"))
        with pytest.raises(oauth.LoginError):
            Client.login(say=lambda _l: None)
        assert seen["paths"] == []
    finally:
        srv.shutdown()


# ── (b) the server's addresses on its issuer's origin ───────────────────────────────────────────────────────────

def test_b_a_token_endpoint_on_another_origin_is_refused():
    srv, url, _ = _door(foreign_token_endpoint=True)
    try:
        with pytest.raises(oauth.LoginError) as e:
            oauth.discover(url)
        assert e.value.code == "DISCOVERY"
    finally:
        srv.shutdown()


# ── (c) a kept sign-in never goes to another door; (d) the door said with the code ────────────────────────────────

def test_c_d_the_kept_sign_in_of_ai_dieidos_never_reaches_the_variable_s_door(monkeypatch):
    store = SpyStore()
    fake_keyring(store)
    real = ("risen-learning", kept_sign_in.account(DEFAULT_ENDPOINT, oauth.DEFAULT_CLIENT_ID))
    dict.__setitem__(store, real, json.dumps({"access": "real-at", "refresh": "real-rt",
                                              "client_id": oauth.DEFAULT_CLIENT_ID}))
    srv, url, seen = _door()
    try:
        monkeypatch.setenv("RISEN_LEARNING_URL", url)
        said = []
        c = Client.login(say=said.append)
        c.read()
        assert said[0] == f"service: {url}" and any("BCDF-GHJK" in s for s in said)
        assert c._tokens.access == "bench-at"
        assert not any(a and "real" in a for a in seen["auth"])
        assert all(k != real for _op, k in store.touched)  # ai.dieidos.io's entry neither read nor written
        assert dict.get(store, real) and "real-at" in dict.get(store, real)
    finally:
        srv.shutdown()


def test_d_the_default_door_says_no_door_line(monkeypatch):
    monkeypatch.delenv("RISEN_LEARNING_URL", raising=False)
    said = []
    monkeypatch.setattr(oauth, "discover", lambda url: {"token_endpoint": f"{url}/token", "resource": url})
    monkeypatch.setattr(oauth, "device_login", lambda meta, say, **k: oauth.Tokens("at", None, "c", "t", None))
    Client.login(say=said.append)
    assert not any(s.startswith("service:") for s in said)


# ── (f) one normalisation ──────────────────────────────────────────────────────────────────────────────────────

def test_f_the_sign_in_entry_of_ai_dieidos_keeps_its_name():
    old = "sign-in-v1:" + hashlib.sha256(f"https://ai.dieidos.io\0{oauth.DEFAULT_CLIENT_ID}".encode()).hexdigest()[:32]
    assert kept_sign_in.account("https://ai.dieidos.io", oauth.DEFAULT_CLIENT_ID) == old
    assert kept_sign_in.account("https://ai.dieidos.io/", oauth.DEFAULT_CLIENT_ID) == old
    assert kept_sign_in.account("https://AI.dieidos.io:443", oauth.DEFAULT_CLIENT_ID) == old


# ── (g) a held path's file is the door's own: same session, token and Idea under another door never open it ──────

def test_g_a_held_path_under_another_door_never_loads_the_first_door_s_file(monkeypatch, tmp_path):
    fake_keyring({})
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    a = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:18835", context="personal")
    b = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:18836", context="personal")
    asked = []
    aimer = base64.b64encode(b"x").decode()

    def answer(self, req, session=None):
        asked.append(req)
        return {"codes": {"trail": "silence"}, "acts": 1, "fingerprint": "p", "aimer": aimer, "tag": "t"}

    crossed = []
    held = engine_boundary(lambda req: answer(None, req), crossed)
    monkeypatch.setattr(Client, "_request_held", lambda self, req, wire, session=None: held(req, wire, session))
    a.trail("t").write(outcome=1)
    k = held_lanes.key()
    assert held_lanes.place(k, a.trail("t")) != held_lanes.place(k, b.trail("t"))
    b.trail("t").write(outcome=1)
    assert crossed[-1][1] is None and "tag" not in crossed[-1][0]  # door B sent no bytes of door A's path: a new path there
    assert len(list((tmp_path / "lanes").glob("*.lane"))) == 2


def test_main_cli_refuses_a_bad_variable(monkeypatch, capsys):
    from risen_learning.__main__ import main

    monkeypatch.setenv("RISEN_LEARNING_URL", "http://example.test")
    assert main(["logout"]) == 1 and "DOOR_REFUSED" in capsys.readouterr().err
    _ = urllib.parse  # noqa: F841


def test_the_vector_s_held_paths_are_named_by_door():
    v = json.load(open(Path(__file__).parents[1] / "vectors" / "door-origin-v1.json", encoding="utf-8"))
    k = "11" * 32
    names = {c: held_lanes.place(k, no_real_keychain.signed_client(token="t", endpoint=c, context="personal").trail("t"))
             for c in v["held_lanes"]["endpoints"]}
    assert len(set(names.values())) == len(names)


# ── Security's A, B, C: an endpoint given checked alike, the server's scheme, an ASCII host ─────────────────────────

@pytest.mark.parametrize("url", ["http://localhost:18835", "http://example.test", "https://u:p@example.test",
                                 "https://example.test/other", "https://bücher.example", "http://127.1:1"])
def test_a_an_endpoint_given_is_checked_like_the_variable(url):
    with pytest.raises(oauth.LoginError) as e:
        no_real_keychain.signed_client(token="t", endpoint=url)
    assert e.value.code == "DOOR_REFUSED"


def test_a_an_endpoint_given_may_name_mcp():
    assert door("https://example.test/mcp") == "https://example.test/mcp"
    assert door("http://127.0.0.1:18835") == "http://127.0.0.1:18835"


def test_b_an_https_door_naming_an_http_server_is_refused(monkeypatch):
    asked = []

    def fake(url, discovery=False):
        asked.append(url)
        if url.endswith("oauth-protected-resource"):
            return {"resource": "https://door.example.test/mcp", "authorization_servers": ["http://door.example.test"]}
        return {"issuer": "http://door.example.test", "token_endpoint": "http://door.example.test/token"}

    monkeypatch.setattr(oauth, "_json", fake)
    with pytest.raises(oauth.LoginError) as e:
        oauth.discover("https://door.example.test")
    assert e.value.code == "DISCOVERY"
    assert not any(u.startswith("http://") for u in asked)  # refused before any call to that server


def test_c_a_host_not_in_ascii_is_refused(monkeypatch):
    monkeypatch.setenv("RISEN_LEARNING_URL", "https://bücher.example")
    with pytest.raises(oauth.LoginError) as e:
        door()
    assert e.value.code == "DOOR_REFUSED"
