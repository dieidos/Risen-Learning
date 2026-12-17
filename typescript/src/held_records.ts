// What a held file keeps (held-wire/1), moved out of held_lanes.ts (its length) and unchanged: a trail's
// bytes and seal, or a school's sealed state and its signed lessons; the container read and written; the school's
// formats, the retired ones refused by their own name. `held_lanes.ts` keeps the files, their lock and the secure store,
// and re-exports the three public names of this module.

import { createPublicKey, verify as verifySignature } from "node:crypto";
import { RisenLearningError } from "./browser.js";
import { ANSWER_BOUNDS, ceiling, CHUNK_MAX, holdsRetired, read as readWire, write as writeWire, WIRE_BYTES, type Bounds, type Chunk } from "./held_wire.js";

// A lane with a Verb keeps its names (`seal` … `erratum`); a trail speaks the four gestures.
/** What a held file keeps: a trail's bytes and seal, or a school's sealed state and its lesson chunks (rank 1 … n). */
export type Kept = { lane?: Uint8Array; tag?: string; state?: Uint8Array; lessons?: Uint8Array[] };
/** What to do with a held file kept before held-wire/1: said with its refusal. */
const REKEEP = "erase this path (`erase` / `forget`) and seal it again: nothing was sent";
/** What to do with a school of a retired format (`DSB2`, `SBLK`; `SST3`, `SLE3`): said with its refusal. */
const REDECLARE = "erase this school (`forget`) and declare it again: nothing was sent";
const latin1 = (b: Uint8Array): string => Buffer.from(b.buffer, b.byteOffset, b.byteLength).toString("latin1");
const prefixOf = (b: Uint8Array): string => latin1(b.subarray(0, 4));

/** A school (school/4-lessons-signed): its sealed state "DSS4" — a plain prefix, a key's number, a counter of 8 bytes
 *  big-endian, then what only the engine opens — and its lessons "DSL4", signed in clear (`verifiedLesson`). "DSB2",
 *  "DSS3" and "DSL3" are the retired formats, refused by their own name (-). */
const STATE_PREFIX = "DSS4";
const LESSON_PREFIX = "DSL4";
const RETIRED_PREFIXES: readonly string[] = ["DSB2", "DSS3", "DSL3"];
const isRetired = (b: Uint8Array): boolean => b.length >= 4 && RETIRED_PREFIXES.includes(prefixOf(b));
const SCHOOL_MIN_BYTES = 4 + 1 + 8 + 12 + 16;
/** The engine's ceiling on a school's state (6 MiB), checked before anything is decoded. */
const SCHOOL_MAX_BYTES = CHUNK_MAX.SST4;
/** A held file's bounds, before any walk: a school's SST4 and n SLE4, n its counter read on the state's header (the
 *  first chunk's payload, `DSS4` at 32, the counter at 37); otherwise a trail's HLAN and HTAG. */
function restBounds(plain: Uint8Array): Bounds {
  const raw = Buffer.from(plain.buffer, plain.byteOffset, plain.byteLength);
  if (raw.length >= 32 + 13 && raw.subarray(16, 20).toString("latin1") === "SST4" && raw.subarray(32, 36).toString("latin1") === STATE_PREFIX) {
    const n = raw.readBigUInt64BE(32 + 5);
    const lessons = n > 0xffffffffn ? 0xffffffff : Number(n); // the header's count is a u32: no school holds more
    return { maxChunks: 1 + lessons, maxBytes: ceiling(["SST4"]) + lessons * (16 + CHUNK_MAX.SLE4) };
  }
  return { maxChunks: 2, maxBytes: ceiling(["HLAN", "HTAG"]) };
}

/** The service's public keys of signed school lessons (`school/4-lessons-signed`), by `kid`: pinned here, never asked of
 *  the door. Empty until the service's key is laid down; empty, every lesson is refused SCHOOL_KEY_UNKNOWN (it fails
 *  closed, and the publication refuses it). Nothing adds or replaces a key: no environment variable, file, setting,
 *  argument or door's answer. */
