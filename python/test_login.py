"""`Client.login` — the same OAuth as the connector of mcp.dieidos.io (« un seul écosystème »), against a
stand-in authorisation server built on its contract: discovery (RFC 9728, 8414), the fixed public client (never a
registration, RFC 7591, from the terminal), the device grant (RFC 8628) and the browser on the local loopback (RFC 8252, PKCE S256), the refresh on a 401. No network."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import hashlib
import json
import os
import sys
import threading
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import tempfile

# as `conftest.py` does for pytest: no real post of this computer, and a stand-in secure store, never the real one
os.environ["DIEIDOS_DESKTOP_CONFIG"] = os.path.join(tempfile.gettempdir(), "risen-learning-tests-no-post", "desktop.json")
from test_held_lanes import fake_keyring  # noqa: E402

KEYCHAIN: dict = {}
KEYCHAIN_KEY = lambda account: ("risen-learning:" + account, account)  # noqa: E731
fake_keyring(KEYCHAIN)

from risen_learning import Client, RisenLearningError
from risen_learning import oauth

# (O6) — the guard: no test opens this computer's browser; the system's opener only records here
SYSTEM_OPENED: list = []
oauth._system_open = SYSTEM_OPENED.append


def _server():
    # the SDK's public client, registered once (`risen-learning-personal`): any port of the loopback, and the code
    state = {"polls": 0, "codes": {}, "clients": {oauth.DEFAULT_CLIENT_ID: ["loopback", oauth.DEVICE_GRANT]},
             "registrations": 0, "refreshed": 0, "calls": [], "resource_sent": {}, "rotate": True}

    class H(BaseHTTPRequestHandler):
        def _send(self, status, body, headers=None):
            data = json.dumps(body).encode() if body is not None else b""
            self.send_response(status)
            for k, v in (headers or {}).items():
                self.send_header(k, v)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def _form(self):
            n = int(self.headers.get("Content-Length") or 0)
            raw = self.rfile.read(n).decode()
            if self.headers.get("Content-Type", "").startswith("application/json"):
                return json.loads(raw)
            return {k: v[0] for k, v in urllib.parse.parse_qs(raw).items()}

        def do_GET(self):  # noqa: N802
            u = urllib.parse.urlsplit(self.path)
            base = f"http://127.0.0.1:{self.server.server_address[1]}"
            if u.path.startswith("/moved/"):  # where a redirection would lead: valid metadata, never to be read
                state["moved_hits"] = state.get("moved_hits", 0) + 1
                u = urllib.parse.urlsplit(u.path[len("/moved"):])
            elif u.path.lstrip("/") == state.get("redirect", "-"):
                return self._send(302, None, {"Location": f"{base}/moved{u.path}"})
            if u.path == "/.well-known/oauth-protected-resource":
                return self._send(200, {"resource": state.get("resource_override", f"{base}/mcp"),
                                        "authorization_servers": [base]})
            if u.path == "/.well-known/oauth-authorization-server":
                return self._send(200, {"issuer": state.get("issuer_override", base), "authorization_endpoint": f"{base}/oauth/authorize",
                                        "token_endpoint": f"{base}/oauth/token", "registration_endpoint": f"{base}/oauth/register",
                                        "device_authorization_endpoint": f"{base}/oauth/device_authorization"})
            if u.path == "/oauth/authorize":  # the person consents at once: the code goes back to the loopback
                q = {k: v[0] for k, v in urllib.parse.parse_qs(u.query).items()}
                allowed = state["clients"][q["client_id"]]  # a fixed client: any port of the loopback (RFC 8252 §7.3)
                assert (q["redirect_uri"] in allowed or ("loopback" in allowed and q["redirect_uri"].startswith(
                    "http://127.0.0.1:"))) and q["code_challenge_method"] == "S256"
                state["authorized_by"] = q["client_id"]
                state["codes"]["c1"] = q["code_challenge"]
                state["resource_sent"]["authorize"] = q.get("resource")
                return self._send(302, None, {"Location": f"{q['redirect_uri']}?code=c1&state={q['state']}"})
            return self._send(404, {})

        def do_POST(self):  # noqa: N802
            f = self._form()
            if self.path == "/oauth/register":
                state["registrations"] += 1
                cid = f"cl-{len(state['clients'])}"
                state["clients"][cid] = f["redirect_uris"]
                return self._send(200, {"client_id": cid})
            if self.path == "/oauth/device_authorization":
                assert oauth.DEVICE_GRANT in state["clients"][f["client_id"]]
                state["requested_scope"] = f["scope"]
                state["resource_sent"]["device_authorization"] = f.get("resource")
                return self._send(200, {"device_code": "dev-1", "user_code": "BCDF-GHJK", "interval": 0,
                                        "verification_uri": "https://as/oauth/device", "expires_in": 60,
                                        "verification_uri_complete": state.get("page", "https://as/oauth/device?user_code=BCDFGHJK")})
            if self.path == "/oauth/token":
                g = f["grant_type"]
                state["resource_sent"][g] = f.get("resource")
                if g == oauth.DEVICE_GRANT:
                    state["polls"] += 1
                    if state["polls"] == 1:
                        return self._send(400, {"error": "authorization_pending"})
                    if state["polls"] == 2:
                        return self._send(400, {"error": "slow_down"})
                    return self._send(200, {"access_token": "at-device", "refresh_token": "rt-1", "token_type": "Bearer"})
                if g == "authorization_code":
                    chal = base64.urlsafe_b64encode(hashlib.sha256(f["code_verifier"].encode()).digest()).rstrip(b"=").decode()
                    if state["codes"].pop(f["code"], None) != chal:
                        return self._send(400, {"error": "invalid_grant"})
                    return self._send(200, {"access_token": "at-browser", "refresh_token": "rt-2", "token_type": "Bearer"})
                if g == "refresh_token":
                    state["refreshed"] += 1
                    state["refresh_sent"] = f["refresh_token"]
                    rotated = {"refresh_token": "rt-3"} if state["rotate"] else {}
                    return self._send(200, {"access_token": "at-renewed", "token_type": "Bearer", **rotated})
            if self.path == "/mcp":  # the door: 401 to the first token, then a session
                body = f
                state["calls"].append((self.headers.get("Authorization"), body.get("method")))
                if self.headers.get("Authorization") != "Bearer at-renewed":
                    return self._send(401, {"error": "invalid_token"})
                if body.get("method") == "initialize":
                    return self._send(200, {"jsonrpc": "2.0", "id": body["id"], "result": {}}, {"mcp-session-id": "s"})
                if body.get("method") == "tools/call":
                    text = json.dumps({"entries": [], "count": 0})
                    return self._send(200, {"jsonrpc": "2.0", "id": body["id"],
                                            "result": {"content": [{"type": "text", "text": text}]}})
                return self._send(202, None)
            return self._send(404, {})

        def log_message(self, *_a):
            pass

    srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, f"http://127.0.0.1:{srv.server_address[1]}", state


def main() -> int:
    checks = []

    def check(n, ok):
        checks.append((n, bool(ok)))

    os.environ.pop(oauth.CLIENT_ID_ENV, None)
    srv, url, state = _server()
    said = []
    rl = Client.login(url, say=said.append)
    check("by default, the device grant: a code to type, the poll kept and slowed, the tokens",
          rl._tokens.access == "at-device" and state["polls"] == 3 and any("BCDF-GHJK" in l and "user_code=" in l for l in said))
    check("with no client given, none in the environment: the fixed public client, no registration",
          rl._tokens.client_id == "risen-learning-personal" and state["registrations"] == 0)
    # without a post, the sign-in is kept in the secure store, one entry per door and client
    from risen_learning import kept_sign_in

    entry = kept_sign_in.account(url, oauth.DEFAULT_CLIENT_ID)
    check("the sign-in is kept in the keychain, named by no door and no person",
          list(KEYCHAIN) == [KEYCHAIN_KEY(entry)] and url not in entry and "at-device" in KEYCHAIN[KEYCHAIN_KEY(entry)])
    polls = state["polls"]
    again = Client.login(url, say=said.append)
    check("another process signs in by the kept sign-in: nothing asked again",
          again._tokens.access == "at-device" and state["polls"] == polls)
    meta = oauth.discover(url)
    check("a kept sign-in serves no other door, and its own door however written", kept_sign_in.load("http://127.0.0.1:1", oauth.DEFAULT_CLIENT_ID, meta) is None
          and kept_sign_in.load(url + "/", oauth.DEFAULT_CLIENT_ID, meta) is not None)
    import json as _json

    kept_entry = _json.loads(KEYCHAIN[KEYCHAIN_KEY(entry)])
    check("the entry keeps no address: the refresh goes where the door's discovery says",
          sorted(kept_entry) == ["access", "client_id", "refresh"]
          and again._tokens.token_endpoint == f"{url}/oauth/token")
    KEYCHAIN[KEYCHAIN_KEY(entry)] = _json.dumps({**kept_entry, "token_endpoint": "https://elsewhere.test/token"})
    forged = Client.login(url, say=said.append)
    check("an address slipped into the entry is never used", forged._tokens.token_endpoint == f"{url}/oauth/token")
    check("logout erases the kept sign-in", again.logout() is True and not KEYCHAIN)
    import keyring as _kr

    # Windows Credential Manager holds 2,560 bytes (1,280 UTF-16 characters): a stand-in that keeps the same bound
    bounded_set = _kr.set_password

    def bounded(s, a, v):
        if len(v) > 1280:
            raise OSError("CredWrite: the stub received bad data")
        bounded_set(s, a, v)

    _kr.set_password = bounded
    long = oauth.Tokens("a" * 1500, "rt-1", oauth.DEFAULT_CLIENT_ID, f"{url}/oauth/token", f"{url}/mcp")
    check("a real-size access token: the refresh token alone is kept, within the bound",
          kept_sign_in.save(url, long) is True and "access" not in _json.loads(KEYCHAIN[KEYCHAIN_KEY(entry)]))
    renewed_before = state["refreshed"]
    short = Client.login(url, say=lambda *_: (_ for _ in ()).throw(AssertionError("asked again")))
    check("then the next sign-in renews it by the refresh token, asks nothing, and keeps the new one",
          short._tokens.access == "at-renewed" and state["refreshed"] == renewed_before + 1
          and "at-renewed" in KEYCHAIN[KEYCHAIN_KEY(entry)])
    check("an entry past the bound even without its access token is not kept",
          kept_sign_in.save(url, oauth.Tokens("a", "r" * 1500, oauth.DEFAULT_CLIENT_ID, "", None)) is False)
    _kr.set_password = bounded_set
    KEYCHAIN.clear()
    state["refreshed"] = renewed_before  # the renewal counted below is the 401's alone

    system_backend = _kr.get_keyring
    _kr.get_keyring = lambda: type("PlaintextKeyring", (), {"__module__": "keyrings.alt.file"})()
    plain_told = []
    plain = Client.login(url, say=plain_told.append)
    check("a keychain that writes a file is no keychain: memory only, said, nothing written",
          plain._tokens is not None and not KEYCHAIN and any("No secure store" in t for t in plain_told))
    _kr.get_keyring = lambda: type("ChainerBackend", (), {"__module__": "keyring.backends.chainer", "backends": [
        system_backend(), type("PlaintextKeyring", (), {"__module__": "keyrings.alt.file"})()]})()
    check("a chain that holds a file keychain is no keychain", kept_sign_in.available() is False)
    _kr.get_keyring = system_backend

    def refused(*_):
        raise RuntimeError("locked")

    kept_set, _kr.set_password = _kr.set_password, refused
    refused_told = []
    Client.login(url, say=refused_told.append)
    check("a keychain that refuses to keep the sign-in: said, memory only",
          any("refused to keep" in t for t in refused_told) and not KEYCHAIN)
    _kr.set_password = kept_set
    state["clients"]["registered-sdk"] = [oauth.DEVICE_GRANT]
    registered_before = set(state["clients"])
    sdk = Client.login(url, device=True, client_id="registered-sdk", say=said.append)
    check("device login can use the SDK registration bound to its audience",
          sdk._tokens.client_id == "registered-sdk" and set(state["clients"]) == registered_before)
    oauth.device_login(oauth.discover(url), say=said.append, sleep=lambda _: None,
                       client_id="registered-sdk", scope="blackboard.read")
    check("a read-only device trial requests a single scope", state["requested_scope"] == "blackboard.read")
    browse = lambda u: urllib.request.urlopen(u).read()  # noqa: E731
    state["clients"]["sdk-env"] = ["loopback", oauth.DEVICE_GRANT]
    state["clients"]["sdk-arg"] = ["loopback"]
    before = set(state["clients"])
    os.environ[oauth.CLIENT_ID_ENV] = "sdk-env"
    try:
        by_env = Client.login(url, device=False, open_url=browse)
        check("RISEN_LEARNING_CLIENT_ID: the browser and the loopback with that client, no registration",
              by_env._tokens.client_id == "sdk-env" and state["authorized_by"] == "sdk-env"
              and set(state["clients"]) == before)
        by_arg = Client.login(url, device=False, client_id="sdk-arg", open_url=browse)
        check("an explicit client_id wins over RISEN_LEARNING_CLIENT_ID, still no registration",
              by_arg._tokens.client_id == "sdk-arg" and state["authorized_by"] == "sdk-arg"
              and set(state["clients"]) == before)
        polls = state["polls"]
        state["polls"] = 2  # granted at the next poll
        by_code = Client.login(url, device=True, say=said.append)
        check("device=True with RISEN_LEARNING_CLIENT_ID: the code grant, that client, no registration",
              by_code._tokens.client_id == "sdk-env" and set(state["clients"]) == before)
        state["polls"] = polls
    finally:
        del os.environ[oauth.CLIENT_ID_ENV]
    check("DEFAULT_CLIENT_ID is the SDK's fixed public client", oauth.DEFAULT_CLIENT_ID == "risen-learning-personal")
    KEYCHAIN.clear()
    rl2 = Client.login(url, device=False, open_url=browse)
    check("device=False: the browser and the loopback, under the fixed public client, no registration",
          rl2._tokens.client_id == oauth.DEFAULT_CLIENT_ID and state["authorized_by"] == oauth.DEFAULT_CLIENT_ID
          and set(state["clients"]) == before and state["registrations"] == 0)
    check("the browser and the loopback: PKCE S256, the code exchanged once", rl2._tokens.access == "at-browser")
    check("the session reads the cabinet's door", rl2.read("tableau") == {"entries": [], "count": 0})
    check("a 401 renews the access token once, by its refresh token",
          state["refreshed"] == 1 and rl2._tokens.access == "at-renewed" and state["calls"][0][0] == "Bearer at-browser")
    check("... and the renewed sign-in is the one kept",
          "at-renewed" in KEYCHAIN[KEYCHAIN_KEY(kept_sign_in.account(url, oauth.DEFAULT_CLIENT_ID))])
    keyed = no_real_keychain.signed_client(token="k", endpoint=url)
    try:
        keyed.read("x")
        refused = False
    except RisenLearningError as e:
        refused = e.code == "UNAUTHORIZED"
    check("a key, not signed in, is refused without a renewal", refused and state["refreshed"] == 1)
    door = f"{url}/mcp"
    sent = state["resource_sent"]
    check("RFC 8707: the resource sent to the authorisation, the code, the device grant, its poll and the refresh",
          all(sent.get(k) == door for k in ("authorize", "authorization_code", "device_authorization",
                                             oauth.DEVICE_GRANT, "refresh_token")))
    check("the tokens keep the door's resource", rl2._tokens.resource == door and rl2._tokens.refresh == "rt-3")
    state["rotate"] = False
    kept = oauth.renewed(rl2._tokens)
    check("a refresh with no new refresh token keeps the previous one (tolerant rotation)",
          kept.access == "at-renewed" and kept.refresh == "rt-3" and kept.resource == door)
    again = oauth.renewed(kept)
    check("... and the next refresh still sends it", again.refresh == "rt-3" and state["refresh_sent"] == "rt-3")
    state["rotate"] = True

    def refused_discovery() -> bool:
        try:
            oauth.discover(url)
        except oauth.LoginError as e:
            return e.code == "DISCOVERY"
        return False

    for name, foreign in (("another host", "https://plugin.example.test/mcp"),
                          ("another port", "http://127.0.0.1:1/mcp"), ("another path", f"{url}/other"),
                          ("no resource", "")):
        state["resource_override"] = foreign
        check(f"discovery refuses a foreign resource ({name})", refused_discovery())
    state["resource_override"] = f"{url}/"
    check("discovery accepts the door's root as its resource", oauth.discover(url)["resource"] == f"{url}/")
    del state["resource_override"]
    state["issuer_override"] = "https://auth.example.test"
    check("discovery refuses metadata whose issuer is not the server the door names", refused_discovery())
    del state["issuer_override"]
    opener_before = urllib.request._opener
    for step in (".well-known/oauth-protected-resource", ".well-known/oauth-authorization-server"):
        state["redirect"] = step
        check(f"discovery refuses a redirection (302 at {step})", refused_discovery())
    del state["redirect"]
    check("... and never follows it", state.get("moved_hits", 0) == 0)
    check("discovery leaves the program's urllib opener as it was", urllib.request._opener is opener_before)
    check("discovery accepts direct metadata", oauth.discover(url)["issuer"] == url)
    import contextlib
    import io

    from risen_learning.__main__ import main as cli

    KEYCHAIN.clear()
    out, told = io.StringIO(), []
    with contextlib.redirect_stdout(out):
        code = cli(["login", url], say=told.append)
    check("login writes no token", code == 0 and not out.getvalue())
    told = []
    code = cli(["login", url], say=told.append)
    check("python -m risen_learning login: the kept sign-in found, no code to type",
          code == 0 and told == ["Signed in."] and len(KEYCHAIN) == 1)
    told = []
    code = cli(["logout", url], say=told.append)
    check("python -m risen_learning logout: the kept sign-in erased",
          code == 0 and told == ["Signed out: the kept sign-in is erased."] and not KEYCHAIN)
    KEYCHAIN.clear()
    fake_keyring(None)  # a machine with no keychain: the sign-in stays in memory, and that is said
    told = []
    bare = Client.login(url, say=told.append)
    check("without a keychain, the sign-in stays in memory, said plainly",
          bare._tokens.access == "at-device" and any("No secure store" in t for t in told) and not KEYCHAIN)
    fake_keyring(KEYCHAIN)
    # the same entry in the three SDKs (vectors/kept-sign-in-v1.json)
    import json as _json
    import pathlib

    from risen_learning import kept_sign_in as _k

    vector = _json.loads((pathlib.Path(__file__).parents[1] / "vectors" / "kept-sign-in-v1.json").read_text("utf-8"))
    meta = {"token_endpoint": f"{url}/oauth/token"}
    same = True
    for case in vector["cases"]:
        KEYCHAIN.clear()
        KEYCHAIN[KEYCHAIN_KEY(case["account"])] = case["entry"]
        got = _k.load(case["endpoint"], case["client_id"], meta)
        same &= (_k.account(case["endpoint"], case["client_id"]) == case["account"] and got is not None
                 and [_k.service(case["account"]), case["account"]] == case["keychain"]
                 and (got.access, got.refresh) == (case["access"], case["refresh"]))
    check("the kept entry is the one vector the three SDKs read", same)
    # two processes, one sign-in: the second takes the tokens the first renewed, and renews nothing (a refresh token
    # already turned, replayed, would revoke the whole family at the door)
    KEYCHAIN.clear()
    first = Client.login(url, say=lambda *_: None)
    second = Client.login(url, say=lambda *_: (_ for _ in ()).throw(AssertionError("asked again")))
    first.read("tableau")
    renewed_once = state["refreshed"]
    second.read("tableau")
    check("a second process takes the renewed sign-in from the keychain, renews nothing",
          state["refreshed"] == renewed_once and second._tokens.access == "at-renewed")
    # the device page: said, then opened once, by the opener given, else the system's (the guard here)
    check("O6: no sign-in above opened the system's browser (its page was not the device endpoint's origin)",
          SYSTEM_OPENED == [])
    meta = oauth.discover(url)
    page = f"{url}/oauth/device?user_code=BCDFGHJK"
    events: list = []
    state["page"], state["polls"] = page, 0
    oauth.device_login(meta, say=lambda l: events.append(("say", l)), sleep=lambda _: None,
                       open_url=lambda u: events.append(("open", u)))
    check("O4: the line said first, then the page opened ONCE, across authorization_pending and slow_down",
          [e[0] for e in events] == ["say", "open"] and events[1][1] == page and state["polls"] == 3)
    state["polls"] = 0
    oauth.device_login(meta, say=lambda _: None, sleep=lambda _: None)
    check("no opener given: the system's, once (here the guard records it)", SYSTEM_OPENED == [page])
    SYSTEM_OPENED.clear()
    state["polls"] = 0
    KEYCHAIN.clear()  # no kept sign-in: the device grant runs
    told_noop: list = []
    Client.login(url, say=told_noop.append, open_url=lambda _: None)
    check("O5: an opener that does nothing opens nothing (no variable needed)",
          SYSTEM_OPENED == [] and any("BCDF-GHJK" in t for t in told_noop))
    KEYCHAIN.clear()
    port = url.rsplit(":", 1)[1]
    refused = {
        "http off the loopback": "http://dieidos.io/oauth/device?user_code=BCDFGHJK",
        "another origin (https)": "https://as/oauth/device?user_code=BCDFGHJK",
        "localhost.evil": f"http://localhost.evil:{port}/oauth/device?user_code=BCDFGHJK",
        "user@": f"http://user@127.0.0.1:{port}/oauth/device?user_code=BCDFGHJK",
        "a space": f"{url}/oauth/device?user_code=BCDF GHJK",
        "an unencoded &": f"{url}/oauth/device?user_code=BCDFGHJK&x=1",
        "a quote": f'{url}/oauth/device?user_code="BCDFGHJK',
        "a control character": f"{url}/oauth/device?user_code=BCDF\x07GHJK",
        "another port": f"http://127.0.0.1:{int(port) + 1}/oauth/device?user_code=BCDFGHJK",
    }
    for why, bad in refused.items():
        opened: list = []
        told: list = []
        state["page"], state["polls"] = bad, 0
        oauth.device_login(meta, say=told.append, sleep=lambda _: None, open_url=opened.append)
        check(f"O1/O2: not opened, {why}; the line still said", opened == [] and len(told) == 1 and SYSTEM_OPENED == [])
    state.pop("page")
    check("O1: re-serialised, never passed raw (scheme lower-cased, fragment dropped)",
          oauth._openable(f"HTTP://127.0.0.1:{port}/oauth/device?user_code=AB#x", f"{url}/oauth/device_authorization")
          == f"http://127.0.0.1:{port}/oauth/device?user_code=AB")
    saved_env = {k: os.environ.get(k) for k in ("SSH_CONNECTION", "SSH_TTY", "DISPLAY", "WAYLAND_DISPLAY")}
    try:
        for k in saved_env:
            os.environ.pop(k, None)
        os.environ["SSH_CONNECTION"] = "192.0.2.1 22 192.0.2.2 22"
        over_ssh = oauth._has_display()
        os.environ.pop("SSH_CONNECTION")
        if sys.platform not in ("win32", "darwin"):
            os.environ["DISPLAY"] = ":0"
        here = oauth._has_display()
    finally:
        for k, v in saved_env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
    check("O5: no screen over SSH (and none on a Unix without DISPLAY / WAYLAND_DISPLAY); a screen here",
          over_ssh is False and here is True)
    KEYCHAIN.clear()
    srv.shutdown()
    width = max(len(n) for n, _ in checks)
    for n, ok in checks:
        print(f"{'ok ' if ok else 'FAIL'}  {n.ljust(width)}")
    failed = sum(1 for _, ok in checks if not ok)
    print(f"\n{len(checks) - failed}/{len(checks)} checks passed")
    return 1 if failed else 0



def test_each_kept_sign_in_has_a_target_of_its_own_under_winvault_s_moves():
    """Windows' `keyring` (WinVault) keeps the last account of a service at the target named by the service, and moves
    the one before to `<account>@<service>`; it reads `<account>@<service>` first, then the service. A spy that does
    the same: the kept sign-in, under its own service, never moves the at-rest secret kept under `risen-learning`, and
    each lives at the one target the three SDKs read (the service's name)."""
    import types

    from risen_learning import kept_sign_in, oauth

    targets: dict = {}  # target -> (account, value)

    def read(service, account):
        for target in (f"{account}@{service}", service):
            held = targets.get(target)
            if held and held[0] == account:
                return held[1]
        return None

    def write(service, account, value):
        held = targets.get(service)
        if held and held[0] != account:
            targets[f"{held[0]}@{service}"] = held  # WinVault moves the account before
        targets[service] = (account, value)

    def erase(service, account):
        for target in (f"{account}@{service}", service):
            if targets.get(target, (None,))[0] == account:
                del targets[target]
                return
        raise KeyError(account)

    mod = types.ModuleType("keyring")
    mod.get_keyring = lambda: type("WinVaultKeyring", (), {"__module__": "keyring.backends.Windows"})()
    mod.get_password, mod.set_password, mod.delete_password = read, write, erase
    saved = {k: sys.modules.get(k) for k in ("keyring",)}
    sys.modules["keyring"] = mod
    try:
        write("risen-learning", "held-lanes-v1", "at-rest-key")
        tokens = oauth.Tokens("at", "rt", oauth.DEFAULT_CLIENT_ID, "https://ai.dieidos.io/oauth/token")
        assert kept_sign_in.save("https://ai.dieidos.io", tokens)
        name = kept_sign_in.account("https://ai.dieidos.io", oauth.DEFAULT_CLIENT_ID)
        assert targets["risen-learning"] == ("held-lanes-v1", "at-rest-key"), "the at-rest secret is not moved"
        assert targets[f"risen-learning:{name}"][0] == name, "the sign-in at the one target, the service's name"
        assert not any("@" in t for t in targets), "nothing moved to a compound target"
        meta = {"token_endpoint": "https://ai.dieidos.io/oauth/token"}
        assert kept_sign_in.load("https://ai.dieidos.io", oauth.DEFAULT_CLIENT_ID, meta).refresh == "rt"
        assert kept_sign_in.erase("https://ai.dieidos.io", oauth.DEFAULT_CLIENT_ID)
        assert list(targets) == ["risen-learning"], "logout erases the sign-in alone"
    finally:
        for k, v in saved.items():
            if v is None:
                sys.modules.pop(k, None)
            else:
                sys.modules[k] = v


if __name__ == "__main__":
    sys.exit(main())
