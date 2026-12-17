"""a person's own paths held on their machine — encrypted at rest, the key in the secure store, written whole or not.

The secure store and the door are stand-ins: a dict for the secure store (as `keyring` would answer), and a door that answers
as the engine's held contract does (bytes in, new bytes and a seal out, nothing kept), behind the held wire
(`held-wire/1`): the request's JSON without a byte, its bytes in one container (`engine_boundary`).

    python test_held_lanes.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import hashlib
import hmac
import json
import os
import sys
import tempfile
import time
import types

from no_real_keychain import fake_keyring  # noqa: F401 — the stand-in, re-exported for the other tests
from risen_learning import _held_wire, held_lanes
from risen_learning.client import Client, RisenLearningError

ENGINE_KEY = b"engine-held-lane-v1"


def engine_boundary(door, sent: list | None = None):
    """`Client._request_held`, stood in: the door and the engine's trust boundary (`held-wire/1`). What
    crosses is the request's JSON — never a byte field — and one container (`sent` keeps both); the engine unwraps the
    container into the fields `door` computes on (base64, as before the wire), and wraps its answer's bytes back."""

    def request_held(req, wire, session=None):
        assert not set(held_lanes.BYTE_FIELDS) & set(req), f"a byte field in the request's JSON: {sorted(req)}"
        json.dumps(req)
        if sent is not None:
            sent.append((dict(req), wire))
        chunks = _held_wire.read(wire) if wire is not None else []
        assert wire is None or chunks, "an empty container is never sent"
        b64 = lambda b: base64.b64encode(b).decode()  # noqa: E731
        full = dict(req)
        if req.get("type") == "consolidate":
            pnts = [p for k, p in chunks if k == b"HPNT"]
            assert len(pnts) == len(req["points"]), "one HPNT per point"
            full["points"] = [{**pt, "aimer": b64(p) if p else None} for pt, p in zip(req["points"], pnts)]
        else:
            assert not _held_wire.every(chunks, b"SLE4"), "a school's lessons never go down"
            school, lane, master = (_held_wire.single(chunks, k) for k in (b"SST4", b"HLAN", b"HMST"))
            if school is not None:
                full["school"] = b64(school)
            else:
                full["aimer"] = None if lane is None else b64(lane)
            if master is not None:
                full["master_aimer"] = b64(master)
        answer = dict(door(full))
        back = []
        for field, kind in (("aimer", b"HLAN"), ("school", b"SST4"), ("lesson", b"SLE4")):
            value = answer.pop(field, None)
            if value is not None:
                back.append((kind, base64.b64decode(value)))
        return answer, _held_wire.write(back) if back else None

    return request_held


def bytes_free(req: dict) -> bool:
    """No byte field in a request's JSON (`held-wire/1`)."""
    return not set(held_lanes.BYTE_FIELDS) & set(req) and all(not set(held_lanes.BYTE_FIELDS) & set(p)
                                                                for p in req.get("points") or [])


class Door:
    """The engine, held: a seal appends the act to the bytes it is handed and seals the result; nothing is kept."""

    def __init__(self):
        self.asked = []
        self.untagged = False

    def tag(self, aimer: str) -> str:
        return hmac.new(ENGINE_KEY, aimer.encode(), hashlib.sha256).hexdigest()

    def __call__(self, req: dict) -> dict:
        self.asked.append(dict(req))
        if req.get("aimer") is not None and req.get("tag") != self.tag(req["aimer"]):
            raise RisenLearningError("HELD_LANE_UNSEALED", "the bytes carry no valid seal")
        acts = base64.b64decode(req["aimer"]).decode() if req.get("aimer") else ""
        if req["type"] == "seal":
            acts += f"{req['verb_id']}:{req['outcome']};"
            aimer = base64.b64encode(acts.encode()).decode()
            return {"codes": {"results": "silence"}, "acts": acts.count(";"), "fingerprint": "p",
                    "aimer": aimer, **({} if self.untagged else {"tag": self.tag(aimer)})}
        return {"codes": {"results": "silence"}, "acts": acts.count(";"), "fingerprint": "p", "state": "matches"}


