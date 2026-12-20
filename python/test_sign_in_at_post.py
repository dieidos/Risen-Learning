"""The sign-in kept by the dieidos NodeHost of this computer: one place, one renewal for every program, and a sign-out that
leaves nothing. The NodeHost and the door are played here: nothing real is reached."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import base64
import json
import os
import threading
import time

import pytest

from risen_learning import Client, _sign_in_at_post, kept_sign_in, oauth, post
from risen_learning import client as client_module
from risen_learning.client import RisenLearningError
from risen_learning.post import Post, PostAbsent, PostRefused

DOOR = "https://door.example"
SDK = oauth.DEFAULT_CLIENT_ID


def jwt(name, ttl=600, client_id=SDK):
    body = base64.urlsafe_b64encode(json.dumps({"n": name, "client_id": client_id, "exp": time.time() + ttl}).encode())
    return f"h.{body.decode().rstrip('=')}.s"


class NodeHost(Post):
    """What the NodeHost keeps, in memory. `down`: why it does not answer; `up_at`: when it answers again."""

    def __init__(self):
        self.kept, self.down, self.up_at, self.calls, self.refuse = None, None, None, [], None
        self.lock = threading.Lock()

    def call(self, route, body=None, bearer=None):
        with self.lock:
            if self.up_at is not None and time.monotonic() > self.up_at:
                self.down = self.up_at = None
            if self.down:
                raise PostAbsent(self.down)
            self.calls.append(route)
            if route == "health":
                return {"firm": "f"}
            if self.refuse:
                raise PostRefused(self.refuse, "refused", 403)
            if route == "token/get":
                if self.kept is None:
                    raise PostRefused("TOKEN_ABSENT", "none", 404)
                return dict(self.kept)
            if route == "token/put":
                exp = json.loads(base64.urlsafe_b64decode(body["access_token"].split(".")[1] + "=="))["exp"]
                self.kept = {**body, "expires_at": exp}
                return {"ok": True}
            had, self.kept = self.kept is not None, None
            return {"deleted": had}


class Service:
    """The door's token endpoint: a refresh token serves once, and a second use ends the whole family."""

    def __init__(self):
        self.live, self.renewals, self.ended, self.revoked = "r0", 0, False, []
        self.during = lambda: None
        self.lock = threading.Lock()

    def renewed(self, tokens):
        time.sleep(0.05)
        self.during()
        with self.lock:
            if self.ended or tokens.refresh != self.live:
                self.ended = True
                raise oauth.LoginError("invalid_grant", "played: used twice")
            self.renewals += 1
            self.live = f"r{self.renewals}"
            return oauth.Tokens(jwt(self.live), self.live, tokens.client_id, tokens.token_endpoint, tokens.resource)


@pytest.fixture
def here(monkeypatch):
    node, service, store = NodeHost(), Service(), {}
    no_real_keychain.fake_keyring(store)
    monkeypatch.setattr(post.Post, "find", classmethod(lambda cls, path=None: _found(node)))
    monkeypatch.setattr(oauth, "discover", lambda e: {"token_endpoint": e + "/token", "resource": e})
    monkeypatch.setattr(oauth, "renewed", service.renewed)
    monkeypatch.setattr(oauth, "revoked", lambda meta, client_id, refresh: service.revoked.append((client_id, refresh)) or True)
    monkeypatch.setattr(oauth, "device_login", lambda *a, **k: pytest.fail("a code to type"))
    monkeypatch.setattr(_sign_in_at_post, "RESTART_WAIT_S", 0.6)
    yield type("Here", (), {"node": node, "service": service, "store": store})
    no_real_keychain.fake_keyring({})


def _found(node):
    if node.down and not (node.up_at and time.monotonic() > node.up_at):
        raise PostAbsent(node.down)
    return node


def kept(here, ttl=600, client_id=SDK):
    here.node.kept = {"access_token": jwt("a0", ttl, client_id), "refresh_token": "r0", "expires_at": time.time() + ttl}


def in_store(here, refresh="old"):
    assert kept_sign_in.save(DOOR, oauth.Tokens("old-access", refresh, SDK, DOOR + "/token"))


def test_a_second_program_finds_the_sign_in_without_a_code(here):
    kept(here)
    said = []
    client = Client.login(DOOR, say=said.append)
    assert client._t.access_token == here.node.kept["access_token"] and here.service.renewals == 0
    assert said == [client_module.ENGINE_SENDS]
    assert client_module._kept_sign_in_here(DOOR) and client_module._kept_client(DOOR)._tokens.refresh == "r0"


def test_another_clients_sign_in_is_never_taken(here, monkeypatch):
    kept(here, client_id="another")
    assert client_module._kept_sign_in_here(DOOR) is False and client_module._kept_client(DOOR) is None
    monkeypatch.setattr(oauth, "device_login", lambda *a, **k: oauth.Tokens(jwt("new"), "n0", SDK, DOOR + "/token"))
    assert Client.login(DOOR, say=lambda line: None)._tokens.refresh == "n0"


