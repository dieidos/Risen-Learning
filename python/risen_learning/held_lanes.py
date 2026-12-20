"""A person's own lanes, held on their machine (zero retention): nothing of them stays at the relay or the engine.

Personal paths (`Client(context="personal")`) are sealed by the engine on bytes the client hands it (`"held": true`)
and come back as new bytes with the engine's seal (`tag`): the engine keeps no copy, trinity keeps none. This module
keeps them, one file per path, under `~/.risen-learning/lanes/`:

- **Encrypted at rest** (AES-256-GCM, the probes' compiled core), the file's place as associated data: a file moved to
  another place does not open (`REST_UNOPENED`).
- **The key lives in the secure store** (Windows Credential Manager, macOS Keychain, Secret Service on Linux), drawn
  once. Without a secure store — a server, a container, a Linux without a desktop session — every personal gesture is
  refused `SECURE_STORE_UNAVAILABLE`, its cause and its remedy in one line: never a silent fallback to a file.
  It is drawn under the held paths' lock, once per process; two processes whose `RISEN_LEARNING_LANES` differ but
  which share one secure store must have drawn it before they start together.
- **The file's name** is an HMAC of the door, the session, the path's token and its Idea, under a sub-key of that key
  (another sub-key seals: one per use): it names no one, and the same path always finds the same file.
- **The file holds one `.aimer` container** (`held-wire/1`): `HLAN` + `HTAG` for a trail or a lane; for a
  school its state and its lessons, `[SST4, SLE4 rank 1, …, SLE4 rank n]` — only the state goes down, a Decide's
  answer (new state, new chunk) is recomposed here and the file replaced whole. A school in the retired format
  (`DSB2`, `SBLK`) is refused `SCHOOL_FORMAT_RETIRED`, with its remedy: erase it, declare it again. A file kept
  before (JSON) is refused `HELD_NOT_AIMER`, with its remedy: erase the path, seal it again. On the wire, the request's JSON carries the seals, never a byte; the bytes go in one container (`_held_wire`).
- **Written whole, or not at all**: the new bytes and their seal replace the file in one rename, only if the file is
  still the one read before the gesture (`ACTS_MOVED` otherwise). A seal that comes back without its `tag` is never
  written (`HELD_SEAL_UNTAGGED`).
- **At most once** holds by itself: the engine keeps nothing, so an act whose answer was lost was never kept; sending it
  again seals it once. `expect_acts` is therefore not sent for a held path.
- **One machine, its own paths**: nothing is synchronised between two computers.
"""

from __future__ import annotations

import contextlib
import json
import os
import random
import re
import secrets
import threading
import time
from pathlib import Path

from . import _held_wire
from .client import RisenLearningError

#: The secure store entry that holds the at-rest secret.
SERVICE, ACCOUNT = "risen-learning", "held-lanes-v1"
#: What to do without a keychain: said with every SECURE_STORE_UNAVAILABLE, never a fallback.
_REMEDY = ("run the personal steps in a desktop session (Windows, macOS, or Linux with a Secret Service such as GNOME "
           "Keyring or KWallet); nothing was sent")
#: The lock the at-rest secret is drawn under, beside the held paths' files (their names are hex: it names none of them).
_KEY_LOCK = "at-rest-key"
#: one draw per process — the threads take this lock, then the key kept in memory, per secure store.
_KEY_DRAW = threading.Lock()
_KEY_KEPT: list = []  # [(secure store, key)]: the secure store itself is held, so that its identity names it
#: What an at-rest secret is: 64 hex, as it was drawn. Anything else in its entry is present but unread (D2).
_KEY_FORM = re.compile(r"[0-9a-f]{64}")
#: Gestures the engine serves on held bytes.
#: A lane with a Verb keeps its names (`seal` … `erratum`); a trail speaks the four gestures.
HELD = ("seal", "read", "confront", "transmit", "erratum", "write", "deliberate", "decide")


def sealed(kind: str, fields: dict) -> bool:
    """Does this gesture write an act, whose answer's bytes and seal are kept? A lane's `seal` or `erratum`; a trail's
    `write`, or `decide` with an erratum (a sealed act, kept as a write is)."""
    return kind in ("seal", "erratum", "write") or (kind == "decide" and "erratum" in fields)


