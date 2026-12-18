"""`risen-learning map`: the Map of a project folder, in one command (to 178).

    risen-learning map [folder]              # its code, the doors proposed, the Map, the replay, the Choices that wait
    risen-learning map simulate [folder]       # the replay alone: duplicate, contradiction, silo, then what is new
    risen-learning map anticipate --without X   # the last run's trials without X (or --only X): nothing is written
    risen-learning map --accept [DIR/]       # the doors proposed become doors: all, or a folder's
    risen-learning map --refuse DOOR ...      # never proposed again (DIR/ refuses a whole folder)
    risen-learning map --save                # what is seen now becomes the committed Map: the one way

The scope is the folder: every repository it holds, and nothing git ignores (the downloaded dependencies). A code root
is the outermost folder of a repository that carries a language's manifest. Nothing of the code runs: an index missing
or older than the code is written first, by its indexer, which reads the code. The doors are proposed from the call
graph, without any LLM: the software's entries, then what code of another folder calls. The replay says the three
rules, then the size as a count, never a threshold. Exit code: 0 everything holds, 1 a rule broken, 2 a Choice waits
for a person, 3 the code could not be read.
"""

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import sys

from . import code as _code
from . import map_files, probe

#: A manifest says which language a folder's code is, and so which indexer reads it.
MANIFESTS = {"pyproject.toml": "python", "setup.py": "python", "package.json": "typescript", "Cargo.toml": "rust"}
#: The files of each language, to tell which one a folder is mostly written in when two share it.
SUFFIXES = {"python": (".py",), "typescript": (".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"), "rust": (".rs",)}
#: Where npm, cargo and pip put what they download or build: left out even where git is not there to say it.
FETCHED = {"node_modules", "target", "site-packages", "__pycache__"}
#: The indexers, at the versions the README names.
PYTHON, TYPESCRIPT = "@sourcegraph/scip-python@0.6.6", "@sourcegraph/scip-typescript@0.4.0"
#: scip-python builds `new RegExp(path.sep)`: on Windows a lone `\`, which no RegExp accepts. This preload escapes it.
PRELOAD = pathlib.Path(__file__).with_name("scip_python_windows.cjs")

def _ignored(repo: pathlib.Path) -> "set[pathlib.Path]":
    """The folders git ignores in a repository: its downloaded dependencies, its builds. Empty without git."""
    git = shutil.which("git")
    if git is None:
        return set()
    try:
        out = subprocess.run([git, "ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"],
                             cwd=repo, capture_output=True, timeout=120, check=True).stdout
    except (OSError, subprocess.SubprocessError):
        return set()
    return {(repo / p.decode("utf-8", "replace")).resolve() for p in out.split(b"\0") if p.endswith(b"/")}


def roots(folder) -> "list[tuple[pathlib.Path, str]]":
    """The code roots of a project folder, with their language (see `survey`)."""
    return survey(folder)[0]


def survey(folder) -> "tuple[list[tuple[pathlib.Path, str]], list[tuple[pathlib.Path, str]]]":
    """The code roots of a project folder, and the languages left unread. In each repository, a root is the outermost
    folder that carries a manifest of its language. One folder holds one index: when two languages share it, the one
    with more files under it is read there, and the other one is said left out (its deeper manifests are still roots)."""
    chosen: list[tuple[pathlib.Path, str]] = []
    left: list[tuple[pathlib.Path, str]] = []

    def walk(repo: pathlib.Path) -> None:
        ignored = _ignored(repo)
        manifests: dict[pathlib.Path, set[str]] = {}
        files: dict[pathlib.Path, dict[str, int]] = {}  # under each folder, the files of each language
        stack = [repo]
        while stack:
            here = stack.pop()
            if langs := {MANIFESTS[m] for m in MANIFESTS if (here / m).is_file()}:
                manifests[here] = langs
            files[here] = dict.fromkeys(SUFFIXES, 0)
            for child in sorted(here.iterdir(), key=lambda p: p.name):
                if child.is_symlink():
                    continue
                if child.is_file():
                    for lang, suffixes in SUFFIXES.items():
                        files[here][lang] += child.suffix in suffixes
                elif child.name.startswith(".") or child.name in FETCHED:
                    continue
                elif (child / ".git").exists():
                    walk(child)  # a repository of its own: its own roots, its own ignores
                elif not ((child / "pyvenv.cfg").exists() or child.resolve() in ignored):
                    stack.append(child)
        for here in sorted(files, key=lambda p: len(p.parts), reverse=True):  # each folder adds up to its parent
            if here != repo and here.parent in files:
                for lang, n in files[here].items():
                    files[here.parent][lang] += n
        held: dict[str, list[pathlib.Path]] = {lang: [] for lang in SUFFIXES}
        for here in sorted(manifests, key=lambda p: len(p.parts)):
            free = [lang for lang in manifests[here] if not any(here.is_relative_to(r) for r in held[lang])]
            if not free:
                continue
            lang = max(free, key=lambda lang: (files[here][lang], lang))
            held[lang].append(here)
            chosen.append((here, lang))
            left.extend((here, other) for other in free if other != lang)

    walk(pathlib.Path(folder).resolve())
    return sorted(chosen), sorted(left)


