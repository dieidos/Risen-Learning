"""A path's words as the client gives them: `Reading`, `WhatIf`, and the reading of an answer into them. Moved out of
`client.py` (its length); `client` re-imports every name, so nothing changes for whoever imports it."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass
class Reading:
    """A path's words — one code per modality: `sure` · `to_see` (« Maybe, if… », with its « if ») · `silence` (no
    precedent), or `unreadable` when the reading failed (contract 7.0.0; `raised_hand` is no longer a served word).
    `because`: per modality, the reason (`filled`, `followed`) and its ORDERED `source` list (§ 10 D4) — an alert's
    (`refused_p`, `ceiling`…) or a silence's (`nothing_elected`, D5); `None` where the modality has none."""
    codes: dict
    acts: int
    fingerprint: str
    verbs: dict | None = None
    emerged: list | None = None
    because: dict | None = None
    already: bool = False  # a retried `seal(expect_acts=n)` whose act had already landed: nothing sealed twice
    rectified: list | None = None  # a trail's: the ranks its errata rectified, in the order they were sealed

    def sources(self, modality: str) -> list:
        """The ordered sources of a modality's word: the first is the one the screen says."""
        return list(((self.because or {}).get(modality) or {}).get("source", []))


@dataclass
class WhatIf:
    """A « what if »: the words before and after, nothing written."""
    codes: dict
    after: dict
    emerged: list
    acts: int
    fingerprint: str
    because: dict | None = None
    because_after: dict | None = None


def _because(b: dict | None) -> dict | None:
    """`because` as the client gives it: each `source` an ordered list. During the 7.0.0 sas, a door that still serves
    one string is read as a one-element list (§ 10 D4)."""
    if b is None:
        return None
    out = {}
    for m, r in b.items():
        if r is None:
            out[m] = None
            continue
        s = r.get("source")
        out[m] = {**r, "source": [s] if isinstance(s, str) else list(s or [])}
    return out


def _reading(a: dict) -> Reading:
    return Reading(a["codes"], a["acts"], a["fingerprint"], a.get("verbs"), a.get("emerged"), _because(a.get("because")),
                   a.get("already") is True, a.get("rectified"))
