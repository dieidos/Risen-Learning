// The held wire, `held-wire/1`: what the engine compiles travels as ONE `.aimer` container, never as JSON in its
// place. Private to the SDK: nothing here is exported by `index.ts`.
//
// The container is the public `.aimer` container (version 3): a 16-byte header (`AIMR`, version, chunk count, 0), then
// plain chunks (kind, size u64 LE, back-reference u32 = 0, the payload, zeros to 16). Kinds, written in this order:
// HLAN (a lane's or trail's own bytes), SST4 (a school's sealed state, `DSS4`), SLE4 (one lesson signed in clear, `DSL4`:
// in a Decide's answer and at rest, never in a request), HMST (a « what if »'s master lane), HPNT (one point of a
// consolidation, empty: none), HLNS (`token` 0x00 bytes), HACR (one lane of a reading across, empty: none), and HTAG
// at rest only (the engine's tag of HLAN, ASCII hex). Readers refuse by the name HELD_NOT_AIMER (`SBLK` included:
// `SST3` and `SLE3`: retired).
// The reference codec and its vectors: `wire_ref.py`, `held-wire-v1.json`.
import { RisenLearningError } from "./browser.js";

export type Kind = "HLAN" | "SST4" | "SLE4" | "HMST" | "HPNT" | "HLNS" | "HACR" | "HTAG";
export type Chunk = [Kind, Uint8Array];

const MAGIC = "AIMR";
const VERSION = 3;
const KINDS: ReadonlySet<string> = new Set<Kind>(["HLAN", "SST4", "SLE4", "HMST", "HPNT", "HLNS", "HACR", "HTAG"]);
const SINGLE: ReadonlySet<string> = new Set<Kind>(["HLAN", "SST4", "HMST", "HTAG"]);
/** The kinds retired: `SBLK` with the `DSB2` school block, `SST3` and `SLE3` with `school/3-zstd3` (-). */
export const RETIRED_KINDS: readonly string[] = ["SBLK", "SST3", "SLE3"];
/** The door's ceiling on the container's base64 (32 MiB of text, 24 MiB of container). */
export const HELD_WIRE_MAX_B64 = 32 * 1024 * 1024;
/** The media type of the answer's resource item (MCP `BlobResourceContents`). */
export const AIMER_MIME = "application/vnd.dieidos.aimer";
/** Where a request's container rides (on the request object) and an answer's comes back (on the answer object): a
 *  symbol, so that no JSON ever carries it. */
export const WIRE_BYTES: unique symbol = Symbol("risen-learning.held-wire");
/** On a request: its answer comes in `write`'s own result, or not at all (NO_ANSWER, the session never read again). */
export const ANSWER_IN_WRITE: unique symbol = Symbol("risen-learning.answer-in-write");

function refused(why: string): RisenLearningError {
  return new RisenLearningError("HELD_NOT_AIMER", why);
}

const ascii = (s: string): Uint8Array => Uint8Array.from(s, (c) => c.charCodeAt(0));
const kindAt = (data: Uint8Array, at: number): string => String.fromCharCode(data[at], data[at + 1], data[at + 2], data[at + 3]);

/** The container of these chunks, in the order given. */
export function write(chunks: readonly Chunk[]): Uint8Array {
  let size = 16;
  for (const [kind, payload] of chunks) {
    if (!KINDS.has(kind)) throw refused(`unknown chunk ${kind}`);
    size += 16 + payload.length + ((16 - (payload.length % 16)) % 16);
  }
  const out = new Uint8Array(size);
  const view = new DataView(out.buffer);
  out.set(ascii(MAGIC), 0);
  view.setUint32(4, VERSION, true);
  view.setUint32(8, chunks.length, true);
  let at = 16;
  for (const [kind, payload] of chunks) {
    out.set(ascii(kind), at);
    view.setBigUint64(at + 4, BigInt(payload.length), true);
    out.set(payload, at + 16);
    at += 16 + payload.length + ((16 - (payload.length % 16)) % 16);
  }
  return out;
}

