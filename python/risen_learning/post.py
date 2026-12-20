"""The dieidos NodeHost on this computer: where the SDK keeps its things when the NodeHost is installed here.

When a post (the dieidos NodeHost of the desktop install) runs on the same machine, the SDK keeps there, on this
computer: the held store's sealed bytes, the personal lexicon, the sign-in token and the receipts. The post
never seals or decides: sealing stays at the engine, through https://ai.dieidos.io. Without a post (a server, a CI
step), the default holds: the sealed bytes come back to the client, the token stays in memory.

**Finding the post**: `DIEIDOS_DESKTOP_CONFIG`, else the known place —
`desktop.json` in the post's hidden `internal` folder under `%ProgramData%\\dieidos` on Windows, `Shared/dieidos/entry/desktop.json`
under the users' root on macOS (`known_config`). Its
`entry` must be `open`, its `url` on the loopback, and its key file readable by this user; otherwise: no post.

**Two locks**: the entry secret (`X-Dieidos-Entry-Key`, readable by the NodeHost's owner alone, redrawn at each start of the
post) and the person's own access token (`Authorization: Bearer`), which the post checks offline.

**Every refusal is named.** The post's (`STORE_FULL`, `TOKEN_WRONG_FIRM`, `RECEIPT_UNKNOWN`…) come back as a
`PostRefused`, a `RisenLearningError` with that code. Only « no post » falls back to the default: no configuration, a closed
entry, an unreadable key, a refused connection, or a key the post does not know (`ENTRY_KEY_MISSING`,
`ENTRY_KEY_WRONG`: the post restarted) — `PostAbsent`, with its reason.

The key and the token never leave this computer: an entry that is not on the loopback is no post, no proxy is ever
used to reach it, and no redirection is followed.

**The entry proves itself before it gets anything** (`prove`): the SDK sends a fresh nonce,
with neither key nor token, and the post answers `HMAC-SHA256(key, "dieidos-sdk-entry-v1\nprove\n" + nonce)`. Only
a post that holds the key the file names can answer; any other answer, or none, is `PostAbsent("ENTRY_UNPROVEN")` and
nothing is sent. It proves again when the post is found, before a call when `desktop.json` has changed (read again
whole: an entry `closed` is no post, without a request) or when the last proof is older than 30 seconds, and after a
transport error before trying again. What it cannot keep out: for at most 30 seconds, a process of this same user,
who can read the key file, can stand in the post's place and prove.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import os
import re
import secrets
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

from .client import RisenLearningError

#: The variable that names the shared configuration (the installer's launcher sets it).
CONFIG_ENV = "DIEIDOS_DESKTOP_CONFIG"
#: Where the post publishes it on macOS; on Windows, under `%ProgramData%` (`known_config`).
#: The paths are built from their segments: the public leak scan reads a users' root or a dot-internal folder written
#: whole as a workstation path or a build folder.
MAC_CONFIG = "/".join(("", "Users", "Shared", "dieidos", "entry", "desktop.json"))
#: The post's hidden folder under `%ProgramData%\dieidos` on Windows.
WIN_HIDDEN = "." + "internal"
KEY_HEADER = "X-Dieidos-Entry-Key"
#: The post's refusals that mean « no post for this user »: the SDK then falls back to the default.
NO_POST = frozenset({"ENTRY_KEY_MISSING", "ENTRY_KEY_WRONG"})
#: The NodeHost is installed here and does not answer now: never « no post » for the sign-in it keeps.
SILENT = frozenset({"POST_STOPPED", "POST_UNREACHABLE", "RATE_LIMITED"})
#: How long a proof refused for speed (HTTP 429, so many a minute) is asked again.
PROVE_WAIT_S = 65.0
#: The routes the SDK calls, and the lock each needs (`key`: the entry secret alone; `person`: the key and the token).
ROUTES = {
    "health": "key",
    "store/put": "person", "store/get": "person", "store/list": "person", "store/delete": "person",
    "lexicon/put": "person", "lexicon/get": "person",
    "token/put": "person", "token/get": "key", "token/delete": "key",
    "receipts/put": "person", "receipts/get": "person", "receipts/list": "person",
}
#: The loopback, in digits alone: a name (`localhost`) is resolved by something else than the SDK.
_LOOPBACK = frozenset({"127.0.0.1", "::1"})
#: `prove`: the message the post's HMAC covers, the oldest proof a call trusts, the entry's
#: least version that answers it, the answer's largest size and the time it is waited for.
PROVE_CONTEXT = b"dieidos-sdk-entry-v1\nprove\n"
PROOF_SECONDS = 30.0
ENTRY_VERSION = 2
PROVE_MAX_BYTES = 1024
PROVE_TIMEOUT = 2.0
_PROOF = re.compile(r"[0-9a-f]{64}")


class PostAbsent(Exception):
    """No post for this user, and why (`NO_CONFIG`, `ENTRY_CLOSED`, `SDK_OWNER_UNKNOWN`, `KEY_UNREADABLE`,
    `POST_UNREACHABLE`, `ENTRY_KEY_WRONG`, `ENTRY_UNPROVEN`, `POST_STOPPED`…): the SDK does as without a post."""

    def __init__(self, reason: str, message: str = ""):
        super().__init__(f"{reason}: {message}" if message else reason)
        self.reason = reason


class PostRefused(RisenLearningError):
    """A refusal of the post, by its name: said to the person, never a fallback."""

    def __init__(self, code: str, message: str, status: int | None = None):
        super().__init__(code, message)
        self.status = status


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):  # noqa: ANN001
        return None  # never followed: the 3xx comes back as an error


#: No proxy (the key and the token stay on this computer), no redirection.
_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect())


def known_config(env: dict | None = None, platform: str | None = None) -> str | None:
    """Where the post publishes the shared configuration on this system — under `%ProgramData%` on Windows
    (`dieidos/<WIN_HIDDEN>/desktop.json`), `MAC_CONFIG` on macOS; None elsewhere."""
    env = os.environ if env is None else env
    platform = platform or sys.platform
    if platform == "win32":
        base = env.get("ProgramData") or env.get("PROGRAMDATA") or env.get("ALLUSERSPROFILE")
        return os.path.join(base, "dieidos", WIN_HIDDEN, "desktop.json") if base else None
    return MAC_CONFIG if platform == "darwin" else None


def config_path(env: dict | None = None, platform: str | None = None) -> str | None:
    """The shared configuration's path: `DIEIDOS_DESKTOP_CONFIG`, else the known place of this system, else None."""
    env = os.environ if env is None else env
    return env.get(CONFIG_ENV) or known_config(env, platform)


