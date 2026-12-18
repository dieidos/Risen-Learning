"""MCP over streamable HTTP, by hand — no dependency. One session, reopened when the server forgets it."""

from __future__ import annotations

import json
import math
import secrets
import threading
import time
import urllib.error
import urllib.request

PROTOCOL_VERSION = "2025-06-18"
#: The base64 alphabet (standard, padded): a blob of these alone needs no JSON escaping.
_B64 = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/="


def body_bytes(body: dict) -> bytes:
    """The JSON-RPC body as bytes. A tool argument given as `bytes` is a held wire's base64 (`held-wire/1`): spliced
    into the body as is, never scanned by the JSON encoder — the body is dumped with a placeholder in its place, then
    the placeholder is replaced by the blob."""
    params = body.get("params")
    arguments = params.get("arguments") if isinstance(params, dict) else None
    blobs = [k for k, v in (arguments or {}).items() if isinstance(v, (bytes, bytearray))]
    if not blobs:
        return json.dumps(body).encode("utf-8")
    if len(blobs) > 1:
        raise TransportError("one held blob per call", "PROTOCOL")
    (name,) = blobs
    blob = arguments[name]
    if bytes(blob).translate(None, _B64):
        raise TransportError("a held blob is base64 alone", "PROTOCOL")
    mark = f"held-wire-{secrets.token_hex(16)}"
    text = json.dumps({**body, "params": {**params, "arguments": {**arguments, name: mark}}})
    head, sep, tail = text.partition(f'"{mark}"')
    if not sep or f'"{mark}"' in tail:
        raise TransportError("the held blob's place is not unique", "PROTOCOL")
    return b"".join((head.encode("utf-8"), b'"', bytes(blob), b'"', tail.encode("utf-8")))


class TransportError(RuntimeError):
    """The wire failed: `code` names it as the TypeScript and Rust clients do — TRANSPORT (the
    connection, an HTTP error, an empty or unreadable answer), SESSION (the door refused the MCP session), PROTOCOL
    (an answer that breaks MCP)."""

    def __init__(self, message: str, code: str = "TRANSPORT"):
        super().__init__(message)
        self.code = code


class RateLimited(TransportError):
    """HTTP 429: the door counts calls per window. `retry_after`: the seconds it asks to wait, when it says so."""

    def __init__(self, retry_after: str | None = None):
        super().__init__("429: too many calls", "TOO_FAST")
        try:
            said = float(retry_after) if retry_after is not None else None
        except ValueError:
            said = None
        # a number of seconds, finite (an HTTP date, « inf » or « nan » is not one): as the TypeScript and Rust clients
        self.retry_after = max(0.0, said) if said is not None and math.isfinite(said) else None


#: the deadline of every request this thread makes — set by the engine's own thread alone
#: (`map.simulate()`, `map.anticipate()`); unset anywhere else, where nothing changes.
DUE = threading.local()


def within_due(timeout: float) -> float:
    """`timeout`, or what is left before this thread's deadline if less. Past it, no request starts."""
    at = getattr(DUE, "at", None)
    if at is None:
        return timeout
    left = at - time.monotonic()
    if left <= 0:
        raise TransportError("past the engine's wait: not sent")
    return min(timeout, left)


class Transport:
    def __init__(self, url: str, access_token: str | None, timeout: float = 120.0):
        self.url = url.rstrip("/") + "/mcp"
        self.access_token = access_token
        self.timeout = timeout
        self.session: str | None = None
        self._initialized = False
        self._id = 0

    def _post(self, body: dict) -> tuple[dict | None, dict]:
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.access_token:
            headers["Authorization"] = f"Bearer {self.access_token}"
        if self.session:
            headers["mcp-session-id"] = self.session
        req = urllib.request.Request(self.url, data=body_bytes(body), headers=headers, method="POST")
        timeout = within_due(self.timeout)
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                raw = resp.read().decode("utf-8")
                hdrs = {k.lower(): v for k, v in resp.headers.items()}
        except urllib.error.HTTPError as e:
            if e.code == 401:
                raise TransportError("401: the sign-in was refused", "UNAUTHORIZED") from None
            if e.code == 429:
                raise RateLimited(e.headers.get("Retry-After")) from None
            if e.code == 404 and self.session:
                raise _SessionExpired() from None
            raise TransportError(f"the door returned HTTP {e.code}") from None
        except (urllib.error.URLError, OSError) as e:  # the connection, a timeout
            raise TransportError(f"the connection ended before a response was received: {e}") from None
        if not raw.strip():
            return None, hdrs
        # An SSE answer carries the JSON-RPC message on its `data:` lines; a plain one is JSON.
        if hdrs.get("content-type", "").startswith("text/event-stream"):
            data = [ln[5:].strip() for ln in raw.splitlines() if ln.startswith("data:")]
            data = [d for d in data if d]
            if not data:
                return None, hdrs
            raw = data[-1]
        try:
            return json.loads(raw), hdrs
        except ValueError:
            raise TransportError("an answer that is not JSON") from None

    def _open(self) -> None:
        self._initialized = False
        self.session = None
        self._id += 1
        msg, hdrs = self._post({"jsonrpc": "2.0", "id": self._id, "method": "initialize",
                                "params": {"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                                           "clientInfo": {"name": "risen-learning-python", "version": "0.1.2"}}})
        if msg is None or "error" in msg:
            raise TransportError(f"the server refused the session: {msg}", "SESSION")
        self.session = hdrs.get("mcp-session-id")
        self._post({"jsonrpc": "2.0", "method": "notifications/initialized"})
        self._initialized = True

    def call(self, tool: str, arguments: dict) -> dict:
        """One `tools/call`. Returns the raw result (`content`, `isError`, `_meta`)."""
        for attempt in range(2):
            if not self._initialized:
                self._open()
            self._id += 1
            try:
                msg, _ = self._post({"jsonrpc": "2.0", "id": self._id, "method": "tools/call",
                                     "params": {"name": tool, "arguments": arguments}})
            except _SessionExpired:
                self._initialized = False
                self.session = None
                continue
            if msg is None:
                raise TransportError("an empty answer to a tool call")
            if "error" in msg:
                raise TransportError(f"protocol error: {msg['error']}", "PROTOCOL")
            return msg["result"]
        raise TransportError("the session could not be reopened", "SESSION")


class _SessionExpired(Exception):
    pass
