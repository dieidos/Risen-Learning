"""The common base, upstream of the Hello Worlds (`hello_dev_world.py`, `hello_dev_shop.py`, `hello_dev_accounts.py`, `hello_dts_iris.py`, `hello_dts_har.py`),
which stand on it: what they share — the steps, the runner, the stand-ins, and how a developer's scene prints. No engine to build, no network, no real keychain: the SDK is played
as a newcomer plays it, in seconds.

The stand-ins: the team's door (`TeamDoor`, what a person decided on the Wall), the engine's `graph` lane for the silo
proof (`SiloEngine`), and the door of the trails (`install`).

Stood in, and only these: the wire (`Client._wire`), the OAuth server (`oauth.discover`, `oauth.device_login`), the
secure store (`held_lanes.key`, and the keyring of `no_real_keychain`). Everything else is the SDK as it ships:
`Client.login`, the kept sign-in, `Client.trail`, `request`, `held_lanes` (the real at-rest encryption of `_core`),
the trail's table read by `_core` from the held bytes, the school's block kept beside the trail.

The stand-in engine keeps nothing: what it needs comes back with each request. It writes a real `.aimer`
container so that `trail.read()` reads it as the engine's; its words, fingerprints, receipts and advice are NOT the engine's.
Its receipt is the one the engine signed in the public vectors, so that the public verifier checks a true signature;
it is not the trail's. What these journeys prove is the SDK's side of each gesture, never the engine's answers.
"""

import no_real_keychain  # noqa: F401,I001 — first: no journey reaches the real secure store
import base64
import hashlib
import hmac
import json
import shutil
import struct
import sys
import tempfile
from pathlib import Path

import _lesson_key
import risen_learning
from risen_learning import held_lanes, oauth
from risen_learning.client import Client


def _found(*parts: str) -> Path | None:
    """The first folder above this file that holds `parts`, never above the repository (the first folder holding
    `.git`): the SDK's tree here, the public repository's once published; nothing outside it is ever read or run."""
    for folder in Path(__file__).resolve().parents:
        if folder.joinpath(*parts).exists():
            return folder.joinpath(*parts)
        if (folder / ".git").exists():
            return None
    return None


try:  # the public verifier, published apart; it calls no one
    import risen_learning_verify as verifier
except ImportError:
    _beside = _found("verifier", "python", "risen_learning_verify.py")
    if _beside is not None:
        sys.path.insert(0, str(_beside.parent))
        import risen_learning_verify as verifier
    else:
        verifier = None  # not installed: the receipt is checked by the door alone (`pip install risen-learning-verify`)

#: The public vectors: a receipt the engine signed, and its public key. The stand-in serves it as a trail's receipt.
VECTORS = json.loads(_found("vectors", "vectors-v1.json").read_text(encoding="utf-8"))
#: The receipts the engine seals now: version 6, the signer named `signer_id` (vectors-v2, the same key).
VECTORS_V6 = json.loads(_found("vectors", "vectors-v2.json").read_text(encoding="utf-8"))
KEY = b"stand-in-engine"


def refused(call, code: str = "INVALID_REQUEST") -> None:
    """The call is refused by name, before anything crosses the wire."""
    crossed = len(ASKED)
    try:
        call()
    except risen_learning.RisenLearningError as e:
        assert e.code == code and len(ASKED) == crossed, (e.code, "a refusal before the door sends nothing")
        return
    raise AssertionError("not refused")


def shown_in_clear(lanes: Path, names: tuple) -> list:
    """The held files that name one of these trails, or show an act or a school's block in the clear: none, when the
    held lanes are encrypted."""
    marks = [n.encode() for n in names] + [b"AIMR", b"DSS4", b"DSL4", base64.b64encode(b"DSS4")[:4]]

    def scan(folder: Path) -> list:
        return [f.name for f in Path(folder).glob("*.lane")
                if any(m in f.read_bytes() for m in marks) or any(n in f.name for n in names)]

    # the witness first: the check must find what is in the clear, or its « none » says nothing
    witness = Path(tempfile.mkdtemp(prefix="rl-witness-"))
    for i, m in enumerate(marks):
        (witness / f"w{i}.lane").write_bytes(bytes(32) + m + bytes(32))
    (witness / f"{names[0]}.lane").write_bytes(bytes(64))
    (witness / "neutral.lane").write_bytes(bytes(64))
    found = scan(witness)
    shutil.rmtree(witness)
    assert sorted(found) == sorted([f"w{i}.lane" for i in range(len(marks))] + [f"{names[0]}.lane"]), \
        "the clear-text check misses a witness"
    return scan(lanes)


