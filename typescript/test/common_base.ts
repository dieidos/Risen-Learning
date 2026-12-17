// The common base, upstream of the Hello Worlds (`hello_dev_shop.ts`, `hello_dev_accounts.ts`, `hello_dts_iris.ts`,
// `hello_dts_har.ts`, these two through `door_steps.ts`), as in Python (`python/common_base.py`): the stand-ins, put in place
// by `stand_in_run.ts` under the tests alone. No engine to build, no network, no real keychain: the SDK is played as a
// newcomer plays it, in seconds. How a developer's scene prints is written in `dev_steps.ts`, with no stand-in.
//
// Stood in, and only these: the wire (`AsyncClient.prototype.call`), the OAuth server (`oauth.discover`,
// `oauth.deviceLogin`), the at-rest secret (`NodeHeldLanes.prototype.key`; the keyring is refused by no-real-keychain).
// Everything else is the SDK as it ships: `AsyncClient.login`, `AsyncClient.trail`, `request`, the held lanes (the real at-rest
// encryption of the core), the trail's table read by the core from the held bytes, the school's block kept beside it.
//
// The stand-in engine keeps nothing. It writes a real `.aimer` container so that `trail.read()` reads it as the
// engine's; its words, fingerprints, receipts and advice are NOT the engine's. Its receipt is the one the engine signed in the
// public vectors, checked here the way the public verifier checks it.
import "./no-real-keychain.js"; // first: no journey reaches the real secure store
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, createHmac, createPublicKey, timingSafeEqual, verify as edVerify } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { AsyncClient, TOOLS } from "../src/index.js";
import { NodeHeldLanes } from "../src/held_lanes.js";
import * as oauth from "../src/oauth.js";
import { fromBase64, WIRE_BYTES } from "../src/held_wire.js";
import { legacyOf, wireAnswer } from "./held_stand_in.js";
import { school } from "./common_school.js";
import { useTestLessonKey } from "./lesson_key.js";

/** The public vectors: a receipt the engine signed, and its public key. The stand-in serves it as a trail's receipt. */
export const VECTORS = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "vectors-v2.json"), "utf8"));
const KEY = "stand-in-engine";
/** The engine's `graph` lane for the silo proof, played by the stand-in on the developer's own space. */
export class SiloEngine {
  readonly context = "personal";
  readonly asked: any[] = [];
  async request(req: any): Promise<any> {
    this.asked.push(req);
    return graph(req);
  }
}

/** Every tool the wire was asked for, in order: what crossed, never the engine's answers. */
export const WIRE: string[] = [];
/** Every request that crossed, as the door read it. */
export const ASKED: any[] = [];

type Act = [number, number, number]; // outcome, confidence, mark

/** `.aimer` v3: the header, then one TRCE chunk of rows (one world value: the confidence; the action: the mark; the
 *  reward: the outcome), as `core/src/trace.rs` reads it. */
export function container(acts: Act[]): Buffer {
  const payload = Buffer.alloc(16 + 12 * acts.length);
  payload.writeUInt32LE(acts.length, 0);
  payload.writeUInt32LE(1, 8);
  acts.forEach(([o, c, m], i) => {
    payload.writeFloatLE(c, 16 + 12 * i);
    payload.writeUInt32LE(m, 20 + 12 * i);
    payload.writeFloatLE(o, 24 + 12 * i);
  });
  const chunk = Buffer.alloc(16);
  chunk.write("TRCE", 0, "latin1");
  chunk.writeBigUInt64LE(BigInt(payload.length), 4);
  const header = Buffer.alloc(16);
  header.write("AIMR", 0, "latin1");
  header.writeUInt32LE(3, 4);
  header.writeUInt32LE(1, 8);
  return Buffer.concat([header, chunk, payload, Buffer.alloc((16 - (payload.length % 16)) % 16)]);
}

function actsOf(aimer: string | null | undefined): Act[] {
  if (!aimer) return [];
  const data = Buffer.from(aimer, "base64");
  const n = data.readUInt32LE(32);
  return Array.from({ length: n }, (_, i) =>
    [Math.round(data.readFloatLE(56 + 12 * i)), data.readFloatLE(48 + 12 * i), data.readUInt32LE(52 + 12 * i)] as Act);
}

