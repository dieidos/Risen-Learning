"""A school on the data scientists' door (EDUCATRICE-COEUR-DU-SDK § 8.7): a trail opened by a declaration, taught by a
day, asked for advice — through named types (School, Moment, Ask), one sense a parameter. On the held wire (`held-wire/1`): the school is its sealed
state (`SST4`, `DSS4`) and its sealed lesson chunks (`SLE4`, `DSL4`); only the state goes down, a Decide's answer (new
state, new chunk) is recomposed here, and the file `[SST4, SLE4 rank 1, …, SLE4 rank n]` replaced whole."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import struct

import pytest

from risen_learning import RisenLearningError, _held_wire, held_lanes
from risen_learning import Ask, Moment, School
from risen_learning.trail import Advice
from test_held_lanes import bytes_free, fake_keyring

import _lesson_key


def sealed(counter: int, kid: int = 1) -> bytes:
    """A school's sealed state as the engine gives it: `DSS4`, a key's number, the counter, then opaque bytes."""
    return b"DSS4" + bytes([kid]) + counter.to_bytes(8, "big") + b"a school, sealed" * 3


def lesson(rank: int) -> bytes:
    """A lesson born at counter `rank`: `DSL4`, signed in clear by the test key (-)."""
    return _lesson_key.signed_lesson(rank, b"a day, in clear")


def back(*chunks) -> bytes:
    return _held_wire.write(list(chunks))


STATE = sealed(0)
EMPTY = {"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p", "rectified": []}
DECLARATION = School(axes=("food", "near", "ground"), actions=(2, 5, 9), seats=2)
DAY = [Moment(seat=0, traits=(0.5, -1, 1), action=5, allowed=(2, 5, 9), reward=1.0, origin="lived")]
MOMENTS = [Ask(seat=0, traits=(0.5, 0.5, 1), allowed=(2, 5, 9))]
#: What crosses for them: the wire's form, unchanged (only the client changed).
WIRE_DECLARATION = [["food", "near", "ground"], [2, 5, 9], 2, "own", "known"]
WIRE_DAY = [[0, [0.5, -1.0, 1.0], 5, [2, 5, 9], 1.0, "lived"]]


@pytest.fixture
def door(tmp_path, monkeypatch):
    """A stand-in door that answers as the engine's school does: a declaration its state (counter 0, no chunk), a day
    the delta (new state, new chunk), advice no school chunk. `asked` is what crossed: the request's JSON and the
    container's chunks (`[]` when none was sent)."""
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    monkeypatch.setattr(held_lanes, "_LESSON_KEYS_FOR_TESTS", [(_lesson_key.TEST_KID, _lesson_key.TEST_PUBLIC_HEX)])
    fake_keyring({})
    asked = []

    def request_held(req, wire, session=None):
        assert bytes_free(req), req
        chunks = _held_wire.read(wire) if wire is not None else []
        asked.append((dict(req), chunks))
        if req["type"] == "decide" and isinstance(req.get("receipt"), list):
            if not chunks:
                return {**EMPTY, "sealed": True, "held": True}, back((b"SST4", sealed(0)))
            n = held_lanes.school_counter(chunks[0][1]) + 1
            return {**EMPTY, "sealed": True, "held": True}, back((b"SST4", sealed(n)), (b"SLE4", lesson(n)))
        if req["type"] == "deliberate":
            return {"advice": [9, "silence"][:len(req["fingerprint"])], "audit_failed": False, "deadline": False}, None
        return EMPTY, None

    client = no_real_keychain.signed_client(token="t", session="notes")
    client._request_held = request_held
    return client, asked


def kept(tmp_path) -> list:
    """The school's file, opened: its container's chunks."""
    (f,) = tmp_path.glob("*.lane")
    return _held_wire.read(held_lanes._core().open_at_rest(held_lanes.key(), f.stem, f.read_bytes()))