class TeamDoor:
    """The team's door, as the plugin and the engine serve it: what a person decided at each point, on the Wall."""

    def __init__(self, decided=None, fail=False):
        self.decided, self.asked, self.fail = dict(decided or {}), [], fail

    def __call__(self, request):
        self.asked.append(request["point"])
        if self.fail:
            raise OSError("no network")
        return {"ideas": self.decided.get(request["point"], {})}

    def request(self, req):  # the held function's door asks by `request`
        return self(req)


class SiloEngine:
    """The engine's `graph` lane for the silo proof, played by the stand-in on the developer's own space."""

    context = "personal"

    def __init__(self):
        self.asked = []

    def request(self, req):
        self.asked.append(req)
        return graph(req)

#: Every tool the wire was asked for, in order: what crossed, never the engine's answers.
WIRE: list = []
#: Every request that crossed, as the door read it.
ASKED: list = []


def container(acts):
    """`.aimer` v3: the header, then one TRCE chunk of rows (one world value: the confidence; the action: the mark;
    the reward: the outcome), as `core/src/trace.rs` reads it."""
    payload = struct.pack("<IIII", len(acts), 0, 1, 0) + b"".join(struct.pack("<fIf", c, m, o) for o, c, m in acts)
    chunk = b"TRCE" + struct.pack("<QI", len(payload), 0) + payload + b"\0" * (-len(payload) % 16)
    return b"AIMR" + struct.pack("<III", 3, 1, 0) + chunk


def acts_of(aimer):
    if not aimer:
        return []
    data = base64.b64decode(aimer)
    n = struct.unpack_from("<I", data, 32)[0]
    rows = [struct.unpack_from("<fIf", data, 48 + 12 * i) for i in range(n)]
    return [(int(o), c, m) for c, m, o in rows]


def words(outcomes):
    return {"trail": "sure" if any(o == 1 for o in outcomes) else "silence"}


def print_of(outcomes):
    return hashlib.sha256(json.dumps(outcomes).encode()).hexdigest()


def tagged(aimer):
    return hmac.new(KEY, aimer.encode(), "sha256").hexdigest()


#: The engine's refusal name and the mark of a moment the school decided (the four-term form).
SCHOOL_FORM = "SCHOOL_FORM"
ORIGIN_DECIDED = "⟂decided"


# ── the school: a block the stand-in alone opens, its counter never going back ─────────
def school_block(counter: int, state: dict) -> str:
    """A sealed state (`SST4`): `DSS4`, a key's number, the counter (8 bytes, big-endian), then the stand-in's state:
    the declaration and, per seat, the reward each Action earned. Opaque to the SDK, which reads only the counter."""
    body = json.dumps(state, sort_keys=True).encode()
    body += b"\0" * max(0, 28 - len(body))
    return base64.b64encode(b"DSS4" + b"\x01" + counter.to_bytes(8, "big") + body).decode()


def lesson_chunk(counter: int, day) -> str:
    """A lesson (`SLE4`): `DSL4`, signed in clear by the test key over the day it was born of (-)."""
    return base64.b64encode(_lesson_key.signed_lesson(counter, json.dumps(day).encode())).decode()


def school_state(block: str) -> tuple[int, dict]:
    raw = base64.b64decode(block)
    return int.from_bytes(raw[5:13], "big"), json.loads(raw[13:].rstrip(b"\0"))


