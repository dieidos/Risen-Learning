"""Signing in — the same OAuth as the connector of mcp.dieidos.io, for the person.

    rl = Client.login()                       # a code to type, by default

Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default; in a browser context,
the browser page, its answer on a local loopback (`device=False`; `--browser` on the command line).

No dependency, as the transport. The door says where its authorisation server is (RFC 9728), the server says its
endpoints (RFC 8414); the client signs in as the SDK's fixed public client (`DEFAULT_CLIENT_ID`, no secret,
registered once — never a registration at each sign-in), then:

- **the device grant** (RFC 8628): a code to type on the dieidos page, then the poll — its interval kept, slowed
  when asked;
- **the browser and the local loopback** (RFC 8252 §7.3, PKCE S256): the consent page opens, the answer comes back
  to `http://127.0.0.1:<port>/callback`.

A web application registers its own public client once (RFC 7591), and signs in with it in the browser; the
terminal SDK never registers.

The tokens stay in the client, never in a file: kept by the post, else the secure store; the access
token rides as the Bearer, and is renewed once by its refresh token when the door says 401.

As the browser client (`web-login.ts`): the door's `resource` must be the door itself (same scheme, host and port;
path empty, `/` or `/mcp`) and the server's `issuer` the one the door names, or discovery is refused (`DISCOVERY`);
discovery follows no redirection (a 3xx is refused, `DISCOVERY`); the `resource` is sent (RFC 8707) to the authorisation, the code exchange, the device grant and the refresh. Rotation,
tolerant: a refresh answer with no new `refresh_token` keeps the previous one.
"""

from __future__ import annotations

import base64
import hashlib
import http.server
import json
import os
import re
import secrets
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Callable

#: The device grant (RFC 8628 §3.4).
DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code"
#: Read & Write alone: Decide & Deliberate are served by the dieidos plugin, in your AI tool.
SCOPES = "blackboard.read blackboard.write"
#: The SDK's own public client (no secret), registered once at the authorisation server: every sign-in of the
#: three SDKs is sent under it, never a registration of the moment.
DEFAULT_CLIENT_ID = "risen-learning-personal"
#: The variable that names a fixed public client, in place of `DEFAULT_CLIENT_ID`.
CLIENT_ID_ENV = "RISEN_LEARNING_CLIENT_ID"


def fixed_client_id(client_id: str | None = None) -> str:
    """The fixed public client to sign in with: `client_id` given, else `RISEN_LEARNING_CLIENT_ID`, else
    `DEFAULT_CLIENT_ID`."""
    return client_id or os.environ.get(CLIENT_ID_ENV) or DEFAULT_CLIENT_ID


class LoginError(RuntimeError):
    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code


