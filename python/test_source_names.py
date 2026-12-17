"""`risen-learning map simulate` named a Map's functions by their fingerprints when the
project had no manifest, hence no index of the code: « an agent cannot correct anything with that ». The Python source,
read without running it, names them now, for the screen only: nothing is written."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os

from risen_learning import code
from risen_learning.team_board import Board


def test_the_source_gives_every_key_a_probe_or_the_observer_would_give(tmp_path):
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "__init__.py").write_text("")
    (tmp_path / "shop" / "invoices.py").write_text(
        "def load(c):\n    return []\n\nclass Cart:\n    def total(self):\n        def add(a):\n            return a\n"
        "        return add(1)\n")
    (tmp_path / "broken.py").write_text("def (:\n")  # a file that does not parse is passed over
    keys = code.python_keys(tmp_path, [os.path.join(os.path.realpath(tmp_path), "")])
    assert {"shop.invoices.load", "invoices.load", "invoices.Cart.total", "invoices.Cart.total.<locals>.add",
            "shop/invoices.py:load", "shop/invoices.py:Cart.total"} <= keys


def test_a_board_without_an_index_names_a_token_from_the_source(tmp_path):
    (tmp_path / "invoices.py").write_text("def amount(lines):\n    return 0\n\ndef invoice_total(lines):\n    return 0\n")
    board = Board("invoices", root=tmp_path, observe=False)
    token = board._ledger.idea("invoices.invoice_total")
    observed = board._ledger.idea("invoices.py:amount")
    assert (board.name(token), board.name(observed)) == ("invoice_total", "amount")
    assert board.name("0123456789abcdef") == "0123456789abcdef"  # nothing names it: its token, as before
