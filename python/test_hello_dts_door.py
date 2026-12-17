"""The data scientist Hello Worlds go through the real door when run by hand, and the stand-in plays it under the tests
alone.

    python test_hello_dts_door.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import ast
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
JOURNEYS = ("hello_dts_iris.py", "hello_dts_har.py")

#: Run by hand, but on a machine whose network is cut: the sign-in cannot reach the door. The real path stays as is
#: (no stand-in installed); only the sockets are held to the loopback, and the secure store is the tests' own.
CUT = """
import no_real_keychain, runpy, socket, sys
def refuse(self, address):
    raise ConnectionRefusedError("network cut for this essay")
socket.socket.connect = refuse
sys.argv = [sys.argv[1]]
runpy.run_path(sys.argv[0], run_name="__main__")
"""


def run(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, "-X", "utf8", *args], capture_output=True, text=True, encoding="utf-8",
                          cwd=HERE, timeout=600, check=False, env={**os.environ, "PYTHONPATH": str(HERE), "PYTHONUTF8": "1"})


def holds_on_the_stand_in(journey: str) -> None:
    """The journey in a process of its own, through `stand_in_run.py`: the stand-in door, no network."""
    out = run("stand_in_run.py", journey)
    assert out.returncode == 0, out.stdout + out.stderr
    assert "✘" not in out.stdout, out.stdout
    assert "steps, all held." in out.stdout or "the engine keeps nothing" in out.stdout, out.stdout


def test_iris_holds_end_to_end_on_the_stand_in():
    holds_on_the_stand_in("hello_dts_iris.py")


def test_har_holds_end_to_end_on_the_stand_in():
    holds_on_the_stand_in("hello_dts_har.py")


#: Security I-1: the Iris Hello World announces « No species name »; this proves it on what was sent.
SENT = """
import stand_in_run, common_base, json, runpy, sys
sys.argv = ["hello_dts_iris.py"]
try:
    runpy.run_path("hello_dts_iris.py", run_name="__main__")
except SystemExit as e:
    assert not e.code, e.code
sent = repr(common_base.ASKED)
print(json.dumps({"calls": len(common_base.ASKED),
                  "species": [n for n in ("setosa", "versicolor", "virginica") if n in sent],
                  "axes": [sent.count(a) for a in ("sepal length", "sepal width", "petal length", "petal width")]}))
"""


def test_iris_sends_no_species_name_and_each_measure_once():
    out = run("-c", SENT)
    assert out.returncode == 0, out.stdout + out.stderr
    said = json.loads(out.stdout.strip().splitlines()[-1])
    assert said["species"] == [], said
    assert said["axes"] == [1, 1, 1, 1], said
    assert 0 < said["calls"] <= 24, said   # never more than announced


#: the school's declaration refused once by the door, as the real recorder sees it, then sent again by the SDK.
AGAIN = """
import stand_in_run, common_base, door_steps, json, runpy, sys
from risen_learning import Client, RisenLearningError
code, sent = sys.argv[1], []
door_steps.ASKED = []
def wire(self, tool, arguments):
    if "grav_x" in arguments["content"]:
        sent.append((tool, dict(arguments)))
        if len(sent) == 1:
            raise RisenLearningError(code, "refused once")
    return common_base.wire(self, tool, arguments)
Client._wire = door_steps._record(wire)
Client._renew = lambda self, sent: None
sys.argv = ["hello_dts_har.py"]
try:
    runpy.run_path("hello_dts_har.py", run_name="__main__")
except SystemExit as e:
    assert not e.code, e.code
assert len(sent) == 2 and sent[0] == sent[1], "sent again, identical"
"""


def test_har_holds_when_the_sdk_sends_a_refused_request_again():
    for code in ("TOO_FAST", "UNAUTHORIZED"):
        out = run("-c", AGAIN, code)
        assert out.returncode == 0 and "steps, all held." in out.stdout, code + out.stdout + out.stderr


#: the engine does not answer the first result.
SILENT = """
import stand_in_run, common_base, json, runpy, sys
from risen_learning import Client, RisenLearningError
def wire(self, tool, arguments):
    if json.loads(arguments["content"]).get("type") == "write":
        raise RisenLearningError("ENGINE", "the engine did not answer")
    return common_base.wire(self, tool, arguments)