@dataclass
class Tokens:
    access: str
    refresh: str | None
    client_id: str
    token_endpoint: str
    resource: str | None = None  # RFC 8707: the door the tokens are for, sent again at the refresh


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """Discovery follows no redirection: a 3xx is refused (`DISCOVERY`), never followed."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):  # noqa: ANN001
        fp.close()
        raise LoginError("DISCOVERY", f"{req.full_url}: redirection refused (HTTP {code})")


#: A local opener for discovery alone — never installed globally (the program's own urllib is left as it is).
_DISCOVERY = urllib.request.build_opener(_NoRedirect())


def _json(url: str, data: dict | None = None, timeout: float = 30.0, *, discovery: bool = False) -> dict:
    from .transport import within_due

    timeout = within_due(timeout)  # within the engine's wait, on its thread; past it, nothing sent
    body = None
    headers = {"Accept": "application/json"}
    if data is not None:
        body = urllib.parse.urlencode(data).encode()
        headers["Content-Type"] = "application/x-www-form-urlencoded"
    open_ = _DISCOVERY.open if discovery else urllib.request.urlopen
    try:
        with open_(urllib.request.Request(url, data=body, headers=headers), timeout=timeout) as r:
            return json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        if discovery and 300 <= e.code < 400:
            raise LoginError("DISCOVERY", f"{url}: redirection refused (HTTP {e.code})") from None
        try:
            return json.loads(e.read() or b"{}") | {"_status": e.code}
        except ValueError:
            raise LoginError("SERVER", f"{url}: HTTP {e.code}") from None


def _origin(url: str) -> tuple:
    u = urllib.parse.urlsplit(url)
    try:
        port = u.port or {"http": 80, "https": 443}.get(u.scheme.lower())
    except ValueError:
        port = None
    return u.scheme.lower(), (u.hostname or "").lower(), port


def _door_resource(door: str, resource: object) -> str:
    """The door's `resource` (RFC 9728), only if it is this door: same origin; path empty, `/` or `/mcp`."""
    if not isinstance(resource, str) or not resource:
        raise LoginError("DISCOVERY", f"{door} names no resource")
    r = urllib.parse.urlsplit(resource)
    if (_origin(resource) != _origin(door) or not r.hostname or r.query or r.fragment or r.username or r.password
            or r.path not in ("", "/", "/mcp")):
        raise LoginError("DISCOVERY", f"the OAuth resource {resource} does not match the selected door {door}")
    return resource


def discover(endpoint: str) -> dict:
    """The authorisation server's metadata, from the door's (RFC 9728, then RFC 8414). No redirection is followed:
    a 3xx at either step is refused (`DISCOVERY`)."""
    base = endpoint.rstrip("/")
    resource = _json(f"{base}/.well-known/oauth-protected-resource", discovery=True)
    audience = _door_resource(base, resource.get("resource"))
    servers = resource.get("authorization_servers") or []
    if not servers:
        raise LoginError("DISCOVERY", f"{base} names no authorisation server")
    _server_scheme(servers[0], base)  # before any call to it
    meta = _json(f"{servers[0].rstrip('/')}/.well-known/oauth-authorization-server", discovery=True)
    if meta.get("issuer") != servers[0]:
        raise LoginError("DISCOVERY", f"unexpected issuer {meta.get('issuer')!r}: the door names {servers[0]}")
    if "token_endpoint" not in meta:
        raise LoginError("DISCOVERY", f"{servers[0]} publishes no token endpoint")
    for name in SERVER_ENDPOINTS:  # every address the server gives is the issuer's own
        if name in meta and _origin(str(meta[name])) != _origin(servers[0]):
            raise LoginError("DISCOVERY", f"{servers[0]} names its {name} on another origin: {meta[name]}")
    return {**meta, "resource": audience}


def _server_scheme(server: str, door: str) -> None:
    """The authorisation server named by the door: https, or http on the loopback in digits only when the door itself
    is there — a device code never goes in clear from an https door."""
    def loopback(url: str) -> bool:
        u = urllib.parse.urlsplit(url)
        return u.scheme == "http" and (u.hostname or "") in ("127.0.0.1", "::1")

    try:
        if urllib.parse.urlsplit(server).scheme == "https" or (loopback(server) and loopback(door)):
            return
    except ValueError:
        pass
    raise LoginError("DISCOVERY", f"{door} names an authorisation server not on https: {server}")


#: The addresses an authorisation server publishes: each must be on the issuer's own origin.
SERVER_ENDPOINTS = ("authorization_endpoint", "token_endpoint", "device_authorization_endpoint",
                    "registration_endpoint", "revocation_endpoint")


def door_origin(endpoint: str) -> str:
    """A door's normalised origin — scheme, host, port (the default port left out) — the one name under which the
    SDK keeps anything for a door: its sign-in, its at-rest secret, its folder of held paths."""
    scheme, host, port = _origin(endpoint)
    if ":" in host:
        host = f"[{host}]"
    default = {"http": 80, "https": 443}.get(scheme)
    return f"{scheme}://{host}" + ("" if port in (None, default) else f":{port}")