def test_a_declaration_opens_the_school_and_its_state_alone_goes_with_every_later_gesture(door, tmp_path):
    client, asked = door
    school = client.trail("my-school")
    assert school.write(outcome=DECLARATION).acts == 0
    assert asked[0][0]["receipt"] == WIRE_DECLARATION and asked[0][1] == [] and "tag" not in asked[0][0]
    assert kept(tmp_path) == [(b"SST4", STATE)], "a declaration: its state at counter 0, no chunk"
    day = [Moment(s, (0.5, -1, 1), 5, (2, 5, 9), 1.0, "lived") for s in (0, 1) for _ in range(3)]
    school.write(outcome=day)
    assert asked[1][1] == [(b"SST4", STATE)] and asked[1][0]["receipt"] == [
        [s, [0.5, -1.0, 1.0], 5, [2, 5, 9], 1.0, "lived"] for s in (0, 1) for _ in range(3)]
    advice = school.deliberate(acts=[Ask(0, (0.5, 0.5, 1), (2, 5, 9)), Ask(1, (0, 1, 1), (5, 9))])
    assert isinstance(advice, Advice) and list(advice) == [9, None] and not advice.audit_failed
    assert asked[2][1] == [(b"SST4", sealed(1))] and asked[2][0]["fingerprint"][1] == [1, [0.0, 1.0, 1.0], [5, 9]]
    assert all(k not in asked[2][0] for k in ("acts", "token", "idea", "verb_id", "tag"))


def test_no_request_ever_carries_a_lesson_chunk(door):
    """Deliberate and Decide both send the state alone, however many lessons are kept."""
    client, asked = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    for _ in range(3):
        school.write(outcome=DAY)
        school.deliberate(acts=MOMENTS)
    assert all(not _held_wire.every(chunks, b"SLE4") for _, chunks in asked)
    assert [[k for k, _ in chunks] for _, chunks in asked[1:]] == [[b"SST4"]] * 6


def test_a_decide_s_delta_is_recomposed_in_rank_order_and_the_file_replaced_whole(door, tmp_path):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    for _ in range(3):
        school.write(outcome=DAY)
    assert kept(tmp_path) == [(b"SST4", sealed(3)), (b"SLE4", lesson(1)), (b"SLE4", lesson(2)), (b"SLE4", lesson(3))]
    assert [f.name for f in tmp_path.iterdir()] == [f.name for f in tmp_path.glob("*.lane")], "no tmp, no lock left"
    school.deliberate(acts=MOMENTS)
    assert kept(tmp_path)[0] == (b"SST4", sealed(3)), "advice keeps the school as it was"


def test_a_file_changed_since_it_was_read_is_never_overwritten(door, tmp_path):
    """replaced only if still the file read at the start; otherwise the conflict refusal, nothing forced."""
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    school.write(outcome=DAY)
    (f,) = tmp_path.glob("*.lane")
    request = client._request_held
    other = None

    def meanwhile(req, wire, session=None):  # another process writes the school while this gesture is at the door
        nonlocal other
        answer = request(req, wire, session)
        held_lanes.save(held_lanes.key(), f.stem, {"state": sealed(2, kid=2), "lessons": [lesson(1), lesson(2)]},
                        f.read_bytes())
        other = f.read_bytes()
        return answer

    client._request_held = meanwhile
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == "ACTS_MOVED" and f.read_bytes() == other


def test_a_rotation_replaces_the_state_and_keeps_the_lessons(door, tmp_path):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    school.write(outcome=DAY)
    school.write(outcome=DAY)
    rotated = sealed(2, kid=7)
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, back((b"SST4", rotated)))
    school.write(outcome=DAY)
    assert kept(tmp_path) == [(b"SST4", rotated), (b"SLE4", lesson(1)), (b"SLE4", lesson(2))]


