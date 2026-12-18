"""The committed Map's files: written by one save at a time, over the Map that save knows, and read back from a merge."""

from __future__ import annotations

import contextlib
import functools
import json
import os
import pathlib
import subprocess
import sys
import threading

from . import probe
from .refusals import BUSY, MOVED, NO_LOCK, ForeignSalt, MovedMap

#: What stays on this machine, never committed: the last run, the outbox, the trials' labels and ranks.
LOCAL_ONLY = ("last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp")
#: Beside the Map, never committed: the system's lock on this file is the save in progress.
LOCK = "save.lock"
#: A save waits this long for another one, in milliseconds.
WAIT = 5_000


def put(file: pathlib.Path, data: "str | bytes") -> None:
    """Writes a file of the folder whole or not at all: an agent reading it meanwhile never meets half of it."""
    from .held_lanes import _replace

    whole = file.with_name(f"{file.name}.{os.getpid()}-{threading.get_ident()}.tmp")
    try:
        whole.write_bytes(data.encode("utf-8") if isinstance(data, str) else data)
        _replace(whole, file)
    finally:
        whole.unlink(missing_ok=True)


def raw(file: pathlib.Path) -> bytes:
    """A file of the folder, waited for while another agent replaces it."""
    from .held_lanes import _patiently

    return _patiently(file.read_bytes)


def read(file: pathlib.Path) -> str:
    """The same as text, its line ends as they were saved: git may give others back."""
    return raw(file).decode("utf-8").replace("\r\n", "\n")


_mine = threading.local()


@contextlib.contextmanager
def alone(folder: pathlib.Path):
    """The local files are read and written again one agent at a time, under the lock of a save; a second call in the
    same thread goes through. They are never worth stopping a run: without the lock after the wait, it goes on."""
    held = getattr(_mine, "folders", ())
    lock = None
    if folder not in held:
        with contextlib.suppress(OSError):  # no folder yet, or one that cannot be written
            lock = probe._core().take_lock(folder / LOCK, WAIT)
    _mine.folders = (*held, folder)
    try:
        yield True if folder in held else (None if lock is None else lock.held)
    finally:
        _mine.folders = held
        if lock is not None:
            lock.release()


def run_writer(write):
    @functools.wraps(write)
    def guarded(board):
        if not board.dir.is_dir():
            return None
        with alone(board.dir) as safe:
            if safe is False:
                print(NO_LOCK, file=sys.stderr)
            if safe is None:
                print("Last run not kept: lock unavailable.", file=sys.stderr)
                return None
            return write(board)
    return guarded


def one_at_a_time(write):
    """The same for a function whose first argument is a Board: what it reads of the folder is what it writes over."""
    @functools.wraps(write)
    def alone_in_its_folder(board, *args, **kwargs):
        with alone(pathlib.Path(board.dir)):
            return write(board, *args, **kwargs)
    return alone_in_its_folder


def local(file: pathlib.Path) -> "str | None":
    """A file of the folder as text, or None without one. Windows can show a file absent while it is replaced: looked
    for again with no agent writing."""
    try:
        return read(file)
    except FileNotFoundError:
        if file.parent in getattr(_mine, "folders", ()) or not (file.parent / LOCK).exists():
            return None
    with alone(file.parent):
        return local(file)


def ignore_local(folder: pathlib.Path) -> None:
    """`.risen-learning/.gitignore` names what stays on this machine; a line missing from an existing one is added."""
    ignore = folder / ".gitignore"

    def missing() -> "tuple[list[str], list[str]]":
        kept = (local(ignore) or "").splitlines()
        return kept, [name for name in LOCAL_ONLY if name not in kept]

    if missing()[1]:
        with alone(folder):
            kept, more = missing()
            if more:
                put(ignore, "".join(f"{line}\n" for line in [*kept, *more]))


def write(folder: pathlib.Path, salt: str, known: "str | None", facts: str, lines: bytes) -> None:
    """Writes `map.json` and `map.aimer`, if the salt is still `salt` and `map.json` still `known` (None: still absent)
    or already `facts`; otherwise another save or a merge came first, and nothing is written."""
    path = folder / "map.json"
    kept = folder / "salt"
    lock = probe._core().take_lock(folder / LOCK, WAIT)
    if lock is None:
        raise MovedMap(BUSY)
    if not lock.held:
        print(NO_LOCK, file=sys.stderr)
    try:
        there = raw(path).replace(b"\r\n", b"\n") if path.exists() else None
        if there not in (None if known is None else known.encode(), facts.encode()) \
                or not kept.exists() or raw(kept).strip() != salt.encode():
            raise MovedMap(MOVED)
        for file, data in ((path, facts.encode()), (folder / "map.aimer", lines)):
            put(file, data)
    finally:
        lock.release()


