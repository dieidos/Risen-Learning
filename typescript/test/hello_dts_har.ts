// Review simulated activity data and verify the receipt (the Python journey
// `python/hello_dts_har.py`, in TypeScript). A school recognises a person's activities and hands back what it does not
// know; a trail keeps what was decided from it.
//
//     node dist/test/hello_dts_har.js                      through the door https://ai.dieidos.io: you sign in with Google or Microsoft
//     node dist/test/stand_in_run.js hello_dts_har.js      the same journey against the stand-in door of the tests
//
//     floor har          the twelve traits of a window; a short day; on the wire
//     floor school       the school speaks or stays silent; each day it spoke becomes a piece, fingerprinted
//     floor decides      the school chooses an Action; the move played comes back with what followed it
//     floor first hand   each day checked against the published labels: write(outcome, confidence)
//     floor second hand  decide(): the trail sealed, its receipt kept
//     floor third hand   read(omissions), read(hypothesis): « what if », nothing written; deliberate(fingerprint, acts);
//                        decide(erratum): the second producer's days taken up, nothing erased
//     floor return       another client reads the trail again: the same word, count and fingerprint
//     floor + 4          the administration parameters: token, session, trail, endpoint
//     floor receipts     decide(receipt): it holds, an altered copy does not; the acts held here are the recomputed ones
//     floor +            refusals before the wire, the encrypted file, forget
//
// The twelve parameters, on HAR. Run by hand, it goes through the real door to the engine, as all of the SDK does, and falls
// back on nothing; under the tests, the stand-in of `common_base.ts` plays the door, with no network. Its windows are made here and close on purpose, not HAR windows: what the school says on them does not measure how right it is on HAR. The full run, on the published dataset and the service, is
// `python examples/har_trail.py all "path/to/UCI HAR Dataset" OUT` (DATA-SCIENTISTS.md).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as base from "./door_steps.js"; // the steps, and the door they go through
import { AsyncClient, type Ask, type Moment } from "../src/index.js";

/** The labels published with the seven windows: walking (1), and the last window walking upstairs (2). */
const PUBLISHED = [1, 1, 1, 1, 1, 1, 2];
const FIRST_DAY = [0, 1, 2]; // the person answers three windows: the school speaks only near what it was taught
const DAYS = [[3, 4], [5, 6]]; // then two days of two windows, near the first day's
const ALLOWED = [1, 2, 3]; // the moving activities: walking, upstairs, downstairs
const ORIGIN = "har"; // one neutral origin: never a person's number nor a window's row
/** Window k+1 followed the choice on k (its `to`); window k+2 is the lived one sent next, window k+3 its `to` when a
 * choice follows (the engine keeps the choice itself only when the lived window before it is observed); the next
 * choice is on k+4. The last session asks nothing more: its lived window is the day's last, never observed, no `to`. */
const SESSIONS = [0, 4, 8, 12, 16];
const LABELS: Record<number, number> = { 0: 1, 2: 1, 4: 1, 6: 1, 8: 2, 10: 1, 12: 1, 14: 1, 16: 1, 18: 1 };
/** On the stand-in, the wrong choices of the five sessions (measured; the engine says its own). */
const STAND_IN_ERRORS = 1;

// UCI HAR's twelve traits (python/examples/har_data.py reads the dataset; here, windows made up on this machine)
const HAR_TRAITS = ["grav_x", "grav_y", "grav_z", "acc_std_x", "acc_std_y", "acc_std_z", "gyr_std_x", "gyr_std_y",
  "gyr_std_z", "acc_mag_std", "gdir_x", "gdir_y"];

/** The twelve traits of one window: 128 samples × 9 signals (body acc x y z, gyro x y z, total acc x y z). */
function harTraits(w: number[][]): number[] {
  const mean = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;
  const std = (v: number[]) => { const m = mean(v); return Math.sqrt(mean(v.map((x) => (x - m) ** 2))); };
  const log = (v: number) => Math.log(v + 1e-4);
  const col = (i: number) => w.map((s) => s[i]);
  const g = [6, 7, 8].map((i) => mean(col(i)));
  const n = Math.hypot(...g);
  const norm = w.map((s) => Math.hypot(s[0], s[1], s[2]));
  return [...g, ...[0, 1, 2, 3, 4, 5].map((i) => log(std(col(i)))), log(std(norm)), g[0] / n, g[1] / n];
}