def root() -> Path:
    """Where the held paths live: `RISEN_LEARNING_LANES` if set, else `~/.risen-learning/lanes`."""
    return Path(os.environ.get("RISEN_LEARNING_LANES") or Path.home() / ".risen-learning" / "lanes")


def _core():
    from . import probe

    return probe._core()


def key() -> str:
    """Load the local encryption key from the secure store and cache it in memory.
    Create a key only if the entry is absent. Reject empty or malformed entries without overwriting them.
    Hold the file lock through creation and verification. Use only the value read back from the store.
    Processes sharing a store but using different RISEN_LEARNING_LANES directories have separate locks.
    Initialise the key before starting those processes concurrently."""
    try:
        from .kept_sign_in import system_keyring

        keyring = system_keyring()  # the secure store alone: a backend that writes a file is no secure store
        if keyring is None:
            raise LookupError("no secure store backend")
        with _KEY_DRAW:
            kept = next((k for chain, k in _KEY_KEPT if chain is keyring), None)
            if kept is None:
                d = root()
                own_folder(d)
                with _locked(_KEY_LOCK):
                    present = keyring.get_password(SERVICE, ACCOUNT)  # None: no entry; "" : an entry, empty
                    if present is None:
                        _write_key(keyring, secrets.token_hex(32))
                    elif not (isinstance(present, str) and _KEY_FORM.fullmatch(present)):
                        raise RisenLearningError("SECURE_STORE_UNAVAILABLE", "an at-rest secret is present but unread: none drawn over it")
                    kept = keyring.get_password(SERVICE, ACCOUNT)
                if isinstance(kept, str) and len(kept) == 64:
                    _KEY_KEPT.append((keyring, kept))
    except RisenLearningError:
        raise  # the lock held beyond its bound: refused by its own name
    except Exception as e:  # noqa: BLE001 — any secure store failure is the same named refusal
        why = str(e) if isinstance(e, LookupError) else type(e).__name__
        raise RisenLearningError("SECURE_STORE_UNAVAILABLE", f"no secure store on this machine ({why}): {_REMEDY}") from None
    if not (isinstance(kept, str) and len(kept) == 64):
        raise RisenLearningError("SECURE_STORE_UNAVAILABLE", f"the secure store did not keep the at-rest secret: {_REMEDY}")
    return kept


def _write_key(keyring, value: str) -> None:
    """The at-rest secret written to the keychain: a drawn key alone, never an empty or other value (D2)."""
    if not (isinstance(value, str) and _KEY_FORM.fullmatch(value)):
        raise RisenLearningError("SECURE_STORE_UNAVAILABLE", "only a drawn at-rest secret (64 hex) is ever written: an empty or other value is never kept")
    keyring.set_password(SERVICE, ACCOUNT, value)


class _Path:
    """Another path of the same client (a « what if »'s master): enough to name its file."""

    def __init__(self, client, token: str, idea: str):
        self.client, self.token, self.idea = client, token, idea


def place(k: str, lane) -> str:
    """The path's file name, from the shared core (an HMAC under the name's sub-key): it names no one."""
    c = lane.client
    return _core().lane_name(k, str(getattr(c._t, "url", "")), str(c.session), lane.token, lane.idea)


def own_folder(folder: Path) -> None:
    """The SDK's folder on this computer, made when missing: the person's alone."""
    folder.mkdir(parents=True, exist_ok=True)
    _private(folder)


def _private(path: Path) -> None:
    with contextlib.suppress(OSError):  # POSIX: the owner alone; on Windows the profile's own rights apply
        os.chmod(path, 0o700 if path.is_dir() else 0o600)


#: What to do with a file kept before the held wire (JSON): no transition (`held-wire/1`).
_REKEEP = "erase this path (`lane.erase()`, `trail.forget()`) and seal it again"
#: What to do with a school kept in a retired format (`DSB2`, `SBLK`; `school/3-zstd3`, `SST3`/`SLE3`): no migration.
_REDECLARE = "erase this school (`trail.forget()`) and declare it again"
#: A held request's or answer's JSON never carries bytes: they travel in the container alone.
BYTE_FIELDS = ("aimer", "school", "lesson", "master_aimer", "lanes")


