"""`risen-learning map [folder]` — the Map of a project: its code, the doors proposed, the replay, the Choices that wait.
`risen-learning map simulate [folder]` — the simulation alone: duplicate, contradiction, silo; then what is new.
`risen-learning map anticipate [folder] --without X | --only X [--run]` — the last run's trials, some only; nothing written.
`risen-learning login [endpoint]` — sign in once: the sign-in is kept for every process.
`risen-learning logout [endpoint]` — erase the kept sign-in.

Exit codes of `map` and `map simulate`: 0 everything holds; 1 a rule is broken, which the agent
corrects alone; 2 a Choice waits for a person, in the AI tool; 3 the code could not be read. CI can block the merge on 1 and 2.

`login`: `Client.login()` (the device grant by default here: a code to type on the dieidos page, said on stderr). The
sign-in is kept by the post of this computer when there is one, else in the secure store, never in a file
every `Client.login` after it finds it, renewed by its refresh token, and asks for a
sign-in only when none is kept. Without a secure store it stays in this process's memory, and that is said.
"""

from __future__ import annotations

import argparse
import pathlib
import sys

from .client import DEFAULT_ENDPOINT, Client, RisenLearningError
from .oauth import LoginError

#: What follows `map`: the Map itself, its simulation, or its anticipation.
ACTIONS = ("simulate", "anticipate")