def checked_door(url: str, given: bool = False) -> str:
    """A door named by `RISEN_LEARNING_URL`, refused by name before any call (`DOOR_REFUSED`) unless it is https, or
    http on the loopback written in digits (127.0.0.1, [::1]); no credentials, no path, no query, an ASCII host. Its
    origin. `given`: an `endpoint` given in code, under the same rule, `/mcp` allowed as its path; returned as given."""
    if not url.isascii():  # one name for a door in the three SDKs: Node would write the host in punycode
        raise LoginError("DOOR_REFUSED", f"{url!r}: a door is written in ASCII")
    try:
        u = urllib.parse.urlsplit(url)
        host, _ = (u.hostname or ""), u.port
    except ValueError:
        raise LoginError("DOOR_REFUSED", f"{url!r} is not an address") from None
    paths = ("", "/", "/mcp") if given else ("", "/")
    if u.username or u.password or u.path not in paths or "?" in url or "#" in url or not host:
        raise LoginError("DOOR_REFUSED", f"{url!r}: a door is a scheme, a host and a port, nothing else")
    if u.scheme == "https" or (u.scheme == "http" and host in ("127.0.0.1", "::1")):
        return url if given else door_origin(url)
    raise LoginError("DOOR_REFUSED", f"{url!r}: https only (http on 127.0.0.1 or [::1] alone)")


def _with_resource(form: dict, resource: str | None) -> dict:
    return {**form, "resource": resource} if resource else form


def _tokens(meta: dict, client_id: str, answer: dict, previous_refresh: str | None = None) -> Tokens:
    if "access_token" not in answer:
        raise LoginError(str(answer.get("error", "TOKEN")), str(answer.get("error_description", answer)))
    refresh = answer.get("refresh_token")
    if not isinstance(refresh, str) or not refresh:
        refresh = previous_refresh  # rotation, tolerant: no new refresh token, the previous one is kept
    return Tokens(answer["access_token"], refresh, client_id, meta["token_endpoint"], meta.get("resource"))


#: What a page to open never carries unencoded: a quote, a space, a shell's or Windows' separator.
_UNSAFE = set("\"'<>`\\^&|{}")
_LOOPBACK_NAMES = ("127.0.0.1", "::1", "localhost")


def _openable(uri: object, endpoint: str) -> str | None:
    """The device page to open, re-serialised, or None: https, or http on the loopback (O1); no
    credentials, no control character, space, quote or unencoded separator (O1); the origin of the device
    authorisation endpoint (O2)."""
    if not isinstance(uri, str) or not uri or any(c in _UNSAFE or c.isspace() or ord(c) < 32 or ord(c) == 127
                                                     for c in uri):
        return None
    try:
        u = urllib.parse.urlsplit(uri)
        port = u.port
    except ValueError:
        return None
    scheme, host = u.scheme.lower(), (u.hostname or "").lower()
    if u.username is not None or u.password is not None or "@" in u.netloc or not host:
        return None
    if not (scheme == "https" or (scheme == "http" and host in _LOOPBACK_NAMES)):
        return None
    if _origin(uri) != _origin(endpoint):
        return None
    netloc = (f"[{host}]" if ":" in host else host) + ("" if port is None else f":{port}")
    return urllib.parse.urlunsplit((scheme, netloc, u.path, u.query, ""))


