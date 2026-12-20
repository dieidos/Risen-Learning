"""What the code says of itself: the repository's SCIP index, read for the Map.

A standard indexer writes `index.scip` at the root of the repository (`scip-python index`, `scip-typescript index`,
`rust-analyzer scip .`). The Board reads it there, with the texts it speaks of, and hands both to the core, which says
what no entry and no trial ever reaches, which flows the code leads to, and which Idea only changed its name. Nothing of
it leaves this machine: the Map keeps tokens.

A repository without an index, or whose index is older than its code, is said so on the Map: never read as « nothing is
unreached ». Beside the index, `index.scip.sum` holds the SHA-256 of each file it read: when it is there,
the index is judged by what the files hold, not by their dates, so an index committed with the code holds after a clone.
Beside its digests, a file the index read that is gone, or a file of its languages come since, makes it old too: the
module an agent adds is never left out of the Map.
"""

from __future__ import annotations

import ast
import hashlib
import json
import os
import pathlib
import stat

from . import probe

INDEX = "index.scip"
#: The SHA-256 of each file the index read, one `digest  path` a line: freshness by content.
SUM = "index.scip.sum"
#: Folders the code of a repository is not written in: tools, builds, environments (the same in the three languages).
SKIP = ("node_modules", "target", "__pycache__", "site-packages", "dist", "build")
#: The digest written for a file the indexer was shown and did not read: it was there, so it is not new.
SEEN = "0" * 64
#: The doors the team names from the code, one `file:function` a line, in `.risen-learning/`, committed with it.
DOORS = "doors"


def key(path, name: str, roots) -> "str | None":
    """How a function is known in the code: its file, relative to its repository, and its qualified name. Several
    repositories on one Map: the file starts with its repository's folder."""
    path = os.path.realpath(path)
    for root in roots:
        if path.startswith(root) and os.sep + "site-packages" + os.sep not in path:
            return f"{prefix(root, roots)}{os.path.relpath(path, root).replace(os.sep, '/')}:{name}"
    return None


def prefix(root: str, roots) -> str:
    return os.path.basename(root.rstrip(os.sep)) + "/" if len(roots) > 1 else ""


def source(root: pathlib.Path, roots) -> "tuple[bytes, dict] | str":
    """A repository's index and what the core reads beside it (its texts, its spans, its prefix); or, in words, why it
    cannot be read."""
    index, name = root / INDEX, root.name
    if not index.exists():
        return f"{name}: no {INDEX}, so what nothing reaches is not known"
    data = index.read_bytes()
    texts, spans, newest = {}, {}, 0.0
    # the folders a deeper root holds: read there, never here too
    top = root.resolve()
    held = sorted(f"{r.relative_to(top).as_posix()}/" for r in (pathlib.Path(r).resolve() for r in roots)
                  if r != top and r.is_relative_to(top))
    try:
        files = json.loads(probe._core().code_files(data))
    except ValueError as refused:
        return f"{name}: {INDEX} is refused ({refused})"
    sums = read_sum(root)
    stale = False
    for file in files:
        path = root / file
        if any(file.startswith(h) for h in held):
            continue
        if sums is not None and sums.get(file, SEEN) != SEEN and not path.exists():
            stale = True  # a file the index read, its digest written, is gone
            continue
        if not path.resolve().is_relative_to(root.resolve()) or not path.is_file():
            continue
        raw = path.read_bytes()
        if sums is None:
            newest = max(newest, path.stat().st_mtime)
        elif sums.get(file) != digest(raw):
            stale = True
        texts[file] = raw.decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")  # as read_text
        if file.endswith(".py"):
            spans[file] = _spans(texts[file])
    if sums is not None:  # a file of its languages that neither the index nor its digests know: come since
        known = set(files) | set(sums)
        stale = stale or any(file not in known and not any(file.startswith(h) for h in held)
                             for file in candidates(root, files))
    if stale or (sums is None and newest > index.stat().st_mtime):
        return f"{name}: {INDEX} is older than the code; write it again"
    return data, {"prefix": prefix(os.path.join(str(root), ""), roots), "texts": texts, "spans": spans, "held": held}