export const SCHOOL_LESSON_KEYS: Readonly<Record<number, string>> = Object.freeze({ 1: "2c751613c394a22f8ec22cac4d6e0cb8a2d2097353242e0b126b6e96f2768131" });
/** the one in-process point where a test replaces the pinned keys; never exported by the index. */
let lessonKeysForTests: Readonly<Record<number, string>> | undefined;
/** For the tests that cross the public client: replace the pinned lesson keys in this process; `undefined`
 *  restores them. Not for any other use. @internal */
export function replaceLessonKeysForTests(keys: Readonly<Record<number, string>> | undefined): void {
  lessonKeysForTests = keys === undefined ? undefined : Object.freeze({ ...keys });
}
const lessonKeys = (): Readonly<Record<number, string>> => lessonKeysForTests ?? SCHOOL_LESSON_KEYS;
const LESSON_CONTRACT = "school/4-lessons-signed";
const LESSON_SIGNED_DOMAIN = "v4-school-lesson";
/** A signed lesson's header: "DSL4", kid, rank (8), binding (32), the clear's length (4). */
const LESSON_HEADER = 4 + 1 + 8 + 32 + 4;
const SIGNATURE_BYTES = 64;
/** An Ed25519 public key's DER header (SubjectPublicKeyInfo): the 32 raw bytes follow it. */
const ED25519_SPKI = Buffer.from("302a300506032b6570032100", "hex");

/** A signed lesson checked before it is kept: its shape, its signature under the
 *  pinned key of its kid, its rank against the counter of the state that came with it; its binding is given back, for
 *  the caller to compare with the lessons already kept. Any failure is SCHOOL_BLOCK_REFUSED, an unknown kid
 *  SCHOOL_KEY_UNKNOWN, a former format SCHOOL_FORMAT_RETIRED. Node's `crypto.verify` is not dalek's `verify_strict`
 *  on the edge cases (small-order keys, non-canonical points): with keys pinned here, the gap has no effect. */
export function verifiedLesson(lesson: Uint8Array, rank: bigint, keys: Readonly<Record<number, string>> = SCHOOL_LESSON_KEYS): Buffer {
  const raw = Buffer.from(lesson.buffer, lesson.byteOffset, lesson.byteLength);
  const refused = () => new RisenLearningError("SCHOOL_BLOCK_REFUSED", "the school's lesson does not hold: nothing kept");
  if (isRetired(raw)) throw retired();
  if (raw.length < LESSON_HEADER + SIGNATURE_BYTES || prefixOf(raw) !== "DSL4") throw refused();
  const kid = raw[4];
  const key = keys[kid];
  if (key === undefined) throw new RisenLearningError("SCHOOL_KEY_UNKNOWN", `the school's lesson is signed by key ${kid}, which this SDK does not hold: nothing kept`);
  if (raw.length !== LESSON_HEADER + raw.readUInt32BE(4 + 1 + 8 + 32) + SIGNATURE_BYTES || raw.readBigUInt64BE(5) !== rank) throw refused();
  const body = raw.subarray(0, raw.length - SIGNATURE_BYTES);
  const contract = Buffer.from(LESSON_CONTRACT, "utf8");
  const length = Buffer.alloc(4);
  length.writeUInt32BE(contract.length);
  const signed = Buffer.concat([Buffer.from(LESSON_SIGNED_DOMAIN, "utf8"), length, contract, body]);
  const publicKey = createPublicKey({ key: Buffer.concat([ED25519_SPKI, Buffer.from(key, "hex")]), format: "der", type: "spki" });
  if (!verifySignature(null, signed, publicKey, raw.subarray(raw.length - SIGNATURE_BYTES))) throw refused();
  return Buffer.from(raw.subarray(4 + 1 + 8, 4 + 1 + 8 + 32));
}