def indexer(root: pathlib.Path, language: str) -> "tuple[list[str], dict | None]":
    """The command that writes `index.scip` at a root, and the environment it needs (None: the current one)."""
    npx = shutil.which("npx") or "npx"
    if language == "python":
        env = None
        if os.name == "nt":
            env = dict(os.environ, NODE_OPTIONS=f"{os.environ.get('NODE_OPTIONS', '')} --require {PRELOAD}".strip())
        return [npx, "-y", PYTHON, "index", ".", "--project-name", root.name], env
    if language == "typescript":
        infer = [] if (root / "tsconfig.json").exists() else ["--infer-tsconfig"]
        return [npx, "-y", TYPESCRIPT, "index", *infer], None
    return [shutil.which("rust-analyzer") or "rust-analyzer", "scip", "."], None


def index(root: pathlib.Path, language: str, say) -> bool:
    """Runs the indexer at a root. The indexer reads the code; it never runs it."""
    command, env = indexer(root, language)
    say(f"  indexing {root.name} ({language}) …")
    try:
        done = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True, errors="replace")
    except OSError as e:
        say(f"  {root.name}: the indexer could not start ({e}); install it, or run: {' '.join(command)}")
        return False
    if done.returncode != 0 or not (root / _code.INDEX).exists():
        said = [line.strip() for line in (done.stderr + done.stdout).splitlines() if line.strip()]
        cause = [line for line in said if "error" in line.lower() or "failed" in line.lower()] or said or ["no index"]
        missing = "os error 3" in cause[-1] or "No such file or directory" in cause[-1]
        hint = "; a path its manifest names is not there (a path dependency or a workspace member)" if missing else ""
        say(f"  {root.name}: the indexer failed ({cause[-1][:200]}{hint})")
        return False
    _code.write_sum(root)  # the index is judged by what the files hold
    return True


def proposals(paths: "list[pathlib.Path]") -> "list[tuple[str, str]]":
    """The doors the code proposes, `(key, why)`, from every root that could be read."""
    out = []
    for root in paths:
        got = _code.source(root, paths)
        if isinstance(got, str):
            continue
        out += [tuple(p) for p in json.loads(probe._core().proposed_doors(got[0], json.dumps(got[1])))]
    return out


def answered(doors_file: pathlib.Path) -> "tuple[list[str], set[str]]":
    """The doors file's doors, and every key already answered in it (a door, or a refusal kept as a comment)."""
    data = _code.read_bounded(doors_file) if doors_file.exists() else b""
    text = (data or b"").decode("utf-8", "replace")
    doors = _code.door_lines(text)
    refused = {line.split(REFUSED, 1)[1].strip() for line in text.split("\n") if REFUSED in line}
    return doors, set(doors) | refused


def settled(key: str, known: "set[str]") -> bool:
    """Whether a proposed door is already answered: itself, or a folder answered whole (`folder/`)."""
    return key in known or any(k.endswith("/") and key.startswith(k) for k in known)


def folder_of(key: str) -> str:
    """The folder of a door's key (`folder/file:function`, or a Rust path `crate::module::function`)."""
    path = key.rsplit("::", 1)[0].replace("::", "/") if "::" in key else key.split(":", 1)[0]
    return path.rsplit("/", 1)[0] + "/" if "/" in path else "./"


#: Beyond this many doors proposed, they are said by folder (all of them with --list).
SHOWN = 20


#: How a refusal is kept in the doors file: a comment, so that nothing reads it as a door.
REFUSED = "# not a door:"


