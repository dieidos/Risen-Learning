"""The sign-in the dieidos NodeHost of this computer keeps: found, renewed once on this machine, erased.

One place per computer, the same in the three languages: the NodeHost when it is installed, else the secure store
(`kept_sign_in`), never both. The refresh token is single-use at the door and a second use revokes the whole family: every
program renews under the same file lock as the secure store's, after it has read again what the NodeHost keeps
. Nothing of a token is ever said. Internal: nothing here is one of the SDK's words.
"""

from __future__ import annotations

import sys
import time

from . import kept_sign_in, oauth
from .client import RisenLearningError
from .post import SILENT, PostAbsent, PostRefused, claims

#: How long a NodeHost that restarts is waited for while a sign-in is renewed, kept or erased.
RESTART_WAIT_S = 10.0
#: What a NodeHost that restarts answers: its entry is closed, or opens with a new secret.
_RESTARTS = SILENT | {"ENTRY_KEY_WRONG", "ENTRY_KEY_MISSING"}
NOT_ANSWERING = ("dieidos NodeHost is installed on this computer and does not answer. Start it to keep the sign-in: until "
                 "then, it stays in this process's memory.")
#: The refresh token was spent, and the NodeHost could not be told of the new one: said once, on stderr.
NOT_KEPT = ("dieidos NodeHost did not answer: the renewed sign-in stays in this process's memory. Sign in again in your "
            "next program.")
NOT_REVOKED = ("The service could not be reached to end the sign-in there: it is erased on this computer, and ends by "
               "itself at its term.")


def _patiently(act):
    """`act()`, tried again while the NodeHost restarts."""
    deadline = time.monotonic() + RESTART_WAIT_S
    while True:
        try:
            return act()
        except PostAbsent as e:
            if e.reason not in _RESTARTS or time.monotonic() > deadline:
                raise
        time.sleep(0.25)


def _read(post, meta: dict) -> "tuple[oauth.Tokens, float] | None":
    """The sign-in kept there and when its access token ends; None when there is none (never signed in, or a `logout`)."""
    try:
        got = post.call("token/get")
    except PostRefused as e:
        if e.code == "TOKEN_ABSENT":
            return None
        raise
    access = got.get("access_token") or ""
    return (oauth.Tokens(access, got.get("refresh_token"), str(claims(access).get("client_id") or ""),
                         meta.get("token_endpoint") or "", meta.get("resource")), float(got.get("expires_at") or 0))


def found(post, client_id: str, meta: dict) -> "tuple[oauth.Tokens, bool] | None":
    """The sign-in of the SDK's own public client kept there, and whether its access token has ended; None for any other."""
    got = _read(post, meta)
    if got is None or got[0].client_id != client_id or not got[0].access:
        return None
    return got[0], _ended(got[1])


def _ended(at: float) -> bool:
    return at <= time.time() + 30


def _put(post, tokens) -> None:
    post.call("token/put", {"access_token": tokens.access,
                            **({"refresh_token": tokens.refresh} if tokens.refresh else {})}, tokens.access)


def _erased():
    return oauth.LoginError("ERASED", "the kept sign-in was erased on this machine: sign in again")


def renewed(post, endpoint: str, current, spent: "set[str]") -> "oauth.Tokens":
    """The kept sign-in renewed once on this machine, whatever the number of programs: under the lock, it is read again at
    the NodeHost; another program's is taken; none there any more (a `logout`), nothing is renewed nor written back
    (`ERASED`). `spent`: the refresh tokens this client used and the NodeHost may still show, never taken back."""
    meta = {"token_endpoint": current.token_endpoint, "resource": current.resource}
    with kept_sign_in._renewal_lock(endpoint, current.client_id):
        try:
            got = _patiently(lambda: _read(post, meta))
        except PostAbsent as e:
            raise RisenLearningError("POST_ABSENT", f"dieidos NodeHost keeps this sign-in and does not answer ({e.reason}): "
                                                    "start it, then try again") from None
        if got is None:
            raise _erased()
        kept, ends = got
        if kept.client_id != current.client_id:  # another client's sign-in took its place: never read, never written over
            return oauth.renewed(current)
        sent = current
        if kept.refresh != current.refresh and kept.refresh not in spent:
            if not _ended(ends):
                return kept
            sent = kept
        try:
            tokens = oauth.renewed(sent)
        except oauth.LoginError as e:
            if oauth.refused_by_the_door(e):
                _forget_if_holds(post, meta, sent)  # dead: the next start signs in anew
            raise
        if sent.refresh:
            spent.add(sent.refresh)

        def keep():
            if _read(post, meta) is None:  # a logout during the exchange: not written back
                raise _erased()
            _put(post, tokens)

        try:
            _patiently(keep)
        except PostAbsent:
            print(NOT_KEPT, file=sys.stderr)
        return tokens