function retired(): RisenLearningError {
  return new RisenLearningError("SCHOOL_FORMAT_RETIRED", `this school is of a retired format (DSB2, DSS3, DSL3): ${REDECLARE}`);
}

/** One sealed part of a school, its prefix checked (a retired block by its own name, before anything else). */
function schoolPart(part: Uint8Array | undefined, prefix: string): Buffer {
  const raw = part === undefined ? Buffer.alloc(0) : Buffer.from(part.buffer, part.byteOffset, part.byteLength);
  if (isRetired(raw)) throw retired();
  if (raw.length < SCHOOL_MIN_BYTES || (prefix === STATE_PREFIX && raw.length > SCHOOL_MAX_BYTES) || prefixOf(raw) !== prefix) {
    throw new RisenLearningError("HELD_SEAL_UNTAGGED", `the engine's answer carries no school ${prefix === STATE_PREFIX ? "state" : "lesson chunk"}: nothing kept`);
  }
  return raw;
}

/** A school's counter, read on its state's header (the layout of DSB2): 0 at its declaration, one more for each day
 *  lived. The state stays opaque; only its counter is read, so that an older state is never kept over a newer one. */
export function schoolCounter(state: Uint8Array | undefined): bigint {
  return schoolPart(state, STATE_PREFIX).readBigUInt64BE(5);
}

/** The at-rest file's content: the container itself; JSON (a file from before held-wire/1) is refused by name, a school
 *  of the retired format by its own. */
export function keptOf(plain: Uint8Array): Kept {
  if (plain.length >= 4 && prefixOf(plain) === "DSB2") throw retired();
  let json = true;
  try { JSON.parse(Buffer.from(plain).toString("utf8")); } catch { json = false; }
  if (json) throw new RisenLearningError("HELD_NOT_AIMER", `this held path was kept as JSON, before held-wire/1: ${REKEEP}`);
  if (holdsRetired(plain)) throw retired();
  let chunks: Chunk[];
  try { chunks = readWire(plain, restBounds(plain)); } catch (e) {
    if (e instanceof RisenLearningError && e.code !== "HELD_NOT_AIMER") throw e; // a bound, by its own name
    throw new RisenLearningError("HELD_NOT_AIMER", `this held path is no .aimer container (${(e as Error).message}): ${REKEEP}`);
  }
  const kinds = chunks.map(([k]) => k);
  if (kinds[0] === "SST4" && kinds.slice(1).every((k) => k === "SLE4")) {
    for (const [, payload] of chunks) if (isRetired(payload)) throw retired();
    if (prefixOf(chunks[0][1]) === STATE_PREFIX && chunks.slice(1).every(([, p]) => prefixOf(p) === LESSON_PREFIX)) {
      return { state: chunks[0][1], lessons: chunks.slice(1).map(([, p]) => p) };
    }
  }
  const tag = chunks[1]?.[1];
  if (kinds.join() === "HLAN,HTAG" && chunks[0][1].length > 0 && tag.length > 0 && /^[0-9a-f]+$/i.test(latin1(tag))) {
    return { lane: chunks[0][1], tag: latin1(tag) };
  }
  throw new RisenLearningError("HELD_NOT_AIMER", `this held path holds neither a trail and its seal nor a school (${kinds.join() || "nothing"}): ${REKEEP}`);
}

/** The at-rest container of what is kept. */
export function containerOf(record: Kept): Uint8Array {
  if (record.state !== undefined) return writeWire([["SST4", record.state], ...(record.lessons ?? []).map((l): Chunk => ["SLE4", l])]);
  if (!record.lane?.length || !record.tag) throw new RisenLearningError("HELD_SEAL_UNTAGGED", "no bytes or no seal: nothing kept");
  return writeWire([["HLAN", record.lane], ["HTAG", Buffer.from(record.tag, "latin1")]]);
}