/** What a reader takes at most, checked before any walk: the container's bytes
 *  (HELD_WIRE_TOO_LARGE) and its chunk count (HELD_WIRE_TOO_MANY_CHUNKS). */
export type Bounds = { maxBytes?: number; maxChunks?: number };

/** Each chunk's ceiling (WIRE § 9): over it, HELD_WIRE_TOO_LARGE. Every ceiling is a multiple of 16 (no padding). */
export const CHUNK_MAX: Readonly<Record<Kind, number>> = {
  SST4: 6 * 1024 * 1024, SLE4: 6 * 1024 * 1024,
  HLAN: 3_000_000, HMST: 3_000_000, HPNT: 3_000_000, HLNS: 3_000_000, HACR: 3_000_000, HTAG: 128,
};

/** A container's total ceiling (WIRE § 9): 16 + Σ (16 + ceiling) over the chunks its count allows — no other constant. */
export function ceiling(kinds: readonly Kind[]): number {
  return kinds.reduce((total, k) => total + 16 + CHUNK_MAX[k], 16);
}

/** An answer's bounds (WIRE § 9): one each of HLAN, SST4, SLE4. */
export const ANSWER_BOUNDS = { maxChunks: 3, maxBytes: ceiling(["HLAN", "SST4", "SLE4"]) } as const;

/** The base64 length of `bytes` bytes: the total checked before decoding. */
export const base64Length = (bytes: number): number => Math.ceil(bytes / 3) * 4;

/** The chunks of a container, in order, in its strict form (no byte after the last chunk); anything else is refused
 *  HELD_NOT_AIMER. */
export function read(data: Uint8Array, bounds: Bounds = {}): Chunk[] {
  if (bounds.maxBytes !== undefined && data.length > bounds.maxBytes) {
    throw new RisenLearningError("HELD_WIRE_TOO_LARGE", `a container of ${data.length} bytes, over ${bounds.maxBytes}`);
  }
  if (data.length < 16 || kindAt(data, 0) !== MAGIC) throw refused("no .aimer container");
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  if (view.getUint32(4, true) !== VERSION) throw refused("container version");
  const n = view.getUint32(8, true);
  if (bounds.maxChunks !== undefined && n > bounds.maxChunks) {
    throw new RisenLearningError("HELD_WIRE_TOO_MANY_CHUNKS", `${n} chunks, over ${bounds.maxChunks}`);
  }
  if (n > Math.floor((data.length - 16) / 16)) throw refused("chunk count over size");
  const seen = new Set<string>();
  const out: Chunk[] = [];
  let at = 16;
  for (let i = 0; i < n; i++) {
    if (at + 16 > data.length) throw refused("truncated chunk header");
    const kind = kindAt(data, at);
    const size = view.getBigUint64(at + 4, true);
    if (!KINDS.has(kind) || view.getUint32(at + 12, true) !== 0) throw refused("unknown chunk or back-reference");
    if (SINGLE.has(kind) && seen.has(kind)) throw refused("repeated chunk");
    seen.add(kind);
    const start = at + 16;
    if (BigInt(start) + size > BigInt(data.length)) throw refused("truncated chunk payload");
    if (size > BigInt(CHUNK_MAX[kind as Kind])) {
      throw new RisenLearningError("HELD_WIRE_TOO_LARGE", `a ${kind} of ${size} bytes, over ${CHUNK_MAX[kind as Kind]}`);
    }
    const end = start + Number(size);
    out.push([kind as Kind, data.slice(start, end)]);
    at = end + ((16 - (Number(size) % 16)) % 16);
  }
  if (at !== data.length) throw refused("bytes after the last chunk");
  return out;
}

/** Does this container name a retired kind (`SBLK`, `SST3`, `SLE3`) among its chunk headers? Headers only, no payload read, never a
 *  refusal: a malformed container answers false and is refused by `read`. */
