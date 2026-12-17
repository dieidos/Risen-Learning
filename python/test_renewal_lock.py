"""Two processes sharing a sign-in must renew it only once.
The loopback service revokes reused refresh tokens. Temporary files stand in for the secure store and lock."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from risen_learning import kept_sign_in, oauth

CLIENT = "risen-learning-personal"

# A process of the person: the file secure store, the stand-in door, the moment both start; then a renewal, as the SDK does
# it (`lock`), or as it did before the lock (`bare`: read again, renew, keep).
CHILD = r'''
import no_real_keychain, json, os, sys, time
from pathlib import Path

class FileKeychain:
    def __init__(self, path): self.path = Path(path)
    def _all(self): return json.loads(self.path.read_text()) if self.path.exists() else {}
    def __bool__(self): return True
    def get(self, key, default=None): return self._all().get("\0".join(key), default)
    def __setitem__(self, key, value):
        d = self._all(); d["\0".join(key)] = value
        tmp = self.path.with_suffix(f".{os.getpid()}"); tmp.write_text(json.dumps(d)); os.replace(tmp, self.path)
    def pop(self, key): d = self._all(); v = d.pop("\0".join(key)); self.path.write_text(json.dumps(d)); return v

no_real_keychain.fake_keyring(FileKeychain(sys.argv[1]))
os.environ["RISEN_LEARNING_LANES"] = sys.argv[5]  # one folder for both processes: no_real_keychain drew one each
from risen_learning import kept_sign_in, oauth
endpoint, mode, peer = sys.argv[2], sys.argv[3], int(sys.argv[4])
current = kept_sign_in.load(endpoint, "%s", {"token_endpoint": endpoint + "/token"})
# Both processes must see the initial state, even on a busy runner.
# In the unlocked control, both finish the second read before either writes.
other = kept_sign_in.fresher(endpoint, current) if mode == "bare" else None
ready = Path(sys.argv[1]).parent
(ready / f"ready-{peer}").touch()
deadline = time.monotonic() + 40
while not (ready / f"ready-{1-peer}").exists():
    if time.monotonic() >= deadline:
        raise TimeoutError("The other renewal process did not become ready")
    time.sleep(0.01)
try:
    if mode == "lock":
        t = kept_sign_in.renewed_kept(endpoint, current, oauth.renewed)
    else:
        t = oauth.renewed(other or current)
        kept_sign_in.save(endpoint, t)
    print(json.dumps({"access": t.access}))
except oauth.LoginError as e:
    print(json.dumps({"refused": e.code}))
''' % CLIENT


class Door:
    """The token endpoint of a door that turns its refresh token: single-use, and a replay revokes the family."""

    def __init__(self):
        self.live, self.spent, self.revoked, self.renewals, self.n = {"r0"}, set(), False, 0, 0
        self.lock = threading.Lock()
        door = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                form = urllib.parse.parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
                time.sleep(0.15)  # a renewal takes its time on the wire: two processes are in flight together
                with door.lock:
                    token = form["refresh_token"][0]
                    if token in door.spent:
                        door.revoked = True
                    if door.revoked or token not in door.live:
                        status, body = 400, {"error": "invalid_grant"}
                    else:
                        door.live.discard(token)
                        door.spent.add(token)
                        door.n += 1
                        door.renewals += 1
                        door.live.add(f"r{door.n}")
                        status, body = 200, {"access_token": f"a{door.n}", "refresh_token": f"r{door.n}",
                                             "token_type": "Bearer", "expires_in": 600}
                raw = json.dumps(body).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

            def log_message(self, *a):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.endpoint = f"http://127.0.0.1:{self.server.server_address[1]}"

    def close(self):
        self.server.shutdown()


def _two_processes(mode: str) -> tuple[Door, list[dict]]:
    door = Door()
    folder = Path(tempfile.mkdtemp(prefix="risen-learning-tests-renewal-"))
    keychain = folder / "keychain.json"
    name = kept_sign_in.account(door.endpoint, CLIENT)
    keychain.write_text(json.dumps({f"{kept_sign_in.service(name)}\0{name}": json.dumps({"client_id": CLIENT, "refresh": "r0"})}))
    env = {**os.environ, "PYTHONPATH": str(Path(__file__).parent)}
    children = [subprocess.Popen([sys.executable, "-c", CHILD, str(keychain), door.endpoint, mode, str(peer), str(folder / "lanes")],
                                 cwd=Path(__file__).parent, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 text=True) for peer in range(2)]
    said = []
    for c in children:
        out, err = c.communicate(timeout=60)
        assert c.returncode == 0, err
        said.append(json.loads(out.strip().splitlines()[-1]))
    door.close()
    return door, said


def test_two_processes_renew_the_kept_sign_in_once():
    door, said = _two_processes("lock")
    assert door.renewals == 1 and not door.revoked
    assert said == [{"access": "a1"}, {"access": "a1"}]  # the second took the first's tokens


def test_without_the_lock_two_processes_revoke_the_family():
    door, said = _two_processes("bare")  # replay a refresh token without the lock
    assert door.revoked and any("refused" in s for s in said)


def test_a_dead_lock_is_taken_away_and_a_young_one_is_left(monkeypatch, tmp_path):
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path))
    endpoint = "https://ai.example.test"
    lock = tmp_path / f"sign-in-{kept_sign_in.account(endpoint, CLIENT)[len(kept_sign_in.PREFIX):]}.lock"
    current = oauth.Tokens("", "r0", CLIENT, endpoint + "/token")
    renewed = lambda t: oauth.Tokens("a1", "r1", t.client_id, t.token_endpoint)  # noqa: E731

    lock.touch()
    old = time.time() - kept_sign_in.LOCK_DEAD_S - 5
    os.utime(lock, (old, old))
    began = time.monotonic()
    assert kept_sign_in.renewed_kept(endpoint, current, renewed).access == "a1"
    assert time.monotonic() - began < 2 and not lock.exists() and not list(tmp_path.glob("*.dead"))

    lock.touch()  # a young lock: waited for, never touched; past the wait, renewed without it
    monkeypatch.setattr(kept_sign_in, "LOCK_WAIT_S", 0.3)
    assert kept_sign_in.renewed_kept(endpoint, current, renewed).access == "a1"
    assert lock.exists() and lock.stat().st_size == 0


def test_the_lock_holds_nothing_and_is_let_go(monkeypatch, tmp_path):
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "absent"))  # the folder made when missing
    endpoint = "https://ai.example.test"
    seen = []

    def renewed(t):
        seen.extend(p for p in (tmp_path / "absent").iterdir())
        assert all(p.stat().st_size == 0 for p in seen)  # an empty file, no token, no account, no pid
        return oauth.Tokens("a1", "r1", t.client_id, t.token_endpoint)

    kept_sign_in.renewed_kept(endpoint, oauth.Tokens("", "r0", CLIENT, endpoint + "/token"), renewed)
    assert len(seen) == 1 and seen[0].name.startswith("sign-in-") and "risen" not in seen[0].name
    assert not seen[0].exists()


def test_a_folder_that_cannot_be_made_is_no_lock_never_a_refusal(monkeypatch, tmp_path):
    (tmp_path / "a-file").write_text("")
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "a-file" / "lanes"))  # N1: under a file, never made
    endpoint = "https://ai.example.test"
    began = time.monotonic()
    t = kept_sign_in.renewed_kept(endpoint, oauth.Tokens("", "r0", CLIENT, endpoint + "/token"),
                                  lambda t: oauth.Tokens("a1", "r1", t.client_id, t.token_endpoint))
    assert t.access == "a1" and time.monotonic() - began < 2  # renewed as before, at once
