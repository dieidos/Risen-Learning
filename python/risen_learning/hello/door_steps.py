"""The steps of the data scientist Hello Worlds (`hello_dts_iris.py`, `hello_dts_har.py`), and the door they go through.

Run by hand, a Hello World goes through the real door, as all of the SDK does: you
sign in with Google or Microsoft, and every gesture crosses https://ai.dieidos.io to the engine. Nothing here falls
back on a stand-in: a refusal, a failed sign-in or a machine without a secure store stops the journey, by name,
with a non-zero code. No environment variable turns the stand-in on.

Under the tests alone, `stand_in_run.py` plays the same journey against the stand-in door of `common_base.py`, with
no network and no real secure store; it sets `STAND_IN` before the journey starts.

This module imports no stand-in and touches no secure store: the Hello World is the SDK as it ships.
"""

import base64
import json
import secrets
import shutil
import sys
import tempfile
from pathlib import Path

import risen_learning
from risen_learning import held_lanes
from risen_learning.client import Client

def _utf8_out() -> None:
    """Under Windows an output sent to a file, a CI or `tee` is cp1252, which has no ✔: the journey writes UTF-8."""
    for stream in (sys.stdout, sys.stderr):
        try:
            "✔✘–".encode(stream.encoding or "ascii")
        except (UnicodeEncodeError, LookupError):
            reconfigure = getattr(stream, "reconfigure", None)
            if reconfigure is not None:
                reconfigure(encoding="utf-8")


_utf8_out()

#: Set by `stand_in_run.py`, under the tests alone: the journey plays the stand-in door.
STAND_IN = False
#: The steps held so far, in order.
STEPS: list = []
#: What the step running now did not play: the step is then said « not played », with no ✔ (a ✔ only for what is
#: played).
NOTES: list = []
#: The steps not played, or played in part, in order: said with ⏸, never counted as held.
NOT_PLAYED: list = []
#: Every request that crossed the wire, as the door reads it: recorded here on the real door, by the stand-in under
#: the tests (`stand_in_run.py` points this name at the stand-in's own list).
ASKED: list = []
#: The calls this journey announced, at most: by the SDK, a gesture on your own trail costs
#: no credit; only the rate is bounded.
CALLS = 0
HERE = Path(__file__).resolve().parent


def door() -> str:
    """What answers: the engine, or the stand-in of the tests."""
    return "the stand-in's" if STAND_IN else "the engine's"


def run_name(name: str) -> str:
    """A trail's name for this run: as is under the tests; with a number drawn at random on the real door, so that a
    second run never finds the first one's acts."""
    return name if STAND_IN else f"{name}-{secrets.randbelow(10**6):06d}"


def tell(sent: str, calls: int) -> None:
    """Before anything is sent: what goes out, where, and how many calls."""
    global CALLS
    CALLS = calls
    if STAND_IN:
        print("(the door is the stand-in of the tests: nothing reaches a network)")
        return
    print("Through https://ai.dieidos.io, to the engine. You sign in with Google or Microsoft.")
    print("Sent with every call: your sign-in, the session number, the SDK's name and version, and your network")
    print(f"address, as any connection carries. Sent by this journey: {sent}")
    print(f"It costs 0 credits; it makes at most {calls} call{'s' * (calls != 1)}.")


def _record(original):
    """Each request that crosses, once: one the door refused for its rate or its sign-in (`TOO_FAST`, `UNAUTHORIZED`) is
    sent again by the SDK, identical, and is the same request."""
    refused = None

    def recorded(self, tool, arguments):
        nonlocal refused
        sending = (tool, dict(arguments))
        if sending != refused:
            ASKED.append(json.loads(arguments["content"]) if isinstance(arguments.get("content"), str) else dict(arguments))
        refused = None
        try:
            return original(self, tool, arguments)
        except Exception as e:
            if getattr(e, "code", None) in ("TOO_FAST", "UNAUTHORIZED"):
                refused = sending
            raise
    recorded.recorded = True
    return recorded