def ours(file: str) -> bool:
    """A path the index gives that lies in the repository, where its code is written: relative, in no SKIP folder."""
    parts = file.split("/")
    return bool(parts[-1]) and ":" not in file and all(
        p not in ("", "..") and not p.startswith(".") and p not in SKIP for p in parts[:-1])


def candidates(root: pathlib.Path, files) -> "list[str]":
    """The files of the repository in the languages the index read (by their last suffix), relative, sorted. Neither
    hidden files and folders nor SKIP folders, an environment (`pyvenv.cfg`) or a deeper root (its own index); links are
    not followed."""
    suffixes = {os.path.splitext(f)[1] for f in files if ours(f)} - {""}
    out = []
    for here, dirs, names in os.walk(root):
        dirs[:] = [d for d in dirs if not d.startswith(".") and d not in SKIP and not os.path.islink(os.path.join(here, d))
                   and not os.path.exists(os.path.join(here, d, "pyvenv.cfg"))
                   and not os.path.exists(os.path.join(here, d, INDEX))]
        rel = pathlib.Path(here).relative_to(root).as_posix()
        for n in names:
            p = os.path.join(here, n)
            if not n.startswith(".") and os.path.splitext(n)[1] in suffixes and os.path.isfile(p) and not os.path.islink(p):
                out.append(n if rel == "." else f"{rel}/{n}")
    return sorted(out)


def digest(raw: bytes) -> str:
    """A file's digest, its line endings made one: a clone on another system writes CRLF or LF, the code is the same."""
    return hashlib.sha256(raw.replace(b"\r\n", b"\n").replace(b"\r", b"\n")).hexdigest()


def read_sum(root: pathlib.Path) -> "dict[str, str] | None":
    """The digests beside the index, by file; None when there are none (then the dates judge)."""
    try:
        lines = (root / SUM).read_text(encoding="utf-8").splitlines()
    except OSError:
        return None
    sums = {}
    for line in lines:
        sha, _, file = line.partition("  ")
        if len(sha) == 64 and file:
            sums[file] = sha
    return sums


def write_sum(root: pathlib.Path) -> "pathlib.Path | None":
    """Writes the digests of the files the index read, once the indexer is done; and SEEN for each file
    of its languages it did not read, so that only a file come since makes the index old."""
    try:
        files = json.loads(probe._core().code_files((root / INDEX).read_bytes()))
    except (OSError, ValueError):
        return None
    top = root.resolve()
    lines = []
    for file in sorted(files):
        path = root / file
        if path.is_file() and path.resolve().is_relative_to(top):
            lines.append(f"{digest(path.read_bytes())}  {file}\n")
    read = set(files)
    lines += [f"{SEEN}  {file}\n" for file in candidates(root, files) if file not in read]
    out = root / SUM
    out.write_text("".join(lines), encoding="utf-8", newline="\n")
    return out


def read(ledger, roots) -> "tuple[dict, list[str]]":
    """Reads the index of each repository into the ledger. Returns the functions' names, by token, for this screen only;
    and what could not be read, in words."""
    names, missing = {}, []
    for root in map(pathlib.Path, roots):
        got = source(root, roots)
        if isinstance(got, str):
            missing.append(got)
            continue
        try:
            names.update(json.loads(ledger.read_code(got[0], json.dumps(got[1]))))
        except ValueError as refused:
            missing.append(f"{root.name}: {INDEX} is refused ({refused})")
    return names, missing


#: What a doors file may hold: it comes with a clone, so it is read as untrusted (bytes, doors, characters a line).
DOORS_BYTES, DOORS_MAX, DOOR_CHARS = 64 * 1024, 256, 512
#: Never printed back: controls, and the characters that hide or reorder text (the same set in the three languages).
_HIDDEN = ((0x00, 0x1F), (0x7F, 0x9F), (0x061C, 0x061C), (0x200B, 0x200F), (0x2028, 0x202E), (0x2060, 0x2064),
           (0x2066, 0x2069), (0xFEFF, 0xFEFF))


def _hidden(c: str) -> bool:
    return any(lo <= ord(c) <= hi for lo, hi in _HIDDEN)


