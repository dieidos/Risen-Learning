"""The post on this computer (NODEHOST-PERSONNEL § 11.3–11.5), against a stand-in post and a stand-in door
(loopback, no network): the store's sealed bytes, the lexicon, the token and the receipts go to the post when its entry
answers; without a post, the default; every refusal of the post is named, and only « no post » falls back. And
on a firm's board, a contribution raises `CONTRIBUTION_THROUGH_DECIDE`, and the board does not believe it inscribed.
Run: `python test_post.py`."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import os
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from risen_learning import Client, RisenLearningError, _held_wire
from risen_learning.post import Post, PostAbsent, PostRefused, proof, receipt_id

KEY = "k" * 64
FIRM = "p-" + "0" * 24
SEALED = base64.b64encode(b"AIMR" + bytes(12) + b"\x00sealed bytes\xff").decode()
#: The seal's answer on the held wire: the store's `.aimer` as one `HLAN`, in the result's resource blob.
SEALED_BLOB = base64.b64encode(_held_wire.write([(b"HLAN", base64.b64decode(SEALED))])).decode()


class Door(BaseHTTPRequestHandler):
    """The SDK door, answering in `write`'s own result. `firm_board`: a firm's board, which takes no contribution."""

    written: list = []
    wires: list = []
    firm_board = False

    def log_message(self, *a):
        pass

    def do_POST(self):
        m = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if m.get("method") == "initialize":
            return self._send({"jsonrpc": "2.0", "id": m["id"], "result": {}}, {"mcp-session-id": "s"})
        if "id" not in m:
            return self._send(None)
        args = m["params"]["arguments"]
        if m["params"]["name"] == "blackboard.read":
            return self._result(m, {"entries": [], "count": 0})
        req = json.loads(args["content"])
        assert "aimer" not in req, "a store's bytes never travel in the JSON"
        Door.written.append(req)
        Door.wires.append(args.get("aimer"))
        if Door.firm_board and req.get("type") not in ("read", "transmit", "confront"):
            return self._result(m, {"ok": False, "answer": {"refused": "CONTRIBUTION_THROUGH_DECIDE"}})
        answer = {"store": {"sealed": args["session_id"]},
                  "recall": {"recalled": args["session_id"]},
                  "transmit": {"state": "served", "receipt": {"version": 4, "lane": req.get("idea")}, "public": "ab" * 32},
                  }.get(req.get("type"), {"ok": True})
        return self._result(m, {"ok": True, "ack": {"seq": len(Door.written)}, "answer": answer},
                            SEALED_BLOB if req.get("type") == "store" else None)

    def _result(self, m, body, blob=None):
        content = [{"type": "text", "text": json.dumps(body)}]
        if blob is not None:
            content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME, "blob": blob}})
        return self._send({"jsonrpc": "2.0", "id": m["id"], "result": {"content": content}})

    def _send(self, obj, headers=None):
        raw = b"" if obj is None else json.dumps(obj).encode()
        self.send_response(200 if obj is not None else 202)
        self.send_header("content-type", "application/json")
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.send_header("content-length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


class StandInPost(BaseHTTPRequestHandler):
    """The post's entry as § 11.3 says it: the two locks, the routes, the named refusals. `refuse`: a refusal forced.
    `prove` answers with the key it holds (`held_key`); `prove_as`: an answer forced (`404`, `307`, `429`, `wrong`,
    `short`, `upper`, `long`, `v1`, `array`), to see the SDK refuse it."""

    items: dict = {}
    seen: list = []
    firm: str | None = FIRM
    refuse: str | None = None
    token: str = "person-token"
    held_key: str = KEY
    prove_as: str | None = None
    STATUS = {"ENTRY_KEY_MISSING": 401, "ENTRY_KEY_WRONG": 401, "TOKEN_MISSING": 401, "TOKEN_REFUSED": 401,
              "TOKEN_WRONG_FIRM": 403, "POST_UNCLAIMED": 409, "STORE_FULL": 507, "STORE_UNKNOWN": 404,
              "RECEIPT_EXISTS": 409, "RECEIPT_UNKNOWN": 404, "LEXICON_ABSENT": 404, "TOKEN_ABSENT": 404,
              "TOKEN_MISMATCH": 400, "ROUTE_UNKNOWN": 404}

    def log_message(self, *a):
        pass

    def do_POST(self):
        route = self.path.removeprefix("/sdk/v1/")
        body = json.loads(self.rfile.read(int(self.headers.get("content-length") or 0)) or b"{}")
        StandInPost.seen.append((route, dict(self.headers), body))
        if route == "prove":
            return self.prove(body)
        try:
            if self.headers.get("X-Dieidos-Entry-Key") is None:
                raise Refuse("ENTRY_KEY_MISSING")
            if self.headers["X-Dieidos-Entry-Key"] != KEY:
                raise Refuse("ENTRY_KEY_WRONG")
            if StandInPost.refuse:
                raise Refuse(StandInPost.refuse)
            if route not in ("health", "token/get", "token/delete"):
                if not StandInPost.firm:
                    raise Refuse("POST_UNCLAIMED")
                bearer = (self.headers.get("Authorization") or "").removeprefix("Bearer ")
                if not bearer:
                    raise Refuse("TOKEN_MISSING")
                if bearer != StandInPost.token:
                    raise Refuse("TOKEN_REFUSED")
            return self._send(200, self.route(route, body))
        except Refuse as r:
            return self._send(self.STATUS.get(r.code, 400), {"error": r.code, "message": r.code.lower()})

    def prove(self, body):
        how = StandInPost.prove_as
        if how in ("404", "429"):
            return self._send(int(how), {"error": "NO"})
        if how == "307":
            self.send_response(307)
            self.send_header("location", "http://127.0.0.1:9/sdk/v1/prove")
            self.send_header("content-length", "0")
            self.end_headers()
            return None
        given = proof(StandInPost.held_key, body.get("nonce", ""))
        given = {"wrong": proof("x" * 64, body.get("nonce", "")), "short": given[:63], "upper": given.upper()}.get(how, given)
        answer = {"post": "dieidos", "entry_version": 1 if how == "v1" else 2, "proof": given}
        if how == "array":
            return self._send(200, [answer])
        if how == "long":
            answer["pad"] = "p" * 1100
        return self._send(200, answer)

    def route(self, route, body):
        it = StandInPost.items
        if route == "health":
            return {"post": "dieidos", "entry_version": 2, "firm": StandInPost.firm, "routes": [], "limits": {}}
        if route == "store/put":
            replaced = ("store", body["name"]) in it
            it[("store", body["name"])] = body["sealed"]
            return {"name": body["name"], "size": len(base64.b64decode(body["sealed"])), "digest": "d", "replaced": replaced}
        if route == "store/get":
            if ("store", body["name"]) not in it:
                raise Refuse("STORE_UNKNOWN")
            return {"name": body["name"], "sealed": it[("store", body["name"])], "size": 1, "digest": "d", "stored_at": "t"}
        if route == "store/list":
            return {"stores": [{"name": n, "size": 1, "stored_at": "t"} for k, n in it if k == "store"]}
        if route == "store/delete":
            return {"name": body["name"], "deleted": it.pop(("store", body["name"]), None) is not None}
        if route == "lexicon/put":
            it[("lexicon", "")] = body["lexicon"]
            return {"size": 1, "digest": "d"}
        if route == "lexicon/get":
            if ("lexicon", "") not in it:
                raise Refuse("LEXICON_ABSENT")
            return {"lexicon": it[("lexicon", "")], "stored_at": "t"}
        if route == "token/put":
            if body["access_token"] != StandInPost.token:
                raise Refuse("TOKEN_MISMATCH")
            it[("token", "")] = {"access_token": body["access_token"], "refresh_token": body.get("refresh_token"),
                                 "expires_at": 4102444800, "sub": "a"}
            return {"kept": True, "expires_at": 4102444800}
        if route == "token/get":
            if ("token", "") not in it:
                raise Refuse("TOKEN_ABSENT")
            return {**it[("token", "")], "stored_at": "t"}
        if route == "token/delete":
            return {"deleted": it.pop(("token", ""), None) is not None}
        if route == "receipts/put":
            if ("receipt", body["id"]) in it:
                raise Refuse("RECEIPT_EXISTS")
            it[("receipt", body["id"])] = body["receipt"]
            return {"id": body["id"], "size": 1, "digest": "d"}
        if route == "receipts/get":
            if ("receipt", body["id"]) not in it:
                raise Refuse("RECEIPT_UNKNOWN")
            return {"id": body["id"], "receipt": it[("receipt", body["id"])], "stored_at": "t"}
        if route == "receipts/list":
            return {"receipts": [{"id": n, "size": 1, "stored_at": "t"} for k, n in it if k == "receipt"]}
        raise Refuse("ROUTE_UNKNOWN")

    def _send(self, status, obj):
        raw = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


class Refuse(Exception):
    def __init__(self, code):
        self.code = code


def serve(handler) -> str:
    srv = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{srv.server_address[1]}"


def desktop(folder: str, entry: dict, key: str | None = KEY, version: int = 2) -> str:
    key_file = os.path.join(folder, "sdk-entry.key")
    if key is not None:
        with open(key_file, "w", encoding="utf-8") as f:
            f.write(key + "\n")
    path = os.path.join(folder, "desktop.json")
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"version": version, "post": "dieidos", "sdk_door": "https://ai.dieidos.io",
                   "entry": {**entry, **({"key_file": key_file} if "url" in entry else {})}}, f)
    return path


def main() -> int:
    checks = []

    def check(name, ok):
        checks.append((name, bool(ok)))

    def raised(f):
        try:
            f()
        except RisenLearningError as e:
            return e.code
        return None

    door, post_url = serve(Door), serve(StandInPost)
    tmp = tempfile.mkdtemp(prefix="rl-post-")

    # ── no post: the default ──────────────────────────────────────────────────────────────────
    os.environ["DIEIDOS_DESKTOP_CONFIG"] = os.path.join(tmp, "absent.json")
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    got = rl.store.seal("mon-store", [[1]], [1], 0.3)
    check("no post: the sealed bytes come back to the client, nothing else",
          got["aimer"] == SEALED and "post" not in got and rl.post_absent == "NO_CONFIG")
    check("no post: the stores kept at a post are refused by name", raised(rl.store.list) == "POST_ABSENT")
    check("no post: the lexicon is not kept here", rl.lexicon.get() is None and rl.lexicon.put({4: "mesurer"}) is None)
    t = rl.lane("me", "task").transmit()
    check("no post: a receipt transmitted is not kept here", t.kept is None and t["state"] == "served")
    check("no post: resume is refused by name", raised(Client.resume) == "POST_ABSENT")
    check("no post: logout forgets the tokens in memory", rl.logout() is False and rl._t.access_token is None)

    for name, entry, key, reason in (
            ("a closed entry", {"state": "closed", "reason": "SDK_OWNER_UNKNOWN"}, KEY, "SDK_OWNER_UNKNOWN"),
            ("an entry off this computer", {"state": "open", "url": "http://192.0.2.1:50052/sdk/v1/"}, KEY, "ENTRY_NOT_LOOPBACK"),
            ("an unreadable key", {"state": "open", "url": post_url + "/sdk/v1/"}, None, "KEY_UNREADABLE"),
            ("a post that does not answer", {"state": "open", "url": "http://127.0.0.1:9/sdk/v1/"}, KEY, "POST_UNREACHABLE"),
            ("a key the post does not hold: it cannot prove it", {"state": "open", "url": post_url + "/sdk/v1/"}, "x" * 64,
             "ENTRY_UNPROVEN")):
        sub = tempfile.mkdtemp(dir=tmp)
        os.environ["DIEIDOS_DESKTOP_CONFIG"] = desktop(sub, entry, key)
        rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
        got = rl.store.seal("mon-store", [[1]], [1], 0.3)
        check(f"{name}: no post ({reason})", rl.post_absent == reason and got["aimer"] == SEALED and "post" not in got)

    StandInPost.firm = None
    os.environ["DIEIDOS_DESKTOP_CONFIG"] = desktop(tempfile.mkdtemp(dir=tmp), {"state": "open", "url": post_url + "/sdk/v1/"})
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    check("a post not yet claimed: said, then as no post", rl.post is None and rl.post_absent == "POST_UNCLAIMED")
    StandInPost.firm = FIRM

    # ── a post: the store, the lexicon, the token, the receipts ────────────────────────────────
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    StandInPost.seen.clear()
    got = rl.store.seal("mon-store", [[1]], [1], 0.3)
    put = StandInPost.seen[-1]
    check("a post: the sealed bytes go to store/put, identical, with the entry key and the person's token",
          put[0] == "store/put" and put[2] == {"name": "mon-store", "sealed": SEALED}
          and put[1].get("X-Dieidos-Entry-Key") == KEY and put[1].get("Authorization") == "Bearer person-token"
          and got["post"]["name"] == "mon-store" and rl.post_absent is None)
    os.environ["HTTP_PROXY"] = "http://127.0.0.1:9"  # a proxy that answers nothing
    try:
        direct = Post.find().health()["firm"] == FIRM
    finally:
        os.environ.pop("HTTP_PROXY", None)
    check("the post is reached with no proxy, whatever the environment says", direct)
    Door.written.clear()
    rl.store.recall("mon-store")
    check("a recall without bytes presents the ones the post keeps (store/get), as one HLAN on the held wire",
          Door.written[-1]["type"] == "recall"
          and _held_wire.read(base64.b64decode(Door.wires[-1])) == [(b"HLAN", base64.b64decode(SEALED))])
    check("store list and get", [s["name"] for s in rl.store.list()] == ["mon-store"] and rl.store.get("mon-store")["sealed"] == SEALED)
    check("store delete, then the post knows it no more",
          rl.store.delete("mon-store") is True and raised(lambda: rl.store.recall("mon-store")) == "STORE_UNKNOWN")
    rl.lexicon.put({4: "mesurer"})
    check("the lexicon kept and read back", rl.lexicon.get() == {"4": "mesurer"})
    t = rl.lane("me", "task").transmit()
    check("a receipt transmitted is kept, by its digest", t.kept == receipt_id(t) and rl.receipts.get(t.kept)["public"] == "ab" * 32)
    again = rl.lane("me", "task").transmit()
    check("transmitted twice: RECEIPT_EXISTS is no error", again.kept == t.kept and len(rl.receipts.list()) == 1)

    from risen_learning.oauth import Tokens

    rl._tokens = Tokens("person-token", "refresh-1", "risen-learning-personal", "http://unused/token")
    kept = rl._keep_token()
    # (E4, defect D.4): a post gone meanwhile is said by post_absent, never a KeyError further down
    check(f"the token kept at the post (token/put), the access token as the bearer (post absent: {rl.post_absent})",
          kept is not None and StandInPost.items.get(("token", ""), {}).get("refresh_token") == "refresh-1")
    back = Client.resume(door, post=Post.find())  # not expired: no discovery, no renewal
    check("resume: the sign-in the post keeps", back._t.access_token == "person-token" and back.context == "personal")
    check("logout: token/delete at the post", rl.logout() is True and ("token", "") not in StandInPost.items)
    check("resume once logged out: TOKEN_ABSENT, by name", raised(lambda: Client.resume(door)) == "TOKEN_ABSENT")

    # ── every refusal named; only « no post » falls back ──────────────────────────────────────
    for code in ("STORE_FULL", "TOKEN_WRONG_FIRM", "POST_UNCLAIMED"):
        rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
        rl.post  # found while the post serves
        StandInPost.refuse = code
        try:
            rl.store.seal("mon-store", [[1]], [1], 0.3)
            e = None
        except PostRefused as err:
            e = err
        StandInPost.refuse = None
        check(f"{code}: said by its name, never a fallback", e is not None and e.code == code and rl.post is not None)
    rl = no_real_keychain.signed_client("someone-else", door, session="s", context="personal")
    check("another person's token: TOKEN_REFUSED, by its name", raised(lambda: rl.store.seal("x", [[1]], [1], 0.3)) == "TOKEN_REFUSED")
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    rl.post
    StandInPost.refuse = "ENTRY_KEY_WRONG"  # the post restarted: its key changed
    got = rl.store.seal("mon-store", [[1]], [1], 0.3)
    StandInPost.refuse = None
    check("the post restarted (ENTRY_KEY_WRONG): no post from now on, the bytes stay with the client",
          rl.post is None and rl.post_absent == "ENTRY_KEY_WRONG" and got["aimer"] == SEALED)
    try:
        Post("http://example.com/sdk/v1/", KEY)
        off = None
    except PostAbsent as e:
        off = e.reason
    check("the key is never sent off this computer", off == "ENTRY_NOT_LOOPBACK")
    for url in ("http://localhost:50052/sdk/v1/", "http://127.0.0.1/sdk/v1/", "https://127.0.0.1:50052/sdk/v1/",
                "http://u@127.0.0.1:50052/sdk/v1/", "http://127.0.0.2:50052/sdk/v1/"):
        try:
            Post(url, KEY)
            off = None
        except PostAbsent as e:
            off = e.reason
        check(f"an entry by a name, without a port, or off the loopback in digits is no post: {url}",
              off == "ENTRY_NOT_LOOPBACK")
    check("[::1] in digits, with a port, is the loopback", Post("http://[::1]:50052/sdk/v1/", KEY).url.startswith("http://[::1]"))

    # ── prove: the entry proves it holds the key before it gets anything ─────────────
    def found(**kw):
        sub = tempfile.mkdtemp(dir=tmp)
        path = desktop(sub, {"state": "open", "url": post_url + "/sdk/v1/"}, **kw)
        os.environ["DIEIDOS_DESKTOP_CONFIG"] = path
        return path

    def nothing_given():
        """Since `seen` was cleared: only `prove`, and it carried neither the key nor a token."""
        return all(r == "prove" and "X-Dieidos-Entry-Key" not in h and "Authorization" not in h
                   for r, h, _ in StandInPost.seen)

    found()
    StandInPost.seen.clear()
    p = Post.find()
    first = StandInPost.seen[0]
    check("a good proof is accepted: the post found proves first, with a nonce of 32 bytes and nothing else",
          p.proven_at is not None and first[0] == "prove" and len(first[2]["nonce"]) == 64
          and set(first[2]) == {"nonce"} and "X-Dieidos-Entry-Key" not in first[1] and "Authorization" not in first[1])
    for how in ("wrong", "404", "v1", "short", "upper", "long", "307", "429", "array"):
        found()
        StandInPost.prove_as = how
        StandInPost.seen.clear()
        rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
        got = rl.store.seal("mon-store", [[1]], [1], 0.3)
        StandInPost.prove_as = None
        check(f"a proof {how}: ENTRY_UNPROVEN, no post, neither key nor token given",
              rl.post_absent == "ENTRY_UNPROVEN" and got["aimer"] == SEALED and nothing_given())
    found(version=1)
    StandInPost.seen.clear()
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    rl.store.seal("mon-store", [[1]], [1], 0.3)
    check("desktop.json version 1: ENTRY_UNPROVEN, without a request", rl.post_absent == "ENTRY_UNPROVEN"
          and StandInPost.seen == [])

    # c. the proof older than 30 seconds is renewed before a call (the clock injected)
    found()
    now = [1000.0]
    p = Post.find()
    p.clock = lambda: now[0]
    p.proven_at = now[0]
    StandInPost.seen.clear()
    p.health()
    fresh = [r for r, _, _ in StandInPost.seen]
    now[0] += 31
    StandInPost.seen.clear()
    p.health()
    stale = [r for r, _, _ in StandInPost.seen]
    check("a proof of 30 seconds serves; past it, the entry proves again before the call",
          fresh == ["health"] and stale == ["prove", "health"])
    now[0] += 31
    StandInPost.held_key = "y" * 64  # another process stands where the post was
    try:
        p.health()
        stale_refused = None
    except PostAbsent as e:
        stale_refused = e.reason
    StandInPost.held_key = KEY
    check("a stale proof that no longer holds: ENTRY_UNPROVEN, the call not sent", stale_refused == "ENTRY_UNPROVEN")

    # b. desktop.json changed between two calls: read again whole; closed is no post, without a request
    path = found()
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    rl.store.seal("mon-store", [[1]], [1], 0.3)
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"version": 2, "post": "dieidos", "entry": {"state": "closed", "reason": "POST_STOPPED"}}, f)
    StandInPost.seen.clear()
    got = rl.store.seal("mon-store", [[1]], [1], 0.3)
    check("the entry closed between two calls (POST_STOPPED): no post, without any request",
          rl.post_absent == "POST_STOPPED" and StandInPost.seen == [] and got["aimer"] == SEALED)

    # the entry replaced by a false one: another url, another key file, a post that does not hold its key
    path = found()
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    rl.store.seal("mon-store", [[1]], [1], 0.3)
    false_url = serve(StandInPost)
    false_key = os.path.join(os.path.dirname(path), "false.key")
    with open(false_key, "w", encoding="utf-8") as f:
        f.write("z" * 64)
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"version": 2, "post": "dieidos",
                   "entry": {"state": "open", "url": false_url + "/sdk/v1/", "key_file": false_key}}, f)
    StandInPost.seen.clear()
    got = rl.store.seal("mon-store", [[1]], [1], 0.3)
    check("the entry replaced by a false one: read again, unproven, neither key nor token given",
          rl.post_absent == "ENTRY_UNPROVEN" and nothing_given() and got["aimer"] == SEALED)

    # d. after a transport error, the entry proves again before trying again
    found()
    p = Post.find()
    sent = []
    real = p._send

    def once_lost(route, body, bearer):
        sent.append(route)
        if len(sent) == 1:
            raise PostAbsent("POST_UNREACHABLE", "reset")
        return real(route, body, bearer)

    p._send = once_lost
    StandInPost.seen.clear()
    h = p.health()
    check("after a transport error: prove, then the call again", h["post"] == "dieidos" and sent == ["health", "health"]
          and [r for r, _, _ in StandInPost.seen] == ["prove", "health"])

    # a post lost on the way never has its sign-in written to the secure store in its place
    from test_held_lanes import fake_keyring

    chain: dict = {}
    fake_keyring(chain)  # a stand-in secure store of this check's own, never the real one
    found()
    rl = no_real_keychain.signed_client("person-token", door, session="s", context="personal")
    rl.post
    rl._tokens = Tokens("person-token", "refresh-2", "risen-learning-personal", "http://unused/token")
    rl.post.proven_at -= 31  # the next call proves again, and the entry no longer can
    StandInPost.prove_as = "wrong"
    lost = rl._held("lexicon/get")
    StandInPost.prove_as = None
    kept = rl._keep_token()
    check("a post lost on the way: the sign-in is not written to the keychain in its place",
          lost is None and rl.post_absent == "ENTRY_UNPROVEN" and kept is None and chain == {})

    # ── a firm's board takes no contribution from the SDK ─────────────────────────────────────
    Door.firm_board = True
    os.environ["DIEIDOS_DESKTOP_CONFIG"] = os.path.join(tmp, "absent.json")
    rl = no_real_keychain.signed_client("firm-token", door, session="tableau-equipe")
    check("a contribution on a firm's board raises CONTRIBUTION_THROUGH_DECIDE",
          raised(lambda: rl.write({"type": "fact", "source": "ci", "signal": "failed"})) == "CONTRIBUTION_THROUGH_DECIDE")
    check("so does a store there", raised(lambda: rl.store.seal("x", [[1]], [1], 0.3)) == "CONTRIBUTION_THROUGH_DECIDE")
    check("the reading still runs there", rl.lane("me", "task").transmit()["state"] == "served")
    Door.firm_board = False

    width = max(len(n) for n, _ in checks)
    for name, ok in checks:
        print(f"{'ok ' if ok else 'FAIL'}  {name.ljust(width)}")
    failed = sum(1 for _, ok in checks if not ok)
    print(f"\n{len(checks) - failed}/{len(checks)} checks passed")
    return 1 if failed else 0


def test_post():
    saved = dict(os.environ)
    try:
        assert main() == 0
    finally:
        os.environ.clear()
        os.environ.update(saved)


if __name__ == "__main__":
    # run directly, outside pytest (and so without conftest.py): the same stand-ins, never the real secure store
    from test_held_lanes import fake_keyring

    os.environ["RISEN_LEARNING_LANES"] = tempfile.mkdtemp(prefix="rl-held-test-")
    fake_keyring({})
    sys.exit(main())