def _retired(why: str) -> RisenLearningError:
    return RisenLearningError("SCHOOL_FORMAT_RETIRED", f"{why}: {_REDECLARE}")


def _record(chunks) -> dict:
    """A kept file's container as a record: `{"aimer": bytes, "tag": str}` (a trail or lane: `HLAN` + `HTAG`) or
    `{"state": bytes, "lessons": [bytes]}` (a school: `SST4`, then its `SLE4` of rank 1 to n, in order)."""
    kinds = [k for k, _ in chunks]
    if kinds == [b"HLAN", b"HTAG"]:
        return {"aimer": chunks[0][1], "tag": chunks[1][1].decode("ascii")}
    if kinds[:1] == [b"SST4"] and all(k == b"SLE4" for k in kinds[1:]):
        if chunks[0][1][:4] in RETIRED_PREFIXES:
            raise _retired("this held school is in a retired format")
        return {"state": chunks[0][1], "lessons": [p for _, p in chunks[1:]]}
    raise _held_wire.HeldNotAimer("a held file holds HLAN and HTAG, or SST4 and its SLE4")


def _container(record: dict) -> bytes:
    if "state" in record:
        return _held_wire.write([(b"SST4", record["state"]), *((b"SLE4", c) for c in record["lessons"])])
    return _held_wire.write([(b"HLAN", record["aimer"]), (b"HTAG", record["tag"].encode("ascii"))])


def load(k: str, name: str) -> tuple[dict | None, bytes | None]:
    """The path's kept bytes and seal (`{"aimer", "tag"}`, or a school's `{"state", "lessons"}`), with the raw file to
    compare before writing; None, None for a new path. A file kept before `held-wire/1` (JSON) is refused
    `HELD_NOT_AIMER`; a school in the retired format (`DSB2`, `SBLK`), `SCHOOL_FORMAT_RETIRED`."""
    f = root() / f"{name}.lane"
    try:
        raw = _patiently(f.read_bytes)
    except FileNotFoundError:
        return None, None
    try:
        plain = _core().open_at_rest(k, name, raw)  # the SDK's own at-rest seal: the school's stays the engine's
    except ValueError as e:
        raise RisenLearningError(str(e) or "REST_UNOPENED", "this held path does not open here") from None
    if plain[:4] == b"DSB2":
        raise _retired("this held file is a DSB2 block")
    head = _held_wire.first(plain)
    if head is not None and head[0] in _held_wire.RETIRED:
        raise _retired(f"this held file holds an {head[0].decode()}")
    if head is not None and head[0] == b"SST4" and head[1][:4] in RETIRED_PREFIXES:
        raise _retired("this held school is in a retired format")
    try:
        if head is not None and head[0] == b"SST4":  # a school: n lesson chunks, n bounded by its state's counter
            bounds = _held_wire.school_at_rest(int.from_bytes(head[1][5:13], "big"))
        elif head is not None:
            bounds = _held_wire.TRAIL_AT_REST
        else:  # no container at all (a JSON kept before held-wire/1): refused as such, whatever its size
            bounds = None
        return _record(_held_wire.read(plain, only=bounds)), raw
    except (_held_wire.HeldNotAimer, UnicodeDecodeError) as e:
        if getattr(e, "kind", None) in _held_wire.RETIRED:
            raise _retired(f"this held file holds an {e.kind.decode()}") from None
        code = getattr(e, "code", "HELD_NOT_AIMER")
        why = e.why if isinstance(e, _held_wire.HeldNotAimer) else "a tag that is not ASCII"
        raise RisenLearningError(code, f"this held file is no held-wire/1 container ({why}): {_REKEEP}") from None


