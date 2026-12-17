"""The Board `risen-learning map --save` opens."""

from __future__ import annotations

from .team_board import Board


class SavedBoard(Board):
    """A `map.aimer` that does not match `map.json` does not stop it, since `map --save` writes it again. Every other
    refusal stands."""

    def _stale(self, lines) -> None:
        pass
