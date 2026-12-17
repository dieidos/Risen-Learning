"""Fisher's Iris, read from this repository only: the fingerprint first, then the rows.

    from iris_data import load_iris
    flowers = load_iris()          # 150 flowers: (traits, action)

The file is `data/iris.csv`, described in `data/IRIS-SOURCE.md` (Fisher 1936, UCI, CC BY 4.0). Nothing is downloaded.
Its sha256 is checked before a single row is read. A file with another fingerprint is refused by name
(`IRIS_ALTERED`).

What a school is sent is only numbers:
- the traits: the four measures (sepal length, sepal width, petal length, petal width), each brought to [0, 1] by
  the smallest and largest value of the 150 flowers. [0, 1] lies inside the [-1, 1] the door accepts.
- the action: the species, as the school's Action number (1 setosa, 2 versicolor, 3 virginica).

Neither a flower's row number nor a species name goes to the school: give each lesson a neutral origin, the same
for every flower, never its row.
"""

from __future__ import annotations

import hashlib
from pathlib import Path

IRIS_CSV = Path(__file__).resolve().parent / "data" / "iris.csv"
IRIS_SHA256 = "0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc"
SPECIES = ("Iris-setosa", "Iris-versicolor", "Iris-virginica")   # Actions 1, 2, 3, in this order
AXES = ("sepal length", "sepal width", "petal length", "petal width")


class IrisRefused(ValueError):
    """The data is refused before it is read: `code` names why."""

    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code


def iris_bytes(path: Path = IRIS_CSV) -> bytes:
    """The file's bytes, only if their sha256 is the one IRIS-SOURCE.md publishes."""
    raw = Path(path).read_bytes()
    found = hashlib.sha256(raw).hexdigest()
    if found != IRIS_SHA256:
        raise IrisRefused("IRIS_ALTERED", f"{Path(path).name} has sha256 {found}, not {IRIS_SHA256}: nothing is read")
    return raw


def measures(path: Path = IRIS_CSV) -> list[tuple[list[float], int]]:
    """The 150 flowers in centimetres, each with its Action number (1, 2 or 3). The empty last line is skipped."""
    rows = []
    for line in iris_bytes(path).decode("ascii").splitlines():
        if not line.strip():
            continue
        *four, species = line.split(",")
        rows.append(([float(v) for v in four], SPECIES.index(species) + 1))
    return rows


def scale(rows: list[tuple[list[float], int]]):
    """The four measures brought to [0, 1] by the 150 flowers' smallest and largest value: (to_traits, to_cm)."""
    lo = [min(x[d] for x, _ in rows) for d in range(4)]
    hi = [max(x[d] for x, _ in rows) for d in range(4)]
    to_traits = lambda cm: [min(1.0, max(0.0, (cm[d] - lo[d]) / (hi[d] - lo[d]))) for d in range(4)]
    to_cm = lambda t: [round(lo[d] + t[d] * (hi[d] - lo[d]), 1) for d in range(4)]
    return to_traits, to_cm


def load_iris(path: Path = IRIS_CSV) -> list[tuple[list[float], int]]:
    """The 150 flowers as a school sees them: (traits in [0, 1], Action number)."""
    rows = measures(path)
    to_traits, _ = scale(rows)
    return [(to_traits(x), action) for x, action in rows]