@pytest.mark.parametrize("gesture", ["deliberate", "declaration"])
def test_a_lesson_chunk_outside_a_decide_is_refused_held_not_aimer(door, tmp_path, gesture):
    client, _ = door
    school = client.trail("my-school")
    if gesture == "deliberate":
        school.write(outcome=DECLARATION)
    before = [f.read_bytes() for f in tmp_path.glob("*.lane")]
    client._request_held = lambda req, wire, session=None: (
        {**EMPTY, "advice": [9], "audit_failed": False, "deadline": False}, back((b"SST4", sealed(1)), (b"SLE4", lesson(1))))
    with pytest.raises(RisenLearningError) as e:
        school.deliberate(acts=MOMENTS) if gesture == "deliberate" else school.write(outcome=DECLARATION)
    assert e.value.code == "HELD_NOT_AIMER" and [f.read_bytes() for f in tmp_path.glob("*.lane")] == before


@pytest.mark.parametrize("answer", [
    lambda: back((b"SST4", sealed(2)), (b"SLE4", lesson(2))),  # the counter jumps a lesson
    lambda: back((b"SLE4", lesson(1))),  # a chunk without its state
], ids=["counter-ahead", "no-state"])
def test_a_decide_s_delta_that_does_not_hold_together_keeps_nothing(door, tmp_path, answer):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    before = [f.read_bytes() for f in tmp_path.glob("*.lane")]
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, answer())
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == "HELD_NOT_AIMER" and [f.read_bytes() for f in tmp_path.glob("*.lane")] == before


A = Ask(0, (0.5,), (2,))
M = Moment(0, (0.5,), 2, (2,), 1.0, "x")


@pytest.mark.parametrize("call, why", [
    # the old positional forms are gone, refused before the wire (no double path)
    (lambda t: t.deliberate(fingerprint=[[0, [0.5], [2]]]), "64 hex; the moments to advise go in acts"),
    (lambda t: t.deliberate(acts=[[0, [0.5], [2]]]), "a moment to advise is an Ask"),
    (lambda t: t.decide(receipt=[["a"], [2], 1, "own"]), "a school is written"),
    (lambda t: t.decide(receipt=[[0, [0.5], [2], "⟂decided"]]), "a school is written"),
    (lambda t: t.write(outcome=[[0, [0.5], 2, [2], 1.0, "x"]]), "a lived moment is a Moment"),
    # one sense a parameter
    (lambda t: t.deliberate(fingerprint="f", acts=[A]), "with a fingerprint, a number of acts"),
    (lambda t: t.deliberate(), "a fingerprint to compare, or 1 to 1920 Ask"),
    (lambda t: t.deliberate(acts=[A] * 1921), "1 to 1920"),
    (lambda t: t.deliberate(acts=[Ask(0, (0.5,), (2,), lived=(M,))]), "lived and governed go with decide"),
    (lambda t: t.decide(moment=A, erratum=(0, 1)), "one parameter at a time"),
    (lambda t: t.decide(moment=[0, [0.5], [2]]), "an Ask"),
    (lambda t: t.write(outcome=DECLARATION, confidence=0.5), "never with a school"),
    # the shapes, as before
    (lambda t: t.deliberate(acts=[Ask(0, (1.5,), (2,))]), "traits"),
    (lambda t: t.deliberate(acts=[Ask(0, (0.5,), (2, 2))]), "distinct"),
    (lambda t: t.deliberate(acts=[Ask(0, (0.5,), (0,))]), "numbers 1 to 12"),
    (lambda t: t.write(outcome=[M] * 601), "at most 600"),
    (lambda t: t.decide(moment=Ask(0, (0.5,), (2,), lived=(M,) * 600)), "at most 600"),
    (lambda t: t.write(outcome=[Moment(0, (0.5,), 13, (2,), 1.0, "x")]), "an Action is numbered"),
    (lambda t: t.write(outcome=School(("a",), (2,), seats=0)), "seats 1 or more"),
    (lambda t: t.write(outcome=School((), (2,))), "axes named"),
    (lambda t: t.write(outcome=School(("a",), (2,), shared_reward="yes")), "shared_reward and advise_everywhere"),
    (lambda t: t.write(outcome=School(("a",), 2)), "ascending, each once"),
    (lambda t: t.write(outcome=School(("a",), (5, 2))), "ascending, each once"),
    (lambda t: t.write(outcome=School(("a",), (2, 2))), "ascending, each once"),
    (lambda t: t.write(outcome=School(("a",), (0, 2))), "ascending, each once"),
    (lambda t: t.write(outcome=School(("a",), (2, 13))), "ascending, each once"),
    (lambda t: t.write(outcome=School(("a",), ())), "ascending, each once"),
    (lambda t: t.decide(moment=Ask(0, (0.5,), None)), "the allowed Actions"),
    (lambda t: t.decide(moment=Ask(0, (0.5,), (13,), governed=True)), "the allowed Actions"),
    (lambda t: t.decide(moment=Ask(0, (1.5,), (2,))), "traits"),
    (lambda t: t.decide(moment=Ask(0, (0.5,), (2,), governed="yes")), "True or False"),
    (lambda t: t.write(outcome=[Moment(0, (0.5,), 2, (2,), 1.0, "x", towards=(1.5,))]), "traits"),
])
def test_what_is_not_a_school_s_shape_is_refused_before_anything_crosses(door, call, why):
    client, asked = door
    with pytest.raises(RisenLearningError, match=why):
        call(client.trail("my-school"))
    assert asked == []