def _forget_if_holds(post, meta: dict, sent) -> None:
    """Erase what the door refused, read again first: another program's fresher sign-in is never touched."""
    try:
        got = _read(post, meta)
        if got is not None and got[0].refresh == sent.refresh:
            post.call("token/delete")
    except (PostAbsent, PostRefused):
        pass  # an erasure that fails adds no error


def keep(post, endpoint: str, tokens) -> None:
    """A new sign-in, kept there; the one the secure store may still hold from before goes: one place per computer."""
    try:
        _patiently(lambda: _put(post, tokens))
    except PostRefused as e:
        if e.code == "TOKEN_WRONG_FIRM":
            raise PostRefused(e.code, "this computer's dieidos NodeHost belongs to another account: sign in with the account "
                                      "that opens your Wall", e.status) from None
        raise
    kept_sign_in.erase(endpoint, tokens.client_id)


def forget(client) -> bool:
    """`logout`: memory, the NodeHost and the secure store, each tried whatever the other gave, then the sign-in ended at
    the door. True if one of them held it; `LOGOUT_INCOMPLETE`, naming it, when one of them may still keep it."""
    mine, endpoint = client._tokens, client._endpoint
    client_id = mine.client_id if mine is not None else oauth.fixed_client_id(None)
    ending = [] if mine is None else [mine]
    client._tokens = None
    client._t.access_token = None
    post = client.post or client._signed_at
    held, left = False, []
    with kept_sign_in._renewal_lock(endpoint, client_id):  # a renewal in progress ends first: nothing is written back after
        if post is not None:
            try:
                got = _patiently(lambda: _read(post, {}))
                if got is not None:
                    ending.append(got[0])
                    held = bool(_patiently(lambda: post.call("token/delete")).get("deleted"))
            except (PostAbsent, PostRefused) as e:
                if not isinstance(e, PostAbsent) or e.reason in _RESTARTS:
                    left.append("dieidos NodeHost")
        elif client.post_absent in SILENT:
            left.append("dieidos NodeHost")
        in_store = kept_sign_in.load(endpoint, client_id, {"token_endpoint": ""})
        if in_store is not None:
            ending.append(in_store)
        erased = kept_sign_in.erased_now(endpoint, client_id)
        held = held or erased is True
        if erased is None:
            left.append("the secure store")
    if not _ended_at_the_door(endpoint, ending):
        print(NOT_REVOKED, file=sys.stderr)
    if left:
        raise RisenLearningError("LOGOUT_INCOMPLETE", f"{' and '.join(left)} may still keep the sign-in: it did not answer. "
                                                      "Start it, then sign out again")
    return held


def _ended_at_the_door(endpoint: str, ending: list) -> bool:
    """Every refresh token held here, revoked at the door (RFC 7009), each once; False when one could not be."""
    refreshes = {t.refresh: t.client_id for t in ending if t.refresh}
    if not refreshes:
        return True
    try:
        meta = oauth.discover(endpoint)
        return all([oauth.revoked(meta, client_id, refresh) for refresh, client_id in refreshes.items()])
    except Exception:  # noqa: BLE001 — no network, a door that names no such address: said by the caller
        return False