def _checks():
    out = []
    check = lambda name, ok: out.append((name, bool(ok)))  # noqa: E731
    with tempfile.TemporaryDirectory() as d:
        import os

        os.environ["RISEN_LEARNING_LANES"] = d
        door, sent = Door(), []
        client = no_real_keychain.signed_client(token="t", context="personal", session="notes")
        client.request = door
        client._request_held = engine_boundary(door, sent)
        lane = client.lane("alice", "i")

        fake_keyring(None)
        try:
            lane.read()
            said = ""
        except RisenLearningError as e:
            said = e.code
        check("without a keychain: SECURE_STORE_UNAVAILABLE, and nothing is sent", said == "SECURE_STORE_UNAVAILABLE" and not door.asked)

        chain: dict = {}
        fake_keyring(chain)
        lane.seal(3, 1, expect_acts=0)
        first, wire = sent[-1]
        check("a new path goes held, without bytes or tag, and no container", first["held"] is True and wire is None
              and "tag" not in first and bytes_free(first))
        check("expect_acts is not sent on a held path", "expect_acts" not in first)
        check("the key was drawn once into the keychain", len(chain.get((held_lanes.SERVICE, held_lanes.ACCOUNT), "")) == 64)
        files = [f for f in os.listdir(d) if f.endswith(".lane")]
        raw = open(os.path.join(d, files[0]), "rb").read() if files else b""
        check("one file, named by no one", len(files) == 1 and "alice" not in files[0] and "notes" not in files[0])
        check("encrypted at rest: neither the bytes nor the seal in clear",
              b"3:1" not in raw and base64.b64encode(b"3:1;") not in raw and b"tag" not in raw and b"AIMR" not in raw)
        k = held_lanes.key()
        plain = held_lanes._core().open_at_rest(k, files[0][:-5], raw)
        check("at rest, the file holds the container: HLAN + HTAG (the tag, ASCII hex)",
              _held_wire.read(plain) == [(b"HLAN", b"3:1;"), (b"HTAG", door.tag(base64.b64encode(b"3:1;").decode()).encode())])

        reading = lane.seal(4, -1)
        second, wire = sent[-1]
        check("the next gesture carries the kept seal in its JSON, and the bytes in one container (HLAN) alone",
              bytes_free(second) and _held_wire.read(wire) == [(b"HLAN", b"3:1;")]
              and second["tag"] == door.tag(base64.b64encode(b"3:1;").decode()))
        check("the answer is read as before, without the bytes", reading.acts == 2)
        lane.read()
        check("a read carries them too, and writes nothing", sent[-1][0]["type"] == "read" and sent[-1][0]["tag"]
              and _held_wire.read(sent[-1][1])[0][0] == b"HLAN")

        door.untagged = True
        before = open(os.path.join(d, files[0]), "rb").read()
        try:
            lane.seal(5, 1)
            said = ""
        except RisenLearningError as e:
            said = e.code
        check("a seal without its tag is never written", said == "HELD_SEAL_UNTAGGED"
              and open(os.path.join(d, files[0]), "rb").read() == before)
        door.untagged = False

        name = held_lanes.place(k, lane)
        record, raw = held_lanes.load(k, name)
        open(os.path.join(d, f"{name}.lane"), "wb").write(raw + b"")  # same bytes: still fine
        lane.seal(6, 1)  # reads, then the file changes under it before the write
        rec2, raw2 = held_lanes.load(k, name)
        try:
            held_lanes.save(k, name, rec2, raw)  # an older read
            said = ""
        except RisenLearningError as e:
            said = e.code
        check("written only over the file that was read: ACTS_MOVED", said == "ACTS_MOVED"
              and held_lanes.load(k, name)[1] == raw2)

        other = client.lane("bob", "i")
        other_name = held_lanes.place(k, other)
        open(os.path.join(d, f"{other_name}.lane"), "wb").write(raw2)  # alice's file put in bob's place
        try:
            other.read()
            said = ""
        except RisenLearningError as e:
            said = e.code
        check("a file moved to another path does not open", said == "REST_UNOPENED")
        os.unlink(os.path.join(d, f"{other_name}.lane"))

        chain[(held_lanes.SERVICE, held_lanes.ACCOUNT)] = "00" * 32
        held_lanes._KEY_KEPT.clear()  # another process, which reads the secure store again (one draw per process)
        try:
            held_lanes.load("00" * 32, name)  # alice's file, under another key
            said = ""
        except RisenLearningError as e:
            said = e.code
        lane.read()
        check("under another key, the file does not open, and the path reads as new",
              said == "REST_UNOPENED" and sent[-1][1] is None and "tag" not in sent[-1][0])
        chain[(held_lanes.SERVICE, held_lanes.ACCOUNT)] = k
        held_lanes._KEY_KEPT.clear()  # and back: another process again

        held_lanes.ask(client.lane("bob", "i"), "read", {"drop": [], "master": "alice"})
        m, wire = sent[-1]
        master = _held_wire.single(_held_wire.read(wire), b"HMST")
        check("a « what if » with a master here carries the master's seal in its JSON, its bytes in HMST",
              m["master"] == "alice" and bytes_free(m) and master
              and m["master_tag"] == door.tag(base64.b64encode(master).decode()))
        asked = len(door.asked)
        try:
            held_lanes.ask(client.lane("bob", "i"), "read", {"drop": [], "master": "nobody"})
            said = ""
        except RisenLearningError as e:
            said = e.code
        check("a master not held here: MASTER_NOT_HELD, nothing sent", said == "MASTER_NOT_HELD" and len(door.asked) == asked)
        client.consolidate([("alice", "i"), ("carl", "i")])
        c, wire = sent[-1]
        pnts = _held_wire.read(wire)
        check("consolidate sends each path's seal in its point, its bytes in one HPNT, an empty one empty; writes nothing",
              c["type"] == "consolidate" and c["held"] is True and c["context"] == "personal" and bytes_free(c)
              and c["points"][0]["token"] == "alice" and [k for k, _ in pnts] == [b"HPNT", b"HPNT"]
              and c["points"][0]["tag"] == door.tag(base64.b64encode(pnts[0][1]).decode())
              and c["points"][1] == {"token": "carl", "idea": "i", "tag": None} and pnts[1][1] == b"")
        asked = len(door.asked)
        check("erasing is the holder's: the file goes, nothing is asked", lane.erase() == 1 and len(door.asked) == asked
              and not [f for f in os.listdir(d) if f.startswith(name)])
        lane.seal(1, 1)
        check("after erasing, the path starts again new", sent[-1][1] is None)

        jname = held_lanes.place(k, client.lane("dora", "i"))  # a file kept before held-wire/1: JSON, sealed at rest
        old = {"aimer": base64.b64encode(b"1:1;").decode(), "tag": door.tag(base64.b64encode(b"1:1;").decode())}
        open(os.path.join(d, f"{jname}.lane"), "wb").write(
            held_lanes._core().seal_at_rest(k, bytes(12), jname, json.dumps(old).encode()))
        asked = len(sent)
        try:
            client.lane("dora", "i").read()
            said, why = "", ""
        except RisenLearningError as e:
            said, why = e.code, e.message
        check("a JSON file kept before held-wire/1: HELD_NOT_AIMER, its remedy said, nothing sent",
              said == "HELD_NOT_AIMER" and "erase" in why and "seal it again" in why and len(sent) == asked)
        check("its remedy holds: erased, the path seals again", client.lane("dora", "i").erase() == 1
              and client.lane("dora", "i").seal(1, 1).acts == 1)

        cabinet = no_real_keychain.signed_client(token="t", session="notes")
        cabinet.request = door
        cabinet._request_held = engine_boundary(door, sent)
        asked = len(sent)
        cabinet.lane("alice", "i").read()
        check("a cabinet's path is not held here (its post keeps it)", "held" not in door.asked[-1] and len(sent) == asked)
        os.environ.pop("RISEN_LEARNING_LANES")

    import pathlib

    v = json.loads((pathlib.Path(__file__).resolve().parents[1] / "vectors" / "held-lane-v1.json").read_text(encoding="utf-8"))
    vlane = types.SimpleNamespace(client=types.SimpleNamespace(_t=types.SimpleNamespace(url=v["url"]), session=v["session"]),
                                  token=v["token"], idea=v["idea"])
    from risen_learning import probe

    check("the vector: the same file name in the three SDKs", held_lanes.place(v["key"], vlane) == v["name"])
    check("the vector: the same sealed content opens", probe._core().open_at_rest(v["key"], v["name"],
          bytes.fromhex(v["sealed_hex"])).decode() == v["plain"])
    return out