const words = (outcomes: number[]) => ({ trail: outcomes.some((o) => o === 1) ? "sure" : "silence" });
export const printOf = (outcomes: number[]) => createHash("sha256").update(JSON.stringify(outcomes)).digest("hex");
const tagged = (aimer: string) => createHmac("sha256", KEY).update(aimer).digest("hex");
/** The outcomes that count: every act no later act rectifies (mark = rank + 1). */
const counted = (acts: Act[]) => acts.filter((_, i) => !acts.some(([, , m]) => m === i + 1)).map(([o]) => o);

// ── the receipt, checked as the public verifier checks it (SPEC-receipts § 2, § 5) ───────────────────
const u32 = (v: number) => { const b = Buffer.alloc(4); b.writeUInt32LE(v >>> 0); return b; };
const f32 = (v: number) => { const b = Buffer.alloc(4); b.writeFloatLE(v); return b; };

/** The v5 or v6 sealed message (the signer by its version's own name, alone), then its Ed25519 seal. */
export function verifyReceipt(r: any, publicKey: Buffer): { verified: boolean } {
  const [signer, other] = r.version === 6 ? ["signer_id", "kid"] : ["kid", "signer_id"];
  if ((r.version !== 5 && r.version !== 6) || other in r) return { verified: false };
  const parts: Buffer[] = [u32(r.version)];
  for (const x of [r[signer], r.kind, r.structure]) parts.push(Buffer.from(String(x), "utf8"), Buffer.from([0]));
  parts.push(f32(r.tolerance), u32((r.signature ?? []).length), ...(r.signature ?? []).map(f32), u32((r.lesson ?? []).length));
  for (const [ctx, middle, outcome] of r.lesson ?? []) parts.push(u32(ctx.length), ...ctx.map(f32), u32(middle), f32(outcome));
  const act = r.act_digests;
  if (act) parts.push(Buffer.from("CAPA"), Buffer.from(act.capa, "hex"), Buffer.from("TRCE"), Buffer.from(act.trace, "hex"));
  else parts.push(Buffer.from("NACT"));
  const key = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), publicKey]), format: "der", type: "spki" });
  return { verified: edVerify(null, Buffer.concat(parts), key, Buffer.from(r.seal, "hex")) };
}

export function engine(req: any): any {
  const kind = req.type;
  const { aimer: _a, tag: _t, school: _s, lesson: _l, ...crossed } = req;
  ASKED.push(crossed);
  if (kind === "decide" && req.receipt && !Array.isArray(req.receipt)) { // checked under the public key
    const verdict = verifyReceipt(req.receipt, Buffer.from(VECTORS.public_key_hex, "hex"));
    return { verified: verdict.verified, signer_is_engine_in_service: true,
      reason: verdict.verified ? "the seal holds: sealed by the engine of this service, not altered" : "the seal does not hold: this receipt was altered", // the door's two sentences
      signer_id: req.receipt.signer_id };
  }
  if (kind === "graph") return graph(req); // the silo proof: reachability in memory, nothing kept
  if (!(req.held === true && req.context === "personal" && req.trail)) throw new Error(`not a held trail: ${JSON.stringify(crossed)}`);
  if (["verb_id", "idea", "token"].some((k) => k in req)) throw new Error("a trail names no Verb, no Idea");
  if (req.school || (kind === "decide" && Array.isArray(req.receipt))) return school(req);
  const acts = actsOf(req.aimer);
  if (req.aimer && !timingSafeEqual(Buffer.from(req.tag), Buffer.from(tagged(req.aimer)))) throw new Error("seal broken");
  const sealed = (next: Act[], more: object = {}) => {
    const aimer = container(next).toString("base64");
    const kept = counted(next);
    return { codes: words(kept), acts: next.length, fingerprint: printOf(kept), aimer, tag: tagged(aimer), ...more };
  };
  if (kind === "write") return sealed([...acts, [req.outcome, req.confidence ?? 1, 0]]);
  if (kind === "decide" && req.erratum) {
    const { rank, outcome } = req.erratum;
    if (!(rank >= 0 && rank < acts.length)) throw new Error("an erratum names an act that exists");
    // the act stays written and visible; the rectifying act points at it (mark = rank + 1) and counts at the end
    // `rectified` says every rank rectified so far, in the order sealed, as the engine does
    return sealed([...acts, [outcome, 1, rank + 1]], { rectified: [...acts.filter((a: number[]) => a[2]).map((a: number[]) => a[2] - 1), rank] });
  }
  if (kind === "read" && ("drop" in req || "add" in req)) {
    const kept = counted(acts).filter((_, i) => !(req.drop ?? []).includes(i)).concat((req.add ?? []).map((a: any) => a.outcome));
    return { codes: words(counted(acts)), after: words(kept), emerged: [], acts: acts.length, fingerprint: printOf(counted(acts)) };
  }
  if (kind === "read") return { codes: words(counted(acts)), acts: acts.length, fingerprint: printOf(counted(acts)) };
  if (kind === "deliberate") { // the fingerprint of the trail, or of its first `acts` acts
    const upto = req.acts === undefined ? acts : acts.slice(0, req.acts);
    return { state: req.fingerprint === printOf(counted(upto)) ? "confronted" : "not-confronted" };
  }
  if (kind === "decide") return { state: "served", public: VECTORS.public_key_hex, receipt: VECTORS.receipt_v6_act };
  throw new Error(`unexpected request ${kind} (${acts.length} acts)`);
}