Client._wire = wire
sys.argv = ["hello_dts_iris.py"]
runpy.run_path("hello_dts_iris.py", run_name="__main__")
"""


def test_iris_names_an_engine_that_does_not_answer():
    out = run("-c", SILENT)
    assert out.returncode == 1 and "Traceback" not in out.stderr, out.stdout + out.stderr
    assert "✘ stopped here" in out.stdout and "ENGINE: the engine did not answer" in out.stdout, out.stdout


def test_by_hand_a_failed_sign_in_stops_by_name_and_never_falls_back():
    for journey in JOURNEYS:
        out = run("-c", CUT, journey)
        assert out.returncode != 0, out.stdout + out.stderr
        assert "✘ sign-in" in out.stdout and "stand-in" not in out.stdout, out.stdout
        assert "Through https://ai.dieidos.io" in out.stdout, "what is sent is said before the sign-in"
        assert "It costs 0 credits; it makes at most" in out.stdout, "the calls are said before the sign-in"


def test_no_environment_variable_turns_the_stand_in_on():
    for journey in JOURNEYS + ("door_steps.py",):
        tree = ast.parse((HERE / journey).read_text(encoding="utf-8"))
        names = {n.attr for n in ast.walk(tree) if isinstance(n, ast.Attribute)}
        assert not {"environ", "getenv"} & names, f"{journey} reads the environment"
        imported = {a.name for n in ast.walk(tree) if isinstance(n, (ast.Import, ast.ImportFrom)) for a in n.names}
        imported |= {n.module for n in ast.walk(tree) if isinstance(n, ast.ImportFrom)}
        assert not {"common_base", "no_real_keychain", "stand_in_run"} & imported, f"{journey} imports a stand-in"


def test_har_sends_no_person_s_window():
    """the HAR Hello World reads no person's file; its windows are made on this machine.
    Each read of the dataset goes to an empty temporary folder, to show its refusal; the eight persons held out of the
    HAR measure (4, 9, 10, 12, 13, 18, 20, 24) are never read, so never sent."""
    probe = ("import stand_in_run, runpy, tempfile\n"
             "from examples import har_data\n"
             "reads = []\n"
             "for name in ('checked', 'load_part', 'load_har'):\n"
             "    real = getattr(har_data, name)\n"
             "    def spy(folder, *a, _real=real, **k):\n"
             "        reads.append(str(folder))\n"
             "        return _real(folder, *a, **k)\n"
             "    setattr(har_data, name, spy)\n"
             "try:\n"
             "    runpy.run_path('hello_dts_har.py', run_name='__main__')\n"
             "except SystemExit as done:\n"
             "    assert done.code == 0, done.code\n"
             "tmp = tempfile.gettempdir()\n"
             "assert reads and all(r.startswith(tmp) for r in reads), reads\n"
             "print('reads', len(reads))\n")
    out = run("-c", probe)
    assert out.returncode == 0 and "reads " in out.stdout, out.stdout + out.stderr


def test_importing_a_journey_signs_in_nowhere_and_sends_nothing():
    probe = ("import no_real_keychain, socket, importlib, sys\n"
             "socket.socket.connect = lambda *a: (_ for _ in ()).throw(AssertionError('a socket at import'))\n"
             "from risen_learning.client import Client\n"
             "Client.login = classmethod(lambda *a, **k: (_ for _ in ()).throw(AssertionError('login at import')))\n"
             "for name in sys.argv[1:]: importlib.import_module(name)\n")
    out = run("-c", probe, *(j.removesuffix(".py") for j in JOURNEYS))
    assert out.returncode == 0, out.stdout + out.stderr


if __name__ == "__main__":
    test_iris_holds_end_to_end_on_the_stand_in()
    test_har_holds_end_to_end_on_the_stand_in()
    test_by_hand_a_failed_sign_in_stops_by_name_and_never_falls_back()
    test_no_environment_variable_turns_the_stand_in_on()
    test_importing_a_journey_signs_in_nowhere_and_sends_nothing()
    print("held")
