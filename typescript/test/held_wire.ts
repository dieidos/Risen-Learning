// The held wire's container (`held-wire/1`) against the reference vectors (`wire_ref.py`, held-wire-v1.json,
// copied under test/fixtures): every case read to its chunks and written back to the same bytes, every refusal named.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { RisenLearningError } from "../src/browser.js";
import { CHUNK_MAX, ceiling, fromBase64, holdsRetired, named, read, toBase64, unnamed, write, type Chunk, type Kind } from "../src/held_wire.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const hex = (b: Uint8Array) => Buffer.from(b).toString("hex");

function refusal(f: () => unknown): string {
  try { f(); return ""; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); }
}

const V = JSON.parse(readFileSync(join(__dirname, "..", "..", "test", "fixtures", "held-wire-v1.json"), "utf8"));
check("the vectors are held-wire/1", V.version === "held-wire/1");

for (const [name, v] of Object.entries<any>(V.read)) {
  const bytes = fromBase64(v.aimer);
  check(`${name}: base64 read as the reference writes it`, toBase64(bytes) === v.aimer && hex(bytes) === Buffer.from(v.aimer, "base64").toString("hex"));
  check(`${name}: read to its chunks`, JSON.stringify(read(bytes).map(([k, p]) => [k, hex(p)])) === JSON.stringify(v.chunks));
  const chunks: Chunk[] = v.chunks.map(([k, p]: [Kind, string]) => [k, Buffer.from(p, "hex")]);
  check(`${name}: written to the same bytes`, toBase64(write(chunks)) === v.aimer);
}
const practice = read(fromBase64(V.read.practice.aimer)).filter(([k]) => k === "HLNS").map(([, p]) => unnamed(p));
check("practice: each HLNS is a token, 0x00, a lane", practice.map(([t]) => t).join() === "tok-a,tok_b"
  && hex(named("tok-a", practice[0][1])) === V.read.practice.chunks[1][1]);

for (const [name, b64] of Object.entries<string>(V.refused)) {
  check(`refused: ${name} → HELD_NOT_AIMER`, refusal(() => read(fromBase64(b64))) === "HELD_NOT_AIMER");
}
const lane = Buffer.from("41494d52000000000000000000000000", "hex");
const one = write([["HLAN", lane]]);
const header = (n: number) => { const b = Buffer.from(one.subarray(0, 16)); b.writeUInt32LE(n, 8); return b; };
check("refused: a chunk count over the size", refusal(() => read(Buffer.concat([header(5), one.subarray(16)]))) === "HELD_NOT_AIMER");
check("refused: a truncated chunk header", refusal(() => read(Buffer.concat([header(2), one.subarray(16), Buffer.alloc(8)]))) === "HELD_NOT_AIMER");
check("refused: a truncated payload", refusal(() => read(one.subarray(0, 40))) === "HELD_NOT_AIMER");
const back = Buffer.from(one); back.writeUInt32LE(1, 16 + 12);
check("refused: a back-reference", refusal(() => read(back)) === "HELD_NOT_AIMER");
check("refused: a repeated SST4, HMST, HTAG", (["SST4", "HMST", "HTAG"] as Kind[]).every((k) =>
  refusal(() => read(write([[k, lane], [k, lane]]))) === "HELD_NOT_AIMER"));
check("SLE4, HPNT, HLNS, HACR repeat", read(write([["SLE4", lane], ["SLE4", lane], ["HPNT", lane], ["HPNT", new Uint8Array(0)], ["HACR", lane], ["HACR", lane]])).length === 6);
check("SBLK is retired: an unknown kind to the reader, refused by the writer, seen by its header alone",
  refusal(() => read(fromBase64(V.refused.sblk_retired))) === "HELD_NOT_AIMER" && refusal(() => write([["SBLK" as Kind, lane]])) === "HELD_NOT_AIMER"
  && holdsRetired(fromBase64(V.refused.sblk_retired)) && !holdsRetired(fromBase64(V.read.school_at_rest.aimer)));
check("refused: a malformed HLNS (no token, no 0x00)", refusal(() => unnamed(Buffer.from("\0abc"))) === "HELD_NOT_AIMER"
  && refusal(() => unnamed(Buffer.from("abc"))) === "HELD_NOT_AIMER");
// the strict form, and the bounds checked before any walk
const atRest = fromBase64(V.read.at_rest.aimer);
check("refused: bytes after the last chunk (strict form)", refusal(() => read(Buffer.concat([atRest, Buffer.alloc(16)]))) === "HELD_NOT_AIMER"
  && refusal(() => read(Buffer.concat([atRest, Buffer.alloc(1)]))) === "HELD_NOT_AIMER");
check("bounded: over its total size, HELD_WIRE_TOO_LARGE, before the magic is even read",
  refusal(() => read(atRest, { maxBytes: atRest.length - 1 })) === "HELD_WIRE_TOO_LARGE"
  && refusal(() => read(Buffer.alloc(64), { maxBytes: 32 })) === "HELD_WIRE_TOO_LARGE" && read(atRest, { maxBytes: atRest.length }).length === 2);
const claims = Buffer.from(header(1_500_000));
check("bounded: over its chunk count, HELD_WIRE_TOO_MANY_CHUNKS, before any walk",
  refusal(() => read(claims, { maxChunks: 3 })) === "HELD_WIRE_TOO_MANY_CHUNKS" && refusal(() => read(atRest, { maxChunks: 1 })) === "HELD_WIRE_TOO_MANY_CHUNKS"
  && read(atRest, { maxChunks: 2 }).length === 2);
check("WIRE § 9: the total is 16 + Σ (16 + ceiling), no other constant",
  ceiling(["SST4", "SLE4", "HLAN"]) === 16 + (16 + 6291456) * 2 + 16 + 3_000_000 && ceiling(["HLAN", "HTAG"]) === 16 + 16 + 3_000_000 + 16 + 128
  && Object.values(CHUNK_MAX).every((c) => c % 16 === 0));
check("WIRE § 9: a chunk over its own ceiling is HELD_WIRE_TOO_LARGE, within the total",
  refusal(() => read(write([["HTAG", Buffer.alloc(144)]]))) === "HELD_WIRE_TOO_LARGE" && read(write([["HTAG", Buffer.alloc(128)]])).length === 1);
check("WIRE § 9: the total checked on the base64 length, before decoding", refusal(() => fromBase64("A".repeat(1 << 20), 1024)) === "HELD_WIRE_TOO_LARGE"
  && refusal(() => fromBase64("!".repeat(1 << 20), 1024)) === "HELD_WIRE_TOO_LARGE" && hex(fromBase64(V.read.trail.aimer, V.read.trail.aimer.length)).length > 0);
check("refused: JSON in place of the container", refusal(() => read(Buffer.from('{"aimer": null}'))) === "HELD_NOT_AIMER");
check("refused: base64 unpadded, or out of the alphabet", ["QUlNUg", "QUlN-g==", "QU=N", "QUlNUgMAAAAĀ"].every((b) =>
  refusal(() => fromBase64(b)) === "HELD_NOT_AIMER"));
const big = Buffer.alloc(100_003, 0xa5);
check("base64 of every length, as Node writes it", [0, 1, 2, 3, 4, 5, 100_003].every((n) => {
  const b = big.subarray(0, n);
  return toBase64(b) === b.toString("base64") && hex(fromBase64(b.toString("base64"))) === b.toString("hex");
}));

for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
const passed = checks.filter(([, ok]) => ok).length;
console.log(`\n${passed}/${checks.length} checks passed`);
process.exit(passed === checks.length ? 0 : 1);