def test_programs_that_renew_together_renew_once(here):
    kept(here, ttl=-5)
    got = []
    threads = [threading.Thread(target=lambda: got.append(Client.login(DOOR, say=lambda line: None))) for _ in range(4)]
    [t.start() for t in threads]
    [t.join() for t in threads]
    assert len(got) == 4 and here.service.renewals == 1 and not here.service.ended
    assert {c._tokens.refresh for c in got} == {"r1"} and here.node.kept["refresh_token"] == "r1"


def test_a_sign_out_is_never_undone_by_an_open_program(here):
    kept(here)
    one, other = Client.login(DOOR, say=lambda line: None), Client.login(DOOR, say=lambda line: None)
    assert one.logout() is True and here.service.revoked == [(SDK, "r0")]
    with pytest.raises(RisenLearningError) as e:
        other._renew(other._t.access_token)
    assert e.value.code == "UNAUTHORIZED" and other._tokens is None and here.node.kept is None and here.service.renewals == 0


def test_a_sign_out_during_the_exchange_is_not_undone(here):
    kept(here)
    client = Client.login(DOOR, say=lambda line: None)
    here.service.during = lambda: setattr(here.node, "kept", None)
    with pytest.raises(RisenLearningError):
        client._renew(client._t.access_token)
    assert here.node.kept is None


def test_a_nodehost_that_restarts_during_a_renewal_keeps_the_new_sign_in(here, capsys):
    kept(here)
    client = Client.login(DOOR, say=lambda line: None)

    def restarts():
        here.node.down, here.node.up_at = "POST_STOPPED", time.monotonic() + 0.3

    here.service.during = restarts
    client._renew(client._t.access_token)
    assert here.node.kept["refresh_token"] == "r1" and not here.store and capsys.readouterr().err == ""


def test_a_nodehost_that_stays_silent_is_said_and_its_old_token_never_used_again(here, capsys):
    kept(here)
    client = Client.login(DOOR, say=lambda line: None)
    here.service.during = lambda: setattr(here.node, "down", "POST_UNREACHABLE")
    client._renew(client._t.access_token)
    assert _sign_in_at_post.NOT_KEPT in capsys.readouterr().err and not here.store, "never in the secure store in its place"
    here.service.during = lambda: None
    here.node.down = None
    assert here.node.kept["refresh_token"] == "r0", "what the NodeHost still shows was spent"
    client._renew(client._t.access_token)
    assert here.node.kept["refresh_token"] == "r2" and not here.service.ended


def test_a_nodehost_silent_before_the_renewal_spends_nothing(here):
    kept(here)
    client = Client.login(DOOR, say=lambda line: None)
    here.node.down = "POST_UNREACHABLE"
    with pytest.raises(RisenLearningError) as e:
        client._renew(client._t.access_token)
    assert e.value.code == "POST_ABSENT" and here.service.renewals == 0


def test_a_refused_sign_in_is_forgotten_there_alone(here):
    kept(here)
    client = Client.login(DOOR, say=lambda line: None)
    here.service.live = "elsewhere"
    with pytest.raises(RisenLearningError):
        client._renew(client._t.access_token)
    assert here.node.kept is None


def test_a_silent_nodehost_is_never_replaced_by_the_secure_store(here, monkeypatch):
    in_store(here)
    before = dict(here.store)
    here.node.down = "POST_STOPPED"
    monkeypatch.setattr(oauth, "device_login", lambda *a, **k: oauth.Tokens(jwt("new"), "n0", SDK, DOOR + "/token"))
    said = []
    client = Client.login(DOOR, say=said.append)
    assert client._tokens.refresh == "n0" and here.store == before and said[-1] == _sign_in_at_post.NOT_ANSWERING
    assert client_module._kept_sign_in_here(DOOR) is False and client_module._kept_client(DOOR) is None


def test_a_new_sign_in_leaves_one_place(here, monkeypatch):
    in_store(here)
    monkeypatch.setattr(oauth, "device_login", lambda *a, **k: oauth.Tokens(jwt("new"), "n0", SDK, DOOR + "/token"))
    Client.login(DOOR, say=lambda line: None)
    assert here.node.kept["refresh_token"] == "n0" and not here.store


def test_the_wrong_account_is_told_which_one(here, monkeypatch):
    monkeypatch.setattr(oauth, "device_login", lambda *a, **k: oauth.Tokens(jwt("new"), "n0", SDK, DOOR + "/token"))
    monkeypatch.setattr(here.node, "refuse", None)
    call = here.node.call

    def wrong(route, body=None, bearer=None):
        if route == "token/put":
            raise PostRefused("TOKEN_WRONG_FIRM", "not the owner", 403)
        return call(route, body, bearer)

    monkeypatch.setattr(here.node, "call", wrong)
    with pytest.raises(RisenLearningError, match="the account that opens your Wall"):
        Client.login(DOOR, say=lambda line: None)


