"""A firm's Traces in codes, for the data scientist and the developer — `Client.traces`.

    from risen_learning import Client
    client = Client.login()                                  # the team's door, the firm's direction
    traces = client.traces(sealed_before="2026-11-01")       # every line sealed before that instant
    table = traces.to_arrow()                                # pip install "risen-learning[arrow]"
    frame = traces.to_pandas()
    traces.to_csv("traces.csv")

What comes back is what the core lets out, and nothing more: codes and numbers (`seq`, `rank`, `sealed_at`, `op`,
`idea_id`, `verb_id`, `action`, `threshold`, `outcome`, `timestamp`), the identifiers as opaque tokens (`tr-`, `ag-`,
`jr-`, `sk-`), never a text — schema `traces-codes/1`. The firm's direction alone may ask (`TRACES_DIRECTION_ONLY`); a
sovereign firm's lines never leave its post (`TRACES_ON_THE_POST`). The lines come by pages, followed for you.
"""

from __future__ import annotations

import csv
import struct
from collections.abc import Iterator
from datetime import date, datetime, timezone
from typing import Any

SCHEMA = "traces-codes/1"
#: The Arrow types of the columns the core serves (a column it adds later is read as text).
_ARROW = {"seq": "int64", "rank": "int64", "sealed_at": "int64", "threshold": "int64", "outcome": "int64",
          "confidence": "float64", "rectifies": "int64"}  # a trail's table (`trail.read()`): rank, outcome, confidence


def instant_ms(at: Any) -> int | None:
    """An instant as UTC milliseconds: `None`, an `int` (already milliseconds), a `datetime` (naive is UTC), a `date`
    (its midnight, UTC) or an ISO 8601 string (`Z` or an offset; none is UTC)."""
    if at is None:
        return None
    if isinstance(at, bool):
        raise TypeError("an instant is not a bool")
    if isinstance(at, int):
        return at
    if isinstance(at, str):
        text = at.strip()
        at = datetime.fromisoformat(text[:-1] + "+00:00" if text.endswith(("Z", "z")) else text)
    if isinstance(at, date) and not isinstance(at, datetime):
        at = datetime(at.year, at.month, at.day)
    if isinstance(at, datetime):
        if at.tzinfo is None:
            at = at.replace(tzinfo=timezone.utc)
        return int(at.timestamp() * 1000)
    raise TypeError(f"an instant is an int (ms), a datetime, a date or an ISO string, not {type(at).__name__}")


class Traces:
    """The lines, in the firm's total order: iterate them (`dict` each), count them, or turn them into a table."""

    def __init__(self, columns: list[str], rows: list[list[Any]], schema: str = SCHEMA) -> None:
        self.columns = list(columns)
        self.rows = [list(r) for r in rows]
        self.schema = schema

    def __len__(self) -> int:
        return len(self.rows)

    def __iter__(self) -> Iterator[dict]:
        for r in self.rows:
            yield dict(zip(self.columns, r))

    def __repr__(self) -> str:
        return f"Traces({len(self)} lines, schema {self.schema!r})"

    def to_dicts(self) -> list[dict]:
        return list(self)

    def to_arrow(self) -> Any:
        """A `pyarrow.Table`, its schema named in the metadata — `pip install "risen-learning[arrow]"`."""
        try:
            import pyarrow as pa
        except ImportError as exc:
            raise ImportError('Traces.to_arrow() needs pyarrow: pip install "risen-learning[arrow]"') from exc
        fields = [(c, getattr(pa, _ARROW.get(c, "string"))()) for c in self.columns]
        data = {c: [r[i] for r in self.rows] for i, c in enumerate(self.columns)}
        return pa.table(data, schema=pa.schema(fields).with_metadata({"schema": self.schema}))

    def to_pandas(self) -> Any:
        """A `pandas.DataFrame`, through Arrow (its integer columns keep their nulls)."""
        return self.to_arrow().to_pandas()

    def to_csv(self, path: str) -> int:
        """The same columns as the core's own export (`# traces-codes/1` first); the count of lines written."""
        with open(path, "w", newline="", encoding="utf-8") as f:
            f.write(f"# {self.schema}\n")
            w = csv.writer(f)
            w.writerow(self.columns)
            for r in self.rows:
                w.writerow(["" if v is None else _cell(v) for v in r])
        return len(self.rows)


def _cell(v):
    """A confidence is kept as a 32-bit float: written as the shortest decimal that reads back to that float, 0.8 and
    not 0.800000011920929. Only the text changes; the value kept and sealed does not."""
    if not isinstance(v, float) or v.is_integer():
        return v
    try:
        kept = struct.unpack("<f", struct.pack("<f", v))[0]
    except (OverflowError, struct.error):
        return v
    if kept != v:
        return v  # not a 32-bit value: as it is
    for digits in range(1, 10):
        shorter = float(f"{v:.{digits}g}")
        if struct.unpack("<f", struct.pack("<f", shorter))[0] == v:
            return shorter
    return v
