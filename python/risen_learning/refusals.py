"""What the refusals of a Board say, the same words in the three languages: a held call without a caller, a `map.aimer`
that does not match `map.json`, a saved Map that lost one of its files, and one another save wrote meanwhile."""

from __future__ import annotations

#: Why a held call cannot be let in when nobody said who calls.
NO_CALLER = "no caller (who=) to read the door for"
#: What to do about a `map.aimer` that does not match `map.json`.
STALE = ("map.aimer does not match map.json: one changed without the other, after a merge or an edit. Review map.json, "
         "then run `risen-learning map --save`")
#: What to do about a saved Map that lost `map.json` or its salt: what it held is in git, and nowhere else.
LOST = ("missing from the saved Map. Restore from git, from the same commit as the other files. To start a new Map "
        "instead, first move the whole .risen-learning folder out of the project: it is your backup")
#: What to do about a Map another agent saved since this one was read: the run it was made with holds the other's alone.
MOVED = ("map.json or salt changed since this Map was opened: another agent or a merge wrote it, so nothing was saved. "
         "Run your tests again, then save again")
#: What to do while another save holds the Map.
BUSY = "another save is in progress. Try again in a moment"
#: Said where the disk has no locks (some network shares): two saves at the same instant are not kept apart.
NO_LOCK = "Warning: this disk does not support file locks. Save the Map from one program at a time."
#: What to do about a salt that is not the one the Map was saved with.
FOREIGN = "salt is not the one map.json was saved with. Restore salt, map.json and map.aimer from git, from the same commit"


def for_whom(who: "str | None") -> str:
    """What a held call's message says of its caller: nothing when there is none."""
    return f" for {who}" if who else ""


class StaleMap(ValueError):
    """`map.aimer` can be read, but it does not say what `map.json` says. `risen-learning map --save` writes it again."""

    def __init__(self, path):
        super().__init__(f"{path}: {STALE}: MAP_LINES_EDITED")


class LostFile(ValueError):
    """The saved Map lost `map.json` or its salt: going on would write a smaller Map over it, or draw another salt."""

    def __init__(self, files):
        super().__init__(f"{' and '.join(files)} {LOST}: {'SALT' if 'salt' in files else 'MAP'}_MALFORMED")


class MovedMap(ValueError):
    """Another save wrote `map.json` since this Board read it, or is writing it: going on would drop what it added."""

    def __init__(self, why):
        super().__init__(f"{why}: ACTS_MOVED")


class ForeignSalt(ValueError):
    """`salt` and `map.json` come from two Maps: every function would look new."""

    def __init__(self):
        super().__init__(f"{FOREIGN}: SALT_MALFORMED")


def check_complete(folder) -> None:
    """A Map was saved here when a `map.*` file is there, whatever its version or a merge tool named it: its salt and
    `map.json` are then expected. `map.aimer` alone can be missing: `map --save` writes it again from `map.json`."""
    from .map_files import LOCK, alone

    def lost() -> "list[str]":
        gone = [name for name in ("salt", "map.json") if not (folder / name).exists()]
        return gone if gone and any(folder.glob("map.*")) else []

    gone = lost()
    if gone and (folder / LOCK).exists():  # looked at again, with no save replacing them
        with alone(folder):
            gone = lost()
    if gone:
        raise LostFile(gone)