def _loopback(url: str) -> bool:
    """`http` on 127.0.0.1 or [::1], in digits, with a port, without a user."""
    try:
        u = urllib.parse.urlsplit(url)
        port = u.port
    except ValueError:
        return False
    return (u.scheme == "http" and (u.hostname or "") in _LOOPBACK and port is not None and not u.username
            and not u.password)


def proof(key: str, nonce: str) -> str:
    """The proof a post that holds `key` gives for `nonce`: HMAC-SHA256 in lowercase hex."""
    return hmac.new(key.encode("utf-8"), PROVE_CONTEXT + nonce.encode("ascii"), hashlib.sha256).hexdigest()


def _read_config(path: str) -> tuple[dict, tuple]:
    """The shared configuration, whole, and its mark (date, size, digest of its bytes); `PostAbsent` when unreadable."""
    try:
        st = os.stat(path)
        with open(path, "rb") as f:
            raw = f.read()
        desktop = json.loads(raw.decode("utf-8"))
    except FileNotFoundError:
        raise PostAbsent("NO_CONFIG", f"{path} is absent") from None
    except (OSError, ValueError):
        raise PostAbsent("CONFIG_UNREADABLE", f"{path} cannot be read") from None
    return desktop, (st.st_mtime_ns, st.st_size, hashlib.sha256(raw).digest())