export function holdsRetired(data: Uint8Array): boolean {
  if (data.length < 16 || kindAt(data, 0) !== MAGIC) return false;
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  const n = view.getUint32(8, true);
  let at = 16;
  for (let i = 0; i < n && at + 16 <= data.length; i++) {
    if (RETIRED_KINDS.includes(kindAt(data, at))) return true;
    const size = view.getBigUint64(at + 4, true);
    if (size > BigInt(data.length)) return false;
    at += 16 + Number(size) + ((16 - (Number(size) % 16)) % 16);
  }
  return false;
}

/** An `HLNS` payload: the token, 0x00, the lane's bytes. */
export function named(token: string, lane: Uint8Array): Uint8Array {
  const t = new TextEncoder().encode(token);
  const out = new Uint8Array(t.length + 1 + lane.length);
  out.set(t, 0);
  out.set(lane, t.length + 1);
  return out;
}

/** The token and lane of an `HLNS` payload. */
export function unnamed(payload: Uint8Array): [string, Uint8Array] {
  const sep = payload.indexOf(0);
  if (sep <= 0) throw refused("malformed lane of the practice");
  return [new TextDecoder().decode(payload.subarray(0, sep)), payload.slice(sep + 1)];
}

// ── base64 (standard, padded), once, by a 256-entry table ─────────────────────────────────────────
const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const DECODE = new Int16Array(256).fill(-1);
for (let i = 0; i < 64; i++) DECODE[ALPHABET.charCodeAt(i)] = i;

export function toBase64(data: Uint8Array): string {
  const parts: string[] = [];
  let line = "";
  for (let i = 0; i < data.length; i += 3) {
    const a = data[i], b = data[i + 1], c = data[i + 2];
    const n = (a << 16) | ((b ?? 0) << 8) | (c ?? 0);
    line += ALPHABET[n >> 18] + ALPHABET[(n >> 12) & 63]
      + (b === undefined ? "=" : ALPHABET[(n >> 6) & 63]) + (c === undefined ? "=" : ALPHABET[n & 63]);
    if (line.length >= 8192) { parts.push(line); line = ""; }
  }
  parts.push(line);
  return parts.join("");
}

/** Strict: padded, the standard alphabet only, at most `HELD_WIRE_MAX_B64` characters; else HELD_NOT_AIMER. `max`:
 *  a tighter bound on the characters, checked first (HELD_WIRE_TOO_LARGE). */
export function fromBase64(text: string, max?: number): Uint8Array {
  if (typeof text === "string" && max !== undefined && text.length > max) {
    throw new RisenLearningError("HELD_WIRE_TOO_LARGE", `a container of ${text.length} base64 characters, over ${max}`);
  }
  if (typeof text !== "string" || text.length % 4 !== 0 || text.length > HELD_WIRE_MAX_B64) throw refused("not a padded base64");
  const pad = text.endsWith("==") ? 2 : text.endsWith("=") ? 1 : 0;
  const out = new Uint8Array((text.length / 4) * 3 - pad);
  const value = (i: number): number => { const c = text.charCodeAt(i); return c > 0xff ? -1 : DECODE[c]; };
  let o = 0;
  for (let i = 0; i < text.length; i += 4) {
    const last = i + 4 === text.length;
    const p2 = last && pad === 2, p3 = last && pad >= 1;
    const v0 = value(i), v1 = value(i + 1), v2 = p2 ? 0 : value(i + 2), v3 = p3 ? 0 : value(i + 3);
    if (v0 < 0 || v1 < 0 || v2 < 0 || v3 < 0) throw refused("not a padded base64");
    const n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
    out[o++] = n >> 16;
    if (!p2) out[o++] = (n >> 8) & 0xff;
    if (!p3) out[o++] = n & 0xff;
  }
  return out;
}
