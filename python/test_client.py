"""The Python client against a stand-in for the door (loopback, no network), built on its contract
(the hosted door's contract): Read & Write, the two tools, keep the production signatures —
`write(session_id, author, content: str, space)`, `read(session_id)` — a request is written as JSON in
`content` and its answer read back in the session's entries under `reply_to`. No engine tool, no
pillar, no `path`, no argument added.

    python test_client.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import risen_learning
from risen_learning import DEFAULT_ENDPOINT, TOOLS, Client, RisenLearningError, _held_wire

# The door's declarations, which it keeps.
DECLARED = {
    "blackboard.write": {"session_id", "author", "content", "space", "aimer"},
    "blackboard.read": {"session_id"},
}
KINDS = {"seal", "store", "erase", "read", "recall", "confront", "transmit"}
calls: list = []
boxes: dict = {}
state = {"seq": 0, "too_fast": 1}


def run(r: dict, session: str) -> dict:
    words = {"codes": {"results": "sure"}, "acts": 5, "fingerprint": "p"}
    if r["type"] == "read" and "drop" not in r:  # § 10 D4–D5: a string source (the sas), a list, no reason
        words = {**words, "because": {"results": {"filled": 0, "followed": 2, "source": "refused_p"},
                                      "means": {"source": ["nothing_elected"]}, "goals": None}}
    if r["type"] == "read" and "drop" in r:
        return {**words, "after": {"results": "to_see"}, "emerged": []}
    if r["type"] == "transmit" and r["token"] == "nobody":
        return {"error": "no such path"}
    if r["type"] == "seal" and "expect_acts" in r and r["expect_acts"] != 5:  # the path holds 5 acts
        return {"refused": "ACTS_MOVED"}
    return {"seal": words, "read": words, "store": {"sealed": session}, "erase": {"erased": 1},
            "recall": {"recalled": session}, "confront": {"state": "same"},
            "transmit": {"state": "served", "receipt": {"version": 5}, "public": "ab" * 32}}[r["type"]]


class Door(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _raw(self, status, obj=None, headers=None):
        raw = b"" if obj is None else json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.send_header("content-length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_POST(self):
        m = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if not self.headers.get("authorization"):
            return self._raw(401)
        if m["method"] == "initialize":
            return self._raw(200, {"jsonrpc": "2.0", "id": m["id"], "result": {"capabilities": {}}}, {"mcp-session-id": "s1"})
        if "id" not in m:
            return self._raw(202)
        name, args = m["params"]["name"], m["params"]["arguments"]
        calls.append({"name": name, "args": args, "auth": self.headers.get("authorization")})

        def answer(o, meta=None, blob=None):
            content = [{"type": "text", "text": json.dumps(o)}]
            if blob is not None:  # a store's sealed bytes: one HLAN, in the result's resource blob (held wire)
                content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME,
                                                                 "blob": blob}})
            self._raw(200, {"jsonrpc": "2.0", "id": m["id"], "result": {"content": content, "_meta": meta or {}}})

        def refuse(code, error):
            self._raw(200, {"jsonrpc": "2.0", "id": m["id"], "result": {
                "isError": True, "content": [{"type": "text", "text": json.dumps({"code": code, "error": error})}]}})
        if args.get("session_id") == "jamais-rattachee":  # trinity's named refusal, in its plain text
            return self._raw(200, {"jsonrpc": "2.0", "id": m["id"], "result": {
                "isError": True, "content": [{"type": "text", "text": "SESSION_NOT_ATTACHED: rattachez ce tableau dans Claude d'abord"}]}})
        box = boxes.setdefault(args["session_id"], [])
        if name == "blackboard.read":
            return answer({"entries": box, "count": len(box)})
        if not isinstance(args.get("content"), str):
            return refuse("OFFER_REFUSED", "content is a JSON request")
        r = json.loads(args["content"])
        if r.get("type") not in KINDS:
            return refuse("OFFER_REFUSED", f"unknown request {r.get('type')}")
        if r["type"] == "seal" and r["verb_id"] == 99:
            return refuse("TOKENS_EXHAUSTED", "0 tokens left, the call costs 1")
        if r["type"] == "store" and not isinstance(r.get("porrection_rate"), (int, float)):
            return refuse("OFFER_REFUSED", "a store needs its porrection_rate")
        if r["type"] == "read" and state["too_fast"] > 0:
            state["too_fast"] -= 1
            return refuse("TOO_FAST", "ten a second")
        state["seq"] += 1
        s = state["seq"]
        box += [{"seq": s, "author": args["author"], "content": r},
                {"seq": s, "author": "trust", "content": {"type": "answer", "reply_to": s, **run(r, args["session_id"])}}]
        direct = r["type"] in ("store", "recall")  # the door answers a store in write's own result, never polled
        sealed = base64.b64encode(_held_wire.write([(b"HLAN", b"AIMR" + bytes(12))])).decode()
        answer({"ok": True, "ack": {"seq": s}, **({"answer": run(r, args["session_id"])} if direct else {})}, {"risen-learning/price": 0 if r["type"] == "erase" else 5 if "drop" in r else 2,
                                                 "risen-learning/tokens_remaining": 500 - s,
                                                 "risen-learning/usage": {"text_in": 120, "text_out": 80, "engine_calls": 1,
                                                                          "engine_units": 4 if "drop" in r else 1}},
               sealed if r["type"] == "store" else None)


def read_and_write_alone():
    """Decide & Deliberate are served by the dieidos plugin, in your AI tool: not in the public API,
    refused by their generic name before the wire (UNKNOWN_TOOL), and not asked at sign-in."""
    from risen_learning import oauth

    rl = no_real_keychain.signed_client("k", endpoint="http://127.0.0.1:1")  # never reached: the refusal comes first

    def refused(tool):
        try:
            rl.call(tool, session_id="aurore")
        except RisenLearningError as e:
            return e.code == "UNKNOWN_TOOL"
        return False
    return [
        ("no `decide` nor `deliberate` in the public API", not any(hasattr(rl, n) for n in ("decide", "deliberate"))
         and set(TOOLS) == {"write", "read"}),
        ("call(blackboard.decide) is refused UNKNOWN_TOOL, before the wire", refused("blackboard.decide")),
        ("call(blackboard.deliberate) is refused UNKNOWN_TOOL, before the wire", refused("blackboard.deliberate")),
        ("the scopes asked are read and write alone", oauth.SCOPES == "blackboard.read blackboard.write"),
    ]


def test_read_and_write_alone():
    for name, ok in read_and_write_alone():
        assert ok, name


def main() -> int:
    srv = ThreadingHTTPServer(("127.0.0.1", 0), Door)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{srv.server_address[1]}"
    checks = []

    def check(n, ok):
        checks.append((n, bool(ok)))

    def raises(code, f):
        try:
            f()
            return False
        except RisenLearningError as e:
            return e.code == code

    writes = lambda: [c for c in calls if c["name"] == "blackboard.write"]  # noqa: E731
    last_write = lambda: json.loads(writes()[-1]["args"]["content"])  # noqa: E731
    check("the default door is https://ai.dieidos.io", DEFAULT_ENDPOINT == "https://ai.dieidos.io")
    check("the SDK exports no verifier", not any(hasattr(risen_learning, n) for n in ("verify_receipt", "Receipt", "Verdict")))
    check("Read & Write, the two tools, and only them", list(TOOLS.values()) == list(DECLARED))
    rl = no_real_keychain.signed_client("k-test", url, session="aurore", author="site")
    for gone in ("presence", "convergence", "emergence", "trust", "tools"):
        check(f"no `{gone}` on the client", not hasattr(rl, gone))
    check("call refuses an engine tool before the wire", raises("UNKNOWN_TOOL", lambda: rl.call("use_presence")) and not calls)
    for name, ok in read_and_write_alone():
        check(name, ok)
    check("blackboard.decide by its generic name: nothing went on the wire", not calls)
    try:
        rl.read("jamais-rattachee")
        named = None
    except RisenLearningError as e:
        named = e.code
    check("a refusal the door names in its text is raised by that name (SESSION_NOT_ATTACHED)", named == "SESSION_NOT_ATTACHED")

    lane = rl.lane("ines", "relance")
    s = lane.seal(4, 1)
    check("lane.seal: a write of {type: seal}, its answer read back", s.codes["results"] == "sure"
          and last_write()["type"] == "seal" and calls[-1]["name"] == "blackboard.read" and calls[-1]["args"] == {"session_id": "aurore"})
    w0 = writes()[-1]["args"]
    check("write carries content as a JSON string, author and space", isinstance(w0["content"], str)
          and w0["author"] == "site" and w0["space"] == "public")
    check("the key rides as a Bearer", calls[-1]["auth"] == "Bearer k-test")
    check("a path's request is metered: price, tokens, usage", rl.last_price == 2 and rl.tokens_remaining == 499
          and rl.last_usage["engine_calls"] == 1)
    check("lane.read: a request {type: read}, TOO_FAST retried", lane.read().codes["results"] == "sure" and last_write()["type"] == "read")
    rb = lane.read()
    check("because.source is an ordered list; one string (the sas) reads as a one-element list",
          rb.sources("results") == ["refused_p"] and rb.because["results"]["followed"] == 2
          and rb.sources("means") == ["nothing_elected"] and rb.because["goals"] is None and rb.sources("goals") == [])
    w = lane.what_if(drop=[4], add=[(4, -1)], master="hugo")
    check("a « what if »: {type: read} carrying drop, add, master", w.after["results"] == "to_see"
          and "conduct" not in last_write() and last_write()["add"] == [{"verb_id": 4, "outcome": -1}]
          and rl.last_price == 5 and rl.last_usage["engine_units"] == 4)
    t = lane.transmit()
    check("transmit: the receipt comes raw, to verify apart", t["state"] == "served" and isinstance(t["public"], str)
          and "reply_to" not in t and "type" not in t)
    check("erase", lane.erase() == 1 and last_write()["type"] == "erase")
    check("an engine error raises ENGINE", raises("ENGINE", lambda: rl.lane("nobody", "x").transmit()))
    rl.store.seal("mon-store", [[1, 0]], [1, 0], 0.3)
    check("store.seal: {type: store} in the store's session, its rate given, no path", last_write().get("porrection_rate") == 0.3
          and writes()[-1]["args"]["session_id"] == "mon-store"
          and last_write()["type"] == "store" and "path" not in last_write())
    check("a store without its rate is refused", raises("OFFER_REFUSED", lambda: rl.request({"type": "store", "data": [[1]], "idea": [1]}, session="mon-store")))
    store = base64.b64encode(b"AIMR" + bytes(12) + b"opaque store").decode()
    sent = lambda: _held_wire.read(base64.b64decode(writes()[-1]["args"]["aimer"]))  # noqa: E731
    check("store.recall: {type: recall}, its bytes as one HLAN on the held wire, none in the JSON",
          rl.store.recall("mon-store", store)["recalled"] == "mon-store" and "aimer" not in last_write()
          and sent() == [(b"HLAN", base64.b64decode(store))])
    check("a store names no context the client has none of", "context" not in last_write())
    check("read is the bare tool: the session's entries", rl.read("mon-store")["count"] == 4)
    me = no_real_keychain.signed_client("k-test", url, session="aurore", author="site", context="personal")
    me.store.seal("mon-personal", [[1, 0]], [1, 0], 0.3)
    check("a personal store carries its context, as a path's request", last_write()["context"] == "personal"
          and last_write()["type"] == "store")
    me.store.recall("mon-personal", store)
    check("a personal recall presents the bytes, with its context", last_write()["context"] == "personal"
          and sent() == [(b"HLAN", base64.b64decode(store))])
    sent = len(writes())
    check("F8: in a personal context, free text is refused here, by the door's name, and never sent",
          raises("CONTRIBUTION_THROUGH_DECIDE", lambda: me.fact("ci", "failed", pr="7"))
          and raises("CONTRIBUTION_THROUGH_DECIDE", lambda: me.write({"type": "ask_po", "question": "why?"}))
          and raises("CONTRIBUTION_THROUGH_DECIDE", lambda: me.write({"type": "answer", "answer": "because"}))
          and len(writes()) == sent)
    check("a refusal raises its code", raises("TOKENS_EXHAUSTED", lambda: lane.seal(99, 1)))
    once = lane.seal(4, 1, expect_acts=5)
    check("seal(expect_acts=n): the count travels, a fresh act is no repeat", last_write()["expect_acts"] == 5 and not once.already)
    check("seal(expect_acts): a path that moved otherwise is refused by name", raises("ACTS_MOVED", lambda: lane.seal(4, 1, expect_acts=2)))
    check("no key: UNAUTHORIZED", raises("UNAUTHORIZED", lambda: no_real_keychain.signed_client(None, url).read()))
    check("every call carried a session_id", all(isinstance(c["args"].get("session_id"), str) for c in calls))
    check("every argument is one the tool declares", all(set(c["args"]) <= DECLARED[c["name"]] for c in calls))

    # The cabinet's door (mcp.dieidos.io) answers a lane request in write's own result: read there, nothing polled.
    cab = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    polled = []
    cab.write = lambda req, session=None: {"ok": True, "answer": {"type": "answer", "codes": {"results": "sure"},
                                                                 "acts": 1, "fingerprint": "p"}}
    cab.read = lambda session=None: polled.append(session) or {"entries": []}
    r = cab.lane("agent-a", "13").read()
    cab.write = lambda req, session=None: {"ok": True, "answer": {"error": "no attested practice"}}
    written = []
    cab.write = lambda req, session=None: written.append((req, session)) or {"ok": True, "ack": "ack:tableau:ci:public"}
    cab.fact("ci", "failed", pr=412, agent="agent-code", migration=61, session="tableau")
    check("a fact of the code is written on the board, tied to its PR and its agent — never a seal",
          written == [({"type": "fact", "source": "ci", "signal": "failed", "pr": "412", "agent": "agent-code",
                        "migration": 61}, "tableau")])
    cab.write = lambda req, session=None: {"ok": True, "answer": {"refused": "LANE_NOT_YOURS"}}
    check("a refused lane is raised by its name, a Dieidos refusal left to dd",
          raises("LANE_NOT_YOURS", lambda: cab.lane("avatar-lea", "13").read())
          and cab.request({"type": "dieidos", "op": "journal", "token": "a", "idea": "13"}) == {"refused": "LANE_NOT_YOURS"})
    cab.write = lambda req, session=None: {"ok": True, "answer": {"error": "no attested practice"}}
    check("a door that answers in write's result is read there, nothing polled",
          r.codes == {"results": "sure"} and not polled and raises("ENGINE", lambda: cab.lane("a", "13").read()))

    srv.shutdown()
    width = max(len(n) for n, _ in checks)
    for n, ok in checks:
        print(f"{'ok ' if ok else 'FAIL'}  {n.ljust(width)}")
    failed = sum(1 for _, ok in checks if not ok)
    print(f"\n{len(checks) - failed}/{len(checks)} checks passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
