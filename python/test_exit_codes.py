"""What a team's CI relies on: the exit codes of `risen-learning map`, and a saved Map that no command makes smaller.

Run: `pytest test_exit_codes.py`. No indexer runs and nothing reaches a network.
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import importlib.util
import itertools
import json

import pytest

from risen_learning import Board, use_choice, use_idea
from risen_learning import __main__ as command
from risen_learning.__main__ import main
from risen_learning.mapping import Simulation
from risen_learning.oauth import LoginError

FILES = ("salt", "map.json", "map.aimer")


def total(x):
    return x * 2


def export(x):
    return x + x


def run(folder, *calls, who=None, save=False):
    with Board("t", root=folder, who=who, observe=False) as board:
        for n, (idea, x) in enumerate(calls):
            with board.trial(f"call {n}"):
                idea(x)
        if save:
            board._save_map()
    return folder / ".risen-learning"


RATE = [2]


def rated(x):
    return x * RATE[0]


def changed(folder):
    """The same function, in the same trial, gives another result than the committed Map's."""
    run(folder, (use_idea(rated), 4), save=True)
    RATE[0] = 3
    try:
        run(folder, (use_idea(rated), 4))
    finally:
        RATE[0] = 2


def asks(folder):
    def close(x):
        return use_choice("which tax applies?")

    run(folder, (use_idea(close), 4))


def the_code_was_expected(folder):
    folder = run(folder, (use_idea(total), 4), save=True)
    (folder / "doors").write_text("shop:total\n", encoding="utf-8")


CODES = [
    (0, "everything holds", lambda f: run(f, (use_idea(total), 4), save=True), ["map", "simulate"]),
    (0, "the Map, with nothing new", lambda f: run(f, (use_idea(total), 4), save=True), ["map"]),
    (0, "some trials only", lambda f: run(f, (use_idea(total), 4)), ["map", "anticipate", "--only", "call 0"]),
    (1, "a result changed", changed, ["map", "simulate"]),
    (1, "a changed result is saved, and said", changed, ["map", "--save"]),
    (2, "a new caller waits for a person", lambda f: run(f, (use_idea(total), 4), who="agent-a"), ["map", "simulate"]),
    (2, "a question waits for a person", asks, ["map", "simulate"]),
    (2, "saved while a caller waits", lambda f: run(f, (use_idea(total), 4), who="agent-a"), ["map", "--save"]),
    (3, "no code and no run", lambda f: None, ["map"]),
    (3, "no run to anticipate from", lambda f: None, ["map", "anticipate", "--only", "call 0"]),
    (3, "the code is expected and cannot be read", the_code_was_expected, ["map", "simulate"]),
]


@pytest.mark.parametrize("code, case, prepare, command", CODES, ids=[c[1] for c in CODES])
def test_the_exit_code(tmp_path, code, case, prepare, command):
    prepare(tmp_path)
    assert main([*command[:2], str(tmp_path), *command[2:]]) == code, case


def test_a_bypassed_check_is_never_saved_and_exits_one(tmp_path, monkeypatch):
    folder = run(tmp_path, (use_idea(total), 4))

    def refused(board):
        raise ValueError("BYPASS_NOT_SAVED")

    monkeypatch.setattr(Board, "_save_map", refused)
    assert main(["map", "--save", str(tmp_path)]) == 1
    assert not (folder / "map.json").exists()


def test_a_simulation_asked_in_the_code_says_three_when_the_code_is_not_read(tmp_path):
    the_code_was_expected(tmp_path)
    board = Board("t", root=tmp_path, observe=False)
    assert Simulation(board, board._draw()).code == 3


class SignIn:
    """Stands in for the client: no network, no secure store."""

    def __init__(self, endpoint=None):
        if endpoint == "http://refused":
            raise LoginError("DOOR_REFUSED", "not an address of the service")

    @classmethod
    def login(cls, endpoint, **options):
        return cls(endpoint)

    def logout(self):
        return True


@pytest.mark.parametrize("code, arguments", [(0, ["login"]), (1, ["login", "http://refused"]), (0, ["logout"]),
                                             (1, ["logout", "http://refused"])])
def test_the_exit_code_of_a_sign_in(monkeypatch, code, arguments):
    monkeypatch.setattr(command, "Client", SignIn)
    assert main(arguments, say=lambda line: None) == code


def test_the_four_examples_without_their_packages_exit_two(monkeypatch):
    monkeypatch.setattr(importlib.util, "find_spec", lambda name: None)
    assert main(["hello"]) == 2


def ideas(data):
    return set(json.loads(data)["ideas"])


@pytest.fixture(scope="module")
def two_maps(tmp_path_factory):
    """This project's Map (two functions, then a run of one) and another project's, under another salt."""
    mine, other = tmp_path_factory.mktemp("mine"), tmp_path_factory.mktemp("other")
    folder = run(mine, (use_idea(total), 4), (use_idea(export), 5), save=True)
    run(mine, (use_idea(export), 5))
    run(other, (use_idea(total), 4), save=True)
    return ({p.name: p.read_bytes() for p in folder.iterdir() if p.is_file()},
            {name: (other / ".risen-learning" / name).read_bytes() for name in FILES})


@pytest.mark.parametrize("command", [["map", "--save"], ["map", "simulate"]], ids=["save", "simulate"])
@pytest.mark.parametrize("states", list(itertools.product(("kept", "missing", "damaged", "other"), repeat=3)), ids="-".join)
def test_no_command_makes_the_saved_map_smaller(tmp_path, two_maps, states, command):
    """After a merge each of the three files can be kept, missing, damaged or another Map's. Either the command refuses
    and leaves them as they are, or the Map it writes holds every function `map.json` held, with `map.aimer` in step."""
    mine, other = two_maps
    folder = tmp_path / ".risen-learning"
    folder.mkdir()
    for name, data in mine.items():
        state = dict(zip(FILES, states)).get(name, "kept")
        if state != "missing":
            (folder / name).write_bytes({"kept": data, "damaged": b"<<<<<<<", "other": other.get(name)}[state])
    before = {name: (folder / name).read_bytes() for name in FILES if (folder / name).exists()}
    code = main([*command, str(tmp_path)], say=lambda line: None)
    after = {name: (folder / name).read_bytes() for name in FILES if (folder / name).exists()}
    salt, facts, lines = states
    if "damaged" in states or (salt == "missing") or (facts == "missing" and lines != "missing"):
        assert code == 3
    if code == 3 or command == ["map", "simulate"]:
        assert after == before, "left as it is"
        return
    assert after["salt"] == before["salt"], "never another salt"
    if "map.json" in before:
        assert ideas(before["map.json"]) <= ideas(after["map.json"]), "no function is lost"
    Board("t", root=tmp_path, observe=False)  # the two files say the same Map