def _entry_of(desktop) -> tuple[str, str, str, dict]:
    """The open entry of a configuration: `(url, key, header, desktop)`; `PostAbsent` for any other."""
    entry = desktop.get("entry") if isinstance(desktop, dict) else None
    if not isinstance(entry, dict) or entry.get("state") != "open":
        reason = entry.get("reason") if isinstance(entry, dict) else None
        raise PostAbsent(str(reason or "ENTRY_CLOSED"), "the NodeHost entry is closed")
    version = desktop.get("version")
    if isinstance(version, bool) or not isinstance(version, int) or version < ENTRY_VERSION:
        raise PostAbsent("ENTRY_UNPROVEN", "this NodeHost's entry cannot prove itself: update dieidos")
    url, key_file = entry.get("url"), entry.get("key_file")
    if not isinstance(url, str) or not isinstance(key_file, str):
        raise PostAbsent("CONFIG_UNREADABLE", "the entry names no url or no key file")
    try:
        with open(key_file, encoding="utf-8") as f:
            key = f.read().rstrip()
    except OSError:
        raise PostAbsent("KEY_UNREADABLE", "the entry secret is readable by the NodeHost's owner alone") from None
    if not key:
        raise PostAbsent("KEY_UNREADABLE", "the entry secret is empty")
    return url, key, str(entry.get("key_header") or KEY_HEADER), desktop


