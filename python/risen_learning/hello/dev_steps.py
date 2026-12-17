"""The scene of the developer Hello Worlds (`hello_dev_world.py`, `hello_dev_shop.py`, `hello_dev_accounts.py`): how
a step, a floor and what you write print, the steps held so far, a project under a fresh git root.

No stand-in here, and no secure store: run by hand, a developer Hello World imports this module and the SDK as it
ships, and goes through the real door (`door_steps.py`). Under the tests alone, `stand_in_run.py` puts the stand-ins
of `common_base.py` in place first.
"""

import importlib.util
import os
import subprocess
import sys
import tempfile
from pathlib import Path

# ── the shop's code and its index, written by hand as a SCIP indexer writes it (`test_code.py` reads them too) ──
SHOP = '''import app

@app.command
def main():
    return {total}([1, 2])

def {total}(prices):
    return add(prices)

def add(prices):
    return sum(prices)

def old():
    return older()

def older():
    return 1
'''


def field(number: int, body: bytes) -> bytes:
    n, size = len(body), b""
    while n > 127:
        size, n = size + bytes([n & 127 | 128]), n >> 7
    return bytes([number << 3 | 2]) + size + bytes([n]) + body


def write_index(root, total: str) -> None:
    """`index.scip` of the shop: each definition, then each call."""
    def occurrence(line, name, role):
        return field(2, field(1, bytes([line, 4, 9])) + field(2, f"scip-python python shop 0 `shop`/{name}().".encode())
                     + bytes([3 << 3, role]))
    defined = {"main": 3, total: 6, "add": 9, "old": 12, "older": 15}
    called = [(4, total), (7, "add"), (13, "older")]
    document = field(1, b"shop.py") + b"".join([occurrence(line, n, 1) for n, line in defined.items()]
                                               + [occurrence(line, n, 0) for line, n in called])
    (root / "index.scip").write_bytes(field(1, field(2, field(1, b"scip-python"))) + field(2, document))


def shop(root, total: str = "total"):
    """The shop's module, written and indexed under `root`, then loaded from there."""
    (root / "shop.py").write_text(SHOP.format(total=total), encoding="utf-8")
    write_index(root, total)
    (root / "app.py").write_text("def command(f):\n    return f\n", encoding="utf-8")
    sys.path.insert(0, str(root))
    try:
        sys.modules.pop("app", None)
        spec = importlib.util.spec_from_file_location("shop", root / "shop.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    finally:
        sys.path.remove(str(root))
    return module


#: The steps held so far, in order.
STEPS: list = []
#: This folder, and the environment a journey's own programs run in: the SDK of this folder, UTF-8.
HERE = Path(__file__).resolve().parent
ENV = {**os.environ, "PYTHONPATH": str(HERE), "PYTHONUTF8": "1"}
#: What the step running now did not play: the step is then said « not played », with no ✔ (a ✔ only for what is
#: played).
NOTES: list = []
#: The steps not played, or played in part, in order: said with ⏸, never counted as held.
NOT_PLAYED: list = []


#: The floors shown (`--floor 3`, `5`, `8` or `team`, several allowed): every step still runs and is checked.
#: With none, the three scenes alone are printed — a duplicate, a contradiction, a new call that waits for a person
#: `--floor team` prints the whole journey.
SHOWN: set = set()
FLOORS = {"3": "3", "5": "5", "8": "8", "+": "team"}
_SHOWING = [False]
_FLOOR_SHOWING = [False]


def scenes_only() -> bool:
    return not SHOWN


def choose_floors(argv: list) -> None:
    """`--floor 5` (or `--floor 3,8`): only these floors are printed; `--floor team`, the whole journey; with none,
    the three scenes."""
    for i, arg in enumerate(argv):
        if arg == "--floor" and i + 1 < len(argv):
            asked = set(argv[i + 1].split(","))
            if not asked <= set(FLOORS.values()):
                raise SystemExit(f"--floor takes {', '.join(FLOORS.values())}, not {argv[i + 1]}")
            SHOWN.update(asked)


def say(line: str = "") -> None:
    """Print, unless this floor is not shown."""
    if _SHOWING[0]:
        print(line)


def floor(title: str) -> None:
    """`floor 3 — …`: a new floor begins; shown or not, by `--floor`."""
    _FLOOR_SHOWING[0] = "team" in SHOWN or FLOORS.get(title.split()[1]) in SHOWN
    _SHOWING[0] = _FLOOR_SHOWING[0]
    say(f"\n{title}")


def scene() -> None:
    """One of the three scenes begins: printed by default, whatever its floor; until its step ends."""
    if scenes_only():
        _SHOWING[0] = True


def scene_over() -> None:
    _SHOWING[0] = _FLOOR_SHOWING[0]


def code(text: str) -> None:
    """What you write for the step that follows, as you would write it: printed before what it gives."""
    for line in text.strip("\n").splitlines():
        say(f"    │ {line}")


def step(title: str):
    """One step of the journey: what it printed, then ✔; or the journey stops there and says which step failed,
    whatever floor is shown."""
    def run(fn):
        try:
            fn()
        except Exception as e:
            print(f"  ✘ {title}\n      {type(e).__name__}: {e}")
            raise SystemExit(1) from e
        if NOTES:  # a part of it is not played: no ✔
            NOT_PLAYED.append(title)
            say(f"  ⏸ {title}")
            while NOTES:
                say(f"      not played: {NOTES.pop(0)}")
            scene_over()
            return fn
        STEPS.append(title)
        say(f"  ✔ {title}")
        scene_over()
        return fn
    return run


# ── the developer Hello Worlds: how a scene prints, and a project written under a fresh git root ────────────────────
def fresh_repo(prefix: str = "hello-dev-") -> Path:
    repo = Path(tempfile.mkdtemp(prefix=prefix))
    subprocess.run(["git", "init", "-q", str(repo)], check=True)
    return repo


def refuses(call, error) -> BaseException:
    try:
        call()
    except error as e:
        return e
    raise AssertionError(f"not refused: {error.__name__}")


def heard(line: str) -> None:
    """What your team says, as risen-learning.com says it."""
    say(f"\n  {line}")


def shows(*lines: str) -> None:
    """What the SDK printed, as it printed it."""
    for line in lines:
        for part in str(line).splitlines():
            say(f"      {part}")


def block(text, first: str, until: str | None = None) -> list[str]:
    """The lines of `text` from the one starting with `first`, up to the one starting with `until`."""
    lines = str(text).splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith(first))
    end = next((i for i, line in enumerate(lines) if until and i > start and line.startswith(until)), len(lines))
    return lines[start:end]


