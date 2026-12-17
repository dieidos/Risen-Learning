"""Review simulated activity data and verify the receipt. A school recognises a person's activities and
hands back what it does not know; a trail keeps what was decided from it.

    python hello_dts_har.py   through the door https://ai.dieidos.io: you sign in with Google or Microsoft
    pytest hello_dts_har.py   the same journey against the stand-in door of the tests (`stand_in_run.py`)

    floor har          the twelve traits of a window; the files under their sha256; a short day; on the wire
    floor school       the school speaks or stays silent; each day it spoke becomes a piece, fingerprinted
    floor decides      the school chooses an Action; the move played comes back with what followed it
    floor first hand   each day checked against the published labels: write(outcome, confidence)
    floor second hand  decide(): the trail sealed, its receipt kept
    floor third hand   read(omissions), read(hypothesis): « what if », nothing written; deliberate(fingerprint, acts);
                       decide(erratum): the second producer's days taken up, nothing erased
    floor return       another client reads the trail again: the same word, count and fingerprint
    floor + 4          the administration parameters: token, session, trail, endpoint
    floor receipts     decide(receipt): it holds, an altered copy does not; the acts held here are the recomputed ones
    floor +            refusals before the wire, the encrypted file, forget

The twelve parameters, on HAR. Run by hand, it goes through the real door to the engine, as all of the SDK does, and
falls back on nothing; under the tests, the stand-in of `common_base.py` plays the door, with no network. Its windows are made here and close on purpose, not HAR windows: what the school says on them does not measure how right it is on HAR. The full run, on the published dataset and the service, is
`python examples/har_trail.py all "path/to/UCI HAR Dataset" OUT` (DATA-SCIENTISTS.md).
"""

import hashlib
import json
import sys
import tempfile
from pathlib import Path

from . import door_steps as base  # the steps, and the door they go through
from .examples import har_trail
from risen_learning import Ask, Client, Moment, School

try:  # the HAR floor needs numpy; the SDK does not
    import numpy as np

    from .examples import har_data
except ImportError:
    np = har_data = None

#: The labels published with the seven windows: walking (1), and the last window walking upstairs (2).
PUBLISHED = [1, 1, 1, 1, 1, 1, 2]
FIRST_DAY = (0, 1, 2)       # the person answers three windows: the school speaks only near what it was taught
DAYS = ([3, 4], [5, 6])     # then two days of two windows, near the first day's
ALLOWED = [1, 2, 3]   # the moving activities: walking, upstairs, downstairs
ORIGIN = "har"        # one neutral origin: never a person's number nor a window's row
seat, reward = 0, 1.0  # one seat for a classifier; a right answer is worth 1
#: The windows the school chooses on, one session each; the labels published for them (walking, once upstairs).
#: Window k+1 followed the choice on k (its `to`); window k+2 is the lived one sent next, window k+3 its `to` when a
#: choice follows (the engine keeps the choice itself only when the lived window before it is observed); the next
#: choice is on k+4. The last session asks nothing more: its lived window is the day's last, never observed, no `to`.
SESSIONS = (0, 4, 8, 12, 16)
LABELS = {0: 1, 2: 1, 4: 1, 6: 1, 8: 2, 10: 1, 12: 1, 14: 1, 16: 1, 18: 1}
#: On the stand-in, the wrong choices of the five sessions (measured; the engine says its own).
STAND_IN_ERRORS = 1


def window(k: int) -> list[float]:
    """Twelve traits of a moving window, made here: no person's window (the stand-in reads only the Action numbers)."""
    return [round(0.01 * k, 2)] * 12


def near(k: int) -> list[float]:
    """Twelve traits made here, not a HAR window, a small step apart on purpose: the school speaks only near what it was
    taught. What it says on them does not measure how right it is on HAR: `examples/har_trail.py all` does."""
    return [round(((i * 5) % 12 - 5.5) / 10 + 0.001 * k, 3) for i in range(12)]


