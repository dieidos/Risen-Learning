"""Reads the Python code of a folder and writes its `index.scip`: where each function is, and which one each name means.

In Python, by `jedi`, which reads the text. It runs in a program of its own, started outside the folder, whose modules
come from this installation alone: nothing of the folder is imported, and no compiled module but Python's own is opened.
"""

from __future__ import annotations

import ast
import concurrent.futures
import os
import pathlib
import sys
import sysconfig
import tempfile

SKIP = ("node_modules", "__pycache__", "site-packages")
#: Below this many files, one process reads them all.
ALONE = 12


def files(root: pathlib.Path) -> "list[str]":
    """The Python files of the folder: no hidden file, no downloaded package, no environment, no link."""
    out = []
    for here, dirs, names in os.walk(root):
        dirs[:] = sorted(d for d in dirs if not d.startswith(".") and d not in SKIP
                         and not os.path.islink(os.path.join(here, d))
                         and not os.path.exists(os.path.join(here, d, "pyvenv.cfg")))
        for name in sorted(names):
            path = pathlib.Path(here, name)
            if name.endswith(".py") and not name.startswith(".") and path.is_file() and not path.is_symlink():
                out.append(path.relative_to(root).as_posix())
    return sorted(out)


def _word(name: str) -> str:
    return name if name.isascii() and name.replace("_", "").isalnum() else f"`{name}`"


def _text(path: pathlib.Path) -> "str | None":
    """The file's text, its first lines' encoding followed; None when Python itself could not read it."""
    import tokenize

    try:
        with tokenize.open(path) as f:
            return f.read()
    except (OSError, SyntaxError, UnicodeDecodeError, LookupError):
        return None


def functions(file: str, text: "str | None") -> "tuple[list[tuple[int, int, str, tuple]], set[str]]":
    """The functions a file defines, `(line, column, symbol, extent)`, lines from 0, and the names it gives to what it
    imports under another one."""
    try:
        tree = ast.parse(text or "")
    except (SyntaxError, ValueError, RecursionError):
        return [], set()
    parts = file[:-3].split("/")
    if parts[-1] == "__init__" and len(parts) > 1:
        parts.pop()
    lines, found, stack = (text or "").split("\n"), [], [(tree, _word(".".join(parts)) + "/")]
    while stack:
        node, inside = stack.pop()
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                symbol = f"{inside}{_word(child.name)}()."
                if child.name != "_":  # a name that says « not used »
                    first = min([child.lineno, *(d.lineno for d in child.decorator_list)]) - 1
                    column = lines[child.lineno - 1].find(child.name, child.col_offset + 3)
                    found.append((child.lineno - 1, max(column, 0), symbol, (first, 0, child.end_lineno - 1, child.end_col_offset)))
                stack.append((child, symbol))
            elif isinstance(child, ast.ClassDef):
                stack.append((child, f"{inside}{_word(child.name)}#"))
            else:
                stack.append((child, inside))
    renamed = {a.asname for n in ast.walk(tree) if isinstance(n, (ast.Import, ast.ImportFrom)) for a in n.names if a.asname}
    return sorted(found), renamed


def _environment():
    """jedi's environment: Python's own modules, read; only those built into this program are opened."""
    from jedi.api.environment import InterpreterEnvironment
    from jedi.inference.compiled.subprocess import InferenceStateSameProcess

    class Reads(InferenceStateSameProcess):
        def load_module(self, dotted_name=None, sys_path=None, **kwargs):
            if dotted_name not in sys.builtin_module_names:
                return None
            return super().__getattr__("load_module")(dotted_name=dotted_name, sys_path=[], **kwargs)

    class Standard(InterpreterEnvironment):
        def get_inference_state_subprocess(self, inference_state):
            return Reads(inference_state)

        def get_sys_path(self):
            return list(dict.fromkeys(sysconfig.get_path(k) for k in ("stdlib", "platstdlib")))

    return Standard()


def _project(root: pathlib.Path, file: str, environment):
    """Where this file's imports are looked for: the folder, its `src`, the folders above the file, Python's own."""
    import jedi

    above = [p for p in (root / file).parents if p.is_relative_to(root) and not (p / "__init__.py").is_file()]
    path = [str(p) for p in dict.fromkeys([root, root / "src", *above]) if p.is_dir()]
    return jedi.Project(str(root), sys_path=path + environment.get_sys_path(), smart_sys_path=False)


def _named(leaf) -> bool:
    """Whether a name may mean a function: neither a parameter, nor the name an argument is given by."""
    above = leaf.parent
    if above.type == "param" and above.name is leaf:
        return False
    return not (above.type == "argument" and above.children[0] is leaf and above.children[1] == "=")