def lines_of(text, *starts: str) -> list[str]:
    return [line.strip() for line in str(text).splitlines() if line.strip().startswith(starts)]


def holds_end_to_end(journey: str) -> None:
    """Under pytest: the journey in a process of its own, through `stand_in_run.py`: the stand-ins of
    `common_base.py`, no network, no real secure store. Run by hand, the journey goes through the real door."""
    out = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "stand_in_run.py"), journey], capture_output=True,
                         text=True, env=ENV, encoding="utf-8", timeout=600, check=False)
    assert out.returncode == 0, out.stdout + out.stderr
    assert "✘" not in out.stdout and "steps, all held" in out.stdout, out.stdout


def first_run(source: str, folder: str) -> tuple[Path, str]:
    """A newcomer's first file, run alone in a sub-folder of a fresh git repository: what it printed."""
    repo = fresh_repo()
    deep = repo / "src" / folder
    deep.mkdir(parents=True)
    (deep / "app.py").write_text(source, encoding="utf-8")
    out = subprocess.run([sys.executable, "app.py"], cwd=deep, capture_output=True, text=True, env=ENV,
                         encoding="utf-8", timeout=120, check=False)
    assert out.returncode == 0, out.stderr
    return repo, out.stdout


def load(root: Path, name: str, source: str):
    """One revision of a module, written under `root` and loaded from there."""
    (root / f"{name}.py").write_text(source, encoding="utf-8")
    spec = importlib.util.spec_from_file_location(name, root / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def end(name: str) -> int:
    """The last lines: the steps held, the calls made through the door (never more than announced), and what this run
    does not prove."""
    from . import door_steps

    shown = (" (three scenes)" if scenes_only() else ""
             if "team" in SHOWN else f" (shown: floor {', '.join(sorted(SHOWN))}; --floor team for the whole journey)")
    waited = f" {len(NOT_PLAYED)} not played." if NOT_PLAYED else ""
    print(f"\n{len(STEPS)} steps, all held{shown}.{waited} {name}")
    if door_steps.STAND_IN:
        print("Not proven here: the engine's words (the stand-in's), the code's index (written by hand, as a SCIP "
              "indexer writes it),\nthe plugin carrying pending decisions to your AI tool, a who= that is declared, "
              "not authenticated.")
        return 0
    assert len(door_steps.ASKED) <= door_steps.CALLS, f"{len(door_steps.ASKED)} calls made, {door_steps.CALLS} announced"
    print(f"{len(door_steps.ASKED)} calls through the door, 0 credits.")
    print("Not proven here: human approval, the code's "
          "index\n(written by hand, as a SCIP indexer writes it), a who= that is declared, not authenticated.")
    return 0
