"""Dieidos — the language a receipt comes out in, as lines.

    from risen_learning import dieidos as dd     # pure, no network: parse, Block, Receipt, Refused
    b = dd.parse("[service]   (Y)a <>t1:3 (T)i -]s =2")
    b.to_dieidos()                               # the glyph form; form="keyboard" for ASCII
    b.lines()                                    # the lines as the analyser read them

    c = Client.login(context="personal")
    dd = c.dieidos                               # the same, bound to your client: ask, listen, journal
    dd.ask("? <>? (T)i")                         # a request with holes, filled by the service
    for b in dd.listen("? <>? (T)i", bound=50, within="10min"): ...
    dd.listen("? <>? (T)i").show()                # in a notebook: the lines received, step after step
    j = dd.journal(); j.at(42); j.diff(40, 42)
    p = dd.parse("[vous -> service]   (Y)a <>:3 (T)i").proposals[0]
    p.validate(by="h")                           # the request to write it, validated by name

The grammar is closed and judged HERE, before anything is sent: a line outside it raises
`dd.Refused`, whose `code` names the refusal (`ZDR_FIELD_REFUSED`, `EDGE_PAIR_REFUSED`, …).
The analyser is the one the service runs, shipped as the `dieidos` module (Rust, one wheel).
Writing a receipt's lines is here.
"""

from __future__ import annotations

import html
import json
import time
from typing import TYPE_CHECKING, Iterator

# The one analyser, the native module `dieidos`: OPTIONAL, built from dieidos/python (maturin), not a PyPI
# extra. Imported lazily, at first use: `import risen_learning` never needs it.
_native = None


def _analyser():
    global _native
    if _native is None:
        try:
            import dieidos as native
        except ImportError:
            raise ImportError("the Dieidos analyser (the native module `dieidos`) is optional and not installed; local "
                              "parsing needs it: build it from dieidos/python with maturin "
                              "(`pip install maturin`, then `pip install` that folder).") from None
        _native = native
    return _native

if TYPE_CHECKING:
    from .client import Client

__all__ = ["Refused", "Block", "Proposal", "Receipt", "Journal", "Listening", "parse"]

#: The units a listening's duration takes.
UNITS = ("s", "min", "h")


class Refused(ValueError):
    """A line outside the grammar, refused by its name before anything is sent."""

    def __init__(self, code: str, message: str = "", line: int = 0, column: int = 0):
        super().__init__(f"{code} (line {line}, column {column}): {message}")
        self.code, self.message, self.line, self.column = code, message, line, column


def _call(fn: str, *args):
    native = _analyser()
    try:
        return getattr(native, fn)(*args)
    except ValueError as e:
        try:
            d = json.loads(str(e))
        except json.JSONDecodeError:
            raise e from None
        raise Refused(d["code"], d.get("message", ""), d.get("line", 0), d.get("column", 0)) from None


class Block:
    """A block of Dieidos lines, as the analyser read it."""

    def __init__(self, data: dict, client: "Client | None" = None, verified: list[int] | None = None):
        self._data, self._client = data, client
        self.verified = verified  # from the facts: the ranks whose engine seal holds
        self.lexicon: dict[int, str] | None = None  # the cabinet's words the door served with it, if any

    @property
    def _json(self) -> str:
        return json.dumps(self._data, ensure_ascii=False)

    def lines(self) -> list[dict]:
        """The lines, each `{"header": …, "body": …}`, in the order written (rank = index + 1)."""
        return [i["Line"] for i in self._data["items"] if isinstance(i, dict) and "Line" in i]

    def to_dieidos(self, form: str = "glyph") -> str:
        """The canonical lines; `form="keyboard"` for the ASCII form."""
        return _call("write_lines", self._json, form)

    def public(self) -> "Block":
        """The same, in the public register: `vous`, `service`, `équipe`."""
        return Block(json.loads(_call("to_public", self._json)), self._client)

    @property
    def proposals(self) -> list["Proposal"]:
        """The proposed lines: edges without identifier, waiting for a named validation."""
        out = []
        for line in self.lines():
            edge = line["body"].get("Edge") if isinstance(line["body"], dict) else None
            if edge and edge["edge"]["id"] is None and edge["word"] is None:
                single = {"items": [{"Line": line}], "names": self._data.get("names", [])}
                out.append(Proposal(single, self._client))
        return out

    def _repr_html_(self) -> str:
        return _pre(self.to_dieidos())

    def __eq__(self, other) -> bool:
        return isinstance(other, Block) and self._data == other._data

    def __repr__(self) -> str:
        return self.to_dieidos()