def test_held_lanes(monkeypatch):
    for name in ("keyring", "keyring.backends", "keyring.backends.fail"):  # restored after: no stand-in leaks out
        monkeypatch.delitem(sys.modules, name, raising=False)
    monkeypatch.delenv("RISEN_LEARNING_LANES", raising=False)
    failed = [name for name, ok in _checks() if not ok]
    assert not failed, failed


class _SlowChain:
    """A secure store stand-in that answers slowly (the window two first users met in): it counts what was drawn into it."""

    def __init__(self, other: str | None = None):
        self.kept, self.sets, self.reads, self.other = None, 0, 0, other
        self.lock = __import__("threading").Lock()

    def get_password(self, service, account):
        import time

        time.sleep(0.01)
        with self.lock:
            self.reads += 1
            if self.other and self.reads == 2:  # another process drew it while this one waited for the lock
                self.kept = self.other
            return self.kept

    def set_password(self, service, account, value):
        import time

        time.sleep(0.01)
        with self.lock:
            self.sets += 1
            self.kept = value


def _first_users(n=8):
    """`n` threads at once, a first use each: each takes the key and writes one act on its own path; returns the keys
    and the errors."""
    import threading

    keys, errors = [None] * n, []

    def first_use(i):
        try:
            k = held_lanes.key()
            name = held_lanes._core().lane_name(k, "http://127.0.0.1:1", "notes", f"path-{i}", "i")
            held_lanes.save(k, name, {"aimer": f"act {i}".encode(), "tag": "a" * 64}, None)
            keys[i] = k
        except Exception as e:  # noqa: BLE001 — collected and asserted
            errors.append(e)

    threads = [threading.Thread(target=first_use, args=(i,)) for i in range(n)]
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=30)
    return keys, errors


