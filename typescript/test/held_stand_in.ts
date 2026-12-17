// the tests' held store — an in-memory secure store and a temporary folder, so no test reaches the real secure store of
// this computer or `~/.risen-learning`. And the held wire (`held-wire/1`) as the door and the engine's boundary play
// it, for the stand-in engines that still speak in byte fields: the request's container unwrapped into them, the
// answer's wrapped back into one container.
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { RisenLearningError } from "../src/browser.js";
import { NodeHeldLanes } from "../src/held_lanes.js";
import { read, unnamed, write, WIRE_BYTES, type Chunk } from "../src/held_wire.js";

export function standInHeld(): NodeHeldLanes {
  let kept: string | null = null;
  return new NodeHeldLanes({ keychain: { get: () => kept, set: (v) => { kept = v; } }, root: mkdtempSync(join(tmpdir(), "rl-held-test-")) });
}

const b64 = (b: Uint8Array) => Buffer.from(b).toString("base64");

/** The request as the engine reads it inside (`trust::respond`): its container's chunks back in its byte fields. A
 *  JSON that carries a byte field itself is refused HELD_NOT_AIMER, as the door refuses it. */
export function legacyOf(req: any, wire: Uint8Array | undefined = req?.[WIRE_BYTES]): any {
  if (["aimer", "school", "master_aimer", "lanes"].some((k) => k in req) || (req.points ?? []).some((p: any) => "aimer" in p)) {
    throw new RisenLearningError("HELD_NOT_AIMER", "a held request's JSON carries a byte field");
  }
  const out: any = { ...req };
  delete out[WIRE_BYTES];
  if (req.held !== true) return out;
  const chunks: Chunk[] = wire ? read(wire) : [];
  if (chunks.some(([k]) => k === "SLE4")) throw new RisenLearningError("SCHOOL_LESSONS_REFUSED", "a lesson chunk never goes down");
  const one = (k: string) => chunks.find(([kind]) => kind === k)?.[1];
  out.aimer = one("HLAN") ? b64(one("HLAN")!) : null;
  if (one("SST4")) out.school = b64(one("SST4")!);
  if (one("HMST")) out.master_aimer = b64(one("HMST")!);
  const points = chunks.filter(([k]) => k === "HPNT");
  if (Array.isArray(req.points)) out.points = req.points.map((p: any, i: number) => ({ ...p, aimer: points[i]?.[1].length ? b64(points[i][1]) : null }));
  const lanes = chunks.filter(([k]) => k === "HLNS").map(([, p]) => unnamed(p));
  if (lanes.length) out.lanes = Object.fromEntries(lanes.map(([t, l]) => [t, b64(l)]));
  return out;
}

/** The engine's answer as the door hands it back: its `aimer`, `school` (the state) and `lesson` moved into one
 *  container. */
export function wireAnswer(answer: any): any {
  if (!answer || typeof answer !== "object") return answer;
  const { aimer, school, lesson, ...rest } = answer;
  const chunks: Chunk[] = [];
  if (typeof aimer === "string" && aimer) chunks.push(["HLAN", Buffer.from(aimer, "base64")]);
  if (typeof school === "string" && school) chunks.push(["SST4", Buffer.from(school, "base64")]);
  if (typeof lesson === "string" && lesson) chunks.push(["SLE4", Buffer.from(lesson, "base64")]);
  if (chunks.length) (rest as any)[WIRE_BYTES] = write(chunks);
  return rest;
}

/** A stand-in for `Client.request` from an engine that speaks in byte fields. */
export function viaWire(engine: (legacy: any) => any): (req: any) => Promise<any> {
  return async (req: any) => wireAnswer(await engine(legacyOf(req)));
}
