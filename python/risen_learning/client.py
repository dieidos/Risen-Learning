"""The client: the two tools of the public door, as Python values. No engine logic — only the wire.

`blackboard.write`, `blackboard.read`, with exactly the arguments they declare. Decide & Deliberate are served by the dieidos plugin, in your AI tool — never by this client: a request is WRITTEN (its JSON in `write.content`) and its answer READ back in
the session's entries, under `reply_to` = the write's `seq`. No pillar, no board, no engine tool. Every call goes to https://ai.dieidos.io, never to the engine. Your
account names your space; there is no path to give.
"""

from __future__ import annotations

import json
import os
import re
import time

from ._approvals import person_changed, renewed_for
from ._readings import (  # noqa: F401 — served from here too
    Reading,
    WhatIf,
    _because,
    _reading,
)
from ._renewal import RENEW_BEFORE_S, _cause, _expires_within, _renewal_lock  # the same
from .transport import RateLimited, Transport, TransportError, within_due

#: The SDK's only door — your own space, and a firm's board with the firm's token. The address
#: `endpoint` takes when none is given.
DEFAULT_ENDPOINT = "https://ai.dieidos.io"
#: The SDK's one setting for another door (a local bench, a staging door), read when no `endpoint` is given: https,
#: or http on 127.0.0.1 / [::1] alone, a scheme, a host and a port — else refused by name (`DOOR_REFUSED`) before any
#: call. Unset: `DEFAULT_ENDPOINT`.
ENDPOINT_ENV = "RISEN_LEARNING_URL"


def door(endpoint: str | None = None) -> str:
    """The door a client speaks to: `endpoint` given, else `RISEN_LEARNING_URL` (checked), else `DEFAULT_ENDPOINT`."""
    from .oauth import checked_door

    if endpoint:
        return checked_door(endpoint, given=True)  # the same rule as the variable
    named = os.environ.get(ENDPOINT_ENV)
    return checked_door(named) if named else DEFAULT_ENDPOINT

#: The two tools, as the door declares them.
TOOLS = {
    "write": "blackboard.write",
    "read": "blackboard.read",
}
LONGEST_WAIT_S = 65.0  # whatever `Retry-After` says: one wait is never longer


class RisenLearningError(RuntimeError):
    """A refusal: `code` is the door's — UNAUTHORIZED, OFFER_REFUSED, TOKENS_EXHAUSTED, TOO_FAST,
    LEDGER_UNAVAILABLE, BUSY, ENGINE, CONTRIBUTION_THROUGH_DECIDE — or this side's TRANSPORT, SESSION, PROTOCOL,
    UNKNOWN_TOOL, NO_ANSWER, POST_ABSENT; or the post's (`post.PostRefused`: STORE_FULL, TOKEN_WRONG_FIRM…). Every code,
    its meaning and what to do: the README's « Errors »."""

    def __init__(self, code: str, message: str, retry_after: float | None = None):
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message
        #: For TOO_FAST from an HTTP 429: the seconds the door asks to wait, when it says so.
        self.retry_after = retry_after


def _answer(c: dict, named: bool = True) -> dict:
    """An answer as the client gives it: without `type` and `reply_to`; an error alone is raised by its text, a refusal
    alone by its name (`LANE_NOT_YOURS` on the team's door) — `named=False` leaves it to the Dieidos module."""
    answer = {k: v for k, v in c.items() if k not in ("type", "reply_to")}
    if set(answer) == {"error"}:
        raise RisenLearningError("ENGINE", str(answer["error"]))
    if named and "refused" in answer and set(answer) <= {"refused", "status"}:
        # a school's refusal carries its HTTP status (`SCHOOL_RATE` 429, `SCHOOL_BUSY` 409); it is
        # raised by its name too, never read as an answer (a decide refused that way was a KeyError on `codes`)
        status = answer.get("status")
        raise RisenLearningError(str(answer["refused"]),
                                 "the door refuses this lane" if status is None else f"the door refuses it ({status})")
    return answer