def answer(doors_file: pathlib.Path, accepted: "list[str]", refused: "list[str]") -> None:
    """Writes the person's answers to the doors file: accepted keys as doors, refused ones as comments."""
    if not accepted and not refused:
        return
    doors_file.parent.mkdir(parents=True, exist_ok=True)
    before = doors_file.read_text(encoding="utf-8") if doors_file.exists() else ""
    lines = [*accepted, *(f"{REFUSED} {key}" for key in refused)]
    head = "" if not before or before.endswith("\n") else "\n"
    doors_file.write_text(before + head + "\n".join(lines) + "\n", encoding="utf-8", newline="\n")


def report(drawn, board, size_before: "tuple[int, int] | None", simulation=None) -> "list[str]":
    """The replay of an addition: the three rules, what is new, then the size as a count."""
    from .mapping import Simulation

    before = "" if size_before is None else f" (committed Map: {counted(*size_before)})"
    return [*(simulation if simulation is not None else Simulation(board, drawn)).lines(), f"  Size: {counted(*size(drawn, board))}{before}"]


#: Where a person decides the Choices that wait: the AI tool, never the terminal.
DECIDE = "Decide them in your AI tool, with the dieidos plugin: https://dieidos.io/install"


def counted_as(n: int, word: str) -> str:
    return f"{n} {word}{'s' * (n != 1)}"


def counted(functions: int, modules: int) -> str:
    return f"{counted_as(functions, 'function')}, {counted_as(modules, 'module')}"


def size(drawn, board) -> "tuple[int, int]":
    """Functions the code holds, and modules: one a door, or one in all when no door is named."""
    doors = (drawn.facts.get("code") or {}).get("doors") or []
    return len(board._code_names or {}), max(len(doors), 1 if board._code_names else 0)


def joined(apart: int, say) -> int:
    """What `map --save` says in a git merge: both Maps are joined, and what each side changed in its own way. Nothing
    of the code is read and no run is used: this one was made before the merge."""
    say("Joined both sides of the merge. Saved to .risen-learning/.")
    if apart:
        say(f"Both sides changed {counted_as(apart, 'result')}, each in its own way: neither is accepted. Check that the "
            "merged code gives the one you want.")
    say("Run your tests again, then risen-learning map simulate, before you commit the merge.")
    return 1 if apart else 0