def sign_in(session: str, **options) -> Client:
    """`Client.login(**options)`, as the SDK ships it. On the real door, the person signs in; every request that crosses is
    recorded, so that the steps « on the wire » check what was really sent."""
    if STAND_IN:
        return Client.login(say=lambda line: None, session=session, **options)
    if not getattr(Client._wire, "recorded", False):
        Client._wire = _record(Client._wire)
    said: list = []

    def tell(line: str) -> None:
        said.append(line)
        print(line)

    try:
        client = Client.login(say=tell, session=session, **options)
    except Exception as e:  # a refused or failed sign-in, or no secure store: said by name, never a fallback
        print(f"  ✘ sign-in\n      {_said(e)}")
        raise SystemExit(1) from e
    print(signed_in(client, said))
    return client


def signed_in(client: Client, said: list) -> str:
    """Where this run is signed in, and where the sign-in is kept: no name, nothing the SDK does not already know."""
    from risen_learning import oauth

    kept = ("this process's memory" if any("this process's memory" in line for line in said)
            else "this computer's dieidos NodeHost" if client.post is not None else "this machine's secure store")
    return f"Signed in to {oauth.door_origin(client._endpoint)}, kept in {kept}."


def _said(e: BaseException) -> str:
    """The refusal's name, then what it says: once, though the SDK's errors already begin with their code."""
    name, text = getattr(e, "code", None) or type(e).__name__, str(e)
    return text if text.startswith(f"{name}: ") else f"{name}: {text}"


def lanes() -> Path:
    """Where this machine holds the trails: the SDK's own folder (`held_lanes.root()`)."""
    return held_lanes.root()


def step(title: str):
    """One step: what it printed, then ✔; or the journey stops there, says which step failed and the refusal's name,
    with a non-zero code."""
    def run(fn):
        try:
            fn()
        except Exception as e:
            print(f"  ✘ {title}\n      {_said(e)}")
            raise SystemExit(1) from e
        if NOTES:  # a part of it is not played: no ✔
            NOT_PLAYED.append(title)
            print(f"  ⏸ {title}")
            while NOTES:
                print(f"      not played: {NOTES.pop(0)}")
            return fn
        STEPS.append(title)
        print(f"  ✔ {title}")
        return fn
    return run


def refused(call, code: str = "INVALID_REQUEST") -> None:
    """The call is refused by name, before anything crosses the wire."""
    crossed = len(ASKED)
    try:
        call()
    except risen_learning.RisenLearningError as e:
        assert e.code == code and len(ASKED) == crossed, (e.code, "a refusal before the door sends nothing")
        return
    raise AssertionError("not refused")


def shown_in_clear(folder: Path, names: tuple) -> list:
    """The held files that name one of these trails, or show an act or a school's block in the clear: none, when the
    held lanes are encrypted. A witness folder is checked first, then erased: the check must find what is in the
    clear, or its « none » says nothing."""
    marks = [n.encode() for n in names] + [b"AIMR", b"DSS4", b"DSL4", base64.b64encode(b"DSS4")[:4]]

    def scan(where: Path) -> list:
        found = []
        for f in where.iterdir():
            if not f.name.endswith(".lane"):
                continue
            try:
                raw = f.read_bytes()
            except FileNotFoundError:
                # A concurrent run can forget its own trail after we list the directory.
                if f.is_symlink() or f.exists():
                    raise
                continue
            if any(m in raw for m in marks) or any(n in f.name for n in names):
                found.append(f.name)
        return found

    witness = Path(tempfile.mkdtemp(prefix="rl-witness-"))
    for i, m in enumerate(marks):
        (witness / f"w{i}.lane").write_bytes(bytes(32) + m + bytes(32))
    (witness / f"{names[0]}.lane").write_bytes(bytes(64))
    (witness / "neutral.lane").write_bytes(bytes(64))
    found = scan(witness)
    shutil.rmtree(witness)
    assert sorted(found) == sorted([f"w{i}.lane" for i in range(len(marks))] + [f"{names[0]}.lane"]), \
        "the clear-text check misses a witness"
    return scan(folder)


