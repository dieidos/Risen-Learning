// The data scientists' door: its parameters, no Verb, no Idea, on the wire and held.
// The door is a stand-in, as in the Python test (`test_trail.py`).
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readdirSync, readFileSync } from "node:fs";
import { createHmac } from "node:crypto";
import { join } from "node:path";
import { PARAMETERS, RisenLearningError, type Ask, type Moment, type School } from "../src/browser.js";
import { Client } from "../src/client.js";
import { standInHeld, viaWire } from "./held_stand_in.js";
import { read as readWire, WIRE_BYTES } from "../src/held_wire.js";
import { secondGeneration } from "./trail_r1.js";
import { lessonsSigned } from "./trail_sst4.js";
import { signedLesson, useTestLessonKey } from "./lesson_key.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const tagOf = (aimer: string) => createHmac("sha256", "engine-held-lane-v1").update(aimer).digest("hex");
const WORDS = { codes: { results: "to_see" }, acts: 1, fingerprint: "p" };

async function code(p: () => Promise<unknown> | unknown): Promise<string> {
  try { await p(); return ""; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); }
}

async function main() {
  const parameters = Object.values(PARAMETERS).flat() as string[];
  check("twelve parameters in five gestures, none a Verb, an Idea or a colour",
    parameters.length === 12 && Object.keys(PARAMETERS).length === 5
    && !parameters.some((k) => ["verb_id", "idea", "action", "colour"].includes(k)));

  // a client with no context: a trail is personal all the same (S8), held here; `asked` is what crossed, less the held bytes
  const lane = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "vectors-v1.json"), "utf8")).trust_lane;
  const aimer = Buffer.from(lane.aimer_hex, "hex").toString("base64");
  const asked: any[] = [];
  let implicit = true;
  const c = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
  (c as any).request = viaWire(async (req: any) => {
    implicit &&= req.context === "personal";
    const { held: _h, aimer: _a, tag: _t, context: _c, ...crossed } = req;
    asked.push(crossed);
    if (req.type === "write" || (req.type === "decide" && req.erratum)) return { ...WORDS, aimer, tag: tagOf(aimer) };
    if (req.type === "decide" && req.receipt) return { valid: true };
    if (req.type === "decide") return { state: "served", receipt: { version: 4 }, public: "k" };
    if (req.type === "deliberate") return { state: "served" };
    if (req.add || (req.drop && req.drop.length)) return { ...WORDS, after: { results: "sure" } };
    return WORDS;
  });
  const trail = c.trail("isolating-prover");
  await trail.write({ outcome: 1, confidence: 1 });
  await trail.read();
  const w: any = await trail.read({ hypothesis: [1, -1], omissions: [0, 1, 2] });
  const state = await trail.deliberate({ fingerprint: "f", acts: 2 });
  const r = await trail.decide();
  const v = await trail.decide({ receipt: { version: 4 } });
  await trail.decide({ erratum: [4, -1] });
  check("write", JSON.stringify(asked[0]) === JSON.stringify({ type: "write", trail: "isolating-prover", outcome: 1, confidence: 1 }));
  check("read with a hypothesis less its omissions", JSON.stringify(asked[2]) === JSON.stringify(
    { type: "read", trail: "isolating-prover", drop: [0, 1, 2], add: [{ outcome: 1 }, { outcome: -1 }] }) && w.after.results === "sure");
  check("deliberate", state === "served" && asked[3].type === "deliberate" && asked[3].fingerprint === "f" && asked[3].acts === 2);
  check("decide: the receipt, then that receipt verified", r.receipt.version === 4 && v.valid === true && asked[4].type === "decide"
    && JSON.stringify(asked[5]) === JSON.stringify({ type: "decide", receipt: { version: 4 } }));
  check("decide: an erratum names a rank and the right outcome",
    JSON.stringify(asked[6]) === JSON.stringify({ type: "decide", trail: "isolating-prover", erratum: { rank: 4, outcome: -1 } }));
  check("no request names a Verb, an Idea or a token", asked.every((q) => !("verb_id" in q) && !("idea" in q) && !("token" in q)));

  const before = asked.length;
  const refused = await Promise.all([
    code(() => trail.write({ outcome: 2 as any })), code(() => trail.write({ outcome: 1, confidence: 1.5 })),
    code(() => trail.read({ hypothesis: [3] })), code(() => trail.decide({ erratum: [-1, 1] })),
    code(() => trail.decide({ receipt: {}, erratum: [0, 1] })), code(() => c.trail("")),
  ]);
  check("a malformed gesture is refused before the door", refused.every((x) => x === "INVALID_REQUEST") && asked.length === before);
  check("a trail is personal without a context: its context implicit, held and forgotten here",
    c.context === undefined && implicit && (await trail.forget()) === 1);

  const held = standInHeld();
  const sent: any[] = [];
  const p = new Client("t", "http://127.0.0.1:1", { context: "personal", session: "notes", post: null, heldLanes: held });
  (p as any).request = viaWire(async (req: any) => {
    sent.push({ ...req });
    let acts = req.aimer ? Buffer.from(req.aimer, "base64").toString() : "";
    if (req.type === "write" || (req.type === "decide" && req.erratum)) {
      acts += `o:${req.erratum ? req.erratum.outcome : req.outcome};`;
      const aimer = Buffer.from(acts).toString("base64");
      return { ...WORDS, acts: acts.split(";").length - 1, aimer, tag: tagOf(aimer) };
    }
    return { ...WORDS, acts: acts.split(";").length - 1 };
  });
  const mine = p.trail("alice-trail");
  await mine.write({ outcome: 1 });
  const second: any = await mine.write({ outcome: -1 });
  const third: any = await mine.decide({ erratum: [0, -1] });
  const last = sent.at(-1);
  check("a personal trail is held here, without a Verb or an Idea", second.acts === 2 && third.acts === 3 && last.held === true
    && last.trail === "alice-trail" && !("verb_id" in last) && !("idea" in last) && !("aimer" in third));
  const root = (held as any).root("http://127.0.0.1:1"); // another door than ai.dieidos.io: its own folder
  check("one file, named by no one", readdirSync(root).filter((f) => f.endsWith(".lane")).length === 1
    && !readdirSync(root).some((f) => f.includes("alice")));
  check("forgotten here", (await mine.forget()) === 1 && (await mine.forget()) === 0);
  check("the table needs no context: forgotten, no act left", (await trail.read()).toRecords().length === 0);

  // question 19: the table is read here, from the held bytes, by the shared core; nothing is sent
  const q = new Client("t", "http://127.0.0.1:1", { context: "personal", session: "notes", post: null, heldLanes: held });
  let crossed = 0;
  (q as any).request = viaWire(async () => { crossed += 1; return { ...WORDS, aimer, tag: tagOf(aimer) }; });
  const bob = q.trail("bob-trail");
  check("a trail not held yet has no acts", (await bob.read()).toRecords().length === 0);
  await bob.write({ outcome: 1 });
  const before19 = crossed;
  const reading = await bob.read();
  const table = reading.toRecords() as any[];
  check("the table is read here, rank by rank, the outcomes the trace's", crossed === before19 + 1 && reading.acts === 1
    && reading.toCsv().startsWith("# trail-table/1\r\nrank,outcome,confidence,rectifies\r\n")
    && table.length === lane.trace_rows.length && table.every((t, i) => t.rank === i && t.outcome === lane.trace_rows[i][3])
    && Object.keys(table[0]).sort().join() === "confidence,outcome,rank,rectifies");
  check("bytes that are no trace are refused by name", (await code(() => mine.write({ outcome: 1 }).then(() => mine.read()))) === "TABLE_UNREAD");

  // a school (EDUCATRICE-COEUR-DU-SDK § 8.7): opened by a declaration, taught by a day, asked for advice; its block kept
  const schoolSent: any[] = [];
  // a school block as the engine gives it (§ 8.9): the prefix, a key's number, the counter, then opaque bytes
  // school/4-lessons-signed: the state's plain prefix `DSS4`, a key's number, the counter, then opaque bytes; a lesson,
  // `DSL4`, signed in clear by the test key, which this process alone puts in place of the pinned list (-)
  const part = (prefix: string, n: number, body = "a school, sealed") => { const c = Buffer.alloc(8); c.writeBigUInt64BE(BigInt(n));
    return Buffer.concat([Buffer.from(prefix, "latin1"), Buffer.from([1]), c, Buffer.from(body.repeat(3))]).toString("base64"); };
  const block = (n: number) => part("DSS4", n);
  const lessonOf = (n: number) => signedLesson(n).toString("base64");
  useTestLessonKey();
  const isDay = (req: any) => req.type === "decide" && Array.isArray(req.receipt) && req.receipt.every(Array.isArray);
  const counters: Record<string, number> = {}; // per trail, as the engine counts a school's lessons
  const s = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
  const schoolCrossed: any[] = []; // the JSON and its container, as they crossed
  const schoolEngine = viaWire(async (req: any) => {
    schoolSent.push(req);
    if (req.type === "deliberate") return { advice: [9, "silence"], audit_failed: false, deadline: false };
    const n = counters[req.trail] = (counters[req.trail] ?? -1) + 1;
    return { codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(n), ...(isDay(req) ? { lesson: lessonOf(n) } : {}) };
  });
  (s as any).request = async (req: any) => { schoolCrossed.push(req); return schoolEngine(req); };
  const school = s.trail("my-school");
  const DECL: School = { axes: ["food", "near", "ground"], actions: [2, 5, 9], seats: 2 };
  const WIRE_DECL = [["food", "near", "ground"], [2, 5, 9], 2, "own", "known"];
  const lived = (seat: number, traits: number[], action: number, allowed: number[], reward: number, more: Partial<Moment> = {}): Moment =>
    ({ seat, traits, action, allowed, reward, origin: "lived", ...more });
  const ask = (seat: number, traits: number[], allowed: number[], more: Partial<Ask> = {}): Ask => ({ seat, traits, allowed, ...more });
  const opened: any = await school.write({ outcome: DECL });
  await school.write({ outcome: [lived(0, [0.5, -1, 1], 5, [2, 5, 9], 1), lived(1, [0, 1, 1], 9, [5, 9], 0)] });
  const advice = await school.deliberate({ acts: [ask(0, [0.5, 0.5, 1], [2, 5, 9]), ask(1, [0, 1, 1], [5, 9])] });
  check("write(outcome: School) opens a school on a new trail, its block kept and not handed back",
    opened.acts === 0 && !("school" in opened) && schoolSent[0].aimer === null && !("school" in schoolSent[0])
    && JSON.stringify(schoolSent[0].receipt) === JSON.stringify(WIRE_DECL));
  check("the wire is today's: a day is lived moments, the advice asked moments",
    JSON.stringify(schoolSent[1].receipt) === JSON.stringify([[0, [0.5, -1, 1], 5, [2, 5, 9], 1, "lived"], [1, [0, 1, 1], 9, [5, 9], 0, "lived"]])
    && JSON.stringify(schoolSent[2].fingerprint) === JSON.stringify([[0, [0.5, 0.5, 1], [2, 5, 9]], [1, [0, 1, 1], [5, 9]]]));
  check("the block goes with the day and the advice", schoolSent[1].school === block(0) && !("school_tag" in schoolSent[1])
    && schoolSent[2].school === block(1) && schoolSent[1].receipt.length === 2 && !("acts" in schoolSent[2]));
  check("held-wire/1: the state crosses as one SST4, never in the JSON; a declaration carries no container",
    schoolCrossed[0][WIRE_BYTES] === undefined && schoolCrossed.slice(1, 3).every((r) => !("school" in r) && !("aimer" in r)
      && readWire(r[WIRE_BYTES]).map(([k]) => k).join() === "SST4"
      && Buffer.from(readWire(r[WIRE_BYTES])[0][1]).toString("base64") === block(schoolCrossed.indexOf(r) - 1)));
  counters["my-school"] = -1; // its next block is block(0), older than the one kept
  check("an older block is never kept over a newer one",
    (await code(() => school.write({ outcome: [lived(0, [0.5, -1, 1], 5, [2, 5, 9], 1)] }))) === "SCHOOL_BLOCK_RECOILED");
  counters["my-school"] = 4; // and then block(5)

  // § 8.9, one block (question 13: no traversal): advice carries the kept school block and nothing else
  const tSent: any[] = [];
  let tCounter = 0;
  const t = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
  (t as any).request = viaWire(async (req: any) => {
    tSent.push(req);
    if (req.type === "deliberate") return { advice: [5], audit_failed: false, deadline: false };
    const n = tCounter++;
    return { codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(n), ...(isDay(req) ? { lesson: lessonOf(n) } : {}) };
  });
  const ts = t.trail("my-school");
  const tAsk = { acts: [ask(0, [0.5, 0.5, 1], [2, 5, 9])] };
  await ts.write({ outcome: DECL });
  await ts.deliberate(tAsk);
  await ts.write({ outcome: [lived(0, [0.5, -1, 1], 5, [2, 5, 9], 1)] });
  await ts.deliberate(tAsk);
  check("advice carries the school block alone, and no traversal ever crosses",
    tSent[1].school === block(0) && tSent[3].school === block(1) && tSent.every((r) => !("traverse" in r)));
  check("advice: an Action, or null for a silence, per moment", JSON.stringify(advice.advice) === JSON.stringify([9, null])
    && advice.audit_failed === false && advice.deadline === false);
  for (const [everywhere, advising] of [[false, "known"], [true, "any"]] as const) {
    const sent = schoolSent.length;
    await s.trail(`declared-${advising}`).write({ outcome: { axes: ["a"], actions: [2], adviseEverywhere: everywhere } });
    check(`a School advising everywhere=${everywhere} is sent "${advising}"`,
      JSON.stringify(schoolSent[sent]?.receipt) === JSON.stringify([["a"], [2], 1, "own", advising]));
  }
  {
    const sent = schoolSent.length;
    await s.trail("declared-shared").write({ outcome: { axes: ["a"], actions: [2], seats: 3, sharedReward: true } });
    check('a School whose seats share their reward is sent "shared"',
      JSON.stringify(schoolSent[sent]?.receipt) === JSON.stringify([["a"], [2], 3, "shared", "known"]));
  }
  const schoolSentBefore = schoolSent.length;
  const one = lived(0, [0.5], 2, [2], 1);
  const refusals: [string, () => Promise<unknown>][] = [
    ["a fingerprint that is not a text", () => school.deliberate({ fingerprint: [[0, [0.5], [2]]] as any })],
    ["acts that are neither a number with a fingerprint nor a list of Ask", () => school.deliberate({ fingerprint: "p", acts: [ask(0, [0.5], [2])] as any })],
    ["no Ask to advise", () => school.deliberate({ acts: [] })],
    ["1 921 Ask", () => school.deliberate({ acts: Array(1921).fill(ask(0, [0.5], [2])) })],
    ["a trait out of [-1, 1]", () => school.deliberate({ acts: [ask(0, [1.5], [2])] })],
    ["an allowed Action out of 1 to 12", () => school.deliberate({ acts: [ask(0, [0.5], [0])] })],
    ["a Moment where an Ask is awaited", () => school.deliberate({ acts: [one as any] })],
    ["an Ask to advise carrying lived moments", () => school.deliberate({ acts: [ask(0, [0.5], [2], { lived: [one] })] })],
    ["601 moments of a day", () => school.write({ outcome: Array(601).fill(one) })],
    ["a School with a confidence", () => school.write({ outcome: DECL, confidence: 0.5 })],
    ["a School whose reward is neither own nor shared", () => school.write({ outcome: { axes: ["a"], actions: [2], sharedReward: "everyone" as any } })],
    ["a School advising neither known nor everywhere", () => school.write({ outcome: { axes: ["a"], actions: [2], adviseEverywhere: "maybe" as any } })],
    ["a School with no axis", () => school.write({ outcome: { axes: [], actions: [2] } })],
    ["a School with no seat", () => school.write({ outcome: { axes: ["a"], actions: [2], seats: 0 } })],
    ["a lived Action out of 1 to 12", () => school.write({ outcome: [lived(0, [0.5], 13, [2], 1)] })],
    ["an Ask where a lived moment is awaited", () => school.write({ outcome: [ask(0, [0.5], [2]) as any] })],
    ["an origin opening with ⟂", () => school.write({ outcome: [lived(0, [0.5], 2, [2], 1, { origin: "⟂decided" })] })],
    ["decided with an origin", () => school.write({ outcome: [lived(0, [0.5], 2, [2], 1, { decided: true })] })],
    ["neither an origin nor decided", () => school.write({ outcome: [lived(0, [0.5], 2, [2], 1, { origin: "" })] })],
    ["a towards out of [-1, 1]", () => school.write({ outcome: [lived(0, [0.5], 2, [2], 1, { towards: [1.5] })] })],
    ["a moment to decide that is a Moment", () => school.decide({ moment: one as any })],
    ["a moment to decide with an Action out of 1 to 12", () => school.decide({ moment: ask(0, [0.5], [13]) })],
    ["a moment to decide with a trait out of [-1, 1]", () => school.decide({ moment: ask(0, [1.5], [2]) })],
    ["a moment to decide governed by a text", () => school.decide({ moment: ask(0, [0.5], [2], { governed: "yes" as any }) })],
    ["600 lived moments and the one to decide", () => school.decide({ moment: ask(0, [0.5], [2], { lived: Array(600).fill(one) }) })],
    ["a moment and an erratum together", () => school.decide({ moment: ask(0, [0.5], [2]), erratum: [0, 1] })],
    ["a school's declaration given to decide", () => school.decide({ receipt: [["a"], [2], 1, "own"] as any })],
  ];
  for (const bad of [2, [], [5, 2], [2, 2], [0, 2], [2, 13]]) {
    refusals.push([`a School's Actions ${JSON.stringify(bad)}`, () => school.write({ outcome: { axes: ["a"], actions: bad as any } })]);
  }
  for (const [what, call] of refusals) check(`${what}: refused here`, (await code(call)) === "INVALID_REQUEST");
  check("nothing malformed crossed", schoolSent.length === schoolSentBefore);
  for (const [governed, mark, said, given] of [[false, "⟂decided", [5], [5]], [true, "⟂governed", ["silence"], [null]]] as const) {
    const mSent: any[] = [];
    let mCounter = 0;
    const m = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
    (m as any).request = viaWire(async (req: any) => {
      mSent.push(req);
      const n = mCounter++;
      const asked = isDay(req) && req.receipt[req.receipt.length - 1].length === 4;
      return { ...(asked ? { advice: said, audit_failed: false, deadline: false } : { codes: { trail: "silence" }, acts: 0, print: "p" }),
               school: block(n), ...(isDay(req) ? { lesson: lessonOf(n) } : {}) };
    });
    const ms = m.trail("my-school");
    await ms.write({ outcome: DECL });
    const answer = await ms.decide({ moment: ask(0, [0.25, 0.75, 0.5], [2, 5], { governed, lived: [lived(0, [0.5, -1, 1], 5, [2, 5, 9], 1, { towards: [0.5, 0.5, 1] })] }) });
    await ms.write({ outcome: [lived(0, [0.5, -1, 1], 5, [2, 5, 9], 1)] });
    check(`decide(moment), governed=${governed}: the lived moments then [seat, traits, allowed, "${mark}"]; its advice, one case; its block kept`,
      JSON.stringify(answer.advice) === JSON.stringify(given) && answer.audit_failed === false && answer.deadline === false
      && !("school" in answer)
      && JSON.stringify(mSent[1].receipt) === JSON.stringify([[0, [0.5, -1, 1], 5, [2, 5, 9], 1, "lived", [0.5, 0.5, 1]], [0, [0.25, 0.75, 0.5], [2, 5], mark]])
      && mSent[1].school === block(0) && mSent[2].school === block(1));
  }
  {
    const dSent: any[] = [];
    const d = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
    let dCounter = 0;
    (d as any).request = viaWire(async (req: any) => { dSent.push(req); const n = dCounter++;
      return { codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(n), ...(isDay(req) ? { lesson: lessonOf(n) } : {}) }; });
    const ds = d.trail("my-school");
    await ds.write({ outcome: DECL });
    await ds.write({ outcome: [lived(0, [0.5], 2, [2], -1, { origin: undefined, decided: true, towards: [0.25] })] });
    check('a Moment decided: true is sent with the origin "⟂decided"',
      JSON.stringify(dSent[1].receipt) === JSON.stringify([[0, [0.5], 2, [2], -1, "⟂decided", [0.25]]]));
  }
  for (const bad of [[0], [13], [5, 99], ["maybe"], [], [3], [2, 2]]) {
    const u = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: standInHeld() });
    (u as any).request = viaWire(async (req: any) => req.type === "deliberate" ? { advice: bad, audit_failed: false, deadline: false }
      : { codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(0) });
    const us = u.trail("my-school");
    await us.write({ outcome: DECL });
    check(`advice ${JSON.stringify(bad)} out of the Actions is refused by name`,
      (await code(() => us.deliberate({ acts: [ask(0, [0.5], [2, 5, 9])] }))) === "ENGINE");
  }

  await lessonsSigned(check, code, part, block, lessonOf); // trail_sst4.ts: school/4-lessons-signed

  await secondGeneration(check, code, block, lessonOf); // trail_r1.ts

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