@contextlib.contextmanager
def _locked(name: str, wait: float = 5.0):
    lock = root() / f"{name}.lock"
    deadline = time.monotonic() + wait
    while True:
        try:
            fd = os.open(lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
            break
        except (FileExistsError, PermissionError):
            # on Windows a lock being removed refuses its creation as access
            # denied, not as present — tried again within the same bound; a folder truly forbidden ends refused by name
            if time.monotonic() > deadline:
                raise RisenLearningError("ACTS_MOVED", "another gesture is writing this path: read it again") from None
            time.sleep(0.02)
    try:
        yield
    finally:
        os.close(fd)
        with contextlib.suppress(FileNotFoundError):
            os.unlink(lock)


def save(k: str, name: str, record: dict, expected: bytes | None) -> None:
    """Replace the path's file with `record` (its container, sealed), in one rename, only if it is still `expected`
    (None: still absent)."""
    d = root()
    own_folder(d)
    f = d / f"{name}.lane"
    sealed = _core().seal_at_rest(k, secrets.token_bytes(12), name, _container(record))
    with _locked(name):
        current = _patiently(f.read_bytes) if f.exists() else None
        if current != expected:
            raise RisenLearningError("ACTS_MOVED", "this path changed since it was read: read it again")
        tmp = d / f"{name}.{secrets.token_hex(4)}.tmp"
        try:
            tmp.write_bytes(sealed)
            _private(tmp)
            _replace(tmp, f)
        finally:  # a rename that failed leaves no sealed copy beside the path
            with contextlib.suppress(FileNotFoundError):
                tmp.unlink()


#: Windows refuses a rename as access denied while another process (an indexer, an antivirus) still holds the target
#: open, for a few milliseconds: tried again within this bound, then refused as it came.
_REPLACE_WAIT, _REPLACE_PAUSE = 5.0, 0.04  # seconds: many agents may want the same file at once
_WINDOWS = os.name == "nt"


def _replace(tmp: Path, f: Path) -> None:
    _patiently(lambda: os.replace(tmp, f))


def _patiently(action):
    """A file another process is replacing refuses to be read too."""
    until = time.monotonic() + _REPLACE_WAIT
    while True:
        try:
            return action()
        except PermissionError:
            if not _WINDOWS or time.monotonic() >= until:
                raise
            time.sleep(random.uniform(0.002, _REPLACE_PAUSE))  # never all at the same instant again


def _personal_key(client):
    if getattr(client, "_application_session", False):
        raise RisenLearningError("SECURE_STORE_UNAVAILABLE", "Application sessions cannot open personal logs")
    return key()


def consolidate(client, paths) -> dict:
    """the engine's consolidation of a person's own held paths (`[(token, idea)]`, 1 to 32), in transit: their
    seals go in the JSON (`points[i]`: token, Idea, tag), their bytes in one container (`HPNT`, in `points` order); the
    engine rebuilds the memories, gives the forms and keeps nothing. An empty path goes as `tag: null` and an empty
    `HPNT` (no container when every path is empty). Nothing is written here."""
    if client.context != "personal":
        raise RisenLearningError("NOT_HELD", "only a person's own paths are consolidated in transit")
    k = _personal_key(client)
    points, chunks = [], []
    for token, idea in paths:
        record, _ = load(k, place(k, _Path(client, token, idea)))
        if record is not None and "state" in record:
            raise RisenLearningError("INVALID_REQUEST", f"`{token}` is a school: a school is not consolidated")
        points.append({"token": token, "idea": idea, "tag": None if record is None else record["tag"]})
        chunks.append((b"HPNT", b"" if record is None else record["aimer"]))
    req = {"type": "consolidate", "held": True, "points": points, "context": client.context}
    # no point with bytes: no container at all, as the TypeScript and Rust clients
    answer, _ = client._request_held(req, _held_wire.write(chunks) if any(p for _, p in chunks) else None)
    return _no_bytes(answer)


def table(lane) -> list[dict]:
    """The held path's acts, read here from its kept bytes (`HLAN`) by the shared core: `[{"rank", "outcome",
    "confidence"}]`, nothing sent (question 19). An empty list for a path not held yet."""
    k = _personal_key(lane.client)
    record, _ = load(k, place(k, lane))
    if record is None or not record.get("aimer"):
        return []
    try:
        return json.loads(_core().trail_table(record["aimer"]))
    except ValueError as e:
        raise RisenLearningError("TABLE_UNREAD", f"the kept bytes are not a readable trace: {e}") from None


#: A school's sealed state (`SST4`, `school/4-lessons-signed`): "DSS4", a key's number, a counter of 8 bytes
#: big-endian, then what only the engine opens — the same plain header as the retired `DSB2` and `DSS3`.
SCHOOL_PREFIX = b"DSS4"
#: A lesson signed in clear (`SLE4`): "DSL4", kid, rank, binding, length, clear, signature — checked by the core
#: (`_core.verified_lesson`) before it is kept.
LESSON_PREFIX = b"DSL4"
#: The retired school formats (`school-state/1`'s `DSB2`, `school/3-zstd3`'s `DSS3` and `DSL3`): refused by their own
#: name, `SCHOOL_FORMAT_RETIRED`.
RETIRED_PREFIXES = (b"DSB2", b"DSS3", b"DSL3")
SCHOOL_MIN_BYTES = 4 + 1 + 8 + 12 + 16
#: The ceiling on a school's state (6 MiB, sealed): the wire's own, one number.
SCHOOL_MAX_BYTES = _held_wire.CEILING[b"SST4"]

#: the one in-process point where a test may replace the pinned lesson keys (`[(kid, 64 hex)]`):
#: private, never exported, never read from the environment, a file, a setting, an argument or the door. `None`:
#: the core's pinned list, `_core().school_lesson_keys()`, the only one a person's lessons are verified against.
_LESSON_KEYS_FOR_TESTS: list | None = None


def _lesson_keys() -> list:
    return _LESSON_KEYS_FOR_TESTS if _LESSON_KEYS_FOR_TESTS is not None else _core().school_lesson_keys()


def school_counter(state) -> int:
    """The counter of a school's sealed state (its raw `SST4`, header `DSS4`): 0 at its declaration, one more for each
    day lived. The state stays opaque; only its counter is read, so that an older state is never kept over a newer one."""
    if isinstance(state, (bytes, bytearray)) and bytes(state[:4]) in RETIRED_PREFIXES:
        raise _retired(f"the school's block is {bytes(state[:4]).decode()}")
    if not isinstance(state, (bytes, bytearray)) or not SCHOOL_MIN_BYTES <= len(state) <= SCHOOL_MAX_BYTES \
            or not state.startswith(SCHOOL_PREFIX):
        raise RisenLearningError("HELD_SEAL_UNTAGGED", "the engine's answer carries no school state: nothing kept")
    return int.from_bytes(state[5:13], "big")


def _verified(lesson: bytes, counter: int, kept: list) -> None:
    """-, C2 and P4 — a Decide's new lesson, checked before anything is kept, in this order: a retired
    format by its name; its shape and Ed25519 signature under the pinned key, and its rank equal to the counter of the
    state of the same answer (the core, one implementation, `verified_lesson`); its binding equal to the one in the
    header of the lessons already kept for this school (no field stored beside them). Any failure:
    `SCHOOL_BLOCK_REFUSED` (or its own name), and neither the state nor the lesson replaces what is kept."""
    if bytes(lesson[:4]) in RETIRED_PREFIXES:
        raise _retired(f"the engine's lesson is {bytes(lesson[:4]).decode()}")
    try:
        binding = _core().verified_lesson(bytes(lesson), counter, _lesson_keys())
    except ValueError as e:
        code = str(e) or "SCHOOL_BLOCK_REFUSED"
        if code == "SCHOOL_FORMAT_RETIRED":
            raise _retired("the engine's lesson is in a retired format") from None
        raise RisenLearningError(code, "the engine's lesson does not hold: nothing kept") from None
    if kept and bytes(kept[0][13:45]) != binding:
        raise RisenLearningError("SCHOOL_BLOCK_REFUSED", "the lesson belongs to another school: nothing kept")


def _kept_school(record, state: bytes, lesson: bytes | None) -> dict:
    """What is kept of a school after an answer (K9d, recomposed here without a post): the new state in place of the
    old, the new lesson appended at the end (a Decide, verified first, C2), or the lessons unchanged (a rotation, a
    declaration). The counter never goes back, and it counts the lessons (lesson i is born at counter i)."""
    counter = school_counter(state)
    old = record if record is not None and "state" in record else None
    if old is not None and counter < school_counter(old["state"]):
        raise RisenLearningError("SCHOOL_BLOCK_RECOILED", "the engine's state is older than the one kept: nothing kept")
    if lesson is not None:
        _verified(lesson, counter, old["lessons"] if old is not None else [])
    lessons = (old["lessons"] if old is not None else []) + ([lesson] if lesson is not None else [])
    if counter != len(lessons):
        raise RisenLearningError("HELD_NOT_AIMER", "the school's counter and its lessons disagree: nothing kept")
    return {"state": state, "lessons": lessons}


def _no_bytes(answer: dict) -> dict:
    """A held answer's JSON carries no bytes (`held-wire/1`): one that does is refused, nothing kept."""
    if any(answer.get(f) is not None for f in BYTE_FIELDS):
        raise RisenLearningError("HELD_NOT_AIMER", "the door's answer carries bytes in its JSON: nothing kept")
    return answer


def ask(lane, kind: str, fields: dict) -> dict:
    """One gesture on a held path: the kept seal goes in the request's JSON, the kept bytes in one container (`HLAN`,
    or a school's state `SST4` alone, and a master's `HMST`); a seal's answer (its `HLAN`, or a school's new `SST4`
    and, for a Decide, its new `SLE4`, verified) replaces them."""
    k = _personal_key(lane.client)
    name = place(k, lane)
    if kind == "erase":  # the holder erases: nothing to ask the engine, which keeps nothing
        f = root() / f"{name}.lane"
        with _locked(name):
            gone = f.exists()
            f.unlink(missing_ok=True)
            for left in root().glob(f"{name}.*.tmp"):  # a sealed copy a failed rename left behind goes with the path
                left.unlink(missing_ok=True)
        return {"erased": int(gone)}
    if kind not in HELD:
        raise RisenLearningError("NOT_HELD", f"`{kind}` is not served on a held path")
    record, raw = load(k, name)
    fields = {f: v for f, v in fields.items() if f != "expect_acts"}  # at most once holds by itself (see above)
    # a trail's bytes and seal, or a school's state alone: its lessons never go down
    held: dict = {"held": True}
    chunks: list = []
    if record is not None and "state" in record:
        school_counter(record["state"])  # a kept state that is no DSS4 state, or too large, never crosses
        chunks.append((b"SST4", record["state"]))
    elif record is not None:
        held["tag"] = record["tag"]
        chunks.append((b"HLAN", record["aimer"]))
    if isinstance(fields.get("master"), str):  # a « what if » folding in another path: its bytes and seal go too
        mrecord, _ = load(k, place(k, _Path(lane.client, fields["master"], lane.idea)))
        if mrecord is None or "aimer" not in mrecord:
            raise RisenLearningError("MASTER_NOT_HELD", "the master path is not held on this machine: nothing was sent")
        held["master_tag"] = mrecord["tag"]
        chunks.append((b"HMST", mrecord["aimer"]))
    if any(kind_ == b"SLE4" for kind_, _ in chunks):  # by construction never; said by its name if it ever were
        raise RisenLearningError("SCHOOL_LESSONS_REFUSED", "a school's lessons never go down: nothing was sent")
    answer, back = lane.client._request_held(lane._req(kind, **fields, **held), _held_wire.write(chunks) if chunks else None)
    _no_bytes(answer)
    try:
        back = _held_wire.read(back, only=_held_wire.ANSWER) if back is not None else []
    except _held_wire.HeldNotAimer as e:
        raise RisenLearningError(e.code, f"the door's answer: {e.why}") from None
    state, aimer = _held_wire.single(back, b"SST4"), _held_wire.single(back, b"HLAN")
    lessons = _held_wire.every(back, b"SLE4")
    deciding = kind == "decide" and record is not None and "state" in record
    if lessons and (not deciding or state is None or len(lessons) > 1):
        raise RisenLearningError("HELD_NOT_AIMER", "a lesson chunk comes back with a Decide's new state alone: nothing kept")
    if state is not None:  # a school's state (declared, taught or rotated): kept with its lessons, opaque here
        save(k, name, _kept_school(record, state, lessons[0] if lessons else None), raw)
        return {f: v for f, v in answer.items() if f != "tag"}
    if sealed(kind, fields):
        tag = answer.get("tag")
        if not (aimer and isinstance(tag, str) and tag and tag.isascii()):
            raise RisenLearningError("HELD_SEAL_UNTAGGED", "the engine's answer carries no bytes or no seal: nothing kept")
        save(k, name, {"aimer": aimer, "tag": tag}, raw)
    return {f: v for f, v in answer.items() if f != "tag"}
