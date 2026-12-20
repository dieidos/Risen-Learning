"""The sign-in kept in the secure store, without a post (/12: « Le SDK garde la connexion »).

One sign-in, by Google or Microsoft, serves every process of this person on this machine: `Client.login()` finds it,
the client renews it by its refresh token when the door refuses the access token, and keeps the new one here; it asks
for a sign-in only when none is kept. `logout` erases it.

- The secure store only (`keyring`): never a file. A backend that is not the system's (`keyrings.alt` and its
  plaintext or encrypted files, any other) counts as no secure store. Without one, the sign-in stays in memory, as before,
  and that is said; a secure store that refuses to keep it is said too.
- The entry holds the tokens and the client, never the address the refresh token goes to: the token endpoint comes
  from the door's own discovery, at each `Client.login`.
- One entry per door (`endpoint`) and per public client (`client_id`): a sign-in never serves another door.
- With a post on this computer nothing changes: the post keeps the sign-in, never the secure store.
"""

from __future__ import annotations

import contextlib
import hashlib
import json
import os
import secrets
import threading
import time

from . import oauth
from .oauth import Tokens, door_origin

SERVICE = "risen-learning"


def service(name: str) -> str:
    """Each kept sign-in under a service of its own, `risen-learning:<account>`: on Windows, `keyring` keeps the last
    account of a service at the target named by the service and moves the one before to `<account>@<service>`; a
    service of one account is never moved, and the three SDKs read it at the one target, the service's name."""
    return f"{SERVICE}:{name}"

#: The longest entry kept, in characters: Windows Credential Manager holds 2,560 bytes, 1,280 UTF-16 characters. Past
#: it, the access token is left out and only the refresh token is kept: the next sign-in renews it first.
LIMIT = 1200
#: The system secure stores `keyring` speaks to: Windows Credential Manager, macOS Keychain, Secret Service (and libsecret),
#: KWallet. Any other backend may write to a file: it is not used.
SYSTEM_BACKENDS = ("keyring.backends.Windows", "keyring.backends.macOS", "keyring.backends.SecretService",
                   "keyring.backends.libsecret", "keyring.backends.kwallet")
#: The entry's name says no door and no person: a digest of the door and the client.
PREFIX = "sign-in-v1:"


def account(endpoint: str, client_id: str) -> str:
    """The entry's name: a digest of the door's normalised origin (`oauth.door_origin`: the one name the at-rest secret
    and the held paths' folder also take) and the client."""
    return PREFIX + hashlib.sha256(f"{door_origin(endpoint)}\0{client_id}".encode()).hexdigest()[:32]


def _system(backend) -> bool:
    """A secure store; the chainer only when every secure store it holds is one."""
    inner = getattr(backend, "backends", None)
    if isinstance(inner, (list, tuple)):
        return bool(inner) and all(_system(b) for b in inner)
    return type(backend).__module__ in SYSTEM_BACKENDS


def system_keyring():
    """The `keyring` module when this machine has a secure store, else None (also for the at-rest secret of the
    personal paths, `held_lanes.key`)."""
    return _keyring()


@contextlib.contextmanager
def _without_wmi():
    """Loading `keyring` asks `platform` for the Windows version and the processor (`keyring.util.platform_`,
    `jaraco.context`). Since Python 3.12, `platform` asks WMI first; on a machine where WMI hangs, the sign-in froze
    162 s without a word. While `keyring` loads, the WMI query fails at once, and `platform` falls back to what it read
    before 3.12, `sys.getwindowsversion()` and the environment: the same answers, without WMI. Elsewhere, nothing
    changes. `platform` keeps what it read then in its cache: the program that uses the SDK may later see the Windows
    version and processor read without WMI."""
    import platform

    query = getattr(platform, "_wmi_query", None)
    if query is None:
        yield
        return

    def _no_wmi(*_args, **_kwargs):
        raise OSError("WMI is not asked while the secure store loads")

    with _WMI_LOCK:
        platform._wmi_query = _no_wmi
        try:
            yield
        finally:
            platform._wmi_query = query


_WMI_LOCK = threading.Lock()


def _keyring():
    """The secure store module, or None when this machine has no secure store (no backend, one that is not the
    system's, or `keyring` absent)."""
    try:
        with _without_wmi():
            import keyring

            backend = keyring.get_keyring()
        return keyring if _system(backend) else None
    except Exception:  # noqa: BLE001 — any secure store failure means: no secure store, memory only
        return None