def test_a_declaration_may_say_the_school_advises_everywhere(door):
    client, asked = door
    client.trail("my-school").write(outcome=School(("food", "near", "ground"), (2, 5, 9), 2, advise_everywhere=True))
    client.trail("other").write(outcome=School(("food",), (2,), 1, shared_reward=True))
    assert asked[0][0]["receipt"] == [*WIRE_DECLARATION[:4], "any"]
    assert asked[1][0]["receipt"] == [["food"], [2], 1, "shared", "known"]


def test_an_older_state_is_never_kept_over_a_newer_one(door):
    client, asked = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    school.write(outcome=DAY)  # counter 1 kept
    request = client._request_held
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, back((b"SST4", sealed(0))))
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == "SCHOOL_BLOCK_RECOILED"
    client._request_held = request
    school.deliberate(acts=MOMENTS)
    assert asked[-1][1] == [(b"SST4", sealed(1))]  # the newer state stayed


@pytest.mark.parametrize("state, code", [
    (b"", "HELD_SEAL_UNTAGGED"), (b"DSS1" + bytes(60), "HELD_SEAL_UNTAGGED"), (b"DSS4" + bytes(10), "HELD_SEAL_UNTAGGED"),
    (b"DSS4" + bytes(6 * 1024 * 1024), "HELD_WIRE_TOO_LARGE"),  # over the chunk's ceiling
], ids=["empty", "prefix", "short", "too-large"])
def test_an_answer_without_a_school_state_keeps_nothing(door, tmp_path, state, code):
    client, _ = door
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, back((b"SST4", state)))
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").write(outcome=DECLARATION)
    assert e.value.code == code and not list(tmp_path.glob("*.lane"))


@pytest.mark.parametrize("answer, container", [
    ({**EMPTY, "school": "RFNTMw==", "sealed": True}, None),
    ({**EMPTY, "lesson": "RFNMMw==", "sealed": True}, None),
    ({**EMPTY, "sealed": True}, b'{"school": "RFNTMw=="}'),
], ids=["state-in-the-json", "lesson-in-the-json", "no-container"])
def test_a_school_outside_the_container_is_refused_held_not_aimer(door, tmp_path, answer, container):
    client, _ = door
    client._request_held = lambda req, wire, session=None: (answer, container)
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").write(outcome=DECLARATION)
    assert e.value.code == "HELD_NOT_AIMER" and not list(tmp_path.glob("*.lane"))


# ── the retired format: `DSB2`, `SBLK`, refused by their own name, remedy said ─────────────────────────────

#: A container holding the retired `SBLK` (as the shared vectors' `sblk_retired`).
SBLK = b"AIMR" + struct.pack("<III", 3, 1, 0) + b"SBLK" + struct.pack("<QI", 0, 0)