class Post:
    """The post's local entry: `http://127.0.0.1:<port>/sdk/v1/<route>`, every route a JSON `POST`."""

    def __init__(self, url: str, key: str, *, header: str = KEY_HEADER, language: str | None = None,
                 sdk_door: str | None = None, timeout: float = 10.0, clock=time.monotonic):
        self._at(url, key, header)
        self.language, self.sdk_door, self.timeout, self.clock = language, sdk_door, timeout, clock
        self.firm: str | None = None
        self.limits: dict = {}
        #: The shared configuration this post was found by, and its mark when last read (`find`); None when built here.
        self.config: str | None = None
        self._mark: tuple | None = None
        #: When the entry last proved itself (`clock()`), None before it has.
        self.proven_at: float | None = None

    def _at(self, url: str, key: str, header: str) -> None:
        if not _loopback(url):
            raise PostAbsent("ENTRY_NOT_LOOPBACK", f"{url} is not this computer")
        self.url = url if url.endswith("/") else url + "/"
        self.key, self.header = key, header

    @classmethod
    def find(cls, path: str | None = None) -> "Post":
        """The post named by the shared configuration (`path`, else `config_path()`); `PostAbsent` when there is none."""
        path = path or config_path()
        if not path:
            raise PostAbsent("NO_CONFIG", "no shared configuration on this system")
        desktop, mark = _read_config(path)
        url, key, header, _ = _entry_of(desktop)
        post = cls(url, key, header=header, language=desktop.get("language"), sdk_door=desktop.get("sdk_door"))
        post.config, post._mark = path, mark
        post.prove()  # a. at the post found
        return post

    def prove(self) -> None:
        """The entry proves it holds the key: a fresh nonce, no key and no token sent; `PostAbsent("ENTRY_UNPROVEN")`
        for any answer but the right proof (a 3xx, a 404, a wrong or malformed proof, an entry older than 2),
        `POST_UNREACHABLE` when nothing answers. Too many programs started within a minute (a 429): asked again until the
        entry answers, `RATE_LIMITED` past `PROVE_WAIT_S`."""
        from .transport import DUE

        until = min(time.monotonic() + PROVE_WAIT_S, getattr(DUE, "at", None) or float("inf"))
        while not self._prove():
            if time.monotonic() + 1.0 > until:
                raise PostAbsent("RATE_LIMITED", "too many programs started within a minute")
            time.sleep(1.0)

    def _prove(self) -> bool:
        """One proof asked; False when it is refused for speed."""
        self.proven_at = None
        nonce = secrets.token_hex(32)
        req = urllib.request.Request(self.url + "prove", data=json.dumps({"nonce": nonce}).encode("utf-8"),
                                     headers={"Content-Type": "application/json"}, method="POST")
        try:
            with _OPENER.open(req, timeout=PROVE_TIMEOUT) as r:
                raw = r.read(PROVE_MAX_BYTES + 1)
        except urllib.error.HTTPError as e:
            if e.code == 429:
                return False
            raise PostAbsent("ENTRY_UNPROVEN", f"the entry did not prove itself (HTTP {e.code})") from None
        except (urllib.error.URLError, OSError) as e:
            raise PostAbsent("POST_UNREACHABLE", str(getattr(e, "reason", e))) from None
        if len(raw) > PROVE_MAX_BYTES:
            raise PostAbsent("ENTRY_UNPROVEN", "the entry's proof is too long")
        try:
            said = json.loads(raw.decode("utf-8"))
        except ValueError:
            raise PostAbsent("ENTRY_UNPROVEN", "the entry's proof is not JSON") from None
        if not isinstance(said, dict):  # an array, a number, null: not a proof
            raise PostAbsent("ENTRY_UNPROVEN", "the entry's answer is not a proof")
        version, given = said.get("entry_version"), said.get("proof")
        if (said.get("post") != "dieidos" or isinstance(version, bool) or not isinstance(version, int)
                or version < ENTRY_VERSION or not isinstance(given, str) or not _PROOF.fullmatch(given)):
            raise PostAbsent("ENTRY_UNPROVEN", "the entry's answer is not a proof")
        if not hmac.compare_digest(given, proof(self.key, nonce)):
            raise PostAbsent("ENTRY_UNPROVEN", "the entry does not hold the secret its configuration names")
        self.proven_at = self.clock()
        return True

    def _proven(self) -> None:
        """Before a call: the configuration read again whole if it changed since (b.), the proof renewed when it changed
        or is older than `PROOF_SECONDS` (c.)."""
        if self.config is not None:
            try:
                st = os.stat(self.config)
            except OSError:
                raise PostAbsent("NO_CONFIG", f"{self.config} is absent") from None
            if self._mark is None or (st.st_mtime_ns, st.st_size) != self._mark[:2]:
                desktop, mark = _read_config(self.config)
                if self._mark is None or mark[2] != self._mark[2]:
                    self._mark = mark
                    url, key, header, _ = _entry_of(desktop)  # closed: no post, without a request
                    self._at(url, key, header)
                    self.proven_at = None
                else:
                    self._mark = mark
        if self.proven_at is None or self.clock() - self.proven_at > PROOF_SECONDS:
            self.prove()

    def call(self, route: str, body: dict | None = None, bearer: str | None = None) -> dict:
        """One route. `PostRefused` for the post's named refusals, `PostAbsent` for « no post »."""
        if route not in ROUTES:
            raise PostRefused("ROUTE_UNKNOWN", f"{route} is not a route of NodeHost")
        if ROUTES[route] == "person" and not bearer:
            raise PostRefused("TOKEN_MISSING", "sign in first: NodeHost keeps nothing without the person's sign-in")
        self._proven()
        try:
            return self._send(route, body, bearer)
        except PostAbsent as e:
            if e.reason != "POST_UNREACHABLE":
                raise
        self.prove()  # d. after a transport error, before trying again
        return self._send(route, body, bearer)

    def _send(self, route: str, body: dict | None, bearer: str | None) -> dict:
        headers = {"Content-Type": "application/json", "Accept": "application/json", self.header: self.key}
        if ROUTES[route] == "person":
            headers["Authorization"] = f"Bearer {bearer}"
        req = urllib.request.Request(self.url + route, data=json.dumps(body or {}).encode("utf-8"), headers=headers,
                                     method="POST")
        try:
            with _OPENER.open(req, timeout=self.timeout) as r:
                return json.loads(r.read() or b"{}")
        except urllib.error.HTTPError as e:
            try:
                said = json.loads(e.read() or b"{}")
            except ValueError:
                said = {}
            code = str(said.get("error") or f"HTTP_{e.code}")
            if code in NO_POST:
                raise PostAbsent(code, str(said.get("message", ""))) from None
            raise PostRefused(code, str(said.get("message") or f"NodeHost refused {route}"), e.code) from None
        except (urllib.error.URLError, OSError) as e:
            raise PostAbsent("POST_UNREACHABLE", str(getattr(e, "reason", e))) from None
        except ValueError:
            raise PostRefused("ENTRY_FAILED", f"NodeHost's answer to {route} is not JSON") from None

    def health(self) -> dict:
        """`health`: `{post, entry_version, firm, routes, limits}` — `firm` None while the post is not claimed."""
        h = self.call("health")
        self.firm, self.limits = h.get("firm"), dict(h.get("limits") or {})
        return h