def school(req):
    """A school's gesture: a declaration opens it, a day teaches it, moments ask its advice."""
    empty = {"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p", "rectified": []}
    receipt = req.get("receipt")
    if req["type"] == "decide" and isinstance(receipt, list) and not req.get("school"):
        assert not all(isinstance(m, list) for m in receipt), "a day needs the school it teaches"
        return {**empty, "school": school_block(0, {"declaration": receipt, "learnt": {}}), "sealed": True}
    counter, state = school_state(req["school"])
    actions = state["declaration"][1]
    if req["type"] == "decide":
        # the four-term form: a day's last moment may be one to decide, [seat, traits, allowed, "⟂decided"]
        asked = receipt[-1] if receipt and len(receipt[-1]) == 4 and isinstance(receipt[-1][3], str) else None
        lived = receipt[:-1] if asked is not None else receipt
        decided = state.setdefault("decided", {})
        for i, m in enumerate(lived):  # the whole day is checked before anything is taught, naming the first fault
            seat, traits, action, allowed, _reward, origin = m[:6]
            if origin == ORIGIN_DECIDED:
                if any(before[0] == seat for before in lived[:i]):
                    return {"error": f"{SCHOOL_FORM}: moment {i}: only a seat's first moment of the day was decided before"}
                kept = decided.get(str(seat))  # [traits, allowed, gesture or None], compared as the engine's Decided::is
                if kept is None or kept[:2] != [list(traits), list(allowed)] or kept[2] not in (None, action):
                    return {"error": f"{SCHOOL_FORM}: moment {i}: a moment decided before is the one this school decided"}
            elif origin.startswith("⟂"):
                return {"error": f"{SCHOOL_FORM}: moment {i}: an origin opening with ⟂ is reserved"}
            # a day that seals never observes a seat's last moment; before a moment to decide, it may carry its `to`
            if asked is None and len(m) == 7 and not any(after[0] == seat for after in lived[i + 1:]):
                return {"error": f"{SCHOOL_FORM}: moment {i}: a seat's last moment of the day is never observed: no `to`"}
        for seat, _traits, action, allowed, reward, origin, *_to in lived:
            assert action in actions and set(allowed) <= set(actions), "a day speaks the declared Actions only"
            learnt = state["learnt"].setdefault(str(seat), {})
            learnt[str(action)] = learnt.get(str(action), 0.0) + reward
        taught = {"lesson": lesson_chunk(counter + 1, receipt)}  # every school Decide is one lesson (chunk i at counter i)
        if asked is None:
            decided.clear()  # a day's end empties what waits, as the engine's live_day does
            return {**empty, "school": school_block(counter + 1, state), **taught, "sealed": True}
        seat, traits, allowed, mark = asked
        if mark != ORIGIN_DECIDED:  # « ⟂governed » is the game master's alone; the stand-in serves no master
            return {"error": f"{SCHOOL_FORM}: a governed answer is the game master's"}
        assert set(allowed) <= set(actions), "a moment speaks the declared Actions only"
        # same state, same move: the best-rewarded allowed Action this seat learnt, else the smallest allowed one
        known = {int(a): r for a, r in state["learnt"].get(str(seat), {}).items() if int(a) in allowed}
        gesture = max(sorted(known), key=known.get) if known else min(allowed)
        # the mid-day state, as the engine's decide_moment keeps it: the last lived moment if its observe waits (no `to`),
        # played with its gesture; else the moment just decided. Either one is the next call's first, as « ⟂decided »
        waits = lived[-1] if lived and len(lived[-1]) == 6 else None
        decided[str(seat)] = ([list(waits[1]), list(waits[3]), waits[2]] if waits is not None
                              else [list(traits), list(allowed), None])
        return {"school": school_block(counter + 1, state), **taught, "advice": [gesture], "audit_failed": False,
                "deadline": False}
    if req["type"] == "deliberate":
        advice = []
        for seat, _traits, allowed in req["fingerprint"]:
            known = {int(a): r for a, r in state["learnt"].get(str(seat), {}).items() if int(a) in allowed and r > 0}
            advice.append(max(known, key=known.get) if known else "silence")
        return {"advice": advice, "audit_failed": False, "deadline": False}
    return empty  # read, or decide without a key: the words of an empty trail


HOLDS = "the seal holds: sealed by the engine of this service, not altered"
ALTERED = "the seal does not hold: this receipt was altered"