def _acts(k, n):
    return [(held_lanes.load(k, held_lanes._core().lane_name(k, "http://127.0.0.1:1", "notes", f"path-{i}", "i"))[0]
             or {}).get("aimer") for i in range(n)]


def test_k4_eight_threads_at_their_first_use_draw_one_key_and_every_act_is_read_again(monkeypatch, tmp_path):
    """eight threads at once, a first use each — one key drawn, the same for all,
    and the eight acts written are read again under the key that stays; before, each could draw its own, the last
    one written won, and an act written under a lost key named a file never read again."""
    from risen_learning import kept_sign_in

    chain = _SlowChain()
    monkeypatch.setattr(kept_sign_in, "system_keyring", lambda: chain)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    keys, errors = _first_users()
    assert errors == [], errors
    assert chain.sets == 1 and set(keys) == {chain.kept}
    assert _acts(chain.kept, 8) == [f"act {i}".encode() for i in range(8)], "every act is read again"
    assert len(list((tmp_path / "lanes").glob("*.lane"))) == 8
    assert not list((tmp_path / "lanes").glob("*.lock")), "the lock is left behind"


def test_k1_one_draw_per_process_then_the_key_kept_in_memory(monkeypatch, tmp_path):
    from risen_learning import kept_sign_in

    chain = _SlowChain()
    monkeypatch.setattr(kept_sign_in, "system_keyring", lambda: chain)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    first = held_lanes.key()
    reads = chain.reads
    assert held_lanes.key() == first and chain.reads == reads, "the second use reads no keychain"


def test_k3_a_key_present_is_never_written_again(monkeypatch, tmp_path):
    from risen_learning import kept_sign_in

    present = "cd" * 32
    chain = _SlowChain()
    chain.kept = present
    monkeypatch.setattr(kept_sign_in, "system_keyring", lambda: chain)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    keys, errors = _first_users()
    assert errors == [] and set(keys) == {present} and chain.sets == 0


def test_k2_only_the_value_read_again_is_used(monkeypatch, tmp_path):
    """The key drawn is written, then read again under the lock: the value read again is the one used (here the
    secure store gives back another, as it would if another process wrote last)."""
    from risen_learning import kept_sign_in

    other = "ab" * 32
    chain = _SlowChain(other=other)
    monkeypatch.setattr(kept_sign_in, "system_keyring", lambda: chain)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    assert held_lanes.key() == other and chain.sets == 1