const same = (a: unknown, b: unknown) => assert.deepEqual(JSON.parse(JSON.stringify(a)), b);

// ── the checks of python/examples/har_trail.py, same logic: published files only, no service ──────────────────────
const ALTERED_AT_MOST = 10; // the second producer claims the first ten days

const sha256 = (data: Buffer | string) => createHash("sha256").update(data).digest("hex");
const demoLabels = PUBLISHED.join("\n") + "\n";
const expectedHash = sha256(demoLabels);

/** Verify the seven simulated labels before using them to judge a prediction. */
function labels(folder: string): number[] {
  let data: Buffer;
  try {
    data = readFileSync(join(folder, "train", "y_train.txt"));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") throw new Error("HAR_MISSING: y_train.txt");
    throw error;
  }
  if (sha256(data) !== expectedHash) throw new Error("HAR_ALTERED: y_train.txt");
  return data.toString("utf8").trim().split(/\s+/).map(Number);
}

/** Day number -> its checks, each true if it holds: one per window the school spoke on, then the fingerprint. */
function checks(folder: string, out: string, altered = false): Map<number, boolean[]> {
  const published = labels(folder);
  const summary: { day_number: number; file: string; sha256: string }[] = JSON.parse(readFileSync(join(out, "pieces.json"), "utf8"));
  const days = altered ? summary.slice(0, ALTERED_AT_MOST) : summary;
  const result = new Map<number, boolean[]>();
  for (const row of days) {
    let data: Buffer | string = readFileSync(join(out, "pieces", row.file));
    const piece = JSON.parse(data.toString("utf8"));
    if (altered) { // the second producer: the first activity said, changed
      const k = piece.said.findIndex((a: unknown) => a !== null);
      piece.said[k] = (piece.said[k] % 6) + 1;
      data = JSON.stringify(piece);
    }
    const held = piece.said.map((a: number | null, i: number) => [a, piece.lines[i]] as const)
      .filter(([a]: readonly [number | null, number]) => a !== null)
      .map(([a, line]: readonly [number | null, number]) => a === published[line]);
    result.set(row.day_number, [...held, sha256(data) === row.sha256]);
  }
  return result;
}

const outcome = (held: boolean[]): -1 | 1 => (held.every(Boolean) ? 1 : -1);
const confidence = (held: boolean[]) => held.filter(Boolean).length / held.length;
/** A confidence as the service keeps it: a 32-bit float. */
const f32 = (x: number) => Math.fround(x);

/** Twelve traits of a moving window, made here: no person's window (the stand-in reads only the Action numbers). */
const window = (k: number): number[] => new Array(12).fill(Math.round(0.01 * k * 100) / 100);

/** Twelve traits made here, not a HAR window, a small step apart on purpose: the school speaks only near what it was
 * taught. What it says on them does not measure how right it is on HAR: `examples/har_trail.py all` does. */
const near = (k: number): number[] => Array.from({ length: 12 }, (_, i) => Math.round((((i * 5) % 12) - 5.5) * 100 + k) / 1000);