def engine(req):
    kind = req.get("type")
    ASKED.append({k: v for k, v in req.items() if k not in ("aimer", "tag", "school")})
    if kind == "decide" and isinstance(req.get("receipt"), dict):  # checked by the public verifier, under the key
        r = req["receipt"]  # as the door: the sealed fields first, or refused by name
        if not (isinstance(r.get("version"), int) and not isinstance(r["version"], bool)) \
                or not all(isinstance(r.get(k), str) for k in ("signer_id", "kind", "structure", "seal")) \
                or isinstance(r.get("tolerance"), bool) or not isinstance(r.get("tolerance"), (int, float)):
            return {"refused": "RECEIPT_MALFORMED"}  # e.g. decide()'s whole answer, where its ["receipt"] was meant
        if verifier is not None:
            holds = verifier.verify_receipt(req["receipt"], bytes.fromhex(VECTORS_V6["public_key_hex"])).verified
        else:  # no verifier installed: the stand-in knows the one receipt it serves
            holds = req["receipt"] == VECTORS_V6["receipt_v6_act"]
        return {"verified": holds, "signer_is_engine_in_service": True,
                "reason": HOLDS if holds else ALTERED,  # the door's two sentences
                "signer_id": req["receipt"].get("signer_id")}  # v6 names its signer `signer_id`
    if kind == "graph":  # the silo proof: reachability in memory, nothing kept
        return graph(req)
    assert req.get("held") is True and req.get("context") == "personal" and req.get("trail"), req
    assert not {"verb_id", "idea", "token"} & set(req), f"a trail names no Verb, no Idea: {req}"
    if req.get("school") or (kind == "decide" and isinstance(req.get("receipt"), list)):
        return school(req)
    acts = acts_of(req.get("aimer"))
    if req.get("aimer"):
        assert hmac.compare_digest(req["tag"], tagged(req["aimer"])), "seal broken"
    outcomes = [o for o, _, _ in acts]
    counted = [o for i, (o, _, m) in enumerate(acts) if not any(mm == i + 1 for _, _, mm in acts)]

    def sealed(new_acts, **more):
        aimer = base64.b64encode(container(new_acts)).decode()
        kept = [o for i, (o, _, m) in enumerate(new_acts) if not any(mm == i + 1 for _, _, mm in new_acts)]
        return {"codes": words(kept), "acts": len(new_acts), "fingerprint": print_of(kept), "aimer": aimer,
                "tag": tagged(aimer), **more}

    if kind == "write":
        return sealed(acts + [(req["outcome"], req.get("confidence", 1.0), 0)])
    if kind == "decide" and "erratum" in req:
        rank = req["erratum"]["rank"]
        assert 0 <= rank < len(acts), "an erratum names an act that exists"
        # the act stays written and visible; the rectifying act points at it (mark = rank + 1) and counts at the end; `rectified` says every rank rectified so far, in the order sealed, as the engine does
        return sealed(acts + [(req["erratum"]["outcome"], 1.0, rank + 1)],
                      rectified=[m - 1 for _, _, m in acts if m] + [rank])
    if kind == "read" and ("drop" in req or "add" in req):
        kept = [o for i, o in enumerate(counted) if i not in set(req.get("drop") or [])]
        kept += [a["outcome"] for a in req.get("add") or []]
        return {"codes": words(counted), "after": words(kept), "emerged": [], "acts": len(acts),
                "fingerprint": print_of(counted)}
    if kind == "read":
        return {"codes": words(counted), "acts": len(acts), "fingerprint": print_of(counted)}
    if kind == "deliberate":  # the fingerprint of the trail, or of its first `acts` acts
        upto = acts if req.get("acts") is None else acts[:req["acts"]]
        kept = [o for i, (o, _, m) in enumerate(upto) if not any(mm == i + 1 for _, _, mm in upto)]
        return {"state": "confronted" if req["fingerprint"] == print_of(kept) else "not-confronted"}
    if kind == "decide":  # a receipt the engine really signed (the public vectors'), not this trail's
        return {"state": "served", "public": VECTORS["public_key_hex"], "receipt": VECTORS_V6["receipt_v6_act"]}
    raise AssertionError(f"unexpected request {kind} ({len(outcomes)} acts)")