def saved(folder: pathlib.Path) -> "tuple[str | None, str | None]":
    """The committed `map.json` as a Board opens it, and why its `map.aimer` is refused, if it is. The two files change
    one after the other: when they do not match, or there is none, they are read again once the save in progress is over."""
    path, lines = folder / "map.json", folder / "map.aimer"

    def both():
        try:
            known = read(path)
        except FileNotFoundError:
            return None, None
        try:
            return known, probe._core().map_file_refusal(known, raw(lines))
        except FileNotFoundError:
            return known, None

    seen = both()
    if (seen[0] is not None and seen[1] != "MAP_LINES_EDITED") or not (folder / LOCK).exists():
        return seen
    try:
        lock = probe._core().take_lock(folder / LOCK, WAIT)
    except OSError:  # a folder that cannot be written: no save is in progress
        return seen
    if lock is None:
        raise MovedMap(BUSY)
    try:
        return both()
    finally:
        lock.release()


def check_salt(ledger, known: "str | None") -> None:
    """The Map says which salt it was saved with, since 0.1.2: under another one, nothing of it would match."""
    try:
        kept = json.loads(known).get("salt_mark") if known else None
    except (ValueError, AttributeError):
        return  # no Map at all: refused by its name, where its lines are read
    if kept is not None and kept != ledger.idea("risen-learning: the salt of this Map"):
        raise ForeignSalt()


def in_conflict(folder: pathlib.Path) -> bool:
    """`map.json` carries git's marks."""
    path = folder / "map.json"
    return path.is_file() and b"\n<<<<<<< " in b"\n" + raw(path)


def _sides(folder: pathlib.Path) -> "list[dict] | None":
    """What both sides of the merge started from ({} when git holds none), then git's own copies of the two sides; None
    when git holds no such conflict. The marked file itself is not read."""
    sides = []
    for stage in (1, 2, 3):
        try:
            side = subprocess.run(["git", "show", f":{stage}:./map.json"], cwd=folder, capture_output=True, check=False)
        except OSError:
            return None
        if side.returncode and stage > 1:
            return None
        sides.append({} if side.returncode else json.loads(side.stdout))
    return sides


def join(folder: pathlib.Path) -> "int | None":
    """Joins the two sides of a merge in conflict on `map.json` and writes the Map: how many results each side changed
    in its own way, or None when git holds no such conflict. The last run is left out: it was made before the merge."""
    from .refusals import check_complete

    check_complete(folder)
    salt, text = raw(folder / "salt").decode("utf-8", "replace").strip(), read(folder / "map.json")
    ledger = probe._core().Ledger(salt)
    sides = _sides(folder)
    if sides is None:
        return None
    for side in sides:
        check_salt(ledger, json.dumps(side))
    # Stable Git stages identify the two contributions. Never replay a user's calls here.
    base, left, right = sides
    batch = probe._core().prepare("batch", json.dumps([base, [["2", left], ["3", right]]]))
    if batch is not None:
        facts = ledger.committed_json(batch, None)
        ignore_local(folder)
        write(folder, salt, text, facts, probe._core().map_file(facts))
        return 0
    start, *both = ({(idea, given): out for idea, given, out in side.get("results", [])} for side in sides)
    mine, theirs = both
    apart = 0
    for key in mine.keys() & theirs.keys():
        if mine[key] == theirs[key]:
            continue
        if start.get(key) == mine[key]:
            mine[key] = theirs[key]  # the side that changed it
        elif start.get(key) == theirs[key]:
            theirs[key] = mine[key]
        else:  # both did, each in its own way: neither is taken
            apart += 1
            for side in both:
                side.pop(key)
                if key in start:  # what the next run is compared with: « changed result »
                    side[key] = start[key]
    for side, results in zip(sides[1:], both):
        side["results"] = [[*key, out] for key, out in sorted(results.items())]
    joined = json.loads(probe._core().merged(*map(json.dumps, sides[1:])))
    before = sides[0]  # in each of the two sides: counted once
    joined["ideas"] = {idea: max(1, n - before.get("ideas", {}).get(idea, 0)) for idea, n in joined["ideas"].items()}
    for calls in ("flows", "graph"):
        once = {(a, b): n for a, b, n in before.get(calls, [])}
        joined[calls] = [[a, b, max(1, n - once.get((a, b), 0))] for a, b, n in joined.get(calls, [])]
    facts = ledger.committed_json(json.dumps(joined), None)
    ignore_local(folder)
    write(folder, salt, text, facts, probe._core().map_file(facts))
    return apart
