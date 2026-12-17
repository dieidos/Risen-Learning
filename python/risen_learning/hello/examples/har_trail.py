"""Evaluate the UCI HAR recordings using the SDK. Review activity predictions and abstentions.
Record results in a trail, reopen it in a second process and verify the receipts online and offline.

From the Python SDK's folder, once logged in (Client.login()), each step in its own process, in this order:
    python examples/har_trail.py school  "path/to/UCI HAR Dataset" OUT [--person 21]
    python examples/har_trail.py write   "path/to/UCI HAR Dataset" OUT      First Hand: produce, then seal
    python examples/har_trail.py decide  "path/to/UCI HAR Dataset" OUT      Second Hand: transmit a receipt
    python examples/har_trail.py read    "path/to/UCI HAR Dataset" OUT      Third Hand: « what if? », then take up
    python examples/har_trail.py resume  "path/to/UCI HAR Dataset" OUT      the return: read back, from a new process
    python examples/har_trail.py verify  "path/to/UCI HAR Dataset" OUT      the receipts: online, then offline
or all of them, one process each:
    python examples/har_trail.py all     "path/to/UCI HAR Dataset" OUT

What it plays:
0. The school. It starts as the Hello World's « six » school (examples/har_world.py), then reads one person's windows
   of the train part, in short days of 5 windows. It says an activity or stays silent; a silence is handed to the
   person, whose answer is taught. Each day on which it spoke becomes a piece: the windows' lines in the published
   files and what it said. Each piece is fingerprinted (sha256) in OUT/pieces.json.
1. First Hand. Each day is checked, by anyone, without the service: every activity the school said is the label
   published with the dataset (train/y_train.txt), and the piece has its fingerprint. Outcome +1 if all hold, else
   -1; confidence = the part that holds. Each day is written on the person's trail. A second producer claims the first
   10 days with a piece whose first activity was changed: the checks refuse them, and its trail reads so.
2. Second Hand. The trail is decided: the service seals its receipt, saved in OUT/receipt.json.
3. Third Hand. « What if the last days were all I kept? » and « what if 12 days more were right? » are read without
   writing anything. The honest trail's fingerprint is confronted with both trails. Then the second producer's days are
   taken up: each refused day is rectified (an erratum) by the outcome the checks give; nothing is erased.
4. The return. A new process reads both trails again: the same words, the same counts, the same fingerprints.
5. The receipts. Online: they hold, and a copy with one outcome changed does not. Offline, without the network: their
   lessons are the outcomes and confidences recomputed here from the published files.

What the trail says is the word of its last day, elected against its earlier days: the oldest day like it decides,
and the word is what followed that day. An early classification error can therefore affect the final verdict.
numpy: the school step needs it (pip install numpy), the SDK does not. The dataset is never downloaded: see
data/HAR-SOURCE.md.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import secrets
import struct
import subprocess
import sys
from pathlib import Path

ALTERED_AT_MOST = 10   # the second producer claims the first ten days
STEPS = ("school", "write", "decide", "read", "resume", "verify")
from risen_learning import Ask, School  # noqa: E402


def client():
    from risen_learning import Client
    return Client.login()


# the checks: published files only, no service ———————————————————————————————————————————————————————————


def labels(folder):
    return [int(x) for x in (Path(folder) / "train" / "y_train.txt").read_text().split()]


def checks(folder, out, altered=False):
    """Day number -> its checks, each True if it holds: one per window the school spoke on, then the fingerprint."""
    published = labels(folder)
    summary = json.loads((Path(out) / "pieces.json").read_text(encoding="utf-8"))
    days = summary[:ALTERED_AT_MOST] if altered else summary
    result = {}
    for row in days:
        data = (Path(out) / "pieces" / row["file"]).read_bytes()
        piece = json.loads(data)
        if altered:   # the second producer: the first activity said, changed
            k = next(i for i, a in enumerate(piece["said"]) if a is not None)
            piece["said"][k] = piece["said"][k] % 6 + 1
            data = json.dumps(piece, separators=(",", ":")).encode()
        held = [a == published[line] for a, line in zip(piece["said"], piece["lines"]) if a is not None]
        result[row["day_number"]] = held + [hashlib.sha256(data).hexdigest() == row["sha256"]]
    return result


def outcome(held):
    return 1 if all(held) else -1


def confidence(held):
    return sum(held) / len(held)


# the steps ——————————————————————————————————————————————————————————————————————————————————————————————————


def school(folder, out, person):
    import numpy as np  # the school's step needs numpy; the checks, the SDK and the Hello World do not

    try:
        from examples import har_data
        from examples import har_world as hw
    except ImportError:
        import har_data
        import har_world as hw
    person_of, activity, traits, part = har_data.load_har(folder)
    train = part == "train"
    start = [int(idx[(j * len(idx)) // hw.START_PER_ACTIVITY]) for p in hw.TEACHERS for a in hw.ALL
             for idx in [np.where(train & (person_of == p) & (activity == a))[0]] for j in range(hw.START_PER_ACTIVITY)]
    scale = hw.scaler(traits[start])
    learnt = [([float(v) for v in scale(traits[[i]])[0]], int(activity[i])) for i in start]
    s = client().trail(f"har-school-{secrets.token_hex(3)}")
    s.forget()
    hw.paced(s.write, outcome=School(axes=har_data.TRAITS, actions=hw.ALL))
    hw.teach(s, learnt)
    (out / "pieces").mkdir(parents=True, exist_ok=True)
    idx = np.where(train & (person_of == person))[0]
    windows = [([float(v) for v in scale(traits[[i]])[0]], int(activity[i]), int(i)) for i in idx]
    summary, said_all = [], []
    for k in range(0, len(windows), hw.DAY):
        day = windows[k:k + hw.DAY]
        advice = hw.paced(s.deliberate, acts=[Ask(0, tuple(t), hw.ALL) for t, _, _ in day])
        said = [a if isinstance(a, int) else None for a in advice]
        said_all += [(x, a) for x, (_, a, _) in zip(said, day)]
        if any(x is not None for x in said):
            n = len(summary) + 1
            data = json.dumps({"day": k // hw.DAY, "lines": [i for _, _, i in day], "said": said},
                              separators=(",", ":")).encode()
            (out / "pieces" / f"day_{n:03d}.json").write_bytes(data)
            summary.append({"day_number": n, "file": f"day_{n:03d}.json", "sha256": hashlib.sha256(data).hexdigest()})
        answers = [(t, a) for (t, a, _), x in zip(day, said) if x is None]   # the person's answers, taught
        if answers:
            hw.teach(s, answers)
    s.forget()
    (out / "pieces.json").write_text(json.dumps(summary, indent=1), encoding="utf-8")
    spoken = [(x, a) for x, a in said_all if x is not None]
    return {"person": person, "windows": len(said_all), "silent": len(said_all) - len(spoken),
            "right_when_spoken": sum(x == a for x, a in spoken), "spoken": len(spoken), "days": len(summary)}


def trails(out):
    run = json.loads((out / "run.json").read_text(encoding="utf-8"))
    c = client()
    return c, c.trail(f"har-days-{run['id']}"), c.trail(f"har-second-producer-{run['id']}")


def reading(r):
    return {"word": r.codes, "acts": r.acts, "fingerprint": r.fingerprint}


def write(folder, out):
    (out / "run.json").write_text(json.dumps({"id": secrets.token_hex(4)}), encoding="utf-8")
    _, days, second = trails(out)
    for trail, altered in ((days, False), (second, True)):
        for held in checks(folder, out, altered).values():
            trail.write(outcome=outcome(held), confidence=confidence(held))
    return {"days": reading(days.read()), "second_producer": reading(second.read())}


def decide(folder, out):
    _, days, second = trails(out)
    (out / "receipt.json").write_text(json.dumps({"receipt": days.decide()["receipt"]}), encoding="utf-8")
    return {"days": reading(days.read()), "second_producer": reading(second.read())}


def read(folder, out):
    _, days, second = trails(out)
    before = days.read()
    last_5 = days.read(omissions=range(max(before.acts - 5, 0)))
    twelve_more = second.read(hypothesis=[1] * 12)
    after = days.read()
    result = {"if_only_the_last_5": last_5.after, "if_12_more_right": twelve_more.after,
              "nothing_written": (before.fingerprint, before.acts) == (after.fingerprint, after.acts),
              "days_fingerprint_on_days": days.deliberate(fingerprint=before.fingerprint, acts=before.acts),
              "days_fingerprint_on_second_producer": second.deliberate(fingerprint=before.fingerprint, acts=before.acts)}
    right = {n: outcome(h) for n, h in checks(folder, out).items()}
    for rank, n in enumerate(list(right)[:ALTERED_AT_MOST]):
        second.decide(erratum=(rank, right[n]))
    taken_up = second.read()
    (out / "receipt_taken_up.json").write_text(json.dumps({"receipt": second.decide()["receipt"]}), encoding="utf-8")
    result["second_producer_taken_up"] = dict(reading(taken_up), rectified=taken_up.rectified)
    return result


def resume(folder, out):
    first = json.loads((out / "write.json").read_text(encoding="utf-8"))
    third = json.loads((out / "read.json").read_text(encoding="utf-8"))["second_producer_taken_up"]
    _, days, second = trails(out)
    taken_up = second.read()
    return {"days_as_written": reading(days.read()) == first["days"],
            "second_producer_as_taken_up": dict(reading(taken_up), rectified=taken_up.rectified) == third}


def f32(x):
    """A confidence as the service keeps it: a 32-bit float."""
    return struct.unpack("<f", struct.pack("<f", float(x)))[0]


def same(lesson, conf, mark, out):
    """A sealed lesson `[[confidence], mark, outcome]`: the mark is 0 for a day, r + 1 for the erratum of rank r."""
    context, m, o = lesson
    return len(context) == 1 and f32(context[0]) == f32(conf) and m == mark and float(o) == float(out)


def verify(folder, out):
    honest = checks(folder, out)
    refused = list(checks(folder, out, altered=True).values())
    want = {"receipt.json": [(confidence(h), 0, outcome(h)) for h in honest.values()],
            "receipt_taken_up.json": [(confidence(h), 0, outcome(h)) for h in refused]
            + [(1.0, r + 1, outcome(h)) for r, h in enumerate(list(honest.values())[:ALTERED_AT_MOST])]}
    c, result = client(), {}
    for name, lessons in want.items():
        receipt = json.loads((out / name).read_text(encoding="utf-8"))["receipt"]
        a = c.trail("har-verify").decide(receipt=receipt)
        forged = copy.deepcopy(receipt)
        forged["lesson"][0][-1] = 0.0 if forged["lesson"][0][-1] != 0 else 1.0
        f = c.trail("har-verify").decide(receipt=forged)
        offline = len(receipt["lesson"]) == len(lessons) and all(map(same, receipt["lesson"], *zip(*lessons)))
        result[name] = {"holds": a.get("verified") is True and a.get("signer_is_engine_in_service") is True,
                        "reason": a.get("reason"), "forged_refused": f.get("verified") is False,
                        "offline_lessons_recomputed": offline}
    return result


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("step", choices=(*STEPS, "all"))
    ap.add_argument("folder", help="the unzipped 'UCI HAR Dataset' folder (see data/HAR-SOURCE.md)")
    ap.add_argument("out", help="a folder of yours: the pieces, the receipts and each step's answer")
    ap.add_argument("--person", type=int, default=21, help="a person of the train part")
    a = ap.parse_args(argv)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    if a.step == "all":   # one process per step: the return reads what other processes wrote
        for step in STEPS:
            subprocess.run([sys.executable, __file__, step, a.folder, a.out, "--person", str(a.person)], check=True)
        return
    run = {"school": lambda: school(a.folder, out, a.person)}.get(a.step) or (lambda: globals()[a.step](a.folder, out))
    result = run()
    (out / f"{a.step}.json").write_text(json.dumps(result, indent=1), encoding="utf-8")
    print(json.dumps(result, indent=1))


if __name__ == "__main__":
    main()
