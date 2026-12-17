"""Check that each test imports no_real_keychain first, including scripts run outside pytest.

The same isolation rule applies in Rust and TypeScript.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import ast
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
#: Not a test nor an essay: the stand-in itself, and pytest's own entry. The Hello Worlds and their steps go through
#: the real door when run by hand; under the tests, `stand_in_run.py` imports this guard
#: first, then plays them (`test_hello_dts_door.py`, and each developer journey's own test).
NOT_RUN = {"no_real_keychain.py", "conftest.py", "hello_dts_iris.py", "hello_dts_har.py", "door_steps.py",
           "hello_dev_world.py", "hello_dev_shop.py", "hello_dev_accounts.py", "dev_steps.py"}


def first_import(path: Path) -> str | None:
    """The module named by the file's first import (a `from __future__` aside), or None when it imports nothing."""
    for node in ast.parse(path.read_text(encoding="utf-8")).body:
        if isinstance(node, ast.ImportFrom) and node.module == "__future__":
            continue
        if isinstance(node, ast.Import):
            return node.names[0].name
        if isinstance(node, ast.ImportFrom):
            return node.module
    return None


def offenders() -> list[str]:
    return sorted(
        p.name for p in HERE.glob("*.py") if p.name not in NOT_RUN and first_import(p) not in (None, "no_real_keychain")
    )


def test_every_test_and_essay_imports_the_stand_in_first():
    assert offenders() == [], f"import no_real_keychain first in: {offenders()}"


def test_the_stand_in_is_never_the_system_keychain():
    import keyring

    assert type(keyring).__name__ == "module" and keyring.__spec__ is None, "keyring here is the stand-in, built in memory"
    from risen_learning import held_lanes

    assert Path.home() / ".risen-learning" not in [held_lanes.root(), *held_lanes.root().parents], "the held paths are never the real ones"


if __name__ == "__main__":
    bad = offenders()
    print("ok: every file imports no_real_keychain first" if not bad else f"FAIL: {bad}")
    sys.exit(1 if bad else 0)