_CHILD = """
import json, os, sys, time
sys.path.insert(0, os.getcwd())
import no_real_keychain  # noqa: F401 — never the real keychain
os.environ["RISEN_LEARNING_LANES"] = sys.argv[4]  # after it: both processes, one place
from risen_learning import held_lanes, kept_sign_in

class FileChain:  # one keychain for both processes: a file, slow, that counts what was drawn into it
    def __init__(self, path):
        self.path = path
    def get_password(self, s, a):
        time.sleep(0.05)
        try:
            return json.load(open(self.path))["key"]
        except (OSError, ValueError, KeyError):
            return None
    def set_password(self, s, a, v):
        time.sleep(0.05)
        try:
            sets = json.load(open(self.path)).get("sets", 0)
        except (OSError, ValueError):
            sets = 0
        with open(self.path, "w") as f:
            json.dump({"key": v, "sets": sets + 1}, f)

chain = FileChain(sys.argv[1])
kept_sign_in.system_keyring = lambda: chain
while time.time() < float(sys.argv[2]):
    time.sleep(0.001)
k = held_lanes.key()
name = held_lanes._core().lane_name(k, "http://127.0.0.1:1", "notes", "path-" + sys.argv[3], "i")
held_lanes.save(k, name, {"aimer": ("act " + sys.argv[3]).encode(), "tag": "a" * 64}, None)
print(k)
"""


def test_k4_two_processes_at_their_first_use_draw_one_key_and_both_acts_are_read_again(monkeypatch, tmp_path):
    """Two processes, one secure store, one place, a first use each at the same instant: one key drawn, both acts read."""
    import json
    import os
    import subprocess
    import time

    script = tmp_path / "child.py"
    script.write_text(_CHILD, encoding="utf-8")
    chain = tmp_path / "keychain.json"
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    start = str(time.time() + 2.0)
    here = os.path.dirname(os.path.abspath(__file__))
    procs = [subprocess.Popen([sys.executable, "-X", "utf8", str(script), str(chain), start, str(i), str(tmp_path / "lanes")], cwd=here,
                              env=dict(os.environ), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
             for i in range(2)]
    outs = [p.communicate(timeout=60) for p in procs]
    assert all(p.returncode == 0 for p in procs), [e for _, e in outs]
    kept = json.loads(chain.read_text())
    assert kept["sets"] == 1 and {o.strip() for o, _ in outs} == {kept["key"]}
    assert _acts(kept["key"], 2) == [b"act 0", b"act 1"]

def test_k6_eight_threads_take_the_lock_sixteen_hundred_times_without_a_refusal(monkeypatch, tmp_path):
    """on Windows a lock being removed refuses its creation as access
    denied — 73 takes out of 1 600 came back refused; now tried again within the bound: none."""
    import threading

    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    (tmp_path / "lanes").mkdir()
    refused = []

    def takes():
        for _ in range(200):
            try:
                with held_lanes._locked("at-rest-key"):
                    pass
            except Exception as e:  # noqa: BLE001 — counted
                refused.append(e)

    threads = [threading.Thread(target=takes) for _ in range(8)]
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=120)
    assert refused == [], f"{len(refused)} of 1600: {refused[:3]}"


def _forbid(d):
    """`d` made unwritable for this user; returns how to give it back (None: this machine cannot forbid it)."""
    import getpass
    import subprocess

    if os.name == "nt":
        who = getpass.getuser()
        subprocess.run(["icacls", str(d), "/deny", f"{who}:(OI)(CI)(W,AD,WD)"], check=True, capture_output=True)
        return lambda: subprocess.run(["icacls", str(d), "/remove:d", who], check=True, capture_output=True)
    if hasattr(os, "geteuid") and os.geteuid() == 0:
        return None  # root writes anywhere
    os.chmod(d, 0o500)
    return lambda: os.chmod(d, 0o700)


def test_k6_a_forbidden_folder_is_refused_by_name_within_six_seconds(monkeypatch, tmp_path):
    import pytest

    d = tmp_path / "lanes"
    d.mkdir()
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(d))
    give_back = _forbid(d)
    if give_back is None:
        pytest.skip("this user writes anywhere")
    try:
        start = time.monotonic()
        with pytest.raises(RisenLearningError) as said:
            with held_lanes._locked("at-rest-key"):
                pass
        assert said.value.code == "ACTS_MOVED" and time.monotonic() - start < 6.0
    finally:
        give_back()


if __name__ == "__main__":
    checks = _checks()
    for name, ok in checks:
        print(("ok  " if ok else "FAIL"), name)
    passed = sum(ok for _, ok in checks)
    print(f"\n{passed}/{len(checks)} checks passed")
    sys.exit(0 if passed == len(checks) else 1)
