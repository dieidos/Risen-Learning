// The steps of the data scientist Hello Worlds (`hello_dts_iris.ts`, `hello_dts_har.ts`), and the door they go through.
// Run by hand, a Hello World goes through the real door, as all of the SDK does: you
// sign in with Google or Microsoft, and every gesture crosses https://ai.dieidos.io to the engine. Nothing here falls
// back on a stand-in: a refusal, a failed sign-in or a machine without a secure store stops the journey, by name,
// with a non-zero code. No environment variable turns the stand-in on. Under the tests
// alone, `stand_in_run.ts` plays the same journey against the stand-in door of `common_base.ts`, with no network; it
// calls `standIn()` first. This file imports no stand-in and touches no secure store (as `python/door_steps.py` and `rust/examples/door_steps/mod.rs`).
import assert from "node:assert/strict";
import { randomInt } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { AsyncClient, RisenLearningError } from "../src/index.js";
import { NodeHeldLanes } from "../src/held_lanes.js";

/** Set by `stand_in_run.ts`, under the tests alone: the journey plays the stand-in door. */
export let STAND_IN = false;
/** The steps held so far, in order. */
export const STEPS: string[] = [];
/** Every request that crossed the wire, as the door reads it: recorded here on the real door, by the stand-in under
 *  the tests (`stand_in_run.ts` points this name at the stand-in's own list). */
export let ASKED: any[] = [];
/** The calls this journey announced, at most: by the SDK, a gesture on your own trail costs no
 *  credit; only the rate is bounded. */
let CALLS = 0;
/** What the step running now did not play: the step is then said « not played », with no ✔ (a ✔ only for what is
 *  played). */
export const NOTES: string[] = [];
/** The steps not played, or played in part, in order: said with ⏸, never counted as held. */
export const NOT_PLAYED: string[] = [];
/** The marks of a held file in the clear: the container, a school's state and lessons, and the state in base64. */
const CLEAR_MARKS = ["AIMR", "DSS4", "DSL4", Buffer.from("DSS4").toString("base64").slice(0, 4)];

export function standIn(asked: any[]): void {
  STAND_IN = true;
  ASKED = asked;
}

/** What answers: the engine, or the stand-in of the tests. */
export const door = (): string => (STAND_IN ? "the stand-in's" : "the engine's");

/** Python's repr of a string, as the Python journey prints it. */
export const repr = (s: string) => `'${s}'`;

/** A trail's name for this run: as is under the tests; with a number drawn at random on the real door. */
export const runName = (name: string): string => (STAND_IN ? name : `${name}-${String(randomInt(1e6)).padStart(6, "0")}`);

/** Before anything is sent: what goes out, where, and how many calls. */
export function tell(sent: string, calls: number): void {
  CALLS = calls;
  if (STAND_IN) {
    console.log("(the door is the stand-in of the tests: nothing reaches a network)");
    return;
  }
  console.log("Through https://ai.dieidos.io, to the engine. You sign in with Google or Microsoft.");
  console.log("Sent with every call: your sign-in, the session number, the SDK's name and version, and your network");
  console.log(`address, as any connection carries. Sent by this journey: ${sent}`);
  console.log(`It costs 0 credits; it makes at most ${calls} call${calls === 1 ? "" : "s"}.`);
}

let recording = false;

/** `AsyncClient.login()`, as the SDK ships it. On the real door the person signs in, and every request that crosses is
 *  recorded, so that the steps « on the wire » check what was really sent. */