def run(folder: str, *, do_index=True, accept=None, refuse=(), save=False, list_all=False, level="module",
        replay_only=False, say=print) -> int:
    """`risen-learning map` (or `map simulate`). 0 everything holds; 1 a rule broken; 2 a Choice waits; 3 the code
    could not be read."""
    from .ideas import Board
    from .mapping import Simulation
    from .saved_board import SavedBoard

    project = pathlib.Path(folder).resolve()
    if save and map_files.in_conflict(project / ".risen-learning"):
        apart = map_files.join(project / ".risen-learning")
        if apart is not None:
            return joined(apart, say)
    found, left = survey(project)
    if not found and not (project / ".risen-learning" / "last-run.json").is_file():
        say(f"No code found in {project}: no pyproject.toml, setup.py, package.json or Cargo.toml outside what git ignores.")
        return 3
    say(f"Project {project.name}: {len(found)} code root{'s' * (len(found) != 1)}"
        + ("" if found else " (no manifest: the Map holds the trials alone)"))
    for root, lang in left:
        say(f"  {root.relative_to(project).as_posix() or '.'} ({lang}): left out, another language holds this "
            "folder's one index")
    unread = []
    for root, lang in found:
        if isinstance(_code.source(root, [root]), str) and do_index:
            index(root, lang, say)  # missing or older than the code: written first, nothing of the code runs
        why = _code.source(root, [root])
        where = root.relative_to(project).as_posix() or "."
        say(f"  {where} ({lang}): " + (why.split(": ", 1)[1] if isinstance(why, str) else "read"))
        if isinstance(why, str):
            unread.append(root)
            command = indexer(root, lang)[0]
            say(f"    to index it: {pathlib.Path(command[0]).stem.lower()} {' '.join(command[1:])}")
    paths = [root for root, _ in found]
    doors_file = project / ".risen-learning" / _code.DOORS
    doors, known = answered(doors_file)
    offered = [(key, why) for key, why in proposals(paths) if not settled(key, known)]
    if refuse:
        answer(doors_file, [], [k for k in refuse if k not in known])
        offered = [(key, why) for key, why in offered if not settled(key, set(refuse))]
    if accept is not None:  # --accept alone takes them all; with folders, only theirs
        taken = [key for key, _ in offered if not accept or settled(key, set(accept))]
        answer(doors_file, taken, [])
        offered = [(key, why) for key, why in offered if key not in set(taken)]
    if offered and not replay_only:
        folders: dict[str, int] = {}
        for key, _ in offered:
            folders[folder_of(key)] = folders.get(folder_of(key), 0) + 1
        say(f"Doors proposed from the code: {len(offered)}, in {counted_as(len(folders), 'folder')} "
            "(accept with --accept [FOLDER/], refuse with --refuse DOOR or FOLDER/)")
        if list_all or len(offered) <= SHOWN:
            say("\n".join(f"  {key}  ({why})" for key, why in offered))
        else:
            ranked = sorted(folders.items(), key=lambda kv: (-kv[1], kv[0]))
            say("\n".join(f"  {where}  {n}" for where, n in ranked[:SHOWN]))
            if len(ranked) > SHOWN:
                say(f"  … and {counted_as(len(ranked) - SHOWN, 'more folder')}")
            say("  (each door: --list)")
    own_run(project / ".risen-learning")
    board = (SavedBoard if save else Board)(project.name, root=project, code=paths, observe=False)
    say(last_run(board))
    drawn = board._draw(level=level)
    size_file = board.dir / "size"
    try:
        before = tuple(map(int, size_file.read_text().split()[:2])) if size_file.exists() else None
        before = before if before is None or len(before) == 2 else None
    except ValueError:  # a count for this screen only: unreadable, it is not shown
        before = None
    trials = bool(board.passages())
    # the code is expected (doors named, a committed Map that read it) and not read; or nothing at all can be read
    if board.code_unread() or (unread and not trials):
        say(f"Simulation: not given. {len(unread)} code root{'s' * (len(unread) > 1)} not read (above), so nothing can be "
            "said in order.")
        return 3
    if unread:
        say("  The code was not read (above): the replay holds on the trials alone.")
    if not replay_only:
        say("\n".join(drawn.map_lines()))
    say("Simulation:")
    replayed = Simulation(board, drawn)
    say("\n".join(report(drawn, board, before, replayed)))
    board.save_outbox()  # what the AI tool reads: the Choices that wait, without a name
    if replayed.new:
        say(f"Choices that wait: {len(replayed.new)}, in .risen-learning/outbox.json. {DECIDE}")
    if save:
        try:
            board._save_map()
        except ValueError as refused:
            if str(refused) != "BYPASS_NOT_SAVED":
                raise
            # a bypass never enters the Map: nothing is written, each bypass is named, exit 1
            say("Not saved: a bypassed check never enters the Map. Fix the code, then save again.")
            for choice in replayed.contradiction:
                if choice.nature == "bypassed_door":
                    say(f"  - {choice}")
            return 1
        size_file.write_text("{} {}\n".format(*size(drawn, board)), encoding="utf-8")
        say("Saved to .risen-learning/: commit it with the code.")
        accepted = [*replayed.duplicate, *replayed.contradiction, *replayed.silo]
        if accepted:
            say(f"Accepted in the Map: {len(accepted)}")
            for finding in accepted:
                say(f"  - {finding}")
        if replayed.new:  # the exit stays 2 while a Choice waits: said, so it reads as no failure
            say(f"Saved. {len(replayed.new)} Choice{'s' if len(replayed.new) > 1 else ''} still wait{'' if len(replayed.new) > 1 else 's'} in your AI tool: exit 2.")
    return replayed.code


def _when(path: pathlib.Path) -> str:
    import datetime

    return datetime.datetime.fromtimestamp(path.stat().st_mtime).strftime("%Y-%m-%d %H:%M")


#: What a refusal of the Map's files means, and what to do, by the name the core gives it (never what the file holds).
UNREADABLE = {
    "SALT_MALFORMED": "salt is not a salt. Restore it from git. In a git merge, see 'Merge two Maps' in the developer guide",
    "MAP_MALFORMED": "map.json is not a Map. In a git merge, run risen-learning map --save: it joins both sides. Otherwise restore it from git",
    "CONTEXT_MALFORMED": "last-run.json is not a run of this Map. Run your tests again (pytest --probes) to replace the incomplete run",
    "FILE_REFUSED": "map.aimer is damaged. Delete it, then run risen-learning map --save to write it again from map.json",
}


