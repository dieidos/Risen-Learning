"""a renewal that fails says why in the text of its UNAUTHORIZED — the door refused the refresh
token (`invalid_grant`), or no answer could be read (`transport`) — with no new error code."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import pytest

from risen_learning import oauth
from risen_learning.client import Client, RisenLearningError


@pytest.mark.parametrize("raised, said", [
    (oauth.LoginError("invalid_grant", "refresh token unknown"), "the session ended (invalid_grant): Client.login() again"),
    (oauth.LoginError("SERVER", "https://door/token: HTTP 503"), "the session ended (transport): Client.login() again"),
    (oauth.LoginError("UNAUTHORIZED", "the sign-in cannot be renewed: sign in again"), "the session ended: Client.login() again"),
], ids=["refused", "transport", "no-refresh-token"])
def test_a_failed_renewal_says_its_cause_in_the_text_alone(monkeypatch, raised, said):
    client = no_real_keychain.signed_client(token="old", endpoint="https://door.example", session="s")
    client._tokens = oauth.Tokens(access="old", refresh="rt", client_id="c", token_endpoint="https://door.example/token",
                                  resource="https://door.example")
    client._post_lost = True  # the renewal itself, not the kept sign-in's

    def refuse(_tokens):
        raise raised

    monkeypatch.setattr(oauth, "renewed", refuse)
    with pytest.raises(RisenLearningError) as e:
        client._renew("old")
    assert e.value.code == "UNAUTHORIZED"
    assert str(e.value).endswith(said) and "refresh token" not in str(e.value)  # the cause, never the detail