def _plant(tmp_path, client, plain: bytes) -> None:
    """A held file for the school `my-school`, sealed at rest as the SDK seals, holding `plain`."""
    k = held_lanes.key()
    name = held_lanes.place(k, client.trail("my-school"))
    (tmp_path / f"{name}.lane").write_bytes(held_lanes._core().seal_at_rest(k, bytes(12), name, plain))


@pytest.mark.parametrize("plain", [
    lambda: sealed(3).replace(b"DSS4", b"DSB2"),  # a file that is a DSB2 block
    lambda: SBLK,  # a container holding SBLK
    lambda: _held_wire.write([(b"SST4", sealed(3).replace(b"DSS4", b"DSB2"))]),  # a state that is a DSB2 block
], ids=["dsb2-file", "sblk-chunk", "dsb2-state"])
def test_a_school_in_the_retired_format_is_refused_by_its_name_with_its_remedy(door, tmp_path, plain):
    client, asked = door
    _plant(tmp_path, client, plain())
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").deliberate(acts=MOMENTS)
    assert e.value.code == "SCHOOL_FORMAT_RETIRED" and "erase" in e.value.message and "declare" in e.value.message
    assert asked == [], "nothing sent"
    assert client.trail("my-school").forget() == 1 and client.trail("my-school").write(outcome=DECLARATION).acts == 0


def test_an_answer_s_dsb2_state_is_refused_by_its_name(door, tmp_path):
    client, _ = door
    client._request_held = lambda req, wire, session=None: (
        {**EMPTY, "sealed": True}, back((b"SST4", sealed(0).replace(b"DSS4", b"DSB2"))))
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").write(outcome=DECLARATION)
    assert e.value.code == "SCHOOL_FORMAT_RETIRED" and not list(tmp_path.glob("*.lane"))


def test_an_answer_s_sblk_is_refused_held_not_aimer(door, tmp_path):
    client, _ = door
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, SBLK)
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").write(outcome=DECLARATION)
    assert e.value.code == "HELD_NOT_AIMER" and not list(tmp_path.glob("*.lane"))


def test_a_school_is_never_consolidated(door):
    client, asked = door
    client.context = "personal"
    client.trail("my-school").write(outcome=DECLARATION)
    with pytest.raises(RisenLearningError) as e:
        client.consolidate([("my-school", "")])
    assert e.value.code == "INVALID_REQUEST" and len(asked) == 1


@pytest.mark.parametrize("bad", [[], [3], [2, 2]])
def test_one_allowed_answer_per_moment(bad):
    from risen_learning.trail import _advice
    with pytest.raises(RisenLearningError, match="one allowed Action"):
        _advice({"advice": bad}, [[2, 5]])


@pytest.mark.parametrize("advice", [[0], [13], [5, 99], ["maybe"], [True]])
def test_advice_out_of_the_actions_is_refused_by_name(door, advice):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    client._request_held = lambda req, wire, session=None: ({"advice": advice, "audit_failed": False, "deadline": False}, None)
    with pytest.raises(RisenLearningError, match="advice out of the Actions") as e:
        school.deliberate(acts=[Ask(0, (0.5,), (2, 5, 9))])
    assert e.value.code == "ENGINE"


def test_a_school_at_rest_holds_no_more_lessons_than_its_counter(door, tmp_path):
    """a held school's file is `SST4` and n `SLE4`, n bounded by the counter its state's header says,
    before any walk (`HELD_WIRE_TOO_MANY_CHUNKS`); a kind a school's file does not take is `HELD_NOT_AIMER`."""
    client, asked = door
    _plant(tmp_path, client, _held_wire.write([(b"SST4", sealed(1)), (b"SLE4", lesson(1)), (b"SLE4", lesson(2))]))
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").deliberate(acts=MOMENTS)
    assert e.value.code == "HELD_WIRE_TOO_MANY_CHUNKS" and asked == []
    _plant(tmp_path, client, _held_wire.write([(b"SST4", sealed(1)), (b"HLAN", b"a trail")]))
    with pytest.raises(RisenLearningError) as e:
        client.trail("my-school").deliberate(acts=MOMENTS)
    assert e.value.code == "HELD_NOT_AIMER" and asked == []
    _plant(tmp_path, client, _held_wire.write([(b"SST4", sealed(1)), (b"SLE4", lesson(1))]))
    client.trail("my-school").deliberate(acts=MOMENTS)
    assert asked[-1][1] == [(b"SST4", sealed(1))]


