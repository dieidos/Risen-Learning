// The common base's school (`common_base.ts`): its stand-in engine's school, moved here as it was (the 400-line limit).
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { signedLesson } from "./lesson_key.js";
// ── the school (EDUCATRICE-COEUR-DU-SDK § 8.7): a block the stand-in alone opens, its counter never going back ─────────
/** `DSS4` (school/4-lessons-signed's state), a key's number, the counter (8 bytes, big-endian), then the stand-in's state.
 *  Opaque to the SDK. A day's lesson, `DSL4`, is signed in clear by the test key; the stand-in reads only the state. */
function schoolBlock(counter: number, state: any): string {
  let body = Buffer.from(JSON.stringify(state));
  if (body.length < 28) body = Buffer.concat([body, Buffer.alloc(28 - body.length)]);
  const n = Buffer.alloc(8);
  n.writeBigUInt64BE(BigInt(counter));
  return Buffer.concat([Buffer.from("DSS4", "latin1"), Buffer.from([1]), n, body]).toString("base64");
}

function lessonChunk(counter: number, day: unknown): string {
  return signedLesson(counter, Buffer.from(JSON.stringify(day))).toString("base64"); // school/4-lessons-signed, the test key
}

function schoolState(block: string): [number, any] {
  const raw = Buffer.from(block, "base64");
  return [Number(raw.readBigUInt64BE(5)), JSON.parse(raw.subarray(13).toString("utf8").replace(/\0+$/, ""))];
}

/** The engine's refusal name and the mark of a moment the school decided (the four-term form). */
const SCHOOL_FORM = "SCHOOL_FORM";
const ORIGIN_DECIDED = "⟂decided";

/** A school's gesture: a declaration opens it, a day teaches it, moments ask its advice. */
export function school(req: any): any {
  const empty = { codes: { trail: "silence" }, acts: 0, fingerprint: "p", rectified: [] };
  const receipt = req.receipt;
  if (req.type === "decide" && Array.isArray(receipt) && !req.school) {
    if (receipt.every(Array.isArray)) throw new Error("a day needs the school it teaches");
    return { ...empty, school: schoolBlock(0, { declaration: receipt, learnt: {} }), sealed: true };
  }
  const [counter, state] = schoolState(req.school);
  const actions: number[] = state.declaration[1];
  if (req.type === "decide") {
    // the four-term form: a day's last moment may be one to decide, [seat, traits, allowed, "⟂decided"]
    const last = receipt[receipt.length - 1];
    const asked = receipt.length && last.length === 4 && typeof last[3] === "string" ? last : null;
    const lived: any[] = asked ? receipt.slice(0, -1) : receipt;
    // [traits, allowed, gesture or null], compared as the engine's Decided::is: traits and allowed exact, the gesture if kept
    const decided: Record<string, [number[], number[], number | null]> = (state.decided ??= {});
    const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
    for (const [i, m] of lived.entries()) { // the whole day is checked before anything is taught, naming the first fault
      const [seat, traits, action, allowed, , origin] = m;
      if (origin === ORIGIN_DECIDED) {
        if (lived.slice(0, i).some((b) => b[0] === seat)) return { error: `${SCHOOL_FORM}: moment ${i}: only a seat's first moment of the day was decided before` };
        const kept = decided[String(seat)];
        if (!kept || !same(kept[0], traits) || !same(kept[1], allowed) || (kept[2] !== null && kept[2] !== action)) return { error: `${SCHOOL_FORM}: moment ${i}: a moment decided before is the one this school decided` };
      } else if (String(origin).startsWith("⟂")) return { error: `${SCHOOL_FORM}: moment ${i}: an origin opening with ⟂ is reserved` };
      // a day that seals never observes a seat's last moment; before a moment to decide, it may carry its `to`
      if (!asked && m.length === 7 && !lived.slice(i + 1).some((a) => a[0] === seat)) return { error: `${SCHOOL_FORM}: moment ${i}: a seat's last moment of the day is never observed: no \`to\`` };
    }
    for (const [seat, , action, allowed, reward] of lived) {
      if (!actions.includes(action) || !allowed.every((a: number) => actions.includes(a))) throw new Error("a day speaks the declared Actions only");
      const learnt = (state.learnt[String(seat)] ??= {});
      learnt[String(action)] = (learnt[String(action)] ?? 0) + reward;
    }
    const taught = { lesson: lessonChunk(counter + 1, receipt) }; // every school Decide is one lesson
    if (!asked) {
      state.decided = {}; // a day's end empties what waits, as the engine's live_day does
      return { ...empty, school: schoolBlock(counter + 1, state), ...taught, sealed: true };
    }
    const [seat, traits, allowed, mark] = asked;
    if (mark !== ORIGIN_DECIDED) return { error: `${SCHOOL_FORM}: a governed answer is the game master's` };
    if (!allowed.every((a: number) => actions.includes(a))) throw new Error("a moment speaks the declared Actions only");
    // same state, same move: the best-rewarded allowed Action this seat learnt, else the smallest allowed one
    const known = Object.entries(state.learnt[String(seat)] ?? {}).map(([a, r]) => [Number(a), r as number])
      .filter(([a]) => allowed.includes(a)).sort((x, y) => x[0] - y[0]);
    const gesture = known.length ? known.reduce((best, x) => (x[1] > best[1] ? x : best))[0] : Math.min(...allowed);
    // the mid-day state, as the engine's decide_moment keeps it: the last lived moment if its observe waits (no `to`),
    // played with its gesture; else the moment just decided. Either one is the next call's first, as « ⟂decided »
    const waits = lived.length && lived[lived.length - 1].length === 6 ? lived[lived.length - 1] : null;
    decided[String(seat)] = waits ? [waits[1], waits[3], waits[2]] : [traits, allowed, null];
    return { school: schoolBlock(counter + 1, state), ...taught, advice: [gesture], audit_failed: false, deadline: false };
  }
  if (req.type === "deliberate") {
    const advice = req.fingerprint.map(([seat, , allowed]: [number, number[], number[]]) => {
      const known = Object.entries(state.learnt[String(seat)] ?? {}).map(([a, r]) => [Number(a), r as number])
        .filter(([a, r]) => allowed.includes(a) && r > 0);
      return known.length ? known.reduce((best, x) => (x[1] > best[1] ? x : best))[0] : "silence";
    });
    return { advice, audit_failed: false, deadline: false };
  }
  return empty; // read, or decide without a key: the words of an empty trail
}
