"""The Client of the sign-in kept on this machine, for `use_map` and the Map: never a sign-in asked.
Moved out of `client.py` (its length), which re-imports both names."""

from __future__ import annotations

from . import _sign_in_at_post, kept_sign_in, oauth
from .client import Client, door
from .post import SILENT


def _kept_sign_in_here(endpoint: str | None = None) -> bool:
    """A sign-in kept on this machine for the door, by the post when there is one, else in the secure store:
    read on this machine alone, no network, never a sign-in asked. False without one, or with a door that names none."""
    try:
        endpoint = door(endpoint)
        here = Client(endpoint=endpoint)
        if here.post is not None:
            return _sign_in_at_post.found(here.post, oauth.fixed_client_id(None), {}) is not None
        if here.post_absent in SILENT:  # the post's sign-in: never looked for elsewhere
            return False
        k = kept_sign_in._keyring()
        if k is None:
            return False
        name = kept_sign_in.account(endpoint, oauth.fixed_client_id(None))
        return bool(k.get_password(kept_sign_in.service(name), name))
    except Exception:  # noqa: BLE001 — a secure store that does not answer keeps nothing
        return False


def _kept_client(endpoint: str | None = None) -> "Client | None":
    """The Client of the sign-in kept here, renewed by its refresh token if it must be; None when there is none or the
    door refuses it. Never a code to type, never a page opened: this is no sign-in, only the one kept."""
    endpoint = door(endpoint)
    client_id = oauth.fixed_client_id(None)
    client = Client(endpoint=endpoint)
    if client.post is not None:  # the post keeps the sign-in, never the store; ended, its first call renews it
        here = _sign_in_at_post.found(client.post, client_id, oauth.discover(endpoint))
        if here is None:
            return None
        client._signed(here[0])
        return client
    if client.post_absent in SILENT:
        return None
    client.use_post(False)
    kept = kept_sign_in.load(endpoint, client_id, oauth.discover(endpoint))
    if kept is not None and not kept.access:
        try:
            kept = kept_sign_in.renewed_kept(endpoint, kept, oauth.renewed, from_store=True)
        except Exception:  # noqa: BLE001 — refused: no door, and nothing asked (a sign-in is the person's gesture)
            return None
    if kept is None:
        return None
    client._tokens, client._t.access_token, client._from_store = kept, kept.access, True
    return client