export async function signIn(session: string, options: Record<string, unknown> = {}): Promise<AsyncClient> {
  // the stand-in alone: the tests never look for this computer's NodeHost
  if (STAND_IN) return AsyncClient.login({ say: () => {}, session, post: null, ...options });
  if (!recording) {
    const proto = AsyncClient.prototype as any, call = proto.call;
    proto.call = async function (tool: string, args: Record<string, unknown>) {
      const req = typeof args?.content === "string" ? JSON.parse(args.content) : { ...args };
      ASKED.push(req);
      return call.call(this, tool, args);
    };
    recording = true;
  }
  const told: string[] = [];
  const say = (line: string) => { told.push(line); console.log(line); };
  let client: AsyncClient;
  try {
    client = await AsyncClient.login({ session, say, ...options });
  } catch (e) { // a refused or failed sign-in, or no secure store: said by name, never a fallback
    console.log(`  ✘ sign-in\n      ${said(e)}`);
    process.exit(1);
  }
  console.log(signedIn(client, told));
  return client;
}

/** Where this run is signed in, and where the sign-in is kept: no name, nothing the SDK does not already know. */
export function signedIn(client: AsyncClient, told: string[]): string {
  const post = client.post as { absent?: string | null } | null | undefined;
  const kept = told.some((line) => line.includes("this process's memory")) ? "this process's memory"
    : post && post.absent === null ? "this computer's dieidos NodeHost" : "this machine's secure store";
  return `Signed in to ${new URL(client.endpoint).origin}, kept in ${kept}.`;
}

/** The refusal's name, then what it says: once, though the SDK's errors already begin with their code. */
function said(e: unknown): string {
  const name = (e as any)?.code ?? (e as Error)?.name ?? "Error", text = (e as Error)?.message ?? String(e);
  return text.startsWith(`${name}: `) ? text : `${name}: ${text}`;
}

/** Where this machine holds the trails: the SDK's own folder. */
export const lanes = (): string => new NodeHeldLanes().root();

/** One step: what it printed, then ✔; or the journey stops there, says which step failed and the refusal's name. */
export async function step(title: string, fn: () => unknown): Promise<void> {
  try {
    await fn();
  } catch (e) {
    console.log(`  ✘ ${title}\n      ${said(e)}`);
    process.exit(1);
  }
  if (NOTES.length) { // a part of it is not played: no ✔
    NOT_PLAYED.push(title);
    console.log(`  ⏸ ${title}`);
    while (NOTES.length) console.log(`      not played: ${NOTES.shift()}`);
    return;
  }
  STEPS.push(title);
  console.log(`  ✔ ${title}`);
}

/** The call is refused by name, before anything crosses the wire. */
export async function refused(call: () => unknown, code = "INVALID_REQUEST"): Promise<void> {
  const crossed = ASKED.length;
  try {
    await call();
  } catch (e) {
    assert.ok(e instanceof RisenLearningError && e.code === code && ASKED.length === crossed, "a refusal before the door sends nothing");
    return;
  }
  throw new Error("not refused");
}

/** The held files that name one of these trails, or show an act or a school's block in the clear: none, when the held
 *  lanes are encrypted. A witness folder is checked first, then erased. */
export function shownInClear(folder: string, names: string[]): string[] {
  const marks = [...names, ...CLEAR_MARKS];
  const scan = (where: string): string[] => readdirSync(where).filter((f) => f.endsWith(".lane")).filter((f) => {
    let raw: Buffer;
    try {
      raw = readFileSync(join(where, f));
    } catch (error) {
      // A concurrent run can forget its own trail after readdirSync.
      if ((error as NodeJS.ErrnoException).code === "ENOENT" && !readdirSync(where).includes(f)) return false;
      throw error;
    }
    return marks.some((m) => raw.includes(m)) || names.some((n) => f.includes(n));
  });
  const witness = mkdtempSync(join(tmpdir(), "rl-witness-"));
  marks.forEach((m, i) => writeFileSync(join(witness, `w${i}.lane`),
    Buffer.concat([Buffer.alloc(32), Buffer.from(m), Buffer.alloc(32)])));
  writeFileSync(join(witness, `${names[0]}.lane`), Buffer.alloc(64));
  writeFileSync(join(witness, "neutral.lane"), Buffer.alloc(64));
  const found = scan(witness);
  rmSync(witness, { recursive: true, force: true });
  assert.deepEqual(found.sort(), [...marks.map((_, i) => `w${i}.lane`), `${names[0]}.lane`].sort(),
    "the clear-text check misses a witness");
  return scan(folder);
}

