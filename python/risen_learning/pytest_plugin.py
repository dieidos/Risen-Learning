"""Your tests, under the probes: the pytest plugin of risen-learning (decided: « le plus seamless ; robuste »).

    pytest --probes            # each test is one trial; the Map and its simulation, after the tests' summary
    pytest --probes=check      # the same, and a green run fails when the simulation does not hold (its code is not 0)

`risen-learning map --save` alone makes what is seen the committed Map. The run's ledger is kept on
this machine, for `risen-learning map anticipate`; the precedents are read once, when the run opens.

Installed with the package (entry point `pytest11`), it does nothing until `--probes` is given. The functions watched
are those under `use_idea`; nothing else of the code is touched. Nothing leaves the machine, unless a sign-in is kept on
it (`risen-learning login`): then the simulation also asks the engine, at most one request of each kind,
in transit — the silos as a graph of drawn numbers, each test as a game (its result shapes, won when it ended without
an error), never a value, a name or the code; what the engine says changes no exit (`--probes=check` included). `.risen-learning/`
is written at the root of the git repository, as `use_map()` writes it, and said when pytest's root is another folder.
The team's name is the `risen_learning_team` ini option, else the name of that root folder.
"""

from __future__ import annotations

import pytest

#: What `--probes` alone means, and the two other modes.
MODES = ("show", "check")
#: Where the plugin keeps its Board on pytest's config.
_KEY = pytest.StashKey["object"]()
#: The line said when pytest's root is not the git root, where `.risen-learning/` is written.
_WHERE = pytest.StashKey[str]()


def pytest_addoption(parser) -> None:
    group = parser.getgroup("risen-learning", "the Map of your code, from your tests run under the probes")
    group.addoption("--probes", nargs="?", const="show", default=None, choices=MODES, metavar="MODE",
                    help="each test is a trial under the probes: show the Map and its simulation (default), or check (a "
                         "green run fails when the simulation does not hold)")
    parser.addini("risen_learning_team", "the team's name for the Map (default: the root folder's name)")


def pytest_configure(config) -> None:
    if not config.getoption("probes"):
        return
    from .ideas import Board
    from .mapping import _root

    root = _root(config.rootpath)  # the git root, as `use_map()` (gêne 3): one Map for the repository
    if root != config.rootpath.resolve():
        config.stash[_WHERE] = f"The Map is kept at the git root, {root / '.risen-learning'}, not in pytest's root."
    team = config.getini("risen_learning_team") or root.name
    try:
        board = Board(team, root=root)
    except (ValueError, OSError) as refused:  # the code and the words of `risen-learning map`, not pytest's internal error
        from .project import unavailable

        pytest.exit(unavailable(refused), returncode=3)
    board.__enter__()
    config.stash[_KEY] = board


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item, nextitem):
    board = item.config.stash.get(_KEY, None)
    if board is None:
        yield
        return
    with board.trial(item.nodeid):  # setup, call and teardown: one trial, named by the test
        yield


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item, call):
    """A failed test's trial is lost: its verdict, kept by rank alone, nothing of the report."""
    outcome = yield
    board = item.config.stash.get(_KEY, None)
    if board is not None and outcome.get_result().failed:
        board._lose(item.nodeid)


#: The Map drawn at the end of the session, and what the mode made of it.
_DRAWN = pytest.StashKey[tuple]()


@pytest.hookimpl(tryfirst=True)
def pytest_sessionfinish(session, exitstatus) -> None:
    """The Map is drawn once the tests ran, and replayed; `check` fails a green run whose simulation does not hold."""
    from .mapping import Simulation

    config = session.config
    board = config.stash.get(_KEY, None)
    if board is None:
        return
    drawn, said = board._draw(), []
    replayed = Simulation(board, drawn)
    board._keep_run()
    if config.getoption("probes") == "check" and replayed.code and exitstatus == pytest.ExitCode.OK:
        session.exitstatus = pytest.ExitCode.TESTS_FAILED
        said.append(f"--probes=check: the simulation does not hold (code {replayed.code}).")
    config.stash[_DRAWN] = ([*drawn.map_lines(), *str(replayed).splitlines()], said)


def pytest_terminal_summary(terminalreporter, exitstatus, config) -> None:
    drawn = config.stash.get(_DRAWN, None)
    if drawn is None:
        return
    terminalreporter.write_sep("-", "risen-learning: the Map of your tests")
    where = config.stash.get(_WHERE, None)
    for line in [*([where] if where else []), *drawn[0], *drawn[1]]:
        terminalreporter.write_line(line)


def pytest_unconfigure(config) -> None:
    board = config.stash.get(_KEY, None)
    if board is not None:
        del config.stash[_KEY]
        board.__exit__(None, None, None)