def main(argv: list[str] | None = None, *, say=None, open_url=None) -> int:
    # the console command `risen-learning` (pip, the desktop installer) or `python -m risen_learning`: said as it ran
    prog = "risen-learning" if pathlib.Path(sys.argv[0]).stem == "risen-learning" else "python -m risen_learning"
    argv = list(sys.argv[1:] if argv is None else argv)
    if argv[:1] == ["map"] and argv[1:2] and argv[1] in ACTIONS:
        argv = [f"map-{argv[1]}", *argv[2:]]  # `map simulate`, `map anticipate`: one command, the same words as the code
    ap = argparse.ArgumentParser(prog=prog, description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="command", required=True, metavar="{map,map simulate,map anticipate,hello,login,logout}")
    hello = sub.add_parser("hello", help="run a Blackboard example")
    hello.add_argument("example", nargs="?", default="all", choices=("all", "shop", "accounts", "iris", "har"))
    hello.add_argument("options", nargs=argparse.REMAINDER, help="--handoff agent-a|agent-b or Iris --draw / --ask")
    login = sub.add_parser("login", help="sign in (the same OAuth as the connector)")
    login.add_argument("endpoint", nargs="?", default=None,
                       help=f"the address of the SDK's door (default: RISEN_LEARNING_URL, else {DEFAULT_ENDPOINT})")
    login.add_argument("--browser", action="store_true", help="the browser and the local loopback, not a code to type")
    logout = sub.add_parser("logout", help="erase the sign-in kept on this computer, and end it at the service")
    logout.add_argument("endpoint", nargs="?", default=None,
                        help=f"the address of the SDK's door (default: RISEN_LEARNING_URL, else {DEFAULT_ENDPOINT})")
    drawn = sub.add_parser("map", help="the Map of a project folder: every repository in it, the doors the code "
                           "proposes, the replay (duplicate, contradiction, silo) and the Choices that wait")
    drawn.add_argument("folder", nargs="?", default=".", help="the project's folder (default: here)")
    drawn.add_argument("--save", action="store_true",
                       help="what is seen now becomes the committed Map (.risen-learning/): commit it with the code")
    drawn.add_argument("--accept", nargs="*", metavar="FOLDER/",
                       help="the doors proposed become doors: all of them, or those of these folders")
    drawn.add_argument("--refuse", nargs="+", default=(), metavar="DOOR",
                       help="these proposed doors are not doors; a FOLDER/ refuses every door in it")
    drawn.add_argument("--level", choices=("module", "function"), default="module",
                       help="module (by default), or down to each function nothing reaches")
    drawn.add_argument("--list", action="store_true", help="list every door proposed, not only their count by folder")
    again = sub.add_parser("map-simulate", help="map simulate: the simulation alone, with its exit code")
    again.add_argument("folder", nargs="?", default=".", help="the project's folder (default: here)")
    suppose = sub.add_parser("map-anticipate", help="map anticipate: the last run's trials, some only; nothing is written")
    suppose.add_argument("folder", nargs="?", default=".", help="the project's folder (default: here)")
    suppose.add_argument("--without", nargs="+", default=(), metavar="X", help="without the trials X ran in (a "
                         "probed function's name, module.function, or a trial's label)")
    suppose.add_argument("--only", nargs="+", default=(), metavar="X", help="only the trials X ran in")
    suppose.add_argument("--run", action="store_true", help="run the tests under the probes first (pytest --probes)")
    a = ap.parse_args(argv)
    if a.command == "hello":
        import subprocess

        options = a.options
        if options and options not in (["--handoff", "agent-a"], ["--handoff", "agent-b"]):
            if a.example != "iris" or options[0] not in ("--draw", "--ask"):
                hello.error("use --handoff agent-a or --handoff agent-b")
        import importlib.util
        import shutil
        import tempfile

        def run(name, cwd=None):
            return subprocess.run([sys.executable, "-I", "-m", "risen_learning.hello." + name, *options],
                                  cwd=cwd).returncode

        if a.example != "all":
            return run(a.example)
        if not options or options[-1] == "agent-a":
            if any(importlib.util.find_spec(m) is None for m in ("numpy", "pytest")):
                print('Install the example dependencies with pip install "risen-learning[hello]".', file=sys.stderr)
                return 2
        _utf8()
        mode = options[-1] if options else "single run"
        print(f"Blackboard | {mode} | Uses the online engine and demo data.", flush=True)
        passed = []
        for name in ("shop", "accounts", "iris", "har"):
            print(f"\n--- {name} ---", flush=True)
            try:
                if mode == "agent-b" and name in ("iris", "har"):
                    receipt = pathlib.Path(name + "-receipt.json")
                    if receipt.is_symlink() or not receipt.is_file():
                        raise OSError(f"Expected {receipt} from agent-a")
                    with tempfile.TemporaryDirectory() as reader:
                        shutil.copyfile(receipt, pathlib.Path(reader) / receipt.name)
                        code = run(name, reader)
                else:
                    code = run(name)
            except OSError as error:
                print(error, file=sys.stderr)
                code = 1
            if code == 0:
                passed.append(name)
        print(f"Blackboard | {mode} | {len(passed)}/4 passed")
        for name in ("shop", "accounts", "iris", "har"):
            print(f"{name}: {'OK' if name in passed else 'FAILED'}")
        return 0 if len(passed) == 4 else 1
    if a.command in ("map", "map-simulate", "map-anticipate"):
        from . import project

        _utf8()
        if a.command == "map-anticipate" and not a.only and not a.without:
            ap.error("map anticipate: --without or --only")
        try:
            if a.command == "map-anticipate":
                return project.anticipate(a.folder, only=a.only, without=a.without, rerun=a.run)
            if a.command == "map-simulate":
                return project.run(a.folder, replay_only=True)
            return project.run(a.folder, accept=a.accept, refuse=a.refuse, save=a.save, list_all=a.list, level=a.level)
        except (ValueError, OSError) as e:
            (say or (lambda msg: print(msg, file=sys.stderr)))(project.unavailable(e))
            return 3
    say = say or (lambda line: print(line, file=sys.stderr))
    if a.command == "logout":
        try:
            erased = Client(endpoint=a.endpoint).logout()
        except (LoginError, RisenLearningError) as e:  # DOOR_REFUSED: RISEN_LEARNING_URL names no door; what may still be kept, named
            print(f"{e}", file=sys.stderr)
            return 1
        say("Signed out: the kept sign-in is erased." if erased else "No sign-in was kept here.")
        return 0
    try:
        client = Client.login(a.endpoint, device=not a.browser, say=say, open_url=open_url)
    except (LoginError, RisenLearningError) as e:
        print(f"{e}", file=sys.stderr)
        return 1
    except OSError as e:  # no network, a service that does not answer, a timeout
        print(f"TRANSPORT: the sign-in service cannot be reached ({getattr(e, 'reason', None) or e}). "
              "Check your connection, then try again.", file=sys.stderr)
        return 1
    say("Signed in.")
    return 0


def _utf8() -> None:
    if (sys.stdout.encoding or "").lower().replace("-", "") != "utf8":  # a Windows pipe speaks cp1252: no ⊃, no →
        sys.stdout.reconfigure(encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
