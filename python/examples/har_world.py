"""Hello World on HAR: a machine that learns a person's activities from them, as it goes, and hands back what it
does not know. Through the SDK only: one trail per school, `decide` to teach, `deliberate` to ask.

From the Python SDK's folder, once logged in (Client.login()):
    python examples/har_world.py "path/to/UCI HAR Dataset"

What it plays (HAR-6, written before it was played, on 9 December 2026):
1. Two schools. « six » knows the six activities. « postures » knows only sitting, standing and lying: walking is
   never taught to it, and it must hand walking back rather than name a posture.
2. Each school starts from 10 windows per activity of ten persons of the train part (3, 5, 6, 7, 8, 11, 14, 15,
   16, 17). Each trait is brought to [-0.25, 0.25] by the smallest and largest value of that start, then kept within
   [-1, 1].
3. Then each person of the test part, in order, window by window, in short days of 5 windows. The school says an
   activity, or stays silent. A silence is handed to the person: their answer is taught to the school at the end of
   the day, so that the person's own answers help with the rest of their windows. The « postures » school learns
   only the posture answers.
4. The measures, per person and on average: how often the school stays silent (delegated), how often it is right
   when it acts alone, and for « postures », how often walking is handed back.

The witness: the nearest neighbour (1-NN), told to stay silent as often as the school, where its margin is the
smallest, on the same growing set of answers. It is printed beside the school, whichever wins.

The persons are the test part's, but person 2's windows were looked at while the traits were chosen: it is left out.
numpy: this example needs it (pip install numpy), the SDK does not: `import risen_learning` stays without numpy.
The dataset is never downloaded: see data/HAR-SOURCE.md.
"""

from __future__ import annotations

import argparse
import secrets
import time

import numpy as np

try:
    from examples import har_data
except ImportError:
    import har_data
from risen_learning import Ask, Moment, School

ALL = [1, 2, 3, 4, 5, 6]
TEACHERS = [3, 5, 6, 7, 8, 11, 14, 15, 16, 17]
PERSONS = [4, 9, 10, 12, 13, 18, 20, 24]
DAY, START_PER_ACTIVITY, TEACH_DAY = 5, 10, 299
ORIGIN = "har"   # one neutral origin for every lesson: never a person's number nor a window's row


def paced(gesture, **fields):
    """A school gesture, waiting for the next minute when the door answers SCHOOL_RATE (its pace per person)."""
    from risen_learning import RisenLearningError
    for _ in range(4):
        try:
            return gesture(**fields)
        except RisenLearningError as e:
            if "SCHOOL_RATE" not in str(e) and "TOO_FAST" not in str(e):
                raise
            time.sleep(60.5 - time.time() % 60)
    raise RuntimeError("SCHOOL_RATE four times in a row")


def teach(school, pairs):
    """Teaches (traits, activity) pairs in days of at most TEACH_DAY moments; each day ends with a closing moment, a
    copy of its last one (a day's last moment only closes the day: it is no lesson)."""
    for k in range(0, len(pairs), TEACH_DAY):
        part = pairs[k:k + TEACH_DAY]
        day = [Moment(0, tuple(t), a, ALL, 1.0, ORIGIN) for t, a in part]
        paced(school.write, outcome=day + [day[-1]])


def scaler(start):
    lo, hi = start.min(0), start.max(0)
    span = np.where(hi > lo, hi - lo, 1)
    return lambda m: np.clip(np.round(((m - lo) / span - 0.5) * 0.5, 6), -1, 1)


def play_school(client, name, known, person, activity, traits, part, persons):
    train = part == "train"
    start = [int(idx[(j * len(idx)) // START_PER_ACTIVITY]) for p in TEACHERS for a in known
             for idx in [np.where(train & (person == p) & (activity == a))[0]] for j in range(START_PER_ACTIVITY)]
    scale = scaler(traits[start])
    learnt = [([float(v) for v in scale(traits[[i]])[0]], int(activity[i])) for i in start]
    school = client.trail(f"har-{name}-{secrets.token_hex(3)}")
    school.forget()
    paced(school.write, outcome=School(axes=har_data.TRAITS, actions=ALL))
    teach(school, learnt)
    rows, flags = {}, {"deadline": 0, "audit_failed": 0}
    for p in persons:
        idx = np.where(~train & (person == p))[0]
        windows = [([float(v) for v in scale(traits[[i]])[0]], int(activity[i])) for i in idx]
        said, nn, margin = [], [], []
        for k in range(0, len(windows), DAY):
            day = windows[k:k + DAY]
            X = np.array([t for t, _ in day], dtype=np.float32)
            L = np.array([t for t, _ in learnt], dtype=np.float32); Y = np.array([a for _, a in learnt])
            dist = np.sqrt(((X[:, None, :] - L[None]) ** 2).sum(-1))
            best = np.stack([np.where(Y == g, dist, np.inf).min(1) for g in known], 1); order = np.sort(best, 1)
            nn += list(np.array(known)[best.argmin(1)]); margin += list(order[:, 1] - order[:, 0])
            advice = paced(school.deliberate, acts=[Ask(0, tuple(t), ALL) for t, _ in day])
            flags["deadline"] += bool(advice.deadline); flags["audit_failed"] += bool(advice.audit_failed)
            got = [a if isinstance(a, int) else None for a in advice]
            said += got
            answers = [(t, a) for (t, a), g in zip(day, got) if g is None and a in known]
            if answers:
                teach(school, answers); learnt += answers
        rows[p] = measure(np.array([g or 0 for g in said]), np.array([a for _, a in windows]), np.array(nn),
                          np.array(margin), known)
    school.forget()
    return rows, flags


def measure(said, truth, nn, margin, known):
    acts = said > 0; n_acts = int(acts.sum())
    keep = np.zeros(len(said), bool); keep[np.argsort(-margin)[:n_acts]] = True
    r = {"delegated": 1 - acts.mean(), "right_alone": (said[acts] == truth[acts]).mean() if n_acts else float("nan"),
         "witness_right_alone": (nn[keep] == truth[keep]).mean() if n_acts else float("nan")}
    if len(known) < 6:
        k = np.isin(truth, known)
        r.update(postures_spoken=acts[k].mean(), postures_right=(said[k & acts] == truth[k & acts]).mean(),
                 walking_handed_back=(~acts[~k]).mean(), witness_walking_handed_back=(~keep[~k]).mean())
    return r


def run(client, folder, persons=PERSONS):
    person, activity, traits, part = har_data.load_har(folder)
    out = {}
    for name, known in (("six", ALL), ("postures", list(har_data.POSTURES))):
        rows, flags = play_school(client, name, known, person, activity, traits, part, persons)
        out[name] = {"persons": rows, "flags": flags,
                     "mean": {k: float(np.nanmean([r[k] for r in rows.values()])) for k in next(iter(rows.values()))}}
    return out


def show(out):
    for name, res in out.items():
        print(f"school « {name} »  (deadline calls {res['flags']['deadline']}, audit failed {res['flags']['audit_failed']})")
        for p, r in res["persons"].items():
            print(f"  person {p:2d}  " + "  ".join(f"{k} {v:.3f}" for k, v in r.items()))
        print("  mean       " + "  ".join(f"{k} {v:.3f}" for k, v in res["mean"].items()))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("folder", help="the unzipped 'UCI HAR Dataset' folder (see data/HAR-SOURCE.md)")
    ap.add_argument("--persons", default=",".join(map(str, PERSONS)))
    a = ap.parse_args()
    from risen_learning import Client
    show(run(Client.login(), a.folder, [int(p) for p in a.persons.split(",")]))
