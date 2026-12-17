"""The Store on the held wire: `seal` and `recall` keep their signatures and returns (`aimer` in base64, yours to
keep), and only the transport changes — a store's sealed `.aimer` travels as ONE `HLAN` (at most 3 000 000 bytes, strict
form), in the result's resource blob for a seal, in the tool's argument `aimer` for a recall; never in a JSON."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import struct

import pytest

from risen_learning import Client, RisenLearningError, _held_wire

STORE = b"AIMR" + bytes(12) + b"a sealed store"
B64 = base64.b64encode(STORE).decode()


def _client(answer: dict, container: bytes | None = None):
    """A client whose wire is stood in: `sent` is every tool call's arguments."""
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    c.use_post(False)  # no post on this machine: the default
    sent = []

    def call(tool, arguments):
        sent.append(dict(arguments))
        content = [{"type": "text", "text": json.dumps({"ok": True, "ack": {"seq": 1}, "answer": answer})}]
        if container is not None:
            content.append({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": _held_wire.MIME,
                                                             "blob": base64.b64encode(container).decode()}})
        return {"content": content}

    c._t.call = call
    return c, sent


def _seal(c):
    return c.store.seal("my-store", [[1, 0]], [1, 0], 0.3)


def test_a_seal_s_bytes_come_in_the_blob_and_are_handed_back_in_base64_as_before():
    c, sent = _client({"sealed": "my-store"}, _held_wire.write([(b"HLAN", STORE)]))
    got = _seal(c)
    assert got == {"sealed": "my-store", "aimer": B64}
    request = json.loads(sent[0]["content"])
    assert request["type"] == "store" and "aimer" not in request and "aimer" not in sent[0], "nothing goes up"


def test_a_seal_s_json_that_carries_the_bytes_is_refused_held_not_aimer():
    c, _ = _client({"sealed": "my-store", "aimer": B64}, None)
    with pytest.raises(RisenLearningError) as e:
        _seal(c)
    assert e.value.code == "HELD_NOT_AIMER"


@pytest.mark.parametrize("container, code", [
    (_held_wire.write([(b"SST4", STORE)]), "HELD_NOT_AIMER"),  # no HLAN: a school's chunk
    (_held_wire.write([(b"HLAN", STORE), (b"SST4", STORE)]), "HELD_WIRE_TOO_MANY_CHUNKS"),  # one HLAN, nothing else
    (_held_wire.write([(b"HLAN", b"not a .aimer")]), "HELD_NOT_AIMER"),  # the HLAN is no .aimer
    (_held_wire.write([(b"HLAN", STORE)]) + bytes(16), "HELD_NOT_AIMER"),  # strict form: nothing after the last chunk
    (b"AIMR" + struct.pack("<III", 3, 1, 0) + b"HLAN" + struct.pack("<QI", 3_000_001, 0), "HELD_WIRE_TOO_LARGE"),
], ids=["no-hlan", "hlan-and-more", "not-aimr", "trailing-bytes", "over-3000000"])
def test_a_seal_s_blob_is_one_hlan_holding_a_aimer(container, code):
    c, _ = _client({"sealed": "my-store"}, container)
    with pytest.raises(RisenLearningError) as e:
        _seal(c)
    assert e.value.code == code


def test_a_recall_sends_its_bytes_as_one_hlan_never_in_the_json():
    c, sent = _client({"recalled": "my-store"})
    assert c.store.recall("my-store", B64) == {"recalled": "my-store"}
    request = json.loads(sent[0]["content"])
    assert request == {"type": "recall"} and sent[0]["session_id"] == "my-store"
    assert _held_wire.read(base64.b64decode(sent[0]["aimer"])) == [(b"HLAN", STORE)]


@pytest.mark.parametrize("aimer, code", [
    ("not base64!", "HELD_NOT_AIMER"),
    (base64.urlsafe_b64encode(b"AIMR\xfb\xff" + bytes(10)).decode(), "HELD_NOT_AIMER"),  # base64, not the standard one
    (base64.b64encode(STORE + b"!").decode().rstrip("="), "HELD_NOT_AIMER"),  # unpadded
    (base64.b64encode(b'{"store": 1}').decode(), "HELD_NOT_AIMER"),  # decodes, but no AIMR
    ("", "HELD_NOT_AIMER"),
    (base64.b64encode(b"AIMR" + bytes(3_000_000)).decode(), "HELD_WIRE_TOO_LARGE"),  # over the HLAN ceiling
], ids=["not-base64", "url-safe", "unpadded", "json", "empty", "over-3000000"])
def test_a_recall_s_bytes_that_are_no_aimer_are_refused_and_nothing_is_sent(aimer, code):
    c, sent = _client({"recalled": "my-store"})
    with pytest.raises(RisenLearningError) as e:
        c.store.recall("my-store", aimer)
    assert e.value.code == code and sent == []


def test_a_recall_at_the_hlan_ceiling_goes():
    c, sent = _client({"recalled": "my-store"})
    at = b"AIMR" + bytes(3_000_000 - 4)
    c.store.recall("my-store", base64.b64encode(at).decode())
    assert _held_wire.read(base64.b64decode(sent[0]["aimer"])) == [(b"HLAN", at)]


def test_a_store_is_answered_in_write_s_result_never_polled():
    c = no_real_keychain.signed_client(token="k", endpoint="http://127.0.0.1:1")
    c.use_post(False)
    sent = []

    def call(tool, arguments):
        sent.append(tool)
        return {"content": [{"type": "text", "text": json.dumps({"ok": True, "ack": {"seq": 1}})}]}

    c._t.call = call
    for gesture in (_seal, lambda c: c.store.recall("my-store", B64)):
        with pytest.raises(RisenLearningError) as e:
            gesture(c)
        assert e.value.code == "NO_ANSWER"
    assert sent == ["blackboard.write", "blackboard.write"], "no blackboard.read: nothing polled"


def test_a_seal_said_sealed_without_its_blob_is_refused_held_not_aimer():
    c, _ = _client({"sealed": "my-store"}, None)
    with pytest.raises(RisenLearningError) as e:
        _seal(c)
    assert e.value.code == "HELD_NOT_AIMER"