def end(not_proven: str) -> int:
    """The last lines: the steps held, the calls made (never more than announced), and what the stand-in does not
    prove."""
    assert len(ASKED) <= CALLS, f"{len(ASKED)} calls made, {CALLS} announced"
    waited = f" {len(NOT_PLAYED)} not played." if NOT_PLAYED else ""
    print(f"\n{len(STEPS)} steps, all held.{waited} {len(ASKED)} call{'s' * (len(ASKED) != 1)}, 0 credits.")
    if STAND_IN:
        print(f"Not proven here: {not_proven}")
    else:
        print("Each trail of this run was forgotten on this machine; the engine keeps nothing.")
    print("Your turn: python/examples/your_turn.py, your own evaluation kept on a trail.")  # the last line: your own evaluation
    return 0


def receipt_handoff(example: str) -> bool:
    """B uses only the signed receipt and B's own connection. A runs the normal example."""
    if sys.argv[1:2] != ["--handoff"]:
        return False
    path = Path(example + "-receipt.json")
    if sys.argv[2:] == ["agent-a"]:
        if path.exists():
            raise SystemExit(f"{path} exists. Start in a fresh directory.")
        return False
    if sys.argv[2:] != ["agent-b"]:
        raise SystemExit("Expected --handoff agent-a or --handoff agent-b")
    receipt = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(receipt, dict) or "signer_id" not in receipt:
        raise SystemExit("Expected the signed receipt from agent A.")
    reader = sign_in("verify-" + example).trail("verify-" + example)
    answer = reader.decide(receipt=receipt)
    if answer.get("verified") is not True or answer.get("signer_is_engine_in_service") is not True:
        raise SystemExit("agent-b: receipt refused.")
    altered = dict(receipt, tolerance=0.5 if receipt.get("tolerance") != 0.5 else 0.0)
    if reader.decide(receipt=altered).get("verified") is not False:
        raise SystemExit("agent-b: altered copy was not rejected.")
    print("agent-b: verified A's receipt and rejected a changed copy without A's journal.")
    print(review(example, receipt))
    return True


def review(example: str, receipt: dict) -> str:
    """Interpret a verified lesson using the example's own evaluation protocol."""
    rows = receipt.get("lesson")
    iris = example == "iris"
    if not isinstance(rows, list) or len(rows) != (5 if iris else 2) or not all(
        isinstance(row, list) and len(row) == 3 and row[1] == (4 if i == 4 else 0)
        and type(row[2]) in (int, float) and row[2] in (-1, 0, 1) for i, row in enumerate(rows)
    ):
        raise ValueError("Unexpected evaluation layout. Check the example and receipt.")
    if iris:
        scores = [rows[i][2] for i in (0, 1, 2, 4)]
        return (f"Blackboard | Iris: replace the guess with its correction. Of 4 checked flowers, "
                f"{scores.count(1)} correct, {scores.count(-1)} wrong, {scores.count(0)} silent.")
    days = [f"day {i}" for i, row in enumerate(rows, 1) if row[2] != 1]
    return "Blackboard | HAR: simulated days to review from A's checks: " + (", ".join(days) or "none") + "."


def share_receipt(example: str, receipt: dict) -> None:
    if not STAND_IN:
        print(review(example, receipt))
    if sys.argv[1:] == ["--handoff", "agent-a"]:
        path = Path(example + "-receipt.json")
        with path.open("x", encoding="utf-8") as f:
            json.dump(receipt, f, allow_nan=False)
        print(f"agent-a: share {path} with the next reader. The encrypted trail stays local.")
