"""If renewal fails without a terminal, return the error without starting interactive sign-in.
With a terminal, report the refusal before prompting. Keep tokens out of errors.
Use a loopback service and a temporary credential store."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import subprocess
import sys
import types
from pathlib import Path

import pytest
from risen_learning import Client, oauth
from test_dead_kept_sign_in import CLIENT, REFUSED, Door, _keep, _kept

HERE = Path(__file__).resolve().parent
REFRESH, ACCESS = "r0-REFRESH-RECOGNISABLE-7f3a", "a0-ACCESS-RECOGNISABLE-9c1e"

#: The child: a stand-in door and secure store, the door's token and device endpoints both counted, then `login`.
CHILD = r'''
import no_real_keychain, json, sys
from risen_learning import Client, kept_sign_in, oauth
from test_dead_kept_sign_in import Door, _keep, _kept
store = {}
no_real_keychain.fake_keyring(store)
answer = json.loads(sys.argv[1])
door = Door(None if answer is None else (answer[0], answer[1].encode()))
_keep(store, door.endpoint, sys.argv[2])
if sys.argv[3] == "erase-fails":
    import keyring
    def refuse(s, a):
        raise RuntimeError("the secure store refused to erase")
    keyring.delete_password = refuse
oauth.discover = lambda endpoint: {"token_endpoint": door.endpoint + "/token",
                                   "device_authorization_endpoint": door.endpoint + "/device"}
said, out = [], {}
try:
    Client.login(door.endpoint, say=said.append)
    out["signed_in"] = True
except Exception as e:
    out.update(code=getattr(e, "code", type(e).__name__), text=str(e), debug=repr(e))
door.close()
out.update(said=said, seen=door.seen, kept=_kept(store, door.endpoint))
print("CHILD " + json.dumps(out))
'''


def _child(tmp_path, answer, refresh=REFRESH, erase="erase"):
    """`login` in a process with no terminal: stdin and stdout are pipes (NUL would pass for a terminal on Windows)."""
    raw = None if answer is None else [answer[0], answer[1].decode()]
    env = {**__import__("os").environ, "RISEN_LEARNING_LANES": str(tmp_path / "lanes")}
    env.pop("RISEN_LEARNING_URL", None)
    r = subprocess.run([sys.executable, "-I", "-c", f"import sys; sys.path[:0] = [{str(HERE)!r}]\n" + CHILD,
                        json.dumps(raw), refresh, erase], stdin=subprocess.PIPE, capture_output=True,
                       cwd=str(HERE), env=env, text=True, timeout=120, check=False)
    line = next((x for x in r.stdout.splitlines() if x.startswith("CHILD ")), None)
    assert line is not None, r.stdout + r.stderr
    return json.loads(line[6:])


def test_i_without_a_terminal_the_refusal_is_given_back_and_nothing_more_is_sent(tmp_path):
    out = _child(tmp_path, REFUSED)
    assert out["code"] == "invalid_grant" and "signed_in" not in out
    assert len(out["seen"]) == 1 and "refresh_token" in out["seen"][0]  # the renewal alone: no device request
    assert out["kept"] is None  # erased, then said, then the error
    assert out["said"] == ["The kept sign-in was refused by the door: sign in again."]


def test_c1_the_error_carries_no_token(tmp_path):
    out = _child(tmp_path, REFUSED)
    for value in (REFRESH, ACCESS, "refresh_token="):
        assert value not in out["text"] and value not in out["debug"]


@pytest.mark.parametrize("answer", [(503, b'{"error": "temporarily_unavailable"}'), None], ids=["503", "cut"])
def test_c2_without_a_terminal_no_renewal_failure_leads_to_a_device_login(tmp_path, answer):
    out = _child(tmp_path, answer)
    assert "signed_in" not in out and out["code"] != "invalid_grant"
    assert len(out["seen"]) == 1 and out["said"] == []  # no device request, nothing said
    assert out["kept"]["refresh"] == REFRESH  # kept: only invalid_grant erases


def test_c5_the_error_is_given_back_even_when_the_erasure_fails(tmp_path):
    out = _child(tmp_path, REFUSED, erase="erase-fails")
    assert out["code"] == "invalid_grant" and len(out["seen"]) == 1
    assert out["said"] == ["The kept sign-in was refused by the door: sign in again."]


def _device_path(chain, monkeypatch):
    """`login` in this process, its refresh refused: what is said and asked, a code to type standing in for the door."""
    door = Door(REFUSED)
    _keep(chain, door.endpoint, REFRESH)
    monkeypatch.setattr(oauth, "discover", lambda endpoint: {"token_endpoint": door.endpoint + "/token"})
    said = []

    def device_login(meta, say, client_id=None, **_):
        said.append("(the code to type)")
        return oauth.Tokens("a9", "r9", client_id, meta["token_endpoint"])

    monkeypatch.setattr(oauth, "device_login", device_login)
    client = Client.login(door.endpoint, say=said.append)
    door.close()
    return client, said, _kept(chain, door.endpoint)


@pytest.fixture
def chain(monkeypatch, tmp_path):
    store: dict = {}
    no_real_keychain.fake_keyring(store)
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    return store


def test_ii_with_a_terminal_nothing_changes(chain, monkeypatch):
    monkeypatch.setattr(oauth, "_terminal", lambda stream: stream is sys.stdin)  # a person at the terminal
    client, said, kept = _device_path(chain, monkeypatch)
    assert said[0] == "The kept sign-in was refused by the door: sign in again." and said[-2] == "(the code to type)"
    assert said[-1].startswith("Kept on this machine:"), "expected a local sign-in notice"
    assert client._tokens.access == "a9" and kept["refresh"] == "r9"


def test_iii_in_a_notebook_nothing_changes(chain, monkeypatch):
    monkeypatch.setattr(oauth, "_terminal", lambda stream: False)  # a notebook's streams are no terminal
    monkeypatch.setitem(sys.modules, "ipykernel", types.ModuleType("ipykernel"))
    client, said, _ = _device_path(chain, monkeypatch)
    assert said[-2] == "(the code to type)" and client._tokens.access == "a9"
    assert said[-1].startswith("Kept on this machine:"), "expected a local sign-in notice"


def test_c4_an_absent_or_closed_stream_is_no_terminal(monkeypatch):
    closed = open(__file__, encoding="utf-8")  # noqa: SIM115 — closed below, on purpose
    closed.close()
    monkeypatch.delitem(sys.modules, "ipykernel", raising=False)
    monkeypatch.setattr(sys, "stdin", None)
    monkeypatch.setattr(sys, "stdout", closed)
    assert oauth._someone_here() is False
    assert CLIENT  # the client the stand-ins keep under