class Proposal(Block):
    """A proposed line (`(Y)a <>:3 (T)i`): possible until a named validation (`✓h`)."""

    def validate(self, by: str | None = None) -> Block:
        """Ask the service to write it, validated by `by` (default: your client's author). The
        service gives it its identifier; the answer is the line as written."""
        if self._client is None:
            raise Refused("LINE_REFUSED", "a proposal is validated through a client: c.dieidos.parse(…)")
        who = by or self._client.author
        data = json.loads(self._json)
        data["items"][0]["Line"]["body"]["Edge"]["quals"].append({"ValidatedBy": who})
        lines = Block(data).to_dieidos("keyboard")
        return _bound(self._client).request("write", lines)

    def refuse(self, by: str | None = None) -> Block:
        """Ask the service to keep it refused by `by` (`✗h`, default: your client's author): the line stays
        possible and carries the name of whoever refused it (4.1.c, 6.1.b)."""
        return self._measured("RefusedBy", by)

    def withdraw(self, by: str | None = None) -> Block:
        """Ask the service to withdraw it by `by` (`∅h`, default: your client's author): the line is withdrawn,
        never erased (4.1.c)."""
        return self._measured("WithdrawnBy", by)

    def _measured(self, qual: str, by: str | None) -> Block:
        if self._client is None:
            raise Refused("LINE_REFUSED", "a proposal is measured through a client: c.dieidos.parse(…)")
        who = by or self._client.author
        data = json.loads(self._json)
        data["items"][0]["Line"]["body"]["Edge"]["quals"].append({qual: who})
        lines = Block(data).to_dieidos("keyboard")
        return _bound(self._client).request("write", lines)


class Receipt:
    """A path's receipt, as the service transmitted it: its lines here, verified apart."""

    def __init__(self, raw: dict, client: "Client | None" = None):
        self.raw, self._client = raw, client

    def _facts(self) -> dict | None:
        """The receipt's facts (contract `receipt-facts.schema.json`), read by the one analyser:
        `{"block", "verified"}` — the ranks whose engine seal holds."""
        facts = self.raw.get("facts")
        if not facts:
            return None
        return json.loads(_call("facts_json", json.dumps(facts, ensure_ascii=False), "service", None))

    def block(self) -> Block:
        """The receipt's lines: from its facts when the service sends them (`facts`), else the
        lines it sends (`dieidos`), in the public register; else its seal alone — what the receipt
        does not carry is not written."""
        facts = self._facts()
        if facts is not None:
            return Block(facts["block"], self._client)
        lines = self.raw.get("dieidos")
        if lines:
            return parse(lines).public()
        r = self.raw.get("receipt") or {}
        head = "[service]"
        if self.raw.get("rank") is not None:
            head += f" [rang {int(self.raw['rank'])}]"
        if isinstance(r.get("seal"), str) and r["seal"]:
            head += f" [empreinte {r['seal'].lower()}]"
        # the receipt's signer, by its version's own name: `signer_id` from v6, `kid` up to v5
        version = r.get("version")
        signer = "signer_id" if isinstance(version, int) and not isinstance(version, bool) and version >= 6 else "kid"
        if isinstance(r.get(signer), str) and r[signer]:
            head += f" [cle {r[signer]}]"
        return parse(head + "\n")

    def to_dieidos(self, form: str = "glyph") -> str:
        return self.block().to_dieidos(form)

    def _repr_html_(self) -> str:
        return _pre(self.to_dieidos())

    def __getitem__(self, k):
        return self.raw[k]


class Journal(Block):
    """The lines of a session, in rank order — replayed at a rank, or compared between two."""

    def at(self, rank: int) -> Block:
        """The state at `rank`: the lines up to it, the last line of each identifier winning."""
        kept: dict = {}
        order: list = []
        for n, item in enumerate(self.lines(), start=1):
            if n > rank:
                break
            edge = item["body"].get("Edge") if isinstance(item["body"], dict) else None
            key = None
            if edge and edge["edge"]["id"] and "Given" in edge["edge"]["id"]:
                key = (edge["edge"]["kind"], edge["edge"]["id"]["Given"])
            key = key or ("line", n)
            if key not in kept:
                order.append(key)
            kept[key] = item
        return Block({"items": [{"Line": kept[k]} for k in order], "names": self._data.get("names", [])}, self._client)

    def diff(self, a: int, b: int) -> Block:
        """Only the lines added after rank `a`, up to rank `b`."""
        lines = self.lines()[a:b]
        return Block({"items": [{"Line": x} for x in lines], "names": self._data.get("names", [])}, self._client)


