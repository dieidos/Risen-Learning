"""The held wire, `held-wire/1`: ONE `.aimer` container carries a held request's bytes, and its answer's.

The public `.aimer` container (version 3): a 16-byte header (`AIMR`, version, chunk count, 0), then plain chunks, each a
16-byte header (kind, payload size, 0 — no back-reference) and its payload padded with zeros to 16 bytes. Kinds:

- `HLAN`: the held lane's or trail's own bytes (absent: an empty lane);
- `SST4`: a school's sealed state (`school/4-lessons-signed`, plain prefix `DSS4`), opaque: the only school chunk of a request;
- `SLE4`: one lesson signed in clear (prefix `DSL4`, a 49-byte header), opaque: a Decide's new one in its answer, and at rest (rank 1
  to n, in order); never in a request;
- `HMST`: a « what if »'s master lane;
- `HPNT`: one point of a consolidation, in `points` order (empty payload: `null`);
- `HLNS`: one lane of the practice on the Idea, `token` 0x00 bytes;
- `HACR`: one lane of a reading across, in the list's order (empty payload: `null`);
- `HTAG`: at rest only, never on the wire: the engine's tag of `HLAN`, in ASCII hex.

Written in that order. Every reader's refusal is `HELD_NOT_AIMER`, said with what failed; `SBLK` (the school block
retired with `DSB2`) is an unknown kind like any other, its kind named on the refusal (`HeldNotAimer.kind`).
"""

from __future__ import annotations

import base64
import binascii
import struct

MAGIC, VERSION = b"AIMR", 3
KINDS = (b"HLAN", b"SST4", b"SLE4", b"HMST", b"HPNT", b"HLNS", b"HACR", b"HTAG")
#: Kinds a container holds at most once.
SINGLE = (b"HLAN", b"SST4", b"HMST", b"HTAG")
#: The school chunks retired: `SBLK` with `DSB2`, `SST3` and `SLE3` with
#: `school/3-zstd3`. Unknown here, named by the held file's reader.
RETIRED = (b"SBLK", b"SST3", b"SLE3")
#: The MCP resource that carries an answer's container (MCP's `BlobResourceContents`).
MIME = "application/vnd.dieidos.aimer"


#: Each chunk's own ceiling: a school's sealed state and lesson chunk 6 MiB, a tag 128
#: bytes, every other chunk 3 000 000 bytes (the former 4 000 000 base64 characters). Over: `HELD_WIRE_TOO_LARGE`.
CEILING = {b"SST4": 6 * 1024 * 1024, b"SLE4": 6 * 1024 * 1024, b"HTAG": 128,
           **{k: 3_000_000 for k in (b"HLAN", b"HMST", b"HPNT", b"HLNS", b"HACR")}}


def total(only: dict) -> int:
    """A container's ceiling: 16 + Σ (16 + ceiling) over the chunks its count allows — no other constant (§ 9)."""
    return 16 + sum(n * (16 + CEILING[k]) for k, n in only.items())


class HeldNotAimer(ValueError):
    """What is not a held-wire container: `code` names it — `HELD_NOT_AIMER`, or a bound passed before any walk
    (`HELD_WIRE_TOO_LARGE`, `HELD_WIRE_TOO_MANY_CHUNKS`); `str(e)` begins with it."""

    def __init__(self, why: str, kind: bytes | None = None, code: str = "HELD_NOT_AIMER"):
        super().__init__(f"{code}: {why}")
        self.why, self.kind, self.code = why, kind, code


def _too_large(size: int, most: int) -> HeldNotAimer:
    return HeldNotAimer(f"{size} bytes, over {most}", code="HELD_WIRE_TOO_LARGE")


def _too_many(n: int, most: int) -> HeldNotAimer:
    return HeldNotAimer(f"{n} chunks, over {most}", code="HELD_WIRE_TOO_MANY_CHUNKS")


def write(chunks) -> bytes:
    """The container of `chunks` (`[(kind, payload)]`), written in the order given."""
    parts = [MAGIC + struct.pack("<III", VERSION, len(chunks), 0)]
    for kind, payload in chunks:
        if kind not in KINDS:
            raise HeldNotAimer(f"unknown chunk {kind!r}")
        parts += [kind, struct.pack("<QI", len(payload), 0), payload, b"\0" * (-len(payload) % 16)]
    return b"".join(parts)


