""" the kept sign-in's door of `use_map`: a `logout` is never undone by a renewal
a post keeps the sign-in, and the real `_kept_client` asks nothing, renews once, keeps no token in what it
says. No network: a local token endpoint, a stand-in secure store. Never the real secure store."""

from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import pytest

from risen_learning import Client, kept_sign_in, oauth
from risen_learning import client as client_module
from risen_learning.client import RisenLearningError
from test_dead_kept_sign_in import CLIENT, REFUSED, Door, _keep, _kept, chain  # noqa: F401 — the fixture


def _tokens(endpoint, access="a0", refresh="r0"):
    return oauth.Tokens(access, refresh, CLIENT, endpoint + "/token")


def _no_sign_in(monkeypatch):
    def asked(*_a, **_k):
        raise AssertionError("a sign-in was asked")

    monkeypatch.setattr(oauth, "device_login", asked)
    monkeypatch.setattr(oauth, "browser_login", asked)


# ── C4: a logout is never undone ─────────────────────────────────────────────────────────────────────────────────────

def test_an_entry_erased_before_the_renewal_is_not_renewed_nor_written(chain):
    endpoint = "https://door.example"
    renewed = []
    with pytest.raises(oauth.LoginError) as e:
        kept_sign_in.renewed_kept(endpoint, _tokens(endpoint), lambda t: renewed.append(t) or _tokens(endpoint, "a1", "r1"),
                                  from_store=True)
    assert e.value.code == kept_sign_in._ERASED and renewed == [] and _kept(chain, endpoint) is None


def test_an_entry_erased_during_the_exchange_is_not_written_back(chain):
    endpoint = "https://door.example"
    _keep(chain, endpoint, "r0", "a0")

    def renew(t):
        name = kept_sign_in.account(endpoint, CLIENT)
        del chain[(kept_sign_in.service(name), name)]  # `logout` in another terminal, while the door answers
        return _tokens(endpoint, "a1", "r1")

    with pytest.raises(oauth.LoginError) as e:
        kept_sign_in.renewed_kept(endpoint, _tokens(endpoint), renew, from_store=True)
    assert e.value.code == kept_sign_in._ERASED and _kept(chain, endpoint) is None


def test_a_sign_in_the_store_never_kept_is_renewed_as_before(chain):
    endpoint = "https://door.example"  # a secure store that refused to keep it: no entry, and that is no logout
    got = kept_sign_in.renewed_kept(endpoint, _tokens(endpoint), lambda t: _tokens(endpoint, "a1", "r1"))
    assert got.access == "a1" and _kept(chain, endpoint)["refresh"] == "r1"


def test_a_failing_store_is_no_logout(chain, monkeypatch):
    endpoint = "https://door.example"
    _keep(chain, endpoint, "r0", "a0")
    real = kept_sign_in._keyring()
    broken = type("K", (), {"get_password": staticmethod(lambda s, a: (_ for _ in ()).throw(OSError("busy")))})
    monkeypatch.setattr(kept_sign_in, "_keyring", lambda: broken)
    assert kept_sign_in._erased(endpoint, CLIENT) is False
    monkeypatch.setattr(kept_sign_in, "_keyring", lambda: real)


def test_a_client_whose_sign_in_was_erased_forgets_its_tokens(chain, monkeypatch):
    endpoint = "https://door.example"
    client = no_real_keychain.signed_client(token="a0", endpoint=endpoint).use_post(False)
    client._tokens, client._from_store = _tokens(endpoint), True  # read from the store, then `logout` erased it
    monkeypatch.setattr(oauth, "renewed", lambda t: pytest.fail("renewed after a logout"))
    with pytest.raises(RisenLearningError) as e:
        client._renew("a0")
    assert e.value.code == "UNAUTHORIZED" and "a0" not in str(e.value) and "r0" not in str(e.value)
    assert client._tokens is None and client._t.access_token is None and _kept(chain, endpoint) is None


def test_the_kept_door_is_not_tried_again_after_a_logout(monkeypatch):
    from risen_learning import mapping

    made = []

    class Gone:
        _tokens = None  # what a renewal leaves after a logout

        def request(self, req):
            raise RisenLearningError("UNAUTHORIZED", "the session ended: Client.login() again")

    monkeypatch.setattr(client_module, "_kept_client", lambda: made.append(1) or Gone())
    door = mapping._KeptDoor()
    for point in ("0" * 16, "1" * 16):
        with pytest.raises(RisenLearningError):
            door.request({"type": "read", "point": point})
    assert made == [1] and door._client is mapping._KeptDoor._TRIED


# ── C9: a post keeps the sign-in ─────────────────────────────────────────────────────────────────────────────────────

def test_with_a_post_here_there_is_no_kept_door(chain, monkeypatch):
    from risen_learning import post

    endpoint = "https://door.example"
    _keep(chain, endpoint, "r0", "a0")
    monkeypatch.setattr(post, "find_for", lambda choice: (None, "NOT_USED") if choice is False else (object(), None))
    monkeypatch.setattr(oauth, "discover", lambda e: pytest.fail("the network, with a post here"))
    assert client_module._kept_client(endpoint) is None


# ── C10: the real `_kept_client` ─────────────────────────────────────────────────────────────────────────────────────

def test_the_kept_client_takes_the_kept_access_token_and_asks_nothing(chain, monkeypatch):
    _no_sign_in(monkeypatch)
    endpoint = "https://door.example"
    _keep(chain, endpoint, "r0", "a0")
    monkeypatch.setattr(oauth, "discover", lambda e: {"token_endpoint": e + "/token"})
    got = client_module._kept_client(endpoint)
    assert got is not None and got._t.access_token == "a0" and got._from_store


def test_the_kept_client_refused_by_the_door_is_none_erased_and_asks_nothing(chain, monkeypatch):
    _no_sign_in(monkeypatch)
    door = Door(REFUSED)
    _keep(chain, door.endpoint, "r0")  # kept by its refresh token alone
    monkeypatch.setattr(oauth, "discover", lambda e: {"token_endpoint": door.endpoint + "/token"})
    try:
        assert client_module._kept_client(door.endpoint) is None
    finally:
        door.close()
    assert len(door.seen) == 1 and _kept(chain, door.endpoint) is None, "one renewal, then erased"


def test_nothing_kept_is_no_door(chain, monkeypatch):
    _no_sign_in(monkeypatch)
    monkeypatch.setattr(oauth, "discover", lambda e: {"token_endpoint": e + "/token"})
    assert client_module._kept_sign_in_here("https://door.example") is False
    assert client_module._kept_client("https://door.example") is None