def _has_display() -> bool:
    """A screen to open a page on: none over SSH, nor on a Unix without DISPLAY or WAYLAND_DISPLAY."""
    if sys.platform in ("win32", "darwin"):
        return not (os.environ.get("SSH_CONNECTION") or os.environ.get("SSH_TTY"))
    return bool(os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY"))


def _someone_here() -> bool:
    """Someone who can see a code to type: a terminal on stdin or stdout, or a notebook's kernel. A
    stream absent or closed is no terminal. Read from the process alone: nothing outside commands it."""
    return "ipykernel" in sys.modules or _terminal(sys.stdin) or _terminal(sys.stdout)


def _terminal(stream) -> bool:
    """A console, and not the null device: on Windows `isatty` is true for NUL too, so the console is asked itself."""
    try:
        if stream is None or not stream.isatty():
            return False
        if sys.platform != "win32":
            return True
        import ctypes
        import msvcrt

        mode = ctypes.c_uint32()
        handle = msvcrt.get_osfhandle(stream.fileno())
        return bool(ctypes.windll.kernel32.GetConsoleMode(ctypes.c_void_p(handle), ctypes.byref(mode)))  # a 64-bit handle
    except Exception:  # noqa: BLE001 — closed, or no descriptor: no terminal
        return False


def _system_open(url: str) -> None:
    """The system's own browser, in a new tab, no shell, not waited for; a failure changes nothing."""
    if not _has_display():
        return
    try:
        import webbrowser

        webbrowser.open(url, new=2)
    except Exception:  # noqa: BLE001 — the line said before is enough
        pass


def device_login(meta: dict, say: Callable[[str], None] = print, sleep: Callable[[float], None] = time.sleep,
                 *, client_id: str | None = None, scope: str = SCOPES,
                 open_url: Callable[[str], object] | None = None) -> Tokens:
    """RFC 8628: a code to type on the dieidos page, then the poll — its interval kept, slowed when asked. The page is
    said, then opened once: by `open_url` if given, else by the system's browser when there is a screen;
    an opener that does nothing opens nothing."""
    if "device_authorization_endpoint" not in meta:
        raise LoginError("DEVICE", "this authorisation server has no device grant")
    client_id = fixed_client_id(client_id)
    d = _json(meta["device_authorization_endpoint"],
              _with_resource({"client_id": client_id, "scope": scope}, meta.get("resource")))
    if "device_code" not in d:
        raise LoginError(str(d.get("error", "DEVICE")), str(d.get("error_description", d)))
    page = d.get('verification_uri_complete') or d['verification_uri']
    say(f"Open {page} and enter the code {d['user_code']}")
    target = _openable(page, meta["device_authorization_endpoint"])
    if target is not None:  # once, before the wait (O4)
        (open_url or _system_open)(target)
    interval, deadline = int(d.get("interval", 5)), time.monotonic() + int(d.get("expires_in", 600))
    while time.monotonic() < deadline:
        sleep(interval)
        a = _json(meta["token_endpoint"], _with_resource({"grant_type": DEVICE_GRANT, "device_code": d["device_code"],
                                                          "client_id": client_id}, meta.get("resource")))
        if a.get("error") == "authorization_pending":
            continue
        if a.get("error") == "slow_down":
            interval += 5
            continue
        return _tokens(meta, client_id, a)
    raise LoginError("expired_token", "the code was not entered in time: sign in again")


def browser_login(meta: dict, open_url: Callable[[str], object] | None = None, timeout: float = 300.0,
                  *, client_id: str | None = None) -> Tokens:
    """RFC 8252 §7.3: the consent page in the browser, its answer on the local loopback; PKCE S256."""
    return _browser_login(meta, open_url, timeout, client_id, SCOPES)


def _application_scope(client_id, extra):
    if (not isinstance(client_id, str) or not re.fullmatch(r"sdk-[a-zA-Z0-9_-]+", client_id)
            or not isinstance(extra, (tuple, list)) or not 1 <= len(extra) <= 32
            or any(not isinstance(s, str) or not re.fullmatch(r"app\.[a-zA-Z0-9][a-zA-Z0-9._:-]{0,122}", s) for s in extra)):
        raise LoginError("invalid_scope", "Invalid application client or permissions")
    return " ".join(dict.fromkeys([*SCOPES.split(), *extra]))


def _browser_login(meta, open_url, timeout, client_id, scope):
    got: dict = {}

    class Callback(http.server.BaseHTTPRequestHandler):
        def do_GET(self) -> None:  # noqa: N802
            q = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)
            got.update({k: v[0] for k, v in q.items()})
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write("<p>Vous pouvez revenir à votre carnet.</p>".encode())

        def log_message(self, *_a) -> None:
            pass

    srv = http.server.HTTPServer(("127.0.0.1", 0), Callback)
    redirect = f"http://127.0.0.1:{srv.server_address[1]}/callback"
    client_id = fixed_client_id(client_id)
    verifier = secrets.token_urlsafe(48)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    state = secrets.token_urlsafe(16)
    url = meta["authorization_endpoint"] + "?" + urllib.parse.urlencode(_with_resource({
        "client_id": client_id, "redirect_uri": redirect, "response_type": "code", "code_challenge": challenge,
        "code_challenge_method": "S256", "scope": scope, "state": state}, meta.get("resource")))
    worker = threading.Thread(target=srv.handle_request, daemon=True)
    srv.timeout = timeout
    worker.start()
    if open_url is None:
        import webbrowser

        open_url = webbrowser.open
    try:
        open_url(url)
        worker.join(timeout)
    finally:
        srv.server_close()
    if (got.get("state") != state or "error" in got or not got.get("code")
            or (scope != SCOPES and got.get("iss") != meta.get("issuer"))):
        raise LoginError(got.get("error", "access_denied"), "the consent did not come back")
    a = _json(meta["token_endpoint"], _with_resource({"grant_type": "authorization_code", "code": got["code"],
                                                      "redirect_uri": redirect, "client_id": client_id,
                                                      "code_verifier": verifier}, meta.get("resource")), discovery=scope != SCOPES)
    if scope != SCOPES and ("error" in a or "_status" in a or not a.get("access_token")
                            or not isinstance(a.get("scope"), str) or sorted(a["scope"].split(" ")) != sorted(scope.split())
                            or str(a.get("token_type")).lower() != "bearer" or not isinstance(a.get("access_token"), str)):
        raise LoginError("invalid_scope", "Application permissions were not granted")
    return _tokens(meta, client_id, a)


