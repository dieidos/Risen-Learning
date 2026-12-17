"""The held wire, `held-wire/1`: the container codec against the shared vectors (`held-wire-v1.json`), its
refusals by the name `HELD_NOT_AIMER`, and the client's side of the wire — the request's JSON without a byte, the
container base64 once in the tool's argument `aimer`, spliced into the JSON-RPC body as is, the answer's container read
from the result's resource blob."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import re
import struct
from pathlib import Path

import pytest

from risen_learning import Client, RisenLearningError, _held_wire
from risen_learning.transport import TransportError, body_bytes

VECTORS = json.loads((Path(__file__).parent / "held-wire-v1.json").read_text(encoding="utf-8"))


@pytest.mark.parametrize("name", sorted(VECTORS["read"]))
def test_every_vector_reads_and_writes_back_byte_for_byte(name):
    v = VECTORS["read"][name]
    data = base64.b64decode(v["aimer"])
    chunks = _held_wire.read(data)
    assert [[k.decode(), p.hex()] for k, p in chunks] == v["chunks"]
    assert _held_wire.write([(k.encode(), bytes.fromhex(p)) for k, p in v["chunks"]]) == data


@pytest.mark.parametrize("name", sorted(VECTORS["refused"]))
def test_every_refused_vector_is_refused_held_not_aimer(name):
    with pytest.raises(_held_wire.HeldNotAimer, match="^HELD_NOT_AIMER"):
        _held_wire.read(base64.b64decode(VECTORS["refused"][name]))


HEADER = b"AIMR" + struct.pack("<I", 3)


@pytest.mark.parametrize("data, why", [
    (b"", "no .aimer"),
    (HEADER + struct.pack("<II", 2, 0), "count over size"),
    (HEADER + struct.pack("<II", 1, 0) + b"HLAN" + struct.pack("<QI", 0, 7), "back-reference"),
    (HEADER + struct.pack("<II", 1, 0) + b"HLAN" + struct.pack("<QI", 32, 0), "truncated chunk payload"),
    (HEADER + struct.pack("<II", 2, 0) + b"HLAN" + struct.pack("<QI", 16, 0) + bytes(16) + b"HTAG",
     "truncated chunk header"),
    (_held_wire.write([(b"SST4", b"a"), (b"SST4", b"b")]), "repeated"),
    (HEADER + struct.pack("<II", 1, 0) + b"SBLK" + struct.pack("<QI", 0, 0), "unknown chunk"),
    (_held_wire.write([(b"HTAG", b"a"), (b"HTAG", b"b")]), "repeated"),
])
def test_what_is_no_container_is_refused_by_name(data, why):
    with pytest.raises(_held_wire.HeldNotAimer, match=why):
        _held_wire.read(data)


def test_sblk_is_an_unknown_kind_named_on_its_refusal():
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(base64.b64decode(VECTORS["refused"]["sblk_retired"]))
    assert e.value.kind == b"SBLK" and e.value.kind in _held_wire.RETIRED
    for kind in _held_wire.RETIRED:  # SBLK, and school/3-zstd3's SST3 and SLE3 (-): no writer writes them
        with pytest.raises(_held_wire.HeldNotAimer):
            _held_wire.write([(kind, b"")])


def test_a_practice_s_lane_names_its_token():
    assert _held_wire.unnamed(_held_wire.named("tok-a", b"\0lane")) == ("tok-a", b"\0lane")
    for bad in (b"no-separator", b"\0lane"):
        with pytest.raises(_held_wire.HeldNotAimer, match="malformed"):
            _held_wire.unnamed(bad)


# ── the body: the blob spliced, never scanned by the JSON encoder ──────────────────────────────────────────────────

def _call(arguments: dict) -> dict:
    return {"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "blackboard.write", "arguments": arguments}}


def test_the_spliced_body_is_valid_json_with_the_exact_base64():
    container = _held_wire.write([(b"HLAN", bytes(range(256)) * 9), (b"HMST", b"\"\\\n</>")])
    blob = _held_wire.encoded(container)
    content = json.dumps({"type": "seal", "held": True, "tag": "ab", "note": "« \" \\ held-wire- »"}, ensure_ascii=False)
    body = body_bytes(_call({"session_id": "s", "content": content, "aimer": blob}))
    parsed = json.loads(body)
    arguments = parsed["params"]["arguments"]
    assert arguments["aimer"] == blob.decode() and arguments["content"] == content
    assert base64.b64decode(arguments["aimer"], validate=True) == container
    assert body.count(blob) == 1 and not re.search(rb"held-wire-[0-9a-f]{32}", body), "the placeholder is gone"


def test_a_body_without_a_blob_is_json_as_before():
    body = _call({"session_id": "s", "content": "{}"})
    assert body_bytes(body) == json.dumps(body).encode("utf-8")


@pytest.mark.parametrize("blob", [b'QUlN"}', b"QUlN\n", b"QU lN"])
def test_a_blob_that_is_not_base64_alone_is_never_spliced(blob):
    with pytest.raises(TransportError) as e:
        body_bytes(_call({"content": "{}", "aimer": blob}))
    assert e.value.code == "PROTOCOL"


# ── the client: `_request_held`, through the real transport (its HTTP alone stood in) ──────────────────────────────

class _Response:
    def __init__(self, body: dict):
        self.body, self.headers = json.dumps(body).encode(), {"Content-Type": "application/json"}

    def read(self):
        return self.body

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


def _door(monkeypatch, result_content: list):
    """An HTTP door: `posted` is every body that crossed, as bytes."""
    posted = []

    def urlopen(req, timeout=None):
        posted.append(req.data)
        msg = json.loads(req.data)
        if msg.get("method") == "initialize":
            return _Response({"jsonrpc": "2.0", "id": msg["id"], "result": {}})
        if "id" not in msg:
            return _Response({})
        return _Response({"jsonrpc": "2.0", "id": msg["id"], "result": {"content": result_content}})

    monkeypatch.setattr("urllib.request.urlopen", urlopen)
    return posted


def _answered(answer: dict, container: bytes | None) -> list:
    content = [{"type": "text", "text": json.dumps({"ok": True, "ack": {"seq": 1}, "answer": answer})}]
    if container is not None:
        content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME,
                                                         "blob": base64.b64encode(container).decode()}})
    return content


def test_a_held_request_crosses_as_json_without_bytes_and_one_container(monkeypatch):
    lane = b"AIMR" + bytes(12) + b"\"bytes\\"
    back = _held_wire.write([(b"HLAN", b"new trail bytes")])
    posted = _door(monkeypatch, _answered({"acts": 1, "tag": "cd"}, back))
    client = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal")
    req = {"type": "write", "trail": "t", "outcome": 1, "held": True, "tag": "ab", "context": "personal"}
    answer, got = client._request_held(req, _held_wire.write([(b"HLAN", lane)]))
    assert answer == {"acts": 1, "tag": "cd"} and got == back
    arguments = json.loads(posted[-1])["params"]["arguments"]
    assert json.loads(arguments["content"]) == req, "the request's JSON, no byte field added"
    assert _held_wire.read(base64.b64decode(arguments["aimer"], validate=True)) == [(b"HLAN", lane)]


def test_a_held_request_without_bytes_sends_no_container(monkeypatch):
    posted = _door(monkeypatch, _answered({"acts": 0}, None))
    client = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal")
    answer, got = client._request_held({"type": "read", "trail": "t", "held": True}, None)
    assert answer == {"acts": 0} and got is None
    assert "aimer" not in json.loads(posted[-1])["params"]["arguments"]


@pytest.mark.parametrize("blob", ["!!not base64", base64.b64encode(b'{"aimer": "QUE="}').decode()],
                         ids=["not-base64", "json"])
def test_an_answer_s_blob_that_is_no_container_is_refused_held_not_aimer(monkeypatch, blob):
    content = _answered({"acts": 1}, None)
    content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME, "blob": blob}})
    _door(monkeypatch, content)
    client = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal")
    with pytest.raises(RisenLearningError) as e:
        client._request_held({"type": "write", "trail": "t", "held": True}, None)
    assert e.value.code == "HELD_NOT_AIMER"



def test_a_held_gesture_is_answered_in_write_s_result_never_polled(monkeypatch):
    """no held answer is read back from the session's entries."""
    posted = _door(monkeypatch, [{"type": "text", "text": json.dumps({"ok": True, "ack": {"seq": 1}})}])
    client = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal")
    with pytest.raises(RisenLearningError) as e:
        client._request_held({"type": "read", "trail": "t", "held": True}, None)
    assert e.value.code == "NO_ANSWER"
    assert [json.loads(p).get("params", {}).get("name") for p in posted if b'"tools/call"' in p] == ["blackboard.write"]