def test_a_held_trail_file_is_hlan_and_htag_alone(door, tmp_path):
    client, _ = door
    k = held_lanes.key()
    name = held_lanes.place(k, client.trail("a-trail"))
    for chunks, code in (([(b"HLAN", b"a"), (b"HTAG", b"ab"), (b"HMST", b"m")], "HELD_WIRE_TOO_MANY_CHUNKS"),
                         ([(b"HLAN", b"a")], "HELD_NOT_AIMER")):
        (tmp_path / f"{name}.lane").write_bytes(held_lanes._core().seal_at_rest(k, bytes(12), name, _held_wire.write(chunks)))
        with pytest.raises(RisenLearningError) as e:
            held_lanes.load(k, name)
        assert e.value.code == code


#: A moment asked of the school (`decide(moment=Ask(…))`); on the wire, a day's last moment `[seat, traits, allowed, mark]`.
TO_DECIDE = Ask(0, (0.25, 0.75, 0.5), (2, 5))
TO_ANSWER = Ask(0, (0.25, 0.75, 0.5), (2, 5), governed=True)
WIRE_ASK = {TO_DECIDE: [0, [0.25, 0.75, 0.5], [2, 5], "⟂decided"], TO_ANSWER: [0, [0.25, 0.75, 0.5], [2, 5], "⟂governed"]}


@pytest.mark.parametrize("asked, advice", [(TO_DECIDE, [5]), (TO_ANSWER, [None])])
def test_a_moment_answered_or_decided_gives_its_advice_and_keeps_the_new_block(door, asked, advice):
    """The school Decide's answer reaches the caller as an `Advice` of one case (a `Reading` has no `advice`), and the
    block it gives back is kept for the next gesture, as a day's is."""
    client, sent = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    plain = client._request_held

    def request_held(req, wire, session=None):
        out, back_ = plain(req, wire, session)
        if isinstance(req.get("receipt"), list) and req["receipt"] and len(req["receipt"][-1]) == 4:
            return {"advice": ["silence" if a is None else a for a in advice], "audit_failed": False, "deadline": False,
                    "held": True}, back_
        return out, back_

    client._request_held = request_held
    lived = Moment(0, (0.5, -1, 1), 5, (2, 5, 9), 1.0, "lived", towards=(0.5, 0.5, 1))
    out = school.decide(moment=Ask(asked.seat, asked.traits, asked.allowed, lived=(lived,), governed=asked.governed))
    assert isinstance(out, Advice) and list(out) == advice and not out.audit_failed and not out.deadline
    assert sent[1][0]["receipt"] == [[0, [0.5, -1.0, 1.0], 5, [2, 5, 9], 1.0, "lived", [0.5, 0.5, 1.0]], WIRE_ASK[asked]]
    assert sent[1][1] == [(b"SST4", STATE)]
    school.write(outcome=DAY)
    assert sent[2][1] == [(b"SST4", sealed(1))], "the block the moment gave back goes next"


def test_a_moment_s_refusal_is_an_error_by_its_name(door):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    client._request_held = lambda req, wire, session=None: (
        {"error": "SCHOOL_FORM: a governed answer is the game master's"}, None)
    with pytest.raises(RisenLearningError, match="game master") as e:
        school.decide(moment=TO_ANSWER)
    assert e.value.code == "ENGINE"


