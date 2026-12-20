"""A path, a transmitted receipt, a store: what a `Client` hands out (`Client.lane`, `Lane.transmit`,
`Client.store`). Moved out of client.py on, at its 500-line limit; client.py re-exports all three."""

from __future__ import annotations

import base64
import binascii

from . import _held_wire
from .client import Client, Reading, RisenLearningError, WhatIf, _because, _reading

#: A store's sealed bytes travel as one `HLAN` (at most 3 000 000 bytes), never in a request's JSON.
_STORE = {b"HLAN": 1}


def _store_bytes(container: bytes) -> bytes:
    """A seal's answer container: one `HLAN`, the store's sealed `.aimer`, and nothing else."""
    try:
        chunks = _held_wire.read(container, only=_STORE)
    except _held_wire.HeldNotAimer as e:
        raise RisenLearningError(e.code, f"the door's answer: {e.why}") from None
    if len(chunks) != 1 or not chunks[0][1].startswith(_held_wire.MAGIC):
        raise RisenLearningError("HELD_NOT_AIMER", "the door's answer holds no store's .aimer")
    return chunks[0][1]


def _presented(aimer) -> bytes:
    """The bytes a recall presents: standard base64 of a `.aimer` (`AIMR`), within its ceiling, or `HELD_NOT_AIMER`."""
    most = _held_wire.CEILING[b"HLAN"]
    if isinstance(aimer, str) and len(aimer) > 4 * -(-most // 3):  # bounded on its base64 length, before decoding
        raise RisenLearningError("HELD_WIRE_TOO_LARGE", f"a store's bytes over {most}: nothing was sent")
    try:
        raw = base64.b64decode(aimer, validate=True) if isinstance(aimer, str) else b""
    except (binascii.Error, ValueError):
        raw = b""
    if not raw.startswith(_held_wire.MAGIC):
        raise RisenLearningError("HELD_NOT_AIMER", "the store's bytes are no standard base64 of a .aimer: nothing was sent")
    if len(raw) > most:
        raise RisenLearningError("HELD_WIRE_TOO_LARGE", f"a store's bytes over {most}: nothing was sent")
    return raw


class Lane:
    """One person on one task: each gesture is a request, written then read back."""

    def __init__(self, client: Client, token: str, idea: str):
        self.client, self.token, self.idea = client, token, idea

    def _req(self, kind: str, **fields) -> dict:
        context = {"context": self.client.context} if self.client.context else {}
        return {"type": kind, "token": self.token, "idea": self.idea, **fields, **context}

    def _ask(self, kind: str, **fields) -> dict:  # a personal path is held on this machine (`held_lanes`)
        held = self.client.context == "personal" and __import__("risen_learning.held_lanes", fromlist=["ask"])
        return held.ask(self, kind, fields) if held else self.client.request(self._req(kind, **fields))

    def seal(self, verb_id: int, outcome: int, confidence: float | None = None, expect_acts: int | None = None) -> Reading:
        """One act; the answer is the new words. `expect_acts`: the acts it holds now — at most once (`already=True`),
        `ACTS_MOVED` if it moved. A personal path is held here (`held_lanes`), where at most once holds by itself."""
        extra = {} if confidence is None else {"confidence": confidence}
        if expect_acts is not None:
            extra["expect_acts"] = expect_acts
        return _reading(self._ask("seal", verb_id=verb_id, outcome=outcome, **extra))

    def read(self) -> Reading:
        """Read this path's words."""
        return _reading(self._ask("read"))

    def what_if(self, drop=None, add=None, master: str | None = None) -> WhatIf:
        """A « what if »: acts dropped or added, a master's path folded in — the new words, nothing written."""
        fields: dict = {"drop": list(drop or [])}
        if add is not None:
            fields["add"] = [a if isinstance(a, dict) else {"verb_id": a[0], "outcome": a[1]} for a in add]
        if master is not None:
            fields["master"] = master
        a = self._ask("read", **fields)
        return WhatIf(a["codes"], a["after"], a.get("emerged", []), a["acts"], a["fingerprint"],
                      _because(a.get("because")), _because(a.get("because_after")))

    def transmit(self) -> "Transmission":
        """The path's receipt and its public key (`receipt`, `public`); `t.receipt` reads it as Dieidos lines."""
        a = self._ask("transmit")
        if a.get("state") != "served":
            raise RisenLearningError("ENGINE", f"the path was not transmitted: {a.get('state')}")
        t = Transmission(a, self.client)
        t.kept = self.client.receipts._keep(a)  # its id at the post, or None without one
        return t

    def erase(self) -> int:
        """Erase this path (costs no token): the number of paths erased."""
        return self._ask("erase")["erased"]


class Transmission(dict):
    """A transmitted receipt: the raw answer (a dict, unchanged), and `receipt`, which draws it."""

    def __init__(self, answer: dict, client: "Client | None" = None):
        super().__init__(answer)
        self._client = client

    @property
    def receipt(self):
        from .dieidos import Receipt

        return Receipt(dict(self), self._client)


class Store:
    """A store, named by its session: sealed and recalled. The door keeps nothing: `seal` hands the sealed
    bytes back (`aimer`, base64), you keep them, and `recall` presents them again. No path."""

    def __init__(self, client: Client):
        self.client = client

    def _req(self, kind: str, **fields) -> dict:
        context = {"context": self.client.context} if self.client.context else {}
        return {"type": kind, **fields, **context}

    def seal(self, name: str, data, idea, porrection_rate: float) -> dict:
        """Seal a store; the answer carries its bytes (`aimer`), yours to keep — and kept at the post when there is one
        (`post` in the answer). `porrection_rate` is required: the engine has no default and the SDK chooses
        none (the door refuses a store without it, OFFER_REFUSED)."""
        answer, back = self.client._request_held(
            self._req("store", data=data, idea=idea, porrection_rate=porrection_rate), None, name)
        if answer.get("aimer") is not None:  # the held wire (kept): the sealed bytes come in the result's blob
            raise RisenLearningError("HELD_NOT_AIMER", "the door's answer carries the store's bytes in its JSON")
        if back is not None:
            answer["aimer"] = base64.b64encode(_store_bytes(back)).decode()  # handed back as before: base64, yours
        elif answer.get("sealed"):  # said sealed, and no bytes came: nothing to keep
            raise RisenLearningError("HELD_NOT_AIMER", "the door says the store is sealed, and sent no .aimer")
        if isinstance(answer.get("aimer"), str) and answer["aimer"]:  # the sealed bytes kept at the post
            kept = self.client._held("store/put", {"name": name, "sealed": answer["aimer"]})
            if kept is not None:
                answer["post"] = kept  # {name, size, digest, replaced}
        return answer

    def recall(self, name: str, aimer: str | None = None) -> dict:
        """Recall a store from the bytes `seal` handed back (`aimer`): the door keeps none, so they are presented. Without
        `aimer`, a post here gives the bytes it keeps (`store/get`; `STORE_UNKNOWN` when it has none); with no post
        either, `AIMER_REQUIRED`."""
        if aimer is None:
            got = self.client._held("store/get", {"name": name})
            if got is None:
                raise RisenLearningError("AIMER_REQUIRED", "the door keeps no store and there is no NodeHost here: "
                                                           "present the bytes `seal` handed back")
            aimer = got["sealed"]
        wire = _held_wire.write([(b"HLAN", _presented(aimer))])  # checked here: nothing sent otherwise
        return self.client._request_held(self._req("recall"), wire, name)[0]

    # ── the stores the post keeps: no post, `POST_ABSENT` ──────────────────────────────────────
    def list(self) -> list:
        """The stores kept at the post: `[{name, size, stored_at}]`."""
        from .post import at_post

        return list(at_post(self.client, "stores", "store/list").get("stores") or [])

    def get(self, name: str) -> dict:
        """A store kept at the post: `{name, sealed, size, digest, stored_at}` (`sealed`: the bytes, base64)."""
        from .post import at_post

        return at_post(self.client, "stores", "store/get", {"name": name})

    def delete(self, name: str) -> bool:
        """Delete a store kept at the post; True if there was one."""
        from .post import at_post

        return bool(at_post(self.client, "stores", "store/delete", {"name": name}).get("deleted"))