class Listening:
    """A request left open, bounded: it receives each new line that fills its holes, keeps the rank
    of its last answer and receives only what comes after. It is seen, so it can be closed."""

    def __init__(self, bound: "_Bound", query: str, lines: int, within: str, token: str | None = None):
        self._b, self._q, self.bound = bound, query, lines
        self._lane = {"token": token} if token else {}
        self.within = within
        self.rank: int | None = None  # the rank of the last line received; none before the first
        self._closed = False
        n = int(within.rstrip("".join(UNITS)) or 0)
        unit = within[len(str(n)):]
        self._until = time.monotonic() + n * {"s": 1, "min": 60, "h": 3600}[unit]

    def close(self) -> None:
        self._closed = True

    def show(self) -> "Journal":
        """In a notebook: the lines received, step after step, in the same cell. Returns what it received, as a
        journal, once it is closed or its time is out."""
        from IPython.display import HTML, display  # the notebook's own

        items: list = []
        names: list = []
        verified: list[int] = []
        cell = display(HTML("<em>listening…</em>"), display_id=True)
        for b in self:
            n = len([i for i in items if isinstance(i, dict) and "Line" in i])
            got = b.verified if b.verified is not None else range(1, len(b.lines()) + 1)
            verified += [n + r for r in got]
            items += b._data["items"]
            names += [x for x in b._data.get("names", []) if x not in names]
            j = Journal({"items": items, "names": names}, None, verified)
            cell.update(HTML(_pre(j.to_dieidos())))
        return Journal({"items": items, "names": names}, self._b._client, verified)

    def __iter__(self) -> Iterator[Block]:
        while not self._closed and time.monotonic() < self._until:
            # the first step names no rank: the lane's lines from its first (rank 0), then those after the last one
            after = {} if self.rank is None else {"after": self.rank}
            a = self._b._ask("listen", self._q, **self._lane, **after)
            if a.get("rank") is not None:  # a step with nothing new gives no rank: the last one is kept
                self.rank = int(a["rank"])
            if (a.get("facts") or {}).get("receipts") or a.get("dieidos") or a.get("refused"):
                yield _answer(a, None)
            else:  # nothing new: wait, never ask again at once (each step is a call)
                time.sleep(1.0)


def _pre(text: str) -> str:
    """The lines for a notebook cell (Jupyter, Colab): escaped, as written."""
    return f'<pre class="dieidos">{html.escape(text)}</pre>'


def _answer(a: dict, client: "Client | None") -> Block:
    """The door's answer: its facts (`{"facts", "rank"}`, as transmit), read by the one analyser —
    the service keeps them; else its lines (`dieidos`). A refusal comes back by its name."""
    if a.get("refused"):
        raise Refused(str(a["refused"]), "the door refuses")
    if a.get("facts"):
        d = json.loads(_call("facts_json", json.dumps(a["facts"], ensure_ascii=False), "service", None))
        b = Block(d["block"], client, d["verified"])
        if isinstance(a.get("lexicon"), dict):  # the cabinet's words, served with a board's journal
            b.lexicon = {int(k): str(v) for k, v in a["lexicon"].items()}
        return b
    return parse(a.get("dieidos") or "", client)


def parse(text: str, client: "Client | None" = None) -> Block:
    """Lines (glyph or keyboard form) → a Block; raises `Refused` by its name."""
    return Block(json.loads(_call("parse_json", text)), client)


def _with_header(query: str, header: str) -> str:
    q = query.strip()
    return q if q.startswith("[") and not q.startswith("[-") else f"{header}   {q}"


class _Bound:
    """The module, bound to a client: what needs the service goes by `write`/`read` — a named
    request, no fifth tool."""

    Refused, Block, Proposal, Receipt, Journal = Refused, Block, Proposal, Receipt, Journal

    def __init__(self, client: "Client"):
        self._client = client

    def parse(self, text: str) -> Block:
        return parse(text, self._client)

    def request(self, op: str, lines: str, **fields) -> Block:
        return _answer(self._ask(op, lines, **fields), self._client)

    def _ask(self, op: str, lines: str, **fields) -> dict:
        parse(lines)  # the grammar judges before anything is sent
        return self._client.request({"type": "dieidos", "op": op, "lines": lines, **fields})

    def ask(self, query: str, token: str | None = None) -> Block:
        """A line with holes (`? <>? (T)i`); the answer is the same line, holes filled. `token`: your lane,
        when the line does not name it (`(Y)tok (T)i ?` names it)."""
        lane = {"token": token} if token else {}
        return self.request("ask", _with_header(query, "[vous -> service]"), **lane)

    def listen(self, query: str, bound: int = 50, within: str = "10min", token: str | None = None) -> Listening:
        """Listen: the same request, left open — at most `bound` lines a step, for `within`."""
        if not any(within.endswith(u) and within[: -len(u)].isdigit() for u in UNITS):
            raise Refused("LINE_REFUSED", f"the duration `{within}`: a number and s, min or h")
        q = _with_header(query, f"[vous ~> service <={int(bound)}/{within}]")
        return Listening(self, q, bound, within, token)

    def journal(self, token: str | None = None, idea: str | None = None, board: str | None = None) -> Journal:
        """The lines, in rank order — of your lane (`token`) on an Idea (`idea`) when you name them; or, on the
        cabinet's door, of a team's BOARD (`board`: its session) — « ce qu'on a fait aujourd'hui », the keeper's facts,
        with the team's words for its Actions when the door serves them (`lexicon`)."""
        req = {"type": "dieidos", "op": "journal"}
        req.update({k: v for k, v in (("token", token), ("idea", idea), ("board", board)) if v})
        b = _answer(self._client.request(req), self._client)
        j = Journal(b._data, self._client, b.verified)
        j.lexicon = b.lexicon
        return j


def _bound(client: "Client") -> _Bound:
    return _Bound(client)