/** The bytes of an answer (held-wire/1), the JSON carrying none: HLAN; a school's new SST4, and with a Decide alone its
 *  new SLE4 (one); nothing else. */
export function answered(answer: any, deciding: boolean): { lane?: Uint8Array; state?: Uint8Array; lesson?: Uint8Array } {
  if (answer && typeof answer === "object" && ["aimer", "school", "lesson"].some((k) => typeof answer[k] === "string")) {
    throw new RisenLearningError("HELD_NOT_AIMER", "the engine's answer carries its bytes as JSON, not as .aimer: nothing kept");
  }
  const bytes: unknown = answer?.[WIRE_BYTES];
  if (bytes === undefined) return {};
  if (!(bytes instanceof Uint8Array)) throw new RisenLearningError("HELD_NOT_AIMER", "the answer's bytes are no container");
  const out: { lane?: Uint8Array; state?: Uint8Array; lesson?: Uint8Array } = {};
  for (const [kind, payload] of readWire(bytes, ANSWER_BOUNDS)) {
    if (kind === "HLAN") out.lane = payload;
    else if (kind === "SST4") out.state = payload;
    else if (kind === "SLE4" && deciding && out.lesson === undefined) out.lesson = payload;
    else throw new RisenLearningError("HELD_NOT_AIMER", `this answer carries no ${kind}${kind === "SLE4" ? " (a lesson chunk comes with a Decide, one)" : ""}: nothing kept`);
  }
  if (out.lesson !== undefined && out.state === undefined) {
    throw new RisenLearningError("HELD_NOT_AIMER", "a lesson chunk comes with its school's new state: nothing kept");
  }
  return out;
}

/** The answer as shown: without its seal and its bytes. */
export function shownOf(answer: any): any {
  if (!answer || typeof answer !== "object") return answer;
  const { aimer: _a, tag: _t, school: _s, lesson: _l, ...shown } = answer;
  delete (shown as any)[WIRE_BYTES];
  return shown;
}

/** -, C2 and P4 — a Decide's new lesson, checked before anything is kept, in this order: a retired
 *  format by its name; its shape and Ed25519 signature under the pinned key, its rank equal to the counter of the
 *  state of the same answer (`verifiedLesson`); its binding equal to the one in the header of the lessons already kept
 *  for this school. Any failure: SCHOOL_BLOCK_REFUSED (or its own name), nothing kept. */
function verified(lesson: Uint8Array, counter: bigint, kept: readonly Uint8Array[]): void {
  if (isRetired(lesson)) throw retired();
  const binding = verifiedLesson(lesson, counter, lessonKeys());
  const first = kept[0];
  if (first !== undefined && !Buffer.from(first.subarray(13, 45)).equals(binding)) {
    throw new RisenLearningError("SCHOOL_BLOCK_REFUSED", "the lesson belongs to another school: nothing kept");
  }
}

/** What is kept of a school after an answer, recomposed here: the state replaced, a Decide's new lesson, verified and
 *  appended at the end; the state's counter never goes back (§ 8.9), and it counts the lessons (lesson i is
 *  born at counter i) — the Python SDK's refusals, to the letter. */
export function keptSchool(record: Kept | null, state: Uint8Array, lesson: Uint8Array | undefined): Kept {
  const counter = schoolCounter(state);
  const old = record?.state !== undefined ? record : null;
  if (old !== null && counter < schoolCounter(old.state)) {
    throw new RisenLearningError("SCHOOL_BLOCK_RECOILED", "the engine's state is older than the one kept: nothing kept");
  }
  if (lesson !== undefined) verified(lesson, counter, old?.lessons ?? []);
  const lessons = [...(old?.lessons ?? []), ...(lesson === undefined ? [] : [lesson])];
  if (counter !== BigInt(lessons.length)) {
    throw new RisenLearningError("HELD_NOT_AIMER", "the school's counter and its lessons disagree: nothing kept");
  }
  return { state, lessons };
}
