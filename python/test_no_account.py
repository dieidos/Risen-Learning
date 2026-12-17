"""« No account to map your code or gate your CI » (DEVELOPERS.md; Security): without a sign-in and with
every socket refused, the four steps of the CI run to the end. `pytest --probes`, `risen-learning map --save`,
`map simulate` and `map anticipate` call nobody.

    python -m pytest test_no_account.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
import subprocess
import sys
import textwrap
from importlib.metadata import entry_points

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = [] if any(e.name == "risen-learning" for e in entry_points(group="pytest11")) else ["-p", "risen_learning.pytest_plugin"]

SHOP = textwrap.dedent('''
    from risen_learning import use_idea

    @use_idea
    def price(lines):
        return round(sum(q * p for q, p in lines), 2)

    @use_idea
    def to_csv(lines):
        return f"total;{price(lines)}"
''')
TESTS = textwrap.dedent('''
    from shop import to_csv

    def test_two_lines():
        assert to_csv([(3, 1.5), (1, 4.0)]) == "total;8.5"
''')

#: The whole CI, in one process whose sockets all refuse: a call to anyone would fail it.
CI = """
import no_real_keychain, socket, sys
tried = []
def refuse(self, address):
    tried.append(address)
    raise ConnectionRefusedError("no network in this test")
socket.socket.connect = refuse
socket.socket.connect_ex = refuse
import pytest
from risen_learning.__main__ import main
root, plugin = sys.argv[1], sys.argv[2:]
assert pytest.main([*plugin, "--probes", "-q", "-p", "no:cacheprovider", root]) == 0
assert main(["map", root, "--save"]) in (0, 2)
assert main(["map", "simulate", root]) == 0, "everything holds against the Map just saved"
assert main(["map", "anticipate", root, "--without", "shop.to_csv"]) in (0, 2)
assert tried == [], tried
print("NO-ACCOUNT-OK")
"""


def test_the_ci_runs_without_an_account_and_calls_nobody(tmp_path):
    (tmp_path / "shop.py").write_text(SHOP, encoding="utf-8")
    (tmp_path / "test_shop.py").write_text(TESTS, encoding="utf-8")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DIEIDOS_", "RISEN_LEARNING_"))}
    env["PYTHONPATH"] = os.pathsep.join([HERE, str(tmp_path)])
    out = subprocess.run([sys.executable, "-c", CI, str(tmp_path), *PLUGIN], cwd=tmp_path, capture_output=True,
                         text=True, encoding="utf-8", env=env, timeout=600, check=False)
    assert out.returncode == 0 and "NO-ACCOUNT-OK" in out.stdout, out.stdout + out.stderr