# ── -, C2 and P4: a Decide's lesson checked before anything is kept ──────────────────────────────────────────────────

def _flipped(raw: bytes) -> bytes:
    return raw[:-1] + bytes([raw[-1] ^ 1])


@pytest.mark.parametrize("new, code", [
    (lambda: _flipped(lesson(1)), "SCHOOL_BLOCK_REFUSED"),
    (lambda: lesson(2), "SCHOOL_BLOCK_REFUSED"),  # a rank that is not the state's counter
    (lambda: b"DSX4" + lesson(1)[4:], "SCHOOL_BLOCK_REFUSED"),
    (lambda: _lesson_key.signed_lesson(1, kid=9), "SCHOOL_KEY_UNKNOWN"),
    (lambda: b"DSL3" + lesson(1)[4:], "SCHOOL_FORMAT_RETIRED"),
    (lambda: b"DSB2" + bytes(20), "SCHOOL_FORMAT_RETIRED"),
], ids=["signature", "rank", "prefix", "kid", "dsl3", "dsb2"])
def test_a_decide_s_lesson_that_does_not_hold_keeps_nothing(door, tmp_path, new, code):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    before = [f.read_bytes() for f in tmp_path.glob("*.lane")]
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, back((b"SST4", sealed(1)), (b"SLE4", new())))
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == code and [f.read_bytes() for f in tmp_path.glob("*.lane")] == before


def test_a_lesson_of_another_school_is_refused_and_nothing_kept(door, tmp_path):
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    school.write(outcome=DAY)  # lesson 1, the test binding
    before = [f.read_bytes() for f in tmp_path.glob("*.lane")]
    other = _lesson_key.signed_lesson(2, bound=_lesson_key.binding("another trail"))
    client._request_held = lambda req, wire, session=None: ({**EMPTY, "sealed": True}, back((b"SST4", sealed(2)), (b"SLE4", other)))
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == "SCHOOL_BLOCK_REFUSED" and [f.read_bytes() for f in tmp_path.glob("*.lane")] == before


def test_the_published_test_key_is_never_pinned_and_holds_nothing_there(door, tmp_path, monkeypatch):
    """RFC 8032 TEST 1 is never in the pinned list; on that list, a test-signed lesson does not hold."""
    assert all(key != _lesson_key.TEST_PUBLIC_HEX for _, key in held_lanes._core().school_lesson_keys())
    client, _ = door
    school = client.trail("my-school")
    school.write(outcome=DECLARATION)
    before = [f.read_bytes() for f in tmp_path.glob("*.lane")]
    monkeypatch.setattr(held_lanes, "_LESSON_KEYS_FOR_TESTS", None)
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    # kid 1 is pinned to the service's key (c683cd09): the test key's signature does not hold under it
    assert e.value.code == "SCHOOL_BLOCK_REFUSED" and [f.read_bytes() for f in tmp_path.glob("*.lane")] == before


def test_no_environment_adds_a_lesson_key(door, tmp_path, monkeypatch):
    """no environment variable adds or replaces a verification key — the engine's names and ours, naming the test
    key, change nothing."""
    monkeypatch.setattr(held_lanes, "_LESSON_KEYS_FOR_TESTS", None)
    for name in ("SCHOOL_LESSON_SIGNING_KEYS_FILE", "SCHOOL_LESSON_KEYS", "RISEN_LEARNING_SCHOOL_LESSON_KEYS",
                 "RISEN_LEARNING_LESSON_KEYS"):
        monkeypatch.setenv(name, f"1={_lesson_key.TEST_PUBLIC_HEX}")
    client, _ = door
    school = client.trail("my-school")
    monkeypatch.setattr(held_lanes, "_LESSON_KEYS_FOR_TESTS", None)
    school.write(outcome=DECLARATION)
    with pytest.raises(RisenLearningError) as e:
        school.write(outcome=DAY)
    assert e.value.code == "SCHOOL_BLOCK_REFUSED"   # the pinned key alone: the test key's lesson does not hold
