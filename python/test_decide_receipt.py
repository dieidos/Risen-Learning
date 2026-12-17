"""decide then decide(receipt=r["receipt"]), end to end on the stand-in door: the receipt decide returns
holds; decide()'s whole answer, passed where its ["receipt"] is meant, is refused by name, RECEIPT_MALFORMED, as the
real door refuses it (its sealed fields first); an altered copy does not hold.

    python -m pytest test_decide_receipt.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

JOURNEY = """
from risen_learning import Client, RisenLearningError
rl = Client.login(session="receipt")
t = rl.trail("decide-receipt")
t.write(outcome=1, confidence=1.0)
r = t.decide()
assert set(r) >= {"receipt"} and "version" not in r, sorted(r)          # an answer: the receipt is inside it
assert t.decide(receipt=r["receipt"])["verified"] is True
assert t.decide(receipt={**r["receipt"], "tolerance": 0.5})["verified"] is False
try:
    t.decide(receipt=r)
    raise SystemExit("the whole answer was taken for a receipt")
except RisenLearningError as e:
    assert e.code == "RECEIPT_MALFORMED", e.code
t.forget()
print("RECEIPT-OK")
"""


def test_the_receipt_decide_returns_holds_and_its_envelope_is_refused(tmp_path):
    journey = tmp_path / "journey.py"
    journey.write_text(JOURNEY, encoding="utf-8")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DIEIDOS_", "RISEN_LEARNING_"))}
    out = subprocess.run([sys.executable, os.path.join(HERE, "stand_in_run.py"), str(journey)], cwd=HERE, env=env,
                         capture_output=True, text=True, encoding="utf-8", timeout=300, check=False)
    assert out.returncode == 0 and "RECEIPT-OK" in out.stdout, out.stdout + out.stderr
