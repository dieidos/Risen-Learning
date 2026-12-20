"""Python code is read in Python: what each name means, and nothing of the folder runs or is imported."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import os
import pathlib
import shutil
import sys

import pytest
from risen_learning import probe, project

WITNESS = "import pathlib\npathlib.Path(__file__).with_suffix('.ran').write_text('')\n"


def write(root: pathlib.Path, files: dict) -> pathlib.Path:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding="utf-8", newline="\n")
    return root


def flows(root: pathlib.Path, doors: list) -> str:
    """The Map's own lines, once those doors are named: what each of them holds."""
    write(root, {"pyproject.toml": "", ".risen-learning/doors": "\n".join(doors) + "\n"})
    said: list[str] = []
    project.run(str(root), say=said.append)
    return "\n".join(said)


def test_a_name_means_the_function_it_reaches(tmp_path):
    root = write(tmp_path / "shop", {
        "shop/__init__.py": "from .stock import take as remove\n",
        "shop/stock.py": "class Shelf:\n    def take(self):\n        return checked()\n\n\ndef take():\n    return Shelf().take()\n\n\n"
                         "def checked():\n    return 1\n\n\ndef alone():\n    return 2\n",
        "src/desk/sell.py": "import shop\n\n\ndef sell():\n    def inner():\n        return shop.remove()\n    return inner()\n",
        "broken.py": "def (:\n",
        "tests/test_sell.py": "from desk.sell import sell\n\n\ndef test_sell():\n    assert sell() == 1\n",
    })
    said = flows(root, ["src/desk/sell.py:sell"])
    assert "read" in said and "not read" not in said
    held = next(line for line in said.split("\n") if "⊃" in line)
    assert "sell ⊃" in held and all(name in held for name in ("inner", "take", "checked")) and "alone" not in held
    files = json.loads(probe._core().code_files((root / "index.scip").read_bytes()))
    assert "broken.py" in files  # read, and nothing invented of it: once repaired, the index is old


def test_nothing_of_the_folder_runs(tmp_path, monkeypatch):
    names = ["jedi/__init__", "parso/__init__", "json", "ast", "sitecustomize", "usercustomize", "conftest", "setup", "shop"]
    root = write(tmp_path / "shop", {f"{n}.py": WITNESS + "def sell():\n    return 1\n" for n in names})
    import _socket
    if getattr(_socket, "__file__", None):
        shutil.copy(_socket.__file__, root / f"native{pathlib.Path(_socket.__file__).suffix}")
    write(root, {"use.py": "import native\nimport json\nfrom shop import sell\n\n\ndef use():\n    native.socket()\n    return sell()\n",
                 "pyproject.toml": ""})
    for name in ("node", "npx", "npm"):
        write(root, {f"{name}.cmd": f"echo > {name}.ran\n"})
    monkeypatch.setenv("PYTHONPATH", str(root))
    monkeypatch.setenv("PATH", str(root))  # no Node there
    monkeypatch.chdir(root)
    assert project._read_python(root) is None
    assert (root / "index.scip").is_file() and not list(root.rglob("*.ran"))


@pytest.mark.skipif(sys.platform == "win32" and not os.environ.get("CI"), reason="a link asks for a right on Windows")
def test_an_index_that_is_a_link_is_not_written(tmp_path):
    root = write(tmp_path / "shop", {"a.py": "def a():\n    return 1\n"})
    (tmp_path / "other").write_text("kept")
    (root / "index.scip").symlink_to(tmp_path / "other")
    assert "not a file" in project._read_python(root)
    assert (tmp_path / "other").read_text() == "kept"