def door_lines(text: str) -> "list[str]":
    """The doors a file names, one a line (`\n`): `#` starts a comment; a line too long, or with a hidden character,
    is left out (a name is printed back as it is); at most DOORS_MAX."""
    named = (line.split("#", 1)[0].strip(" \t\r") for line in text.split("\n"))
    clean = [d for d in named if d and len(d) <= DOOR_CHARS and not any(_hidden(c) for c in d)]
    return clean[:DOORS_MAX]


def read_bounded(path: pathlib.Path, limit: int = DOORS_BYTES) -> "bytes | None":
    """The file's bytes, opened once without following a link where the system allows it, and read at most `limit`;
    None for a link, anything but a file, or more. The doors file and the salt come with a clone: both are read so."""
    try:
        fd = os.open(path, os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0))
    except OSError:
        return None
    with os.fdopen(fd, "rb") as f:
        if not stat.S_ISREG(os.fstat(f.fileno()).st_mode):
            return None
        data = f.read(limit + 1)
    return data if len(data) <= limit else None


def doors(ledger, folder) -> "list[str]":
    """Names the doors of `.risen-learning/doors` to the ledger: each line is a function as the code knows it
    (`file.py:Class.method`, relative to the repository), `#` starts a comment. Nothing runs: the Map draws each door's
    module and the flows between doors from the code alone. Returns the doors the code does not know.

    The file comes with the repository: a link (the file or its folder), a file outside the repository or larger than
    DOORS_BYTES is not read."""
    root = pathlib.Path(folder)
    path = root / DOORS
    if path.is_symlink() or root.is_symlink() or not path.resolve().is_relative_to(root.parent.resolve()):
        return []
    data = read_bounded(path)
    if data is None:
        return []
    return [door for door in door_lines(data.decode("utf-8", errors="replace")) if not ledger.door(door)]


def _spans(text: str) -> "list[list[int]]":
    """Each function's first and last line, from 0: what the index does not always give."""
    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return []  # left out of the graph, never invented
    return [[n.lineno - 1, n.end_lineno - 1] for n in ast.walk(tree)
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))]


#: The most Python files read to name a Map's functions when no index of the code exists.
SOURCE_FILES_MAX = 5000


def python_keys(project: pathlib.Path, roots=()) -> "set[str]":
    """The keys a probe would give the Python functions of `project` (`module.qualname`, every module path a file may
    be imported by), and those the observer gives the functions it sees called (`key`, under `roots`), read from the
    source without running it: what names a Map's functions when the code has no index (no manifest, developer
    essay). For this screen only: never written."""
    from .project import FETCHED, _ignored

    keys: set[str] = set()
    project = pathlib.Path(project).resolve()
    ignored, stack, read = _ignored(project), [project], 0
    while stack and read < SOURCE_FILES_MAX:
        here = stack.pop()
        try:
            children = sorted(here.iterdir(), key=lambda p: p.name)
        except OSError:
            continue
        for child in children:
            if child.is_symlink() or child.name.startswith("."):
                continue
            if child.is_dir():
                if child.name not in FETCHED and not (child / "pyvenv.cfg").exists() and child.resolve() not in ignored:
                    stack.append(child)
                continue
            if child.suffix != ".py" or read >= SOURCE_FILES_MAX:
                continue
            read += 1
            try:
                tree = ast.parse(child.read_bytes())
            except (OSError, SyntaxError, ValueError):
                continue
            parts = list(child.relative_to(project).with_suffix("").parts)
            if parts[-1] == "__init__":
                parts.pop()
            modules = [".".join(parts[i:]) for i in range(len(parts))] or ["__main__"]
            for qualname in _qualnames(tree.body, ""):
                keys.update(f"{m}.{qualname}" for m in modules)
                if observed := key(child, qualname, roots):
                    keys.add(observed)
    return keys


def _qualnames(body, prefix: str):
    for node in body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            yield prefix + node.name
            yield from _qualnames(node.body, f"{prefix}{node.name}.<locals>.")
        elif isinstance(node, ast.ClassDef):
            yield from _qualnames(node.body, f"{prefix}{node.name}.")