def test_a_sign_out_empties_both_places_and_ends_both_at_the_door(here):
    kept(here)
    in_store(here)
    assert Client(endpoint=DOOR).logout() is True
    assert here.node.kept is None and not here.store and sorted(r for _, r in here.service.revoked) == ["old", "r0"]
    assert Client(endpoint=DOOR).logout() is False and len(here.service.revoked) == 2


def test_a_silent_nodehost_is_to_be_started_never_called_absent():
    with pytest.raises(RisenLearningError) as e:
        Client.resume(DOOR, post=post.Post("http://127.0.0.1:9/sdk/v1/", "k"))
    assert e.value.code == "POST_ABSENT" and "start it, then try again" in str(e.value)


def test_a_sign_out_names_the_place_that_may_still_keep_it(here, monkeypatch):
    in_store(here)
    here.node.down = "POST_UNREACHABLE"
    with pytest.raises(RisenLearningError, match="dieidos NodeHost may still keep") as e:
        Client(endpoint=DOOR).logout()
    assert e.value.code == "LOGOUT_INCOMPLETE" and not here.store, "the other place is emptied all the same"
    here.node.down = None
    kept(here)
    in_store(here)
    monkeypatch.setattr(kept_sign_in, "erased_now", lambda *a: None)
    with pytest.raises(RisenLearningError, match="the secure store may still keep"):
        Client(endpoint=DOOR).logout()
    assert here.node.kept is None


def test_a_door_that_does_not_answer_is_said_and_everything_is_erased(here, monkeypatch, capsys):
    kept(here)
    monkeypatch.setattr(oauth, "revoked", lambda *a: False)
    assert Client(endpoint=DOOR).logout() is True and here.node.kept is None
    assert _sign_in_at_post.NOT_REVOKED in capsys.readouterr().err


def test_too_many_starts_are_waited_out(monkeypatch):
    answers = iter([False, False, True])
    monkeypatch.setattr(post.time, "sleep", lambda s: None)
    monkeypatch.setattr(Post, "_prove", lambda self: next(answers))
    Post("http://127.0.0.1:9/sdk/v1/", "k").prove()
    assert next(answers, None) is None
    monkeypatch.setattr(Post, "_prove", lambda self: False)
    monkeypatch.setattr(post, "PROVE_WAIT_S", 0.5)
    with pytest.raises(PostAbsent) as e:
        Post("http://127.0.0.1:9/sdk/v1/", "k").prove()
    assert e.value.reason == "RATE_LIMITED" and e.value.reason in post.SILENT


def test_the_sdks_folder_and_its_lock_are_the_persons_alone(tmp_path, monkeypatch):
    """The folder is made when missing: the owner alone; on Windows the profile's own rights, none added."""
    from risen_learning import kept_sign_in

    folder = tmp_path / "home" / "lanes"
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(folder))
    with kept_sign_in._renewal_lock("https://ai.example.test", "a-client") as held:
        (lock,) = folder.iterdir()
        assert held and lock.stat().st_size == 0
        if os.name == "posix":
            assert (folder.stat().st_mode & 0o777, lock.stat().st_mode & 0o777) == (0o700, 0o600)
        else:
            import subprocess

            said = subprocess.run(["icacls", str(folder)], capture_output=True, text=True, errors="replace").stdout
            rights = [line for line in said.splitlines() if ":(" in line]
            assert rights and all("(I)" in line for line in rights), "inherited from the profile, nothing added"

@pytest.mark.skipif(os.name != "nt", reason="Windows rights")
def test_on_windows_no_other_account_opens_the_sdks_folder(tmp_path, monkeypatch):
    """Read as identifiers, never as translated names: Windows itself, its administrators and the person, no one else."""
    import re
    import subprocess

    from risen_learning import kept_sign_in

    folder, kept = tmp_path / "home" / "lanes", tmp_path / "rights.txt"
    monkeypatch.setenv("RISEN_LEARNING_LANES", str(folder))
    me = subprocess.run(["whoami", "/user", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout
    person = re.search(r"S-1-5-21-[0-9-]+", me).group()
    with kept_sign_in._renewal_lock("https://ai.example.test", "a-client") as held:
        assert held
        subprocess.run(["icacls", str(folder), "/save", str(kept), "/t", "/q"], check=True, capture_output=True)
    entries = re.findall(r"\(A;[^)]*;([^;)]+)\)", kept.read_text(encoding="utf-16-le"))
    assert {"OW", person} & set(entries) and set(entries) <= {"SY", "BA", "OW", person}  # OW: the folder's owner
