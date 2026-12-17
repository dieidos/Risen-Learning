"""« My project »: one command on a project folder.

Run: `python test_project.py` or `pytest`. No indexer runs: the index is written by hand, as in `test_code.py`.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import sys

from risen_learning import project
from test_code import shop


def run(folder, **options):
    said = []
    options.setdefault("do_index", False)  # no indexer runs here: the index is written by hand
    code = project.run(str(folder), say=said.append, **options)
    return code, "\n".join(said)


def test_the_roots_are_the_repositories_and_never_what_is_fetched(tmp_path):
    for manifest in ("pyproject.toml", "web/package.json", "web/node_modules/left/package.json",
                     ".venv/pyproject.toml", "env/pyproject.toml", "env/pyvenv.cfg", "other/Cargo.toml",
                     "other/crates/inner/Cargo.toml", "web/src/inner/package.json"):
        (tmp_path / manifest).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / manifest).write_text("", encoding="utf-8")
    (tmp_path / "other" / ".git").mkdir()  # a repository of its own, inside the project
    roots = [(root.relative_to(tmp_path).as_posix(), lang) for root, lang in project.roots(tmp_path)]
    assert roots == [(".", "python"), ("other", "rust"), ("web", "typescript")]


def test_two_languages_in_one_folder_give_the_one_with_more_files(tmp_path):
    for name in ("pyproject.toml", "package.json", "a.py", "b.py", "e.py", "c.ts", "web/package.json", "web/d.ts",
                 "tools/pyproject.toml"):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("", encoding="utf-8")
    top = tmp_path.resolve()
    # the other language is said left out at the top, and its deeper manifests are still roots
    assert project.survey(tmp_path) == ([(top, "python"), (top / "web", "typescript")], [(top, "typescript")])


def test_code_not_read_gives_no_report(tmp_path):
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    code, said = run(tmp_path)
    assert code == 3  # the code could not be read, and no trial was kept: nothing is said
    assert "no index.scip" in said and "to index it: npx -y @sourcegraph/scip-python" in said
    assert "Simulation: not given" in said and "silo" not in said


def test_doors_are_proposed_then_refused_and_never_proposed_again(tmp_path):
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    shop(tmp_path)
    code, said = run(tmp_path)
    assert code == 0  # a door proposed is not a Choice, and a silo not proven closes nothing
    assert "Doors proposed from the code: 1, in 1 folder" in said and "shop.py:main  (entry)" in said
    run(tmp_path, refuse=("shop.py:main",))
    assert "# not a door: shop.py:main" in (tmp_path / ".risen-learning" / "doors").read_text(encoding="utf-8")
    assert "Doors proposed" not in run(tmp_path)[1]


def test_the_report_says_the_three_rules_then_the_size(tmp_path):
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    shop(tmp_path)
    code, said = run(tmp_path, accept=[])
    assert (tmp_path / ".risen-learning" / "doors").read_text(encoding="utf-8") == "shop.py:main\n"
    assert code == 0  # the silo is to look at, not proven: it closes nothing
    assert "duplicate: not checked" in said and "contradiction: not checked" in said  # no trial ran
    assert "silo: 1 to look at, not proven" in said and "never reached: no entry and no trial reaches old" in said
    assert "        at shop.py:old" in said
    assert "Size: 5 functions, 1 module" in said
    assert run(tmp_path, save=True)[0] == 0
    code, said = run(tmp_path)
    assert code == 0  # what the committed Map knows is quiet
    assert "silo: none" in said and "(committed Map: 5 functions, 1 module)" in said


def test_a_folder_is_answered_whole_and_many_doors_are_said_by_folder(tmp_path, monkeypatch):
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    many = [(f"app/f{i}.py:main", "entry") for i in range(30)] + [("tools/t.py:go", "entry")]
    monkeypatch.setattr(project, "proposals", lambda paths: many)
    monkeypatch.setattr(project._code, "source", lambda root, roots: "x: no index.scip, so what nothing reaches is not known")
    said = run(tmp_path)[1]
    assert "Doors proposed from the code: 31, in 2 folders" in said and "  app/  30" in said and "f7.py" not in said
    assert "app/f7.py:main" in run(tmp_path, list_all=True)[1]
    run(tmp_path, refuse=("app/",))
    said = run(tmp_path)[1]
    assert "Doors proposed from the code: 1, in 1 folder" in said and "tools/t.py:go" in said
    run(tmp_path, accept=["tools/"])
    assert "Doors proposed" not in run(tmp_path)[1]
    assert (tmp_path / ".risen-learning" / "doors").read_text(encoding="utf-8") == "# not a door: app/\ntools/t.py:go\n"


def test_a_root_never_reads_what_a_deeper_root_holds(tmp_path):
    from test_code import shop as write_shop
    (tmp_path / "pyproject.toml").write_text("", encoding="utf-8")
    write_shop(tmp_path)
    inner = tmp_path / "inner"
    inner.mkdir()
    got = project._code.source(tmp_path, [tmp_path, inner])
    assert got[1]["held"] == ["inner/"]


if __name__ == "__main__":
    import pytest

    sys.exit(pytest.main([__file__, "-q"]))