def available() -> bool:
    return _keyring() is not None


def load(endpoint: str, client_id: str, meta: dict) -> Tokens | None:
    """The kept sign-in for this door and client, or None (none kept, no secure store, or an entry not readable). The
    token endpoint and the resource are those of `meta`, the door's discovery, never the entry's."""
    k = _keyring()
    if k is None:
        return None
    try:
        kept = k.get_password(service(name := account(endpoint, client_id)), name)
        if not kept:
            return None
        t = json.loads(kept)
        tokens = Tokens(t.get("access") or "", t.get("refresh"), t["client_id"], meta["token_endpoint"],
                        meta.get("resource"))
    except Exception:  # noqa: BLE001 — an unreadable entry is no sign-in: sign in again
        return None
    # an entry with no access token (too long to keep) serves by its refresh token alone
    return tokens if tokens.client_id == client_id and (tokens.access or tokens.refresh) else None


def _entry(tokens: Tokens) -> str | None:
    """The entry for these tokens, the same in the three languages (`access`, `refresh`, `client_id`, compact JSON):
    without its access token past the bound; None when even that is too long."""
    entry = json.dumps({"access": tokens.access, "refresh": tokens.refresh, "client_id": tokens.client_id},
                       separators=(",", ":"))
    if len(entry) <= LIMIT:
        return entry
    alone = json.dumps({"refresh": tokens.refresh, "client_id": tokens.client_id}, separators=(",", ":"))
    return alone if tokens.refresh and len(alone) <= LIMIT else None


def fits(tokens: Tokens) -> bool:
    """Do these tokens fit in one entry (at worst by the refresh token alone)?"""
    return _entry(tokens) is not None


def fresher(endpoint: str, current: Tokens) -> Tokens | None:
    """The sign-in another process kept since `current` was read: the entry's tokens when they are not `current`'s,
    else None. Read before a renewal: a refresh token already turned, replayed, revokes the whole family at the door."""
    k = _keyring()
    if k is None:
        return None
    try:
        kept = k.get_password(service(name := account(endpoint, current.client_id)), name)
        t = json.loads(kept) if kept else None
        if not isinstance(t, dict) or t.get("client_id") != current.client_id:
            return None
        access, refresh = t.get("access") or "", t.get("refresh")
    except Exception:  # noqa: BLE001 — an unreadable entry: renew as before
        return None
    if refresh == current.refresh and (not access or access == current.access):
        return None
    return Tokens(access, refresh or current.refresh, current.client_id, current.token_endpoint, current.resource)


def save(endpoint: str, tokens: Tokens) -> bool:
    """Keep the sign-in; False when this machine has no secure store, or it refuses (it stays in memory)."""
    k = _keyring()
    if k is None:
        return False
    entry = _entry(tokens)
    if entry is None:
        return False
    try:
        k.set_password(service(name := account(endpoint, tokens.client_id)), name, entry)
    except Exception:  # noqa: BLE001
        return False
    return True


def erase(endpoint: str, client_id: str) -> bool:
    """Erase the kept sign-in; True if there was one."""
    return erased_now(endpoint, client_id) is True


def erased_now(endpoint: str, client_id: str) -> bool | None:
    """`erase`, and None when the secure store refused: the sign-in may still be there."""
    k = _keyring()
    if k is None:
        return False
    name = account(endpoint, client_id)
    try:
        if not k.get_password(service(name), name):
            return False
        k.delete_password(service(name), name)
        return None if k.get_password(service(name), name) else True
    except Exception:  # noqa: BLE001
        return None


#: How long a renewal waits for another process's: past it, the entry is read once more and the
#: renewal goes on without the lock, as before the lock existed.
LOCK_WAIT_S = 10.0
#: The network's bound on a renewal (300 s), then a margin: a lock older than this was left by a process that died, and
#: is taken away. A younger one is never touched.
LOCK_DEAD_S = 300.0 + 60.0