def read(data: bytes, *, only: dict | None = None) -> list[tuple[bytes, bytes]]:
    """The chunks of a container, in order, in its strict form (nothing after the last chunk's padding). `only`: the
    kinds this reader takes, each at most so many times — then, before any walk, the container's size within their
    `total` (`HELD_WIRE_TOO_LARGE`) and its declared count within theirs (`HELD_WIRE_TOO_MANY_CHUNKS`); each chunk
    within its own `CEILING` (`HELD_WIRE_TOO_LARGE`). Anything else is refused `HELD_NOT_AIMER`."""
    data = memoryview(data)
    if only is not None and len(data) > total(only):
        raise _too_large(len(data), total(only))
    if len(data) < 16 or data[:4] != MAGIC:
        raise HeldNotAimer("no .aimer container")
    version, n, _ = struct.unpack_from("<III", data, 4)
    if version != VERSION:
        raise HeldNotAimer(f"container version {version}, not {VERSION}")
    if only is not None and n > sum(only.values()):
        raise _too_many(n, sum(only.values()))
    if n > (len(data) - 16) // 16:
        raise HeldNotAimer("chunk count over size")
    at, seen, out = 16, {}, []
    for _ in range(n):
        if at + 16 > len(data):
            raise HeldNotAimer("truncated chunk header")
        kind = bytes(data[at:at + 4])
        size, link = struct.unpack_from("<QI", data, at + 4)
        if kind not in KINDS or link != 0:
            raise HeldNotAimer("unknown chunk or back-reference", kind)
        if size > CEILING[kind]:
            raise _too_large(size, CEILING[kind])
        seen[kind] = seen.get(kind, 0) + 1
        if kind in SINGLE and seen[kind] > 1:
            raise HeldNotAimer(f"repeated chunk {kind.decode()}")
        if only is not None and seen[kind] > only.get(kind, 0):
            raise HeldNotAimer(f"a chunk {kind.decode()} this reader does not take", kind)
        start = at + 16
        if start + size > len(data):
            raise HeldNotAimer("truncated chunk payload")
        out.append((kind, bytes(data[start:start + size])))
        at = start + size + (-size % 16)
    if at != len(data):
        raise HeldNotAimer("bytes after the last chunk")
    return out


#: What an answer's container may hold: one each of a trail's new bytes, a school's new state, its
#: new lesson chunk.
ANSWER = {b"HLAN": 1, b"SST4": 1, b"SLE4": 1}
#: A trail's or lane's held file: its bytes and their tag.
TRAIL_AT_REST = {b"HLAN": 1, b"HTAG": 1}


def school_at_rest(counter: int) -> dict:
    """A school's held file: its state and n lesson chunks, n the counter its state's header says."""
    return {b"SST4": 1, b"SLE4": counter}


def first(data: bytes) -> tuple[bytes, bytes] | None:
    """The first chunk's kind and the first 16 bytes of its payload, read from its header alone (no walk); None when
    there is no first chunk to read."""
    if len(data) < 48 or data[:4] != MAGIC or struct.unpack_from("<I", data, 8)[0] < 1:
        return None
    return bytes(data[16:20]), bytes(data[32:48])


def single(chunks, kind: bytes) -> bytes | None:
    """The payload of the one `kind` chunk, or None."""
    return next((p for k, p in chunks if k == kind), None)


def every(chunks, kind: bytes) -> list[bytes]:
    """The payloads of every `kind` chunk, in order."""
    return [p for k, p in chunks if k == kind]


def named(token: str, lane: bytes) -> bytes:
    """An `HLNS` payload: the token, 0x00, the lane's bytes."""
    return token.encode() + b"\0" + lane


def unnamed(payload: bytes) -> tuple[str, bytes]:
    token, sep, lane = payload.partition(b"\0")
    if not sep or not token:
        raise HeldNotAimer("malformed lane of the practice")
    return token.decode(), lane


def encoded(container: bytes) -> bytes:
    """base64 once (standard, padded), as ASCII bytes: what MCP's text carries."""
    return base64.b64encode(container)


def decoded(blob) -> bytes:
    """An answer's container: base64 (standard, padded), bounded before it is decoded, read whole (`ANSWER`)."""
    if not isinstance(blob, (str, bytes)) or not blob:
        raise HeldNotAimer("no blob of base64")
    if len(blob) > 4 * -(-total(ANSWER) // 3):  # bounded on its base64 length, before it is decoded
        raise _too_large(len(blob) // 4 * 3, total(ANSWER))
    try:
        data = base64.b64decode(blob, validate=True)
    except (binascii.Error, ValueError):
        raise HeldNotAimer("the blob is not base64") from None
    read(data, only=ANSWER)
    return data


def result_blob(result: dict) -> str | None:
    """The base64 of a tool result's container: its `resource` item of type `application/vnd.dieidos.aimer`, or None."""
    for c in (result or {}).get("content") or []:
        if not isinstance(c, dict) or c.get("type") != "resource":
            continue
        r = c.get("resource") or {}
        if r.get("mimeType") == MIME:
            return r.get("blob")
    return None
