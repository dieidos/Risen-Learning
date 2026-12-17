// The trail suite's second generation (`trail.ts`), moved here as it was (the 400-line limit): its checks run in
// trail.js, in the same place and order.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { Client } from "../src/client.js";
import type { Moment, School } from "../src/browser.js";
import { standInHeld, wireAnswer } from "./held_stand_in.js";
import { read as readWire, WIRE_BYTES } from "../src/held_wire.js";

export async function secondGeneration(check: (n: string, ok: unknown) => void, code: (p: () => Promise<unknown> | unknown) => Promise<string>,
                                       block: (n: number) => string, lessonOf: (n: number) => string): Promise<void> {
  // the second generation (Banc Créatures, /12): a school's declaration or day refused with its status
  // (`SCHOOL_RATE` 429, `SCHOOL_BUSY` 409) is thrown by its name, nothing kept; a new school beside a living one keeps
  // its own block, never over the other's
  const held = standInHeld();
  const g = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: held });
  const states: Record<string, number> = {};
  let refuse: Record<string, unknown> | null = null;
  const sent: any[] = [];
  (g as any).write = async (req: any) => {
    sent.push(req);
    if (refuse) { const r = refuse; refuse = null; return { seq: 1, answer: r }; }
    const n = req.trail in states ? states[req.trail] + 1 : 0;
    states[req.trail] = n;
    const w = wireAnswer({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(n),
      ...(n > 0 ? { lesson: lessonOf(n) } : {}) }) as any;
    const { [WIRE_BYTES]: bytes, ...json } = w;
    return { seq: 1, answer: json, [WIRE_BYTES]: bytes };
  };
  const declaration: School = { axes: ["food", "near", "ground"], actions: [2, 5, 9], seats: 2 };
  const day: Moment[] = [{ seat: 0, traits: [0.5, -1, 1], action: 5, allowed: [2, 5, 9], reward: 1, origin: "lived" }];
  const a = g.trail("g-school-a"), c = g.trail("g-school-c");
  await a.write({ outcome: declaration });
  await a.write({ outcome: day });
  refuse = { refused: "SCHOOL_RATE", status: 429 };
  check("second generation: a declaration refused SCHOOL_RATE (429) is thrown by its name",
    (await code(() => c.write({ outcome: declaration }))) === "SCHOOL_RATE");
  await c.write({ outcome: declaration });
  await c.write({ outcome: day });
  refuse = { refused: "SCHOOL_BUSY", status: 409 };
  check("second generation: a day refused SCHOOL_BUSY (409) is thrown by its name",
    (await code(() => a.write({ outcome: day }))) === "SCHOOL_BUSY");
  await a.write({ outcome: day });
  const blockOf = (r: any) => { const w = readWire(r?.[WIRE_BYTES] ?? r?.aimer_bytes ?? new Uint8Array()); return w.length ? Buffer.from(w[0][1]).toString("base64") : null; };
  check("second generation: the new school's first day carries its own block, the living one's its own",
    blockOf(sent[4]) === block(0) && blockOf(sent[6]) === block(1));
}