@contextlib.contextmanager
def _renewal_lock(endpoint: str, client_id: str):
    """One renewal at a time on this machine for one kept sign-in: an empty file, mode 0600, in the
    SDK's folder, named by the entry's digest alone. Yields True when held, False when the wait ran out."""
    from . import held_lanes

    folder = held_lanes.root()
    try:
        held_lanes.own_folder(folder)  # a sign-in may come before any held path, with the same rights
    except OSError:  # N1: a folder that cannot be made is no lock, never a refusal
        yield False
        return
    lock = folder / f"sign-in-{account(endpoint, client_id)[len(PREFIX):]}.lock"
    deadline = time.monotonic() + LOCK_WAIT_S
    fd = None
    while fd is None:
        try:
            fd = os.open(lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
            taken = time.monotonic()
        except OSError:  # present, being removed, or a folder that refuses: waited for, then no lock (N1)
            _take_away_if_dead(lock)
            if time.monotonic() > deadline:
                break
            time.sleep(0.02)
    try:
        yield fd is not None
    finally:
        if fd is not None:
            os.close(fd)
            # held past the bound, another process may have taken it away and laid its own: that one is never removed
            if time.monotonic() - taken < LOCK_DEAD_S:
                with contextlib.suppress(OSError):
                    os.unlink(lock)


def _take_away_if_dead(lock) -> None:
    """A lock older than LOCK_DEAD_S, left by a process that died: renamed to a name of its own, then erased. One process
    alone succeeds the rename; the lock of another is never unlinked in place."""
    try:
        if time.time() - os.stat(lock).st_mtime <= LOCK_DEAD_S:
            return
        dead = lock.with_name(f"{lock.name}.{secrets.token_hex(8)}.dead")
        os.rename(lock, dead)
    except OSError:  # gone meanwhile, or renamed by another process first
        return
    with contextlib.suppress(OSError):
        os.unlink(dead)


#: The kept sign-in was erased on this machine (`logout`) while a Client held it: never renewed, never written again.
_ERASED = "ERASED"


def _erased(endpoint: str, client_id: str) -> bool:
    """The secure store answers, and holds no entry for this door and client: a `logout`. Read on its
    own, never by `fresher`. A secure store that fails is no answer: then as before."""
    k = _keyring()
    if k is None:
        return False
    name = account(endpoint, client_id)
    try:
        return not k.get_password(service(name), name)
    except Exception:  # noqa: BLE001 — no answer: renewed as before
        return False


def renewed_kept(endpoint: str, current: Tokens, renew, *, from_store: bool = False) -> Tokens:
    """The kept sign-in renewed once on this machine, whatever the number of processes: under the
    lock, the entry is read again; when another process changed it, its tokens are taken, renewed only if it keeps no
    access token; else `renew(current)`, kept, and only then the lock is let go. The refresh token is single-use at the
    door, and a second use revokes the whole family. Past the wait, the same steps, without the lock. Without a
    secure store the sign-in lives in this process alone: renewed as it is. `from_store`: this sign-in was read from the
    secure store or kept there; its entry gone (a `logout`) before the renewal or during it, nothing is renewed nor
    written back, `ERASED`."""
    if not available():
        return renew(current)
    with _renewal_lock(endpoint, current.client_id):
        if from_store and _erased(endpoint, current.client_id):  # a logout: nothing renewed
            raise oauth.LoginError(_ERASED, "the kept sign-in was erased on this machine: sign in again")
        other = fresher(endpoint, current)
        if other is not None and other.access:
            return other
        sent = other or current
        try:
            tokens = renew(sent)
        except Exception as e:
            if oauth.refused_by_the_door(e):
                _erase_if_holds(endpoint, sent)  # dead: the next start signs in anew
            raise
        if from_store and _erased(endpoint, current.client_id):  # a logout during the exchange: nothing written back
            raise oauth.LoginError(_ERASED, "the kept sign-in was erased on this machine: sign in again")
        save(endpoint, tokens)
        return tokens


def _erase_if_holds(endpoint: str, sent: Tokens) -> None:
    """Erase the entry the door refused, read again first: only while it still holds the refresh token that was sent
   ; another process's fresher entry is never touched. Nothing else is erased; a failure is silent."""
    k = _keyring()
    if k is None or not sent.refresh:
        return
    name = account(endpoint, sent.client_id)
    try:
        kept = k.get_password(service(name), name)
        t = json.loads(kept) if kept else None
        if isinstance(t, dict) and t.get("client_id") == sent.client_id and t.get("refresh") == sent.refresh:
            k.delete_password(service(name), name)
    except Exception:  # noqa: BLE001 — an erasure that fails adds no error
        pass