class Client:
    def __init__(self, *, endpoint: str | None = None, session: str = "default",
                 author: str = "sdk", timeout: float = 120.0, answer_for: float = 5.0,
                 context: str | None = None, max_waits: int = 8):
        """`endpoint`: the door's address; `session`: the session your paths
        use; `author`: who writes; `answer_for`: how long to look for an answer in the session's entries.
        `context="personal"`: your paths are your own, on your account's space (a personal sign-in on
        ai.dieidos.io, `Client.login(context="personal")`). `max_waits`: how many times a
        call refused for speed (TOO_FAST, HTTP 429) waits and is sent again — a refused call did nothing.
        No `endpoint`: `RISEN_LEARNING_URL`, else https://ai.dieidos.io (`door`)."""
        endpoint = door(endpoint)
        self._t = Transport(endpoint, None, timeout)
        self.session = session
        self.context = context
        self.max_waits = max_waits
        self.author = author
        self.answer_for = answer_for
        self.tokens_remaining: int | None = None
        self.last_price: int | None = None
        #: The last call's metered price and usage (a path's request): text_in, text_out,
        #: engine_calls, engine_units. An erasure is free.
        self.last_usage: dict | None = None
        self.store = Store(self)
        self._tokens = None  # the OAuth tokens of `login`, renewed once on a 401
        self._endpoint = endpoint

    @classmethod
    def login_application(cls, client_id: str, additional_scopes: list[str] | tuple[str, ...], *,
                          endpoint: str | None = None, open_url=None) -> "Client":
        """Request registered application permissions in a fresh browser session. Keep access in memory only."""
        from . import oauth
        scope = oauth._application_scope(client_id, additional_scopes)
        endpoint = door(endpoint)
        meta = oauth.discover(endpoint)
        tokens = oauth._browser_login(meta, open_url, 300.0, client_id, scope)
        client = cls(token=tokens.access, endpoint=endpoint, context="personal").use_post(False)
        client._application_session = True
        person_changed()
        return client

    @classmethod
    def login(cls, endpoint: str | None = None, *, device: bool = True, client_id: str | None = None,
              say=print, open_url=None, **options) -> "Client":
        """Signed in by the same OAuth as the connector of mcp.dieidos.io — for the person, on the lanes its agents
        write. Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default, the page opened
        once when there is a screen (`open_url`: an opener that does nothing opens nothing); in a browser context, the
        browser page, its answer on a local loopback (`device=False`; `--browser` on the command line). `client_id`: the
        public client to sign in as, else `RISEN_LEARNING_CLIENT_ID`, else `oauth.DEFAULT_CLIENT_ID`; never a registration.

        One sign-in serves every process: found where this computer keeps it, renewed by its refresh token when the door
        refuses it, asked again only when none is kept, erased by `logout`. The dieidos NodeHost keeps it when it is
        installed here, else the secure store; without either it stays in memory, and that is said."""
        from . import _sign_in_at_post, kept_sign_in, oauth
        from .post import SILENT

        client_id = oauth.fixed_client_id(client_id)
        endpoint = door(endpoint)
        client = cls(endpoint=endpoint, **options)
        meta = oauth.discover(endpoint)  # the renewal goes where the door says, never where an entry says
        silent = client.post is None and client.post_absent in SILENT
        if not silent:
            if client.post is not None:
                kept, ended = _sign_in_at_post.found(client.post, client_id, meta) or (None, False)
            else:
                kept = kept_sign_in.load(endpoint, client_id, meta)
                ended = kept is not None and not kept.access  # kept by its refresh token alone
            if kept is not None and ended:  # renewed now, and kept again
                try:  # once on this machine: another process may renew the same entry at the same moment
                    kept = (_sign_in_at_post.renewed(client.post, endpoint, kept, client._spent) if client.post is not None
                            else kept_sign_in.renewed_kept(endpoint, kept, oauth.renewed, from_store=True))
                except Exception as e:  # a refresh the door refuses: sign in again
                    if oauth.refused_by_the_door(e):  # said before the code to type
                        say("The kept sign-in was refused by the door: sign in again.")
                    if not oauth._someone_here():  # nobody to see a code: the error, no device login
                        raise
                    kept = None
            if kept is not None:
                client._signed(kept)
                if client.post is not None:  # found without a code to type: what leaves with it is said all the same
                    say(ENGINE_SENDS)
                return client
        if oauth.door_origin(endpoint) != oauth.door_origin(DEFAULT_ENDPOINT):
            say(f"service: {oauth.door_origin(endpoint)}")  # where the person signs in, said with the code to type
        tokens = (oauth.device_login(meta, say, client_id=client_id, **({"open_url": open_url} if open_url else {}))
                  if device else oauth.browser_login(meta, open_url, client_id=client_id))
        person_changed()
        client._tokens, client._t.access_token = tokens, tokens.access
        kept_here = client._keep_token()
        client._from_store = kept_here == {"kept": "keychain"}
        if client._from_store or client._signed_at is not None:  # the gesture says, once, what will leave with it
            say(ENGINE_SENDS)
        if silent:
            say(_sign_in_at_post.NOT_ANSWERING)
        elif kept_here is None and client.post is None:
            say("No secure store on this machine: the sign-in stays in this process's memory."
                if not kept_sign_in.available() else
                "The secure store refused to keep the sign-in: it stays in this process's memory."
                if kept_sign_in.fits(tokens) else
                "The sign-in is too long for the secure store: it stays in this process's memory.")
        return client

    # ── the two tools, as declared ──────────────────────────────────────────────────────
    def write(self, content, session: str | None = None) -> dict:
        """`blackboard.write(session_id, author, content, space)`: a request (JSON in `content`), its
        acknowledgement `{ok, ack: {seq}}`."""
        text = content if isinstance(content, str) else json.dumps(content, ensure_ascii=False)
        _free_text_refused(self.context, text)
        written = self.call(TOOLS["write"], session_id=session or self.session, author=self.author, content=text,
                            space="public")
        _contribution_refused(written)
        return written

    def fact(self, source: str, signal: str, *, pr: str | None = None, agent: str | None = None,
             session: str | None = None, **about) -> dict:
        """Code → Harness (act III): a signal of the code — a CI run, a production error — written on the board
        as a FACT, tied to its PR and its agent (`fact("ci", "failed", pr="412", agent="agent-code", migration=61)`).
        A fact is NOT a verdict: it alerts, and never moves a lane's word; a person turns it into a verdict, in their
        Claude. On a firm's board it is a contribution, written in Claude with the plugin; the SDK door refuses it there
        by name (`CONTRIBUTION_THROUGH_DECIDE`), and a trial door too (OFFER_REFUSED)."""
        fact = {"type": "fact", "source": str(source), "signal": str(signal),
                **({"pr": str(pr)} if pr else {}), **({"agent": str(agent)} if agent else {}), **about}
        return self.write(fact, session)

    def read(self, session: str | None = None) -> dict:
        """`blackboard.read(session_id)`: the session's entries — each request written and its answer. A firm's
        board not yet attached is refused by name (`SESSION_NOT_ATTACHED`): it is attached in Claude, with the plugin."""
        return self.call(TOOLS["read"], session_id=session or self.session)

    def request(self, req: dict, session: str | None = None) -> dict:
        """A request, run: written, then its answer read back by `reply_to` (without `type`, `reply_to`). A door that
        answers in `write`'s own result (`answer`: ai.dieidos.io, a person's lanes and a firm's board) is read there, nothing polled."""
        session = session or self.session
        written = self.write(req, session)
        named = req.get("type") != "dieidos"  # a Dieidos refusal stays dd.Refused (dieidos._answer)
        if isinstance(written.get("answer"), dict):
            return _answer(written["answer"], named)
        seq = written["ack"]["seq"]
        deadline = time.monotonic() + within_due(self.answer_for)  # never past the engine's wait
        while True:
            for e in self.read(session).get("entries") or []:
                c = e.get("content")
                if e.get("author") == "trust" and isinstance(c, dict) and c.get("reply_to") == seq:
                    return _answer(c, named)
            if time.monotonic() >= deadline:
                raise RisenLearningError("NO_ANSWER", f"no answer to request {seq} in session {session}")
            time.sleep(0.1)

    def _request_held(self, req: dict, wire: bytes | None, session: str | None = None) -> tuple[dict, bytes | None]:
        """`held-wire/1`: JSON without bytes in `content`, ONE container (`wire`) in `aimer`; the answer, its blob's."""
        from . import _held_wire

        text = json.dumps(req, ensure_ascii=False)
        _free_text_refused(self.context, text)
        arguments = {"session_id": session or self.session, "author": self.author, "content": text, "space": "public"}
        if wire is not None:
            arguments["aimer"] = _held_wire.encoded(wire)  # bytes: spliced into the body as is (`Transport._post`)
        written, result = self._calling(TOOLS["write"], arguments)
        _contribution_refused(written)
        blob = _held_wire.result_blob(result)
        try:
            back = None if blob is None else _held_wire.decoded(blob)
        except _held_wire.HeldNotAimer as e:
            raise RisenLearningError(e.code, f"the door's answer: {e.why}") from None
        if not isinstance(written.get("answer"), dict):  # answered in `write`'s result, never polled (§ 3)
            raise RisenLearningError("NO_ANSWER", "the door gave no answer in write's result: nothing kept")
        return _answer(written["answer"]), back

    def traces(self, *, sealed_before=None, page: int = 5000, session: str | None = None) -> "Traces":
        """The firm's Traces in codes, every page followed (the request `traces` of the team's door): a `Traces`,
        with `.to_arrow()`, `.to_pandas()`, `.to_csv()`. `sealed_before`: only the lines sealed before this instant
        (milliseconds, a `datetime`, a `date` or an ISO string; UTC without an offset) — the « as of » of a retro-test.
        The firm's direction alone may ask (`TRACES_DIRECTION_ONLY`); codes only ever come back, never a text."""
        from .traces import SCHEMA, Traces, instant_ms

        ask = {"type": "traces", "page": int(page)}
        before = instant_ms(sealed_before)
        if before is not None:
            ask["sealed_before"] = before
        columns: list | None = None
        rows: list = []
        after = None
        while True:
            got = self.request({**ask, **({"after": after} if after is not None else {})}, session)
            if columns is not None and got.get("columns") != columns:
                raise RisenLearningError("ENGINE", "the columns changed between two pages: read again")
            columns = list(got.get("columns") or [])
            rows += got.get("rows") or []
            nxt = got.get("next")
            if nxt is None:
                return Traces(columns, rows, got.get("schema") or SCHEMA)
            if after is not None and nxt <= after:
                raise RisenLearningError("ENGINE", f"the pages did not move forward ({after} → {nxt})")
            after = nxt

    def lane(self, token: str, idea: str) -> "Lane":
        """A path: one person (`token`) on one task (`idea`)."""
        return Lane(self, token, idea)

    def trail(self, name: str) -> "Trail":
        """The data scientists' door: a trail of outcomes, no Verb and no Idea; four gestures, `write`,
        `read`, `deliberate`, `decide`, and `forget` (`risen_learning.trail`)."""
        from .trail import Trail

        return Trail(self, name)

    def consolidate(self, paths) -> dict:  # the engine's consolidation of your held paths `[(token, idea)]`, in transit
        return __import__("risen_learning.held_lanes", fromlist=["consolidate"]).consolidate(self, paths)

    # ── the post on this computer (NODEHOST-PERSONNEL § 11.5) ─────────────────────────────────
    _post_choice = None  # None: found on first use; False: never; a `post.Post`: that one
    _post_found = False
    _post = None
    #: A post found, then lost (gone, restarted, or its entry no longer proven): the sign-in it kept is never written
    #: to the secure store in its place.
    _post_lost = False
    #: The post that keeps this sign-in, renewed there alone, even while it restarts; None when the secure store keeps it.
    _signed_at = None
    #: The sign-in was read from the secure store or kept there: an entry gone means a `logout`.
    _from_store = False
    #: Why there is no post (`NO_CONFIG`, `POST_UNCLAIMED`…), once looked for; None while there is one.
    post_absent: str | None = None

    def use_post(self, post) -> "Client":
        """`False`: never keep anything at a post (the default); a `post.Post`: that one; `None`: found on first use."""
        if getattr(self, "_application_session", False):
            post = False
        self._post_choice, self._post_found, self._post = post, False, None
        return self

    @property
    def post(self):
        """The post of this computer (`post.Post`), or None — then `post_absent` says why and the default holds: the sealed
        bytes come back to you, the token stays in memory. A post not yet claimed is said once (sign in from the
        dieidos icon), then the SDK does as without one."""
        if not self._post_found:
            from .post import find_for

            self._post_found = True
            self._post, self.post_absent = find_for(self._post_choice)
        return self._post

    def _held(self, route: str, body: dict | None = None) -> dict | None:
        """One route of the post with this person's sign-in; None without a post. See `post.held`."""
        from .post import held

        return held(self, route, body)

    def _keep_token(self) -> dict | None:
        """`token/put` of the signed-in tokens, at the post; without a post, in the secure store,
         `{"kept": "keychain"}`; None when neither keeps it (memory only). A post gone between two calls
        is no post from then on: `post_absent` names why, never silent — and the secure store does not
        take its place."""
        if self._tokens is None:
            return None
        if self.post is None:
            from .post import SILENT
            if self._post_lost or self.post_absent in SILENT:  # the post's to keep: never in the secure store in its place
                return None
            from . import kept_sign_in

            return {"kept": "keychain"} if kept_sign_in.save(self._endpoint, self._tokens) else None
        from ._sign_in_at_post import keep
        keep(self.post, self._endpoint, self._tokens)
        self._signed_at = self.post
        return {"kept": "post"}

    def _signed(self, tokens) -> None:
        """Signed in with what this computer keeps: at the post when there is one, else from the secure store."""
        self._tokens, self._t.access_token = tokens, tokens.access
        self._signed_at, self._from_store = self.post, self.post is None

    @property
    def _spent(self) -> set:
        """The refresh tokens this client used: what a post that could not be told may still show."""
        return self.__dict__.setdefault("_spent_here", set())

    def logout(self) -> bool:
        """Forget the sign-in: it leaves memory, the post and the secure store, and ends at the door. True if the post or
        the secure store held one; `LOGOUT_INCOMPLETE` when one of them may still keep it."""
        if getattr(self, "_application_session", False):
            self._t.access_token = None
            self._t.session = None
            self._t._initialized = False
            person_changed()
            return False
        from ._sign_in_at_post import forget
        person_changed()
        try:
            return forget(self)
        finally:
            person_changed()  # an answer read meanwhile does not serve either

    @classmethod
    def resume(cls, endpoint: str | None = None, *, post=None, **options) -> "Client":
        """The sign-in the post keeps (`token/get`, the entry secret alone), renewed by its refresh token when the access
        token has expired; `context` is `"personal"` unless given. Without a post: `POST_ABSENT`; with a post that keeps
        none: `TOKEN_ABSENT` — then sign in (`Client.login`)."""
        from .post import resume

        return resume(cls, door(endpoint), post, options)

    @property
    def lexicon(self):
        """The personal lexicon (A3 bis), kept at the post: `get()` at the start, `put(lexicon)` at each change."""
        from .post import Lexicon

        return Lexicon(self)

    @property
    def receipts(self):
        """The receipts kept at the post: each one transmitted is kept there (`Lane.transmit`); `list()`, `get(id)`."""
        from .post import Receipts

        return Receipts(self)

    @property
    def dieidos(self):
        """The Dieidos module bound to this client: `parse`, `ask`, `listen`, `journal`."""
        from .dieidos import _Bound

        return _Bound(self)

    # ── the wire ────────────────────────────────────────────────────────────────────────
    def call(self, tool: str, **arguments) -> dict:
        """One of the two tools, by name; any other name (`blackboard.decide`, `blackboard.deliberate` among them)
        is refused here, before the wire (`UNKNOWN_TOOL`).

        `TOO_FAST` is waited out and sent again, up to `max_waits` times: at the start of the next second
        when the door counts per clock second, after `Retry-After` (or 1, 2, 4… s, at most 30) when it
        answers HTTP 429. A call refused for speed did nothing and costs no token."""
        if tool not in TOOLS.values():
            raise RisenLearningError("UNKNOWN_TOOL", f"{tool} is not one of the two tools")
        return self._calling(tool, arguments)[0]

    def _calling(self, tool: str, arguments: dict) -> tuple[dict, dict]:
        waits = 0
        while True:
            try:
                return self._call_once(tool, arguments)
            except RisenLearningError as e:
                if e.code != "TOO_FAST" or waits >= self.max_waits:
                    raise
                if e.retry_after is not None:
                    time.sleep(min(e.retry_after, LONGEST_WAIT_S))
                elif e.message.startswith("429"):
                    time.sleep(min(2.0 ** waits, 30.0))
                else:
                    time.sleep(1.02 - (time.time() % 1.0))
                waits += 1

    def _wire(self, tool: str, arguments: dict) -> dict:
        """One tool call on the wire; its failure by its name (TOO_FAST, UNAUTHORIZED, TRANSPORT, SESSION, PROTOCOL)."""
        try:
            return self._t.call(tool, arguments)
        except RateLimited as e:
            raise RisenLearningError("TOO_FAST", str(e), e.retry_after) from None
        except TransportError as e:
            raise RisenLearningError(e.code, str(e)) from None

    def _renew(self, sent: str | None) -> None:
        """Renews the access token `sent` carried, unless another thread or `Client` of this process did meanwhile."""
        from .oauth import LoginError, renewed

        with _renewal_lock(self._endpoint, self._tokens.client_id):
            if self._t.access_token != sent:  # another thread of this client renewed it: its token, sent again
                return
            before = self._tokens.access
            # another process, or another `Client` here, may have renewed: its tokens, kept; else renewed once on this
            # machine, under the kept sign-in's lock, at the post that keeps it or in the secure store.
            try:  # a signed-in client renews its access token once, by its refresh token
                keychain = self.post is None and not self._post_lost  # a post lost on the way never hands it over
                if self._signed_at is not None:
                    from . import _sign_in_at_post

                    self._tokens = _sign_in_at_post.renewed(self._signed_at, self._endpoint, self._tokens, self._spent)
                elif keychain:
                    from . import kept_sign_in

                    self._tokens = kept_sign_in.renewed_kept(self._endpoint, self._tokens, renewed,
                                                             from_store=self._from_store)
                else:
                    self._tokens = renewed(self._tokens)
            except LoginError as e:
                if e.code == "ERASED":  # a logout on this machine: the tokens are forgotten here too
                    self._tokens, self._t.access_token, self._from_store = None, None, False
                    person_changed()
                raise RisenLearningError("UNAUTHORIZED", f"the session ended{_cause(e)}: Client.login() again") from None
            self._t.access_token = self._tokens.access
            renewed_for(before, self._tokens.access)
            if not keychain and self._signed_at is None:
                self._keep_token()

    def _call_once(self, tool: str, arguments: dict) -> tuple[dict, dict]:
        sent = self._t.access_token  # the token this call carries: another thread may renew it meanwhile
        if self._tokens is not None and self._tokens.refresh and _expires_within(sent, RENEW_BEFORE_S):
            self._renew(sent)
            sent = self._t.access_token
        # a call cut on the wire (TRANSPORT) is never sent again here: a Decide may have been recorded
        try:
            result = self._wire(tool, arguments)
        except RisenLearningError as e:
            if e.code != "UNAUTHORIZED":
                raise
            if self._tokens is None:
                raise RisenLearningError("UNAUTHORIZED", "the sign-in was refused") from None
            self._renew(sent)
            result = self._wire(tool, arguments)
        meta = result.get("_meta") or {}
        if "risen-learning/price" in meta:
            self.last_price = meta["risen-learning/price"]
        if "risen-learning/usage" in meta:
            self.last_usage = meta["risen-learning/usage"]
        if "risen-learning/tokens_remaining" in meta:
            self.tokens_remaining = meta["risen-learning/tokens_remaining"]
        text = "".join(c.get("text", "") for c in result.get("content", []) if c.get("type") == "text")
        try:
            body = json.loads(text) if text else {}
        except json.JSONDecodeError:
            body = {"text": text}
        if result.get("isError"):
            said = str(body.get("error", text))
            # a refusal the door names in its text (« SESSION_NOT_ATTACHED: … ») is raised by that name
            named = re.match(r"([A-Z][A-Z0-9_]{2,})(?::|$)", said.strip())
            raise RisenLearningError(body.get("code") or (named.group(1) if named else "REFUSED"), said)
        return body, result