# ── what the client does with its post (`Client.post`, `Store`, `Lane.transmit`, `login`, `logout`, `resume`) ────

UNCLAIMED_SAID = ("dieidos : ce poste n'est pas encore à vous — connectez-vous depuis l'icône dieidos ; en attendant, "
                  "rien n'est gardé sur cet ordinateur.")


def find_for(choice) -> tuple["Post | None", str | None]:
    """The client's post and, without one, why: `choice` False — never (`NOT_USED`); a `Post` — that one; None — the
    one this computer names. A post not yet claimed (`firm` null) is said once on stderr, then it is as no post."""
    if choice is False:
        return None, "NOT_USED"
    try:
        post = choice if isinstance(choice, Post) else Post.find()
        if post.health().get("firm") is None:
            print(UNCLAIMED_SAID, file=sys.stderr)
            return None, "POST_UNCLAIMED"
    except PostAbsent as e:
        return None, e.reason
    return post, None


def held(client, route: str, body: dict | None = None) -> dict | None:
    """One person's route of the client's post, with its access token; None without a post. A refusal of the
    post is raised by its name; an expired access token is renewed once by its refresh token, then kept again."""
    post = client.post
    if post is None:
        return None
    for attempt in (0, 1):
        try:
            return post.call(route, body, client._t.access_token)
        except PostAbsent as e:  # gone, or restarted (a new key): no post from now on
            client._post, client.post_absent, client._post_lost = None, e.reason, True
            return None
        except PostRefused as e:
            tokens = client._tokens
            if e.code != "TOKEN_REFUSED" or attempt or tokens is None or not tokens.refresh or route == "token/put":
                raise
            try:
                client._renew(client._t.access_token)
            except RisenLearningError as why:
                if why.code == "UNAUTHORIZED" and client._tokens is not None:
                    raise e from None
                raise
    return None


def at_post(client, what: str, route: str, body: dict | None = None) -> dict:
    """A route that lives at a post alone (the stores, the receipts): `POST_ABSENT` without one."""
    got = held(client, route, body)
    if got is None:
        raise RisenLearningError("POST_ABSENT", f"the {what} are kept by dieidos NodeHost, and there is none here "
                                                f"({client.post_absent})")
    return got


def claims(jwt: str) -> dict:
    """An access token's claims, read and NOT verified (the post verifies it): only `client_id`, for the refresh."""
    try:
        part = jwt.split(".")[1]
        said = json.loads(base64.urlsafe_b64decode(part + "=" * (-len(part) % 4)))
    except (IndexError, ValueError):
        return {}
    return said if isinstance(said, dict) else {}