def graph(req):
    """The engine's `graph` lane, as `graph.rs` answers: each never-reached node, `sure` when nothing reaches it,
    `to_see` when only deduced edges do, `raised_hand` when a walked edge does."""
    deduced = set(req["deduced"])

    def reached(walk):
        out, nxt = set(req["entries"]), {}
        for i, (a, b) in enumerate(req["edges"]):
            if walk(i):
                nxt.setdefault(a, []).append(b)
        todo = list(out)
        while todo:
            for m in nxt.get(todo.pop(), []):
                if m not in out:
                    out.add(m)
                    todo.append(m)
        return out

    walked, every = reached(lambda i: i not in deduced), reached(lambda i: True)
    word = lambda u: "raised_hand" if u in walked else "to_see" if u in every else "sure"
    return {"ref": req["ref"], "verdicts": [{"node": u, "word": word(u)} for u in req["unreached"]]}


def held_wire_stand_in(engine, arguments: dict) -> dict:
    """The door and the engine's trust boundary, stood in (`held-wire/1`): a held request's JSON carries no byte, its
    bytes come in one container (the argument `aimer`), unwrapped here into the fields `engine` reads; the answer's
    bytes go back in the result's resource blob."""
    from risen_learning import _held_wire

    req = json.loads(arguments["content"])
    assert not {"aimer", "school", "lesson", "master_aimer", "lanes"} & set(req), f"a byte field in the JSON: {sorted(req)}"
    held, blob = req.get("held") is True, arguments.get("aimer")
    assert held or blob is None, "bytes travel with a held request alone"
    chunks = _held_wire.read(base64.b64decode(blob, validate=True)) if blob is not None else []
    assert not _held_wire.every(chunks, b"SLE4"), "a school's lessons never go down"
    lane, school = _held_wire.single(chunks, b"HLAN"), _held_wire.single(chunks, b"SST4")
    b64 = lambda b: base64.b64encode(b).decode()  # noqa: E731
    if held:
        req = {**req, **({"school": b64(school)} if school is not None else {"aimer": None if lane is None else b64(lane)})}
    answer = dict(engine(req))
    back = [(k, base64.b64decode(answer.pop(f))) for f, k in (("aimer", b"HLAN"), ("school", b"SST4"), ("lesson", b"SLE4"))
            if held and answer.get(f) is not None]
    content = [{"type": "text", "text": json.dumps({"ok": True, "ack": {"seq": 1}, "answer": answer})}]
    if back:
        content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME,
                                                         "blob": b64(_held_wire.write(back))}})
    return {"content": content}


def wire(self, tool, arguments):
    WIRE.append(tool)
    assert tool == risen_learning.TOOLS["write"], tool
    return held_wire_stand_in(engine, arguments)


def device_login(meta, say, client_id=None):
    say("(stand-in) open the dieidos page and type the code shown: here, nobody has to")
    return oauth.Tokens(access="stand-in", refresh="r", client_id=client_id, token_endpoint=meta["token_endpoint"],
                        resource=meta["resource"])


def install() -> None:
    """Put the stand-ins in place; call once, before the first `Client.login()`."""
    Client._wire = wire
    # the stand-in engine signs with the test key: here, in the gesture that sets the stand-ins, never at import, so
    # a journey played through the real door keeps the pinned list
    _lesson_key.use_test_lesson_key()
    held_lanes.key = lambda: "11" * 32
    oauth.discover = lambda url, *a, **k: {"token_endpoint": f"{url}/token", "resource": url}
    oauth.device_login = device_login


# ── the developer Hello Worlds: their scene, written once in `dev_steps.py`, with no stand-in ───────────────────
from dev_steps import (  # noqa: E402,F401 — the same objects: one list of steps, one scene
    ENV, FLOORS, HERE, NOTES, SHOWN, STEPS, _SHOWING, block, choose_floors, code, end, first_run, floor, fresh_repo,
    heard, holds_end_to_end, lines_of, load, refuses, say, shows, step)