def unavailable(error: Exception) -> str:
    """One line on why the Map cannot be given: the file, the reason, what to do. Never a word of the file's content."""
    from .refusals import STALE, ForeignSalt, LostFile, MovedMap, StaleMap

    if isinstance(error, (LostFile, MovedMap, ForeignSalt)):
        return f"Map unavailable: {error}."
    if isinstance(error, StaleMap):
        return f"Map unavailable: .risen-learning/{STALE}."
    name = str(error).rsplit(": ", 1)[-1]
    if type(error) is ValueError and name in UNREADABLE:
        return f"Map unavailable: .risen-learning/{UNREADABLE[name]} ({name})."
    if type(error) is ValueError and str(error).endswith(f"map.aimer: {name}") and _code_name(name):
        return f"Map unavailable: .risen-learning/{UNREADABLE['FILE_REFUSED']} ({name})."
    if isinstance(error, OSError):
        return f"Map unavailable: {error.filename}: {error.strerror}." if error.filename else f"Map unavailable: {error}."
    at = error.__traceback__
    while at is not None and at.tb_next is not None:
        at = at.tb_next
    where = f" at {pathlib.Path(at.tb_frame.f_code.co_filename).name}:{at.tb_lineno}" if at is not None else ""
    return f"Map unavailable: an unexpected {type(error).__name__}{where}. Please report it."


def _code_name(name: str) -> bool:
    return name.replace("_", "").isalnum() and name.isupper()


def own_run(folder: pathlib.Path) -> None:
    """A run is kept under the Map's salt, and stays here, out of git, when the Map's files go: without that salt, its
    fingerprints match nothing a new one would give."""
    from .refusals import check_complete

    check_complete(folder)
    if (folder / "last-run.json").is_file() and not (folder / "salt").exists():
        raise ValueError("CONTEXT_MALFORMED")


def last_run(board) -> str:
    if not board.dir.is_dir():
        return _read_run(board)
    with map_files.alone(board.dir) as safe:
        if safe is None:
            raise map_files.MovedMap(map_files.BUSY)
        return _read_run(board, safe)


def _read_run(board, safe=True) -> str:
    """Read both files under one lock. A missing verdict never counts as success."""
    kept = board.dir / "last-run.json"
    raw = map_files.local(board.dir / "verdicts.json")
    if raw is not None and raw.strip() == "null":
        raise ValueError("CONTEXT_MALFORMED")
    run = map_files.local(kept)
    if run is None:
        return "  Trials: none kept here; run your tests under the probes (pytest --probes) to replay them."
    board._ledger = probe._core().Ledger.from_json(board._salt(), run)
    order = list(dict.fromkeys(p["trial"] for p in board.passages() if p.get("trial") is not None))
    board._verdicts = {}
    try:
        ranks = json.loads(raw or "null")
        if safe and isinstance(ranks, list) and len(ranks) == len(order) and all(
            isinstance(row, list) and len(row) == 2 and type(row[0]) is int and row[0] == n
            and type(row[1]) is bool for n, row in enumerate(ranks, 1)
        ):
            board._verdicts = {label: row[1] for label, row in zip(order, ranks)}
    except (ValueError, RecursionError):
        pass
    board._unknown_verdicts = set(order).difference(board._verdicts)
    note = " Verdicts unknown. Run the tests again before asking for advice." if board._unknown_verdicts else ""
    return f"  Trials: the run of {_when(kept)} (pytest --probes){note}"


def anticipate(folder: str, *, only=(), without=(), rerun=False, say=print) -> int:
    """`risen-learning map anticipate`: the last run's trials, some of them only, compared without running anything
. `rerun` runs the tests under the probes first (`pytest --probes`)."""
    from .ideas import Board

    project = pathlib.Path(folder).resolve()
    kept = project / ".risen-learning" / "last-run.json"
    if rerun:
        say("Running the tests under the probes first: pytest --probes")
        subprocess.run([sys.executable, "-m", "pytest", "--probes", "-q"], cwd=project, check=False)
    if not kept.is_file():
        say("No run kept yet: run your tests under the probes (pytest --probes), or add --run.")
        return 3
    own_run(project / ".risen-learning")
    board = Board(project.name, root=project, code=[r for r, _ in survey(project)[0]] or None, observe=False)
    summary = last_run(board)
    if getattr(board, "_unknown_verdicts", None):
        say(summary)
    when = _when(kept)
    said = ", ".join([*(f"only {x}" for x in only), *(f"without {x}" for x in without)])
    drawn = board._draw(only=list(only) or None, without=list(without) or None,
                        title=f"Anticipated before an agent acts, {said} (the run of {when}; nothing is written)")
    from .mapping import _anticipated

    say(str(_anticipated(board, drawn, list(only) or None, list(without) or None)))  # the engine, with a sign-in kept (271)
    return 0


if __name__ == "__main__":
    sys.exit(run(sys.argv[1] if len(sys.argv) > 1 else "."))