#: The door's refusal of a refresh token (HTTP 400, RFC 6749 § 5.2): unknown, expired, revoked, or its grant withdrawn.
#: Only `renewed` raises it, and only on that 400; the kept sign-in that met it is dead.
REFUSED = "invalid_grant"


def refused_by_the_door(e: BaseException) -> bool:
    """True when the door refused the refresh token itself: never on a cut, a 5xx, a timeout or an unreadable answer."""
    return isinstance(e, LoginError) and e.code == REFUSED


def revoked(meta: dict, client_id: str, refresh: str) -> bool:
    """The sign-in of this refresh token ended at the door (RFC 7009); False when it names no address for it, or refuses."""
    at = meta.get("revocation_endpoint")
    return bool(at) and "_status" not in _json(at, {"token": refresh, "token_type_hint": "refresh_token",
                                                    "client_id": client_id}, timeout=10.0)


def renewed(tokens: Tokens) -> Tokens:
    """The access token renewed by its refresh token — rotated when the server gives a new one, else the previous
    one is kept (tolerant rule, the same as the browser client's)."""
    if not tokens.refresh:
        raise LoginError("UNAUTHORIZED", "the sign-in cannot be renewed: sign in again")
    a = _json(tokens.token_endpoint, _with_resource({"grant_type": "refresh_token", "refresh_token": tokens.refresh,
                                                     "client_id": tokens.client_id}, tokens.resource))
    if a.get("error") == REFUSED and a.get("_status") != 400:
        # `invalid_grant` is the door's refusal only with its 400 (RFC 6749 § 5.2): any other answer is no refusal
        raise LoginError("SERVER", f"{tokens.token_endpoint}: HTTP {a.get('_status', 200)}")
    return _tokens({"token_endpoint": tokens.token_endpoint, "resource": tokens.resource}, tokens.client_id, a,
                   tokens.refresh)