#: Free text the personal door never takes (a fact, a question to a colleague, its answer): refused here, never sent.
FREE_TEXT = ("fact", "ask_po", "answer")


def _free_text_refused(context: "str | None", text: str) -> None:
    """In a personal context, a free text is refused on this machine, by the name the door gives it, before it leaves
    (zero retention review): the door would refuse it too, but only once the text had travelled."""
    if context != "personal":
        return
    try:
        kind = json.loads(text).get("type")
    except (ValueError, AttributeError):
        return
    if kind in FREE_TEXT:
        raise RisenLearningError("CONTRIBUTION_THROUGH_DECIDE", "a personal door takes no free text: nothing left this "
                                                                "machine")


def _contribution_refused(written: dict) -> None:
    """On a firm's board the SDK door takes no contribution — it goes through Claude, consented by a decision.
    The refusal comes back in `write`'s own answer: it is raised by its name, and nothing was written."""
    answer = written.get("answer") if isinstance(written, dict) else None
    if isinstance(answer, dict) and answer.get("refused") == "CONTRIBUTION_THROUGH_DECIDE":
        raise RisenLearningError("CONTRIBUTION_THROUGH_DECIDE", "a contribution to a firm's board is made in Claude, "
                                                                "with the dieidos plugin: nothing was written")


# after Client, which they take: a path, a transmitted receipt, a store (lane.py)
from .lane import Lane, Store, Transmission  # noqa: F401


#: Said once, by the sign-in that is kept on this machine: what leaves with it, always the
#: same line, in the three languages. Not an option: the gesture is `login`.
ENGINE_SENDS = ("Kept on this machine: map.simulate() and map.anticipate() now present the Map's call graph, and your "
                "trials' result shapes and verdicts, to the engine, in transit; never a value, a name or the code.")


from ._kept_client import _kept_client, _kept_sign_in_here  # noqa: E402,F401 — it takes `Client`