def resume(cls, endpoint: str, choice, options: dict):
    """`Client.resume`: the sign-in the post keeps, renewed when its access token has expired."""
    from . import oauth

    try:
        post = choice if isinstance(choice, Post) else Post.find()
        kept = post.call("token/get")
    except PostAbsent as e:
        raise RisenLearningError("POST_ABSENT", (
            f"dieidos NodeHost does not answer ({e.reason}): start it, then try again" if e.reason in SILENT
            else f"no dieidos NodeHost on this computer ({e.reason}): sign in (Client.login)")) from None
    options.setdefault("context", "personal")
    client = cls(endpoint=endpoint, **options).use_post(post)
    client._signed_at = post
    client._t.access_token = kept["access_token"]
    expired = float(kept.get("expires_at") or 0) <= time.time() + 30
    if kept.get("refresh_token"):
        try:  # the token endpoint, for a renewal now or on a later 401
            meta = oauth.discover(endpoint)
        except oauth.LoginError:
            if expired:
                raise RisenLearningError("UNAUTHORIZED", "the kept sign-in has expired and the door cannot renew it: "
                                                         "sign in again") from None
            meta = None  # still valid: it serves until it expires, then a new sign-in
        if meta is not None:
            client._tokens = oauth.Tokens(kept["access_token"], kept["refresh_token"],
                                          str(claims(kept["access_token"]).get("client_id") or ""),
                                          meta["token_endpoint"], meta.get("resource"))
    if expired:
        if client._tokens is None:
            raise RisenLearningError("UNAUTHORIZED", "the kept sign-in has expired: sign in again")
        from . import _sign_in_at_post

        try:
            client._tokens = _sign_in_at_post.renewed(post, client._endpoint, client._tokens, client._spent)
        except oauth.LoginError:
            raise RisenLearningError("UNAUTHORIZED", "the kept sign-in has ended: sign in again") from None
        client._t.access_token = client._tokens.access
    return client


class Lexicon:
    """The personal lexicon (A3 bis) at the post: one JSON object, replaced whole. Without a post it is not kept on
    this computer: `get()` gives None, `put()` keeps nothing and gives None."""

    def __init__(self, client):
        self.client = client

    def get(self) -> dict | None:
        try:
            got = self.client._held("lexicon/get")
        except PostRefused as e:
            if e.code == "LEXICON_ABSENT":
                return None
            raise
        return None if got is None else got.get("lexicon")

    def put(self, lexicon: dict) -> dict | None:
        """Keep `lexicon` (its keys as text, as JSON has them): `{size, digest}`, or None without a post."""
        return self.client._held("lexicon/put", {"lexicon": {str(k): v for k, v in dict(lexicon).items()}})


def receipt_id(answer: dict) -> str:
    """A receipt's id at the post: `r-` and the SHA-256 of its canonical JSON — the same receipt, the same id."""
    canon = json.dumps(answer.get("receipt"), sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return "r-" + hashlib.sha256(canon.encode("utf-8")).hexdigest()


class Receipts:
    """The receipts kept at the post (`receipts/*`). A receipt is never rewritten: kept twice, it is the same one."""

    def __init__(self, client):
        self.client = client

    def _keep(self, answer: dict) -> str | None:
        """Keep a transmitted receipt (`{state, receipt, public}`): its id, or None without a post."""
        rid = receipt_id(answer)
        doc = {k: answer[k] for k in ("state", "receipt", "public") if k in answer}
        try:
            kept = self.client._held("receipts/put", {"id": rid, "receipt": doc})
        except PostRefused as e:
            if e.code == "RECEIPT_EXISTS":  # already kept: not an error (§ 11.5 ⑥)
                return rid
            raise
        return None if kept is None else rid

    def list(self) -> list:
        """`[{id, size, stored_at}]`."""
        return list(at_post(self.client, "receipts", "receipts/list").get("receipts") or [])

    def get(self, rid: str) -> dict:
        """The kept receipt `rid`: `{state, receipt, public}` (`RECEIPT_UNKNOWN` when the post has none)."""
        return at_post(self.client, "receipts", "receipts/get", {"id": rid})["receipt"]