/** The engine's `graph` lane, as `graph.rs` answers: each never-reached node, `sure` when nothing reaches it, `to_see`
 *  when only deduced edges do, `raised_hand` when a walked edge does. */
export function graph(req: any): any {
  const deduced = new Set<number>(req.deduced);
  const reached = (walk: (i: number) => boolean) => {
    const out = new Set<number>(req.entries), next = new Map<number, number[]>();
    req.edges.forEach(([a, b]: number[], i: number) => { if (walk(i)) next.set(a, [...(next.get(a) ?? []), b]); });
    const todo = [...out];
    while (todo.length) for (const m of next.get(todo.pop()!) ?? []) if (!out.has(m)) { out.add(m); todo.push(m); }
    return out;
  };
  const walked = reached((i) => !deduced.has(i)), every = reached(() => true);
  const word = (u: number) => (walked.has(u) ? "raised_hand" : every.has(u) ? "to_see" : "sure");
  return { ref: req.ref, verdicts: req.unreached.map((u: number) => ({ node: u, word: word(u) })) };
}

/** Put the stand-ins in place; call once, before the first `AsyncClient.login()`. */
export function install(): void {
  // the stand-in engine signs with the test key: here, in the gesture that sets the stand-ins, never at import, so a
  // journey played through the real door keeps the pinned list
  useTestLessonKey();
  (AsyncClient.prototype as any).call = async function (tool: string, args: Record<string, unknown>) {
    WIRE.push(tool);
    if (tool !== TOOLS.write) throw new Error(`unexpected tool ${tool}`);
    // held-wire/1: the door and the engine's boundary — the container beside the JSON, the answer's bytes in one too
    const req = JSON.parse(String(args.content));
    const answer = wireAnswer(engine(legacyOf(req, typeof args.aimer === "string" ? fromBase64(args.aimer) : undefined)));
    const bytes = answer?.[WIRE_BYTES];
    if (bytes) delete answer[WIRE_BYTES];
    return { ok: true, ack: { seq: 1 }, answer, ...(bytes ? { [WIRE_BYTES]: bytes } : {}) };
  };
  NodeHeldLanes.prototype.key = () => "11".repeat(32);
  (oauth as any).discover = async (url: string) => ({ token_endpoint: `${url}/token`, resource: url });
  (oauth as any).deviceLogin = async (meta: any, say: (line: string) => void = () => {}, clientId?: string) => {
    say("(stand-in) open the dieidos page and type the code shown: here, nobody has to");
    return { access: "stand-in", refresh: "r", clientId: clientId ?? "", tokenEndpoint: meta.token_endpoint, resource: meta.resource };
  };
}

export const CLEAR_MARKS = ["AIMR", "DSS4", "DSL4", Buffer.from("DSS4").toString("base64").slice(0, 4)];
