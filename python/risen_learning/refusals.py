"""What the refusals of a Board say, the same words in the three languages: a held call without a caller, and a
`map.aimer` that does not match `map.json`."""

from __future__ import annotations

#: Why a held call cannot be let in when nobody said who calls.
NO_CALLER = "no caller (who=) to read the door for"
#: What to do about a `map.aimer` that does not match `map.json`.
STALE = ("map.aimer does not match map.json: one changed without the other, after a merge or an edit. Review map.json, "
         "then run `risen-learning map --save`")


def for_whom(who: "str | None") -> str:
    """What a held call's message says of its caller: nothing when there is none."""
    return f" for {who}" if who else ""


class StaleMap(ValueError):
    """`map.aimer` can be read, but it does not say what `map.json` says. `risen-learning map --save` writes it again."""

    def __init__(self, path):
        super().__init__(f"{path}: {STALE}: MAP_LINES_EDITED")