async function journey(): Promise<number> {
  if (await base.receiptHandoff("har")) return 0;
  const lanes = base.lanes();
  console.log("Hello, data scientist world, on HAR — simulated movements. UCI HAR measurements are a separate study.");
  base.tell("the twelve traits' names once, then numbers: traits of windows made on this machine, no person's "
    + "window; your outcomes and confidences.", 44);
  const rl = await base.signIn("notebook");
  const names = Object.fromEntries(["har", "har-days", "har-second-producer", "har-school", "har-decides", "ci-trail", "other"]
    .map((n) => [n, base.runName(n)]));
  const advice = (a: number | null) => a === null || ALLOWED.includes(a); // on the real door: an Action, or silence (null)
  const folder = mkdtempSync(join(tmpdir(), "hello-dts-har-"));
  mkdirSync(join(folder, "train"));
  const out = join(folder, "out");
  mkdirSync(join(out, "pieces"), { recursive: true });
  const days = rl.trail(names["har-days"]), second = rl.trail(names["har-second-producer"]);
  const state: Record<string, any> = {};

  console.log("\nfloor har (recognise an activity: a phone at the waist, twelve traits, six Actions)");
  const phone = rl.trail(names["har"]);
  const harState: { lie?: number[]; stand?: number[]; walk?: number[] } = {};

  await base.step("the twelve traits of a window: where gravity points, how much the body moves", () => {
    const still = (axis: number) => Array.from({ length: 128 }, () => { const s = new Array(9).fill(0); s[axis] = 1; return s; });
    const walking = still(6).map((s, k) => s.map((v, i) => (i < 6 ? v + 0.3 * Math.sin(k * (i + 1)) : v)));
    const scaled = (w: number[][]) => harTraits(w).map((v) => Math.min(1, Math.max(-1, Math.round((v / 10) * 1e6) / 1e6)));
    [harState.lie, harState.stand, harState.walk] = [scaled(still(8)), scaled(still(6)), scaled(walking)];
    assert.ok([harState.lie, harState.stand, harState.walk].every((t) => t.length === 12));
  });

  await base.step("demo labels: refuse a missing file or a changed label of the same size before scoring", () => {
    const file = join(folder, "train", "y_train.txt");
    assert.throws(() => labels(folder), /HAR_MISSING/);
    writeFileSync(file, "2" + demoLabels.slice(1));
    assert.throws(() => labels(folder), /HAR_ALTERED/);
    writeFileSync(file, demoLabels);
    assert.deepEqual(labels(folder), PUBLISHED);
  });

  await base.step("a short day: compare walking advice before and after a labelled example", async () => {
    const allowed = [1, 2, 3, 4, 5, 6];
    const lived = (traits: number[], action: number) => ({ seat: 0, traits, action, allowed, reward: 1.0, origin: "har" });
    await phone.write({ outcome: { axes: HAR_TRAITS, actions: allowed } });
    await phone.write({ outcome: [lived(harState.lie!, 6), lived(harState.stand!, 5)] });
    const before = (await phone.deliberate({ acts: [{ seat: 0, traits: harState.walk!, allowed: [1, 2, 3] }] })).advice;
    if (base.STAND_IN) same(before, [null]); else assert.ok(before.length === 1 && advice(before[0]));
    await phone.write({ outcome: [lived(harState.walk!, 1)] }); // the person's answer, taught
    const after = (await phone.deliberate({ acts: [{ seat: 0, traits: harState.walk!, allowed: [1, 2, 3] }] })).advice;
    if (base.STAND_IN) same(after, [1]); else assert.ok(after.length === 1 && advice(after[0]));
    console.log(`    walking: before ${before[0] ?? "Silence"}, after ${after[0] ?? "Silence"} (${base.door()} advice)`);
  });

  await base.step("on the wire: the twelve traits' names once, then numbers; no person, no window's row, one origin", () => {
    const lessons = base.ASKED.map((r) => r.receipt)
      .filter((r) => Array.isArray(r) && r.length > 0 && r.every((m: any) => Array.isArray(m) && m.length === 6 && m[1].length === 12))
      .flat();
    assert.ok(lessons.length === 3 && lessons.every((m: any[]) => m[5] === "har"));
    const sent = JSON.stringify(base.ASKED);
    assert.equal(HAR_TRAITS.reduce((n, name) => n + sent.split(`"${name}"`).length - 1, 0), 12, "each trait's name, once");
  });

  console.log("\nfloor school (it speaks, or hands the window back)");

  const SCHOOL = { axes: Array.from({ length: 12 }, (_, i) => `t${i}`), actions: [1, 2, 3, 4, 5, 6] };
  const ask = (traits: number[], more: { lived?: Moment[] } = {}): Ask => ({ seat: 0, traits, allowed: ALLOWED, ...more });

  await base.step("write({ outcome: School }): the declaration opens the school", async () => {
    const school = state.school = rl.trail(names["har-school"]);
    await school.write({ outcome: SCHOOL });
  });

  await base.step("deliberate({ acts: [Ask] }): silence on the first day; the person's answers are taught", async () => {
    const school = state.school;
    const first = state.asked = (await school.deliberate({ acts: FIRST_DAY.map((k) => ask(near(k))) })).advice;
    if (base.STAND_IN) assert.deepEqual(first, [null, null, null]); else assert.ok(first.every(advice));
    await school.write({ outcome: FIRST_DAY.map((k) => ({ seat: 0, traits: near(k), action: PUBLISHED[k], allowed: ALLOWED, reward: 1.0, origin: ORIGIN })) });
  });

  await base.step("the next days it speaks; each day it spoke is a piece, its sha256 in pieces.json", async () => {
    const summary = [];
    let silent = 0;
    for (const [i, lines] of DAYS.entries()) {
      const n = i + 1;
      const given = (await state.school.deliberate({ acts: lines.map((k) => ask(near(k))) })).advice;
      if (base.STAND_IN) assert.deepEqual(given, [1, 1], "walking, as taught"); else assert.ok(given.every(advice));
      const said = given.map((a: unknown) => (ALLOWED.includes(a as number) ? a : null)); // a silence is no word: never judged
      silent += said.filter((a: unknown) => a === null).length;
      if (said.every((a: unknown) => a === null)) continue; // a silent day is no piece
      const data = JSON.stringify({ day: n, lines, said });
      const file = `day_${String(n).padStart(3, "0")}.json`;
      writeFileSync(join(out, "pieces", file), data);
      summary.push({ day_number: n, file, sha256: sha256(data) });
    }
    writeFileSync(join(out, "pieces.json"), JSON.stringify(summary));
    console.log(`    asked the person ${state.asked.filter((a: unknown) => a === null).length} times, then answered alone (${base.door()} advice); silent on ${silent} of ${DAYS.flat().length} windows`);
    assert.ok(summary.length, "the school stayed silent on every window: nothing to judge");
    assert.equal(await state.school.forget(), 1);
  });

  console.log("\nfloor school decides (it chooses an Action; the move played comes back)");

  await base.step("decide({ moment: Ask }): the school chooses an Action", async () => {
    const school = state.decides = rl.trail(names["har-decides"]);
    await school.write({ outcome: SCHOOL });
    const chosen = (await school.decide({ moment: ask(window(0)) })).advice;
    assert.ok(chosen.length === 1 && ALLOWED.includes(chosen[0])); // one Action, nothing else
    state.chosen = { 0: chosen[0] };
  });

  await base.step("each session, the move played comes back with what followed it (towards), then the next window to choose on", async () => {
    const school = state.decides, chosen: Record<number, number> = state.chosen, marks: string[] = [];
    let errors = 0;
    for (const k of SESSIONS) {
      const a = chosen[k];
      const r = a === LABELS[k] ? 1 : -1; // the move played is its own
      if (r < 0) errors += 1;
      const next = SESSIONS.includes(k + 4);
      const lived: Moment[] = [{ seat: 0, traits: window(k), action: a, allowed: ALLOWED, reward: r, decided: true, towards: window(k + 1) }, // what followed k
        { seat: 0, traits: window(k + 2), action: LABELS[k + 2], allowed: ALLOWED, reward: 1.0, origin: ORIGIN, ...(next ? { towards: window(k + 3) } : {}) }];
      if (next) { // the next window to choose on
        const answer = await school.decide({ moment: ask(window(k + 4), { lived }) });
        assert.equal(answer.advice.length, 1);
        chosen[k + 4] = answer.advice[0];
        assert.ok(ALLOWED.includes(chosen[k + 4]));
      } else await school.write({ outcome: lived });
      marks.push(String(r));
    }
    if (base.STAND_IN) assert.equal(errors, STAND_IN_ERRORS);
    console.log(`    ${SESSIONS.length} sessions: ${marks.join(" ")}   (1 right, -1 wrong)`);
    console.log(`    ${errors} wrong of ${SESSIONS.length} (${base.door()} advice)`);
    console.log("    each choice is scored against the label published for its own window, not against what came next");
  });

  await base.step("a moment returned that is not the one decided, or towards on the last lived moment: refused by name", async () => {
    const school = state.decides;
    await school.decide({ moment: ask(window(20)) });
    const decided = (k: number, to: number): Moment => ({ seat: 0, traits: window(k), action: 1, allowed: ALLOWED, reward: 0.0, decided: true, towards: window(to) });
    const tries: [Moment[], string][] = [
      [[decided(21, 22), { seat: 0, traits: window(22), action: 1, allowed: ALLOWED, reward: 1.0, origin: ORIGIN }], "is the one this school decided"],
      [[decided(20, 21), { seat: 0, traits: window(22), action: 1, allowed: ALLOWED, reward: 1.0, origin: ORIGIN, towards: window(23) }], "no `to`"],
    ];
    for (const [day, says] of tries) {
      let said = "";
      try { await school.write({ outcome: day }); } catch (e: any) { said = String(e?.message ?? e); }
      assert.ok(said.includes("SCHOOL_FORM") && said.includes(says), said || "not refused");
      assert.ok(!said.includes(String(window(21)[0])) && !said.includes(String(window(23)[0]))); // nothing sent is quoted
    }
    assert.equal(await school.forget(), 1);
  });

  console.log("\nfloor first hand (produce, then seal)");

  await base.step("check the recorded predictions against the simulated labels locally", () => {
    state.checks = checks(folder, out);
    if (base.STAND_IN) assert.deepEqual([...state.checks], [[1, [true, true, true]], [2, [true, false, true]]]);
    state.altered = checks(folder, out, true);
    assert.ok([...state.altered.values()].every((h: boolean[]) => outcome(h) === -1), "a changed piece is refused");
  });

  await base.step("write(outcome, confidence): one act per day, on the person's trail and on the second producer's", async () => {
    for (const [trail, held] of [[days, state.checks], [second, state.altered]] as const) {
      for (const h of held.values()) await trail.write({ outcome: outcome(h), confidence: confidence(h) });
    }
    assert.deepEqual([(await days.read()).acts, (await second.read()).acts], [2, 2]);
  });

  console.log("\nfloor second hand (receive, test, transmit)");

  await base.step("decide(): the trail sealed; its receipt is kept in a file of yours, no credential in it", async () => {
    const taken = await days.decide();
    state.receipt = taken.receipt;
    writeFileSync(join(out, "receipt.json"), JSON.stringify({ receipt: taken.receipt }));
    assert.ok(taken.receipt && typeof taken.receipt === "object");
    assert.ok("signer_id" in taken.receipt && !("kid" in taken.receipt)); // v6 names its signer `signer_id`
  });

  console.log("\nfloor third hand (take up again)");

  await base.step("read({ omissions }), read({ hypothesis }): « what if », before and after; nothing written", async () => {
    const before = state.before = await days.read();
    const alone = (await days.read({ omissions: [0] })).after, supposed = (await second.read({ hypothesis: new Array(12).fill(1) })).after;
    if (base.STAND_IN) assert.deepEqual([alone, supposed], [{ trail: "silence" }, { trail: "sure" }]);
    assert.ok([alone, supposed].every((w: any) => ["sure", "to_see", "silence"].includes(w?.trail)));
    const again = await days.read();
    assert.deepEqual([again.fingerprint, again.acts], [before.fingerprint, before.acts]);
  });

  await base.step("deliberate({ fingerprint, acts }): the trail's fingerprint is its own, not the second producer's", async () => {
    const before = state.before;
    assert.equal(await days.deliberate({ fingerprint: before.fingerprint, acts: before.acts }), "confronted");
    assert.equal(await second.deliberate({ fingerprint: before.fingerprint, acts: before.acts }), "not-confronted");
  });

  await base.step("decide({ erratum: [rank, outcome] }): each refused day taken up by the recomputed outcome, never erased", async () => {
    const right = [...state.checks.values()].map(outcome);
    let words: any;
    for (const [rank, o] of right.entries()) words = await second.decide({ erratum: [rank, o] });
    assert.equal(words.acts, 4);
    assert.deepEqual(words.rectified, [0, 1]); // every refused day
    state.takenUp = await second.read();
  });

  console.log("\nfloor return (read back)");

  await base.step("another client, the same trails: the same word, count and fingerprint", async () => {
    const again = await base.signIn("notebook"); // signed in again: a new client, same notebook
    for (const [name, was] of [["har-days", state.before], ["har-second-producer", state.takenUp]] as const) {
      const now = await again.trail(names[name]).read();
      assert.deepEqual([now.codes, now.acts, now.fingerprint], [was.codes, was.acts, was.fingerprint]);
    }
  });

  console.log("\nfloor + 4 (the administration parameters)");

  await base.step("sign-in: AsyncClient.login() carries the sign-in on each call", async () => {
    if (base.STAND_IN) {
      state.ci = new AsyncClient("stand-in", undefined, { session: "ci", post: null }).trail(names["ci-trail"]);
      assert.equal((await state.ci.write({ outcome: 1 })).acts, 1);
    } else assert.ok(rl.endpoint.startsWith("https://"));
  });

  await base.step("session: the notebook's name, given at sign-in", () => {
    assert.equal(rl.session, "notebook");
  });

  await base.step("trail: one name, one trail; another name holds nothing of it", async () => {
    assert.equal((await days.read()).acts, 2);
    assert.equal((await rl.trail(names["other"]).read()).acts, 0);
  });

  await base.step("endpoint: the door's address, https://ai.dieidos.io unless told", () => {
    assert.ok(rl.endpoint.startsWith("https://"));
    assert.equal(new AsyncClient("t", "https://door.example", { post: null }).endpoint, "https://door.example");
  });

  console.log("\nfloor receipts (verify)");

  await base.step("decide({ receipt }): the kept receipt holds; an altered copy does not", async () => {
    const receipt = JSON.parse(readFileSync(join(out, "receipt.json"), "utf8")).receipt;
    const held = await days.decide({ receipt });
    assert.equal(held.verified, true);
    assert.equal(held.signer_is_engine_in_service, true);
    const altered = await days.decide({ receipt: { ...receipt, tolerance: 0.5 } });
    assert.equal(altered.verified, false);
    assert.equal(altered.signer_is_engine_in_service, true);
    base.shareReceipt("har", receipt);
  });

  await base.step("offline: the acts held on this machine are the outcomes and confidences recomputed from the labels", async () => {
    const held = (await days.read()).toRecords().map((r) => [r.outcome, r.confidence] as [number, number]);
    const want = [...state.checks.values()].map((h: boolean[]) => [outcome(h), confidence(h)] as [number, number]);
    assert.equal(held.length, want.length);
    assert.ok(held.every(([o, c], i) => o === want[i][0] && f32(c) === f32(want[i][1])));
  });

  console.log("\nfloor + (what holds around)");

  await base.step("malformed gestures are refused by name, before the door", async () => {
    await base.refused(() => days.write({ outcome: 2 as any }));
    await base.refused(() => days.write({ outcome: 1, confidence: 1.5 }));
    await base.refused(() => days.read({ hypothesis: [0, 3] }));
    await base.refused(() => days.decide({ erratum: [-1, 1] }));
    await base.refused(() => phone.deliberate({ acts: [{ seat: 0, traits: [0.5], allowed: [0] }] }));
    await base.refused(() => rl.trail(""));
  });

  await base.step("held here, encrypted: no file names a trail or shows an act in the clear", () => {
    assert.deepEqual(base.shownInClear(lanes, ["har-days", "har-second-producer", "har-school", "ci-trail"].map((n) => names[n])), []);
  });

  await base.step("forget(): each trail's file goes from this machine", async () => {
    assert.ok((await days.forget()) === 1 && (await second.forget()) === 1 && (await phone.forget()) === 1);
    if (base.STAND_IN) assert.equal(await state.ci.forget(), 1);
    assert.ok(!base.STAND_IN || !readdirSync(lanes).some((n) => n.endsWith(".lane"))); // on your machine, your other trails stay
  });

  return base.end("the engine's words, fingerprints, receipts and advice (the stand-in's), and the receipt's own "
    + "lessons (the stand-in serves the public vectors' receipt, not this trail's); the full run is examples/har_trail.py.");
}

journey().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