/** Never more calls than announced. */
export function withinAnnounced(): void {
  assert.ok(ASKED.length <= CALLS, `${ASKED.length} calls made, ${CALLS} announced`);
}

/** The last lines: the steps held, the credits spent on the real door, and what the stand-in does not prove. */
export function end(notProven: string): number {
  assert.ok(ASKED.length <= CALLS, `${ASKED.length} calls made, ${CALLS} announced`);
  const waited = NOT_PLAYED.length ? ` ${NOT_PLAYED.length} not played.` : "";
  console.log(`\n${STEPS.length} steps, all held.${waited} ${ASKED.length} call${ASKED.length === 1 ? "" : "s"}, 0 credits.`);
  if (STAND_IN) console.log(`Not proven here: ${notProven}`);
  else console.log("Each trail of this run was forgotten on this machine; the engine keeps nothing.");
  console.log("Your turn: python/examples/your_turn.py, your own evaluation kept on a trail."); // the last line: your own evaluation
  return 0;
}


export async function receiptHandoff(example: string): Promise<boolean> {
  if (process.argv[2] !== "--handoff") return false;
  const file = example + "-receipt.json";
  const who = process.argv.length === 4 ? process.argv[3] : "";
  if (who === "agent-a") {
    if (existsSync(file)) throw new Error(file + " exists. Start in a fresh directory.");
    return false;
  }
  if (who !== "agent-b") throw new Error("Expected --handoff agent-a or --handoff agent-b");
  const receipt = JSON.parse(readFileSync(file, "utf8"));
  assert.ok(receipt && typeof receipt === "object" && "signer_id" in receipt);
  const reader = await signIn("verify-" + example);
  const trail = reader.trail("verify-" + example);
  const answer = await trail.decide({ receipt });
  assert.ok(answer.verified === true && answer.signer_is_engine_in_service === true, "agent-b: receipt refused.");
  const altered = { ...receipt, tolerance: receipt.tolerance === 0.5 ? 0 : 0.5 };
  assert.equal((await trail.decide({ receipt: altered })).verified, false, "agent-b: altered copy was not rejected.");
  console.log("agent-b: verified A's receipt and rejected a changed copy without A's journal.");
  console.log(review(example, receipt));
  return true;
}

function review(example: string, receipt: unknown): string {
  const rows = (receipt as { lesson?: unknown }).lesson;
  const iris = example === "iris";
  assert.ok(Array.isArray(rows) && rows.length === (iris ? 5 : 2) && rows.every((row, i) =>
    Array.isArray(row) && row.length === 3 && row[1] === (i === 4 ? 4 : 0) && [-1, 0, 1].includes(row[2])),
    "Unexpected evaluation layout. Check the example and receipt.");
  if (iris) {
    const scores = [0, 1, 2, 4].map(i => rows[i][2]);
    const count = (value: number) => scores.filter(score => score === value).length;
    return "Blackboard | Iris: replace the guess with its correction. Of 4 checked flowers, "
      + `${count(1)} correct, ${count(-1)} wrong, ${count(0)} silent.`;
  }
  const days = rows.flatMap((row, i) => row[2] === 1 ? [] : [`day ${i + 1}`]);
  return "Blackboard | HAR: simulated days to review from A's checks: " + (days.join(", ") || "none") + ".";
}

export function shareReceipt(example: string, receipt: unknown): void {
  if (!STAND_IN) console.log(review(example, receipt));
  if (process.argv[2] !== "--handoff" || process.argv[3] !== "agent-a") return;
  const file = example + "-receipt.json";
  writeFileSync(file, JSON.stringify(receipt), { flag: "wx" });
  console.log(`agent-a: share ${file} with the next reader. The encrypted trail stays local.`);
}