def mentions(root: str, file: str, text: str, names: "set[str]", at: "dict[tuple[str, int], str]") -> "list[tuple[int, int, int, str]]":
    """Each name of a file that means a function of the folder: `(line, column, end, symbol)`."""
    import jedi

    base, environment = pathlib.Path(root), _environment()
    own, out = str(base / file), set()

    def script():
        return jedi.Script(text, path=own, project=_project(base, file, environment), environment=environment)

    def ask(reader, leaf) -> bool:
        line, column = leaf.start_pos
        try:
            found = reader.goto(line, column, follow_imports=True)
        except Exception:  # a name jedi cannot follow: left out, never invented
            return False
        for name in found:
            symbol = at.get((str(name.module_path), name.line))
            if symbol is None or name.type == "param" or (name.name == "__init__") != (leaf.value == "__init__"):
                continue
            if symbol.endswith(f"{_word(name.name)}().") and (str(name.module_path), name.line) != (own, line):
                out.add((line - 1, column, column + len(leaf.value), symbol))
        return bool(found)

    reader, left = script(), []
    leaf = reader._module_node.get_first_leaf()
    while leaf is not None:
        if leaf.type == "name" and leaf.value in names and _named(leaf) and not ask(reader, leaf):
            if leaf.get_previous_leaf() is not None and leaf.get_previous_leaf().value == ".":
                left.append(leaf)
        leaf = leaf.get_next_leaf()
    if left:  # jedi bounds what it follows for a whole file: what it left unsaid is asked again, the last first
        reader = script()
        for leaf in reversed(left):
            ask(reader, leaf)
    return sorted(out)


def _begin(cache: str) -> None:
    from jedi import settings

    settings.cache_directory = cache  # never beside the person's own editor's
    settings.auto_import_modules = []


def _number(n: int) -> bytes:
    out = bytearray()
    while n > 127:
        out.append(n & 127 | 128)
        n >>= 7
    return bytes(out) + bytes([n])


def _field(number: int, value: "bytes | str | int") -> bytes:
    if isinstance(value, int):
        return _number(number << 3) + _number(value)
    raw = value.encode("utf-8") if isinstance(value, str) else value
    return _number(number << 3 | 2) + _number(len(raw)) + raw


def _occurrence(where, symbol: str, extent=None) -> bytes:
    packed = b"".join(map(_number, where))
    return _field(2, _field(1, packed) + _field(2, symbol) + (b"" if extent is None else _field(3, 1) + _field(7, b"".join(map(_number, extent)))))


def write(root: pathlib.Path) -> None:
    root = root.resolve()
    read = {file: _text(root / file) for file in files(root)}
    defined, names = {}, set()
    at: "dict[tuple[str, int], str]" = {}
    for file, text in read.items():
        defined[file], renamed = functions(file, text)
        names |= renamed
        for line, _, symbol, _ in defined[file]:
            at[(str(root / file), line + 1)] = symbol
            names.add(symbol[:-3].rsplit("/", 1)[-1].rsplit("#", 1)[-1].rsplit(".", 1)[-1].strip("`"))
    asked = sorted(((file, text) for file, text in read.items() if text), key=lambda f: -len(f[1]))  # the longest first
    said: "dict[str, list]" = {}
    with tempfile.TemporaryDirectory(prefix="risen-learning-") as cache:
        workers = min(os.cpu_count() or 1, 32) if len(asked) > ALONE else 1
        if workers == 1:
            _begin(cache)
            said = {file: mentions(str(root), file, text, names, at) for file, text in asked}
        else:
            with concurrent.futures.ProcessPoolExecutor(workers, initializer=_begin, initargs=(cache,)) as pool:
                waits = {file: pool.submit(mentions, str(root), file, text, names, at) for file, text in asked}
                said = {file: wait.result() for file, wait in waits.items()}
    prefix = f"scip-python python {root.name.replace(' ', '  ') or 'project'} 0 "
    out = [_field(1, _field(2, _field(1, "scip-python") + _field(2, "risen-learning")) + _field(3, root.as_uri()) + _field(4, 1))]
    for file in read:
        body = [_field(4, "python"), _field(1, file)]
        body += [_occurrence((line, column, column + len(symbol)), prefix + symbol, extent) for line, column, symbol, extent in defined[file]]
        body += [_occurrence((line, column, end), prefix + symbol) for line, column, end, symbol in said.get(file, ())]
        out.append(_field(2, b"".join(body)))
    fresh = root / f"index.scip.{os.getpid()}"
    fresh.write_bytes(b"".join(out))
    os.replace(fresh, root / "index.scip")


if __name__ == "__main__":
    write(pathlib.Path(sys.argv[1]))