def journey() -> int:
    if base.receipt_handoff("har"):
        return 0
    lanes = base.lanes()
    print("Hello, data scientist world, on HAR — simulated movements. UCI HAR measurements are a separate study.")
    base.tell("the twelve traits' names once, then numbers: traits of windows made on this machine, no person's "
              "window; your outcomes and confidences.", 45)
    rl = base.sign_in("notebook")
    names = {n: base.run_name(n) for n in ("har", "har-days", "har-second-producer", "har-school", "har-decides",
                                           "other")}
    folder = Path(tempfile.mkdtemp(prefix="hello-dts-har-"))
    (folder / "train").mkdir()
    (folder / "train" / "y_train.txt").write_text("\n".join(map(str, PUBLISHED)) + "\n")
    out = folder / "out"
    (out / "pieces").mkdir(parents=True)
    results, second = rl.trail(names["har-days"]), rl.trail(names["har-second-producer"])
    state = {}

    print("\nfloor har (recognise an activity: a phone at the waist, twelve traits, six Actions)")
    phone = rl.trail(names["har"])
    if np is None:
        print("    – not played: the HAR floor needs numpy (pip install numpy); the SDK does not")
    else:

        @base.step("the twelve traits of a window: where gravity points, how much the body moves")
        def _():
            rng = np.random.default_rng(0)
            still = np.zeros((2, 128, 9)); still[0, :, 8] = 1.0; still[1, :, 6] = 1.0     # lying (gravity on z), standing (on x)
            moving = still[1:].copy(); moving[0, :, :6] += rng.normal(0, 0.3, (128, 6))   # walking: the same tilt, moving
            state["windows"] = har_data.traits_of(np.concatenate([still, moving]))
            assert state["windows"].shape == (3, 12) and len(har_data.TRAITS) == 12

        @base.step("Python local check: the files are read only under their published sha256; a missing or altered one is refused by name")
        def _():
            with tempfile.TemporaryDirectory() as d:
                for code in ("HAR_MISSING", "HAR_ALTERED"):
                    try:
                        har_data.load_part(d, "test")
                    except har_data.HarRefused as e:
                        assert e.code == code
                    else:
                        raise AssertionError("not refused")
                    for rel, (size, _) in har_data.FINGERPRINTS.items():   # the right sizes, not the right bytes
                        (Path(d) / rel).parent.mkdir(parents=True, exist_ok=True)
                        (Path(d) / rel).write_bytes(b"0" * size)

        @base.step("a short day: compare walking advice before and after a labelled example")
        def _():
            lie, stand, walk = (list(map(float, np.clip(w / 10, -1, 1).round(6))) for w in state["windows"])
            allowed = [1, 2, 3, 4, 5, 6]
            phone.write(outcome=School(axes=har_data.TRAITS, actions=allowed))
            phone.write(outcome=[Moment(seat, lie, 6, allowed, 1.0, "har"), Moment(seat, stand, 5, allowed, 1.0, "har")])
            (before,) = phone.deliberate(acts=[Ask(seat, walk, (1, 2, 3))])
            assert before is None if base.STAND_IN else before in [*ALLOWED, None], "no walking precedent: the window is handed back"
            phone.write(outcome=[Moment(seat, walk, 1, allowed, 1.0, "har")])                   # the person's answer, taught
            (after,) = phone.deliberate(acts=[Ask(seat, walk, (1, 2, 3))])
            assert after == 1 if base.STAND_IN else after in [*ALLOWED, None]
            print(f"    walking: before {before if before is not None else 'Silence'}, after {after if after is not None else 'Silence'} ({base.door()} advice)")

        @base.step("on the wire: the twelve traits' names once, then numbers; no person, no window's row, one origin")
        def _():
            days = [r["receipt"] for r in base.ASKED if isinstance(r.get("receipt"), list) and r["receipt"]
                    and all(isinstance(m, list) and len(m) == 6 and len(m[1]) == 12 for m in r["receipt"])]
            lessons = [m for day in days for m in day]
            assert len(lessons) == 3 and all(m[5] == "har" for m in lessons)
            assert sum(repr(base.ASKED).count(repr(name)) for name in har_data.TRAITS) == 12, "each trait's name, once"

    print("\nfloor school (it speaks, or hands the window back)")

    @base.step("write(outcome=School(…)): the declaration opens the school")
    def _():
        school = state["school"] = rl.trail(names["har-school"])
        school.write(outcome=School(axes=[f"t{i}" for i in range(12)], actions=(1, 2, 3, 4, 5, 6)))

    @base.step("deliberate(acts=[Ask(…)]): silence on the first day; the person's answers are taught")
    def _():
        school = state["school"]
        first = state["asked"] = list(school.deliberate(acts=[Ask(seat, near(k), ALLOWED) for k in FIRST_DAY]))
        assert first == [None] * 3 if base.STAND_IN else all(a in [*ALLOWED, None] for a in first)
        school.write(outcome=[Moment(seat, near(k), PUBLISHED[k], ALLOWED, reward, ORIGIN) for k in FIRST_DAY])

    @base.step("the next days it speaks; each day it spoke is a piece, its sha256 in pieces.json")
    def _():
        summary, silent = [], 0
        for n, lines in enumerate(DAYS, 1):
            advice = list(state["school"].deliberate(acts=[Ask(seat, near(k), ALLOWED) for k in lines]))
            assert advice == [1, 1] if base.STAND_IN else all(a in [*ALLOWED, None] for a in advice)
            said = [a if a in ALLOWED else None for a in advice]                # a silence is no word: never judged
            silent += said.count(None)
            if all(a is None for a in said):
                continue                                                          # a silent day is no piece
            data = json.dumps({"day": n, "lines": lines, "said": said}, separators=(",", ":")).encode()
            (out / "pieces" / f"day_{n:03d}.json").write_bytes(data)
            summary.append({"day_number": n, "file": f"day_{n:03d}.json", "sha256": hashlib.sha256(data).hexdigest()})
        (out / "pieces.json").write_text(json.dumps(summary))
        print(f"    asked the person {state['asked'].count(None)} times, then answered alone "
              f"({base.door()} advice); silent on {silent} of {sum(map(len, DAYS))} windows")
        assert summary, "the school stayed silent on every window: nothing to judge"
        assert state["school"].forget() == 1

    print("\nfloor school decides (it chooses an Action; the move played comes back)")

    @base.step("decide(moment=Ask(…)): the school chooses an Action")
    def _():
        school = state["decides"] = rl.trail(names["har-decides"])
        school.write(outcome=School(axes=[f"t{i}" for i in range(12)], actions=(1, 2, 3, 4, 5, 6)))
        advice = school.decide(moment=Ask(seat, window(0), ALLOWED)).advice
        assert len(advice) == 1 and advice[0] in ALLOWED                       # one Action, nothing else
        state["chosen"] = {0: advice[0]}

    @base.step("each session, the move played comes back with what followed it (towards), then the next window to choose on")
    def _():
        school, chosen, marks = state["decides"], state["chosen"], []
        errors = 0
        for k in SESSIONS:
            a = chosen[k]
            played, r = a, 1.0 if a == LABELS[k] else -1.0                         # the move played is its own
            errors += r < 0
            nxt = k + 4 in SESSIONS
            lived = [Moment(seat, window(k), played, ALLOWED, r, towards=window(k + 1), decided=True),  # what followed k
                     Moment(seat, window(k + 2), LABELS[k + 2], ALLOWED, reward, ORIGIN, towards=window(k + 3))]
            if nxt:                                                                  # the next window to choose on
                (chosen[k + 4],) = school.decide(moment=Ask(seat, window(k + 4), ALLOWED, lived=lived)).advice
            else:                                          # the day's last lived window: never observed, no towards
                lived[1] = Moment(seat, window(k + 2), LABELS[k + 2], ALLOWED, reward, ORIGIN)
                school.write(outcome=lived)
            if k + 4 in SESSIONS:
                assert chosen[k + 4] in ALLOWED
            marks.append(f"{r:g}")
        if base.STAND_IN:
            assert errors == STAND_IN_ERRORS, errors
        print(f"    {len(SESSIONS)} sessions: {' '.join(marks)}   (1 right, -1 wrong)")
        print(f"    {errors} wrong of {len(SESSIONS)} ({base.door()} advice)")
        print("    each choice is scored against the label published for its own window, not against what came next")

    @base.step("a moment returned that is not the one decided, or towards on the last lived moment: refused by name")
    def _():
        school = state["decides"]
        school.decide(moment=Ask(seat, window(20), ALLOWED))
        for day, says in (([Moment(seat, window(21), 1, ALLOWED, 0.0, towards=window(22), decided=True),  # not the one decided
                            Moment(seat, window(22), 1, ALLOWED, 1.0, ORIGIN)], "is the one this school decided"),
                          ([Moment(seat, window(20), 1, ALLOWED, 0.0, towards=window(21), decided=True),
                            Moment(seat, window(22), 1, ALLOWED, 1.0, ORIGIN, towards=window(23))], "no `to`")):  # last: none
            try:
                school.write(outcome=day)
            except base.risen_learning.RisenLearningError as e:
                assert "SCHOOL_FORM" in str(e) and says in str(e), str(e)
                assert repr(window(21)[0]) not in str(e) and repr(window(23)[0]) not in str(e)  # nothing sent is quoted
            else:
                raise AssertionError("not refused")
        assert school.forget() == 1

    print("\nfloor first hand (produce, then seal)")

    @base.step("check the recorded predictions against the simulated labels locally")
    def _():
        state["checks"] = har_trail.checks(folder, out)
        assert state["checks"] == {1: [True, True, True], 2: [True, False, True]} or not base.STAND_IN
        state["altered"] = har_trail.checks(folder, out, altered=True)
        assert all(har_trail.outcome(h) == -1 for h in state["altered"].values()), "a changed piece is refused"

    @base.step("write(outcome, confidence): one act per day, on the person's trail and on the second producer's")
    def _():
        for held in state["checks"].values():                               # the person's days
            results.write(outcome=har_trail.outcome(held), confidence=har_trail.confidence(held))
        for held in state["altered"].values():                              # the second run's, one day changed
            second.write(outcome=har_trail.outcome(held), confidence=har_trail.confidence(held))
        assert (results.read().acts, second.read().acts) == (2, 2)

    print("\nfloor second hand (receive, test, transmit)")

    @base.step("decide(): the trail sealed; its receipt is kept in a file of yours, no credential in it")
    def _():
        taken = results.decide()
        state["receipt"] = taken["receipt"]
        (out / "receipt.json").write_text(json.dumps({"receipt": taken["receipt"]}))
        assert isinstance(taken["receipt"], dict)
        assert "signer_id" in taken["receipt"] and "kid" not in taken["receipt"]  # v6 names its signer `signer_id`

    print("\nfloor third hand (take up again)")

    @base.step("read(omissions), read(hypothesis): « what if », before and after; nothing written")
    def _():
        before = state["before"] = results.read()
        alone, supposed = results.read(omissions=[0]).after, second.read(hypothesis=[1] * 12).after
        assert (alone, supposed) == ({"trail": "silence"}, {"trail": "sure"}) or not base.STAND_IN
        assert alone["trail"] in ("sure", "to_see", "silence") and supposed["trail"] in ("sure", "to_see", "silence")
        assert (results.read().fingerprint, results.read().acts) == (before.fingerprint, before.acts)

    @base.step("deliberate(fingerprint, acts): the trail's fingerprint is its own, not the second producer's")
    def _():
        before = state["before"]
        assert results.deliberate(fingerprint=before.fingerprint, acts=before.acts) == "confronted"
        assert second.deliberate(fingerprint=before.fingerprint, acts=before.acts) == "not-confronted"

    @base.step("decide(erratum=(rank, outcome)): each refused day taken up by the recomputed outcome, never erased")
    def _():
        right = [har_trail.outcome(h) for h in state["checks"].values()]
        for rank, outcome in enumerate(right):
            words = second.decide(erratum=(rank, outcome))
        assert words.acts == 4 and words.rectified == [0, 1], (words.acts, words.rectified)   # every refused day
        state["taken_up"] = second.read()

    print("\nfloor return (read back)")

    @base.step("another client, the same trails: the same word, count and fingerprint")
    def _():
        again = base.sign_in("notebook")   # signed in again: a new client, same notebook
        for name, was in (("har-days", state["before"]), ("har-second-producer", state["taken_up"])):
            now = again.trail(names[name]).read()
            assert (now.codes, now.acts, now.fingerprint) == (was.codes, was.acts, was.fingerprint)

    print("\nfloor + 4 (the administration parameters)")

    @base.step("sign-in: Client.login() carries the sign-in on each call")
    def _():
        assert results.client is rl

    @base.step("session: the notebook's name, given at sign-in")
    def _():
        assert rl.session == "notebook"

    @base.step("trail: one name, one trail; another name holds nothing of it")
    def _():
        assert results.read().acts == 2 and rl.trail(names["other"]).read().acts == 0

    @base.step("endpoint: the door's address, https://ai.dieidos.io unless told")
    def _():
        assert rl._endpoint.startswith("https://")
        assert Client(endpoint="https://door.example")._endpoint == "https://door.example"

    print("\nfloor receipts (verify)")

    @base.step("decide(receipt=…): the kept receipt holds; an altered copy does not")
    def _():
        receipt = json.loads((out / "receipt.json").read_text())["receipt"]
        held = results.decide(receipt=receipt)
        assert held["verified"] is True and held["signer_is_engine_in_service"] is True
        altered = results.decide(receipt={**receipt, "tolerance": 0.5})
        assert altered["verified"] is False and altered["signer_is_engine_in_service"] is True
        base.share_receipt("har", receipt)

    @base.step("offline: the acts held on this machine are the outcomes and confidences recomputed from the labels")
    def _():
        held = [(r["outcome"], r["confidence"]) for r in results.read().to_dicts()]
        want = [(har_trail.outcome(h), har_trail.confidence(h)) for h in state["checks"].values()]
        assert all(o == w and har_trail.f32(c) == har_trail.f32(wc) for (o, c), (w, wc) in zip(held, want))
        assert len(held) == len(want)

    print("\nfloor + (what holds around)")

    @base.step("malformed gestures are refused by name, before the door")
    def _():
        base.refused(lambda: results.write(outcome=2))
        base.refused(lambda: results.write(outcome=1, confidence=1.5))
        base.refused(lambda: results.read(hypothesis=[0, 3]))
        base.refused(lambda: results.decide(erratum=(-1, 1)))
        base.refused(lambda: phone.deliberate(acts=[Ask(seat, (0.5,), (0,))]))
        base.refused(lambda: rl.trail(""))

    @base.step("held here, encrypted: no file names a trail or shows an act in the clear")
    def _():
        assert base.shown_in_clear(lanes, tuple(names[n] for n in ("har-days", "har-second-producer", "har-school"))) == []

    @base.step("forget(): each trail's file goes from this machine")
    def _():
        assert results.forget() == 1 and second.forget() == 1 and phone.forget() == (0 if np is None else 1)
        assert not base.STAND_IN or not list(lanes.glob("*.lane"))   # on your machine, your other trails stay

    return base.end("the engine's words, fingerprints, receipts and advice (the stand-in's), and the receipt's own "
                    "lessons (the stand-in serves the public vectors' receipt, not this trail's); the full run is "
                    "examples/har_trail.py.")


if __name__ == "__main__":
    sys.exit(journey())
