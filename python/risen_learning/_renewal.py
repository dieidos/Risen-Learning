"""When and how a sign-in is renewed: early before its end, one renewal at a time per door and sign-in, and the cause
said when it fails. Moved out of `client.py` (its length); `client` re-imports every name."""

from __future__ import annotations

import base64
import json
import threading
import time

#: an access token this close to its end is renewed before the call, not after a
#: 401: a door that refuses an expired token closes the connection without reading a large body, and the client
#: then sees a cut (TRANSPORT), never the 401 that would have renewed it.
RENEW_BEFORE_S = 10.0

# One renewal at a time per door and sign-in, in this whole process: two threads, or two `Client`s of one kept
# sign-in, that met the same expired token renewed it twice, and the refresh token, single-use, refused the second
# (« the session ended »). The second waits, then takes the first's tokens (its own client, or the kept sign-in).
_RENEWALS: dict[tuple[str, str], threading.Lock] = {}
_RENEWALS_LOCK = threading.Lock()


def _renewal_lock(endpoint: str, client_id: str) -> threading.Lock:
    with _RENEWALS_LOCK:
        return _RENEWALS.setdefault((endpoint, client_id), threading.Lock())


def _expires_within(token: str | None, seconds: float) -> bool:
    """True when `token` is a JWT whose `exp` falls within `seconds`. Read only to choose WHEN to renew: never
    trusted for anything else (the door verifies). A token that is no JWT, or has no `exp`, is never renewed early."""
    try:
        payload = token.split(".")[1]
        exp = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))["exp"]
        return float(exp) - time.time() <= seconds
    except Exception:  # noqa: BLE001 — not a JWT with an `exp`: renewed on a 401, as before
        return False


def _cause(e: BaseException) -> str:
    """Why a renewal failed, in the text of its UNAUTHORIZED: the door refused the refresh token
    (`invalid_grant`), or no answer could be read (`transport`: a cut, a 5xx, a timeout). No refresh token: nothing."""
    from .oauth import refused_by_the_door

    if refused_by_the_door(e):
        return " (invalid_grant)"
    return "" if getattr(e, "code", None) == "UNAUTHORIZED" else " (transport)"