# ── the strict, bounded reading ───────────────────────────────────────────────────────────────────────────────

def test_bytes_after_the_last_chunk_are_refused_held_not_aimer():
    for extra in (b"\0", bytes(16), b"AIMR"):
        with pytest.raises(_held_wire.HeldNotAimer, match="after the last chunk") as e:
            _held_wire.read(_held_wire.write([(b"HLAN", b"x")]) + extra)
        assert e.value.code == "HELD_NOT_AIMER"
    with pytest.raises(_held_wire.HeldNotAimer, match="after the last chunk"):  # the last padding cut short
        _held_wire.read(_held_wire.write([(b"HLAN", b"x")])[:-1])


def test_the_total_size_is_bounded_before_any_walk():
    assert _held_wire.total(_held_wire.ANSWER) == 16 + (16 + 3_000_000) + 2 * (16 + 6 * 1024 * 1024), "§ 9"
    assert _held_wire.total(_held_wire.school_at_rest(4)) == 16 + 5 * (16 + 6 * 1024 * 1024), "a school: 1 + n"
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(b"not even a container" * 4, only={b"HTAG": 0})
    assert e.value.code == "HELD_WIRE_TOO_LARGE"
    with pytest.raises(_held_wire.HeldNotAimer) as e:  # an answer's blob, bounded on its base64 length, never decoded
        _held_wire.decoded("!" * (4 * -(-_held_wire.total(_held_wire.ANSWER) // 3) + 4))
    assert e.value.code == "HELD_WIRE_TOO_LARGE"


@pytest.mark.parametrize("kind, most", [(b"SST4", 6 * 1024 * 1024), (b"SLE4", 6 * 1024 * 1024), (b"HTAG", 128),
                                        (b"HLAN", 3_000_000), (b"HMST", 3_000_000), (b"HPNT", 3_000_000),
                                        (b"HLNS", 3_000_000), (b"HACR", 3_000_000)])
def test_each_chunk_is_bounded_by_its_own_ceiling(kind, most):
    assert _held_wire.read(_held_wire.write([(kind, bytes(most))])) == [(kind, bytes(most))]
    declared = HEADER + struct.pack("<II", 1, 0) + kind + struct.pack("<QI", most + 1, 0)  # its payload not even there
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(declared)
    assert e.value.code == "HELD_WIRE_TOO_LARGE"


def test_the_chunk_count_is_bounded_before_any_walk():
    declared = HEADER + struct.pack("<II", 1_500_000, 0)  # 1.5 million chunks declared, none there
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(declared, only=_held_wire.ANSWER)
    assert e.value.code == "HELD_WIRE_TOO_MANY_CHUNKS"


@pytest.mark.parametrize("chunks, code", [
    ([(b"HLAN", b"a"), (b"SST4", b"s"), (b"SLE4", b"l")], None),
    ([(b"SST4", b"s"), (b"SLE4", b"l"), (b"SLE4", b"m")], "HELD_NOT_AIMER"),
    ([(b"HLAN", b"a"), (b"HMST", b"m")], "HELD_NOT_AIMER"),
    ([(b"HPNT", b"")], "HELD_NOT_AIMER"),
    ([(b"HLAN", b"a"), (b"SST4", b"s"), (b"SLE4", b"l"), (b"SLE4", b"m")], "HELD_WIRE_TOO_MANY_CHUNKS"),
], ids=["one-of-each", "two-lessons", "a-master", "a-point", "four-chunks"])
def test_an_answer_holds_at_most_one_sst3_one_sle3_one_hlan(chunks, code):
    data = _held_wire.write(chunks)
    if code is None:
        assert _held_wire.read(data, only=_held_wire.ANSWER) == chunks
        return
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.decoded(base64.b64encode(data))
    assert e.value.code == code


def test_a_trail_at_rest_is_hlan_and_htag_alone():
    assert _held_wire.read(_held_wire.write([(b"HLAN", b"a"), (b"HTAG", b"ab")]), only=_held_wire.TRAIL_AT_REST)
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(_held_wire.write([(b"HLAN", b"a"), (b"SST4", b"s")]), only=_held_wire.TRAIL_AT_REST)
    assert e.value.code == "HELD_NOT_AIMER"
    with pytest.raises(_held_wire.HeldNotAimer) as e:
        _held_wire.read(_held_wire.write([(b"HLAN", b"a"), (b"HTAG", b"ab"), (b"HMST", b"m")]), only=_held_wire.TRAIL_AT_REST)
    assert e.value.code == "HELD_WIRE_TOO_MANY_CHUNKS"


def test_an_answer_s_bounds_are_said_by_their_name_through_the_client(monkeypatch):
    content = _answered({"acts": 1}, None)
    blob = base64.b64encode(_held_wire.write([(b"HLAN", b"x")]) + bytes(16)).decode()
    content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME, "blob": blob}})
    _door(monkeypatch, content)
    client = no_real_keychain.signed_client(token="t", endpoint="http://127.0.0.1:1", context="personal")
    with pytest.raises(RisenLearningError) as e:
        client._request_held({"type": "write", "trail": "t", "held": True}, None)
    assert e.value.code == "HELD_NOT_AIMER"
    content[1]["resource"]["blob"] = base64.b64encode(HEADER + struct.pack("<II", 4, 0)).decode()
    with pytest.raises(RisenLearningError) as e:
        client._request_held({"type": "write", "trail": "t", "held": True}, None)
    assert e.value.code == "HELD_WIRE_TOO_MANY_CHUNKS"
