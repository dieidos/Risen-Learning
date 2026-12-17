// `useIdea` and the ledger of passages, against the vectors every language reads. No network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { result, Session, useIdea } from "../src/ideas.js";

const root = join(__dirname, "..", "..", "..");
const vec = JSON.parse(readFileSync(join(root, "vectors", "probe-passages-v1.json"), "utf8"));
const SALT: string = vec.salt;
const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** One step of the vectors on a core ledger; a refusal comes back by its name. */
function play(ledger: any, step: any): string {
  try {
    if (step.do === "enter") ledger.enter(step.key, JSON.stringify(step.input), JSON.stringify(step.context));
    else if (step.do === "signal") ledger.signal(step.id);
    else ledger.leave(step.id, step.state, "output" in step ? JSON.stringify(step.output) : undefined);
  } catch (e) { return e instanceof Error ? e.message : String(e); }
  return "";
}

type Order = { lines: [string, number, number][] };
function loadOrder(raw: Order): Order { return { lines: [...raw.lines] }; }
let total = function total(order: Order, rate = 0.2): number {
  return Math.round(order.lines.reduce((s, [, q, p]) => s + q * p, 0) * (1 + rate) * 100) / 100;
};
function toCsv(order: Order): string {
  if (order.lines.length === 0) throw new RangeError("an empty order has no export");
  return `total;${total(order)}`;
}

async function main() {
  // the binding plays the vectors as the core does
  const core = require("../src/native.js").loadNative();
  const ledger = new core.Ledger(SALT);
  check("the scenario's steps pass", vec.steps.every((s: any) => play(ledger, s) === ""));
  check("the ledger says what the vectors say", same(JSON.parse(ledger.toJson()), vec.ledger));
  for (const r of vec.refusals) check(`refused by its name: ${r.name}`, play(ledger, r) === r.refused);
  check("the refusals wrote nothing", same(JSON.parse(ledger.toJson()), vec.ledger));
  check("an Idea's token is the same in every language",
    Object.entries(vec.ideas).every(([key, token]) => ledger.idea(key) === token));

  // the probed function is the function
  const order: Order = { lines: [["pen", 3, 1.5], ["notebook", 1, 4.0]] };
  const plainTotal = total(order), plainCsv = toCsv(order);
  const pLoad = useIdea(loadOrder), pTotal = useIdea(total), pCsv = useIdea(toCsv);
  check("outside a session, a probed function is the plain function", pTotal(order) === plainTotal);
  check("a probe keeps the function's name and arity", pTotal.name === "total" && pTotal.length === total.length);
  check("probing twice is probing once", useIdea(pTotal) === pTotal);

  total = pTotal; // toCsv now reaches total through its probe
  const session = new Session(SALT, { who: "u1", revision: "r1" });
  session.run(() => {
    session.trial("two lines", () => {
      const loaded = pLoad({ lines: order.lines });
      check("the same return", pCsv(loaded) === plainCsv && same(loaded, order));
      let raised: unknown;
      try { pCsv({ lines: [] }); } catch (e) { raised = e; }
      check("the same exception", raised instanceof RangeError && raised.message === "an empty order has no export");
    });
    pTotal(order, 0.1);
  });
  let ps = session.passages();
  const by = new Map(ps.map((p) => [p.id, p]));
  check("every call left one passage", same(ps.map((p) => p.rank), [1, 1, 1, 2, 2]) && by.size === 5);
  check("a passage knows its caller among the probes", by.get(3)!.parent === 2 && by.get(2)!.parent === undefined);
  check("what was raised is kept as the output of a failed passage",
    by.get(4)!.state === "failed" && by.get(4)!.output_shape === "o" && by.get(1)!.state === "done");
  check("the trial and who are kept, and end with their block",
    by.get(2)!.trial === "two lines" && by.get(2)!.who === "u1" && by.get(2)!.revision === "r1" && by.get(5)!.trial === undefined);
  const text = JSON.stringify(ps);
  check("nothing was named, nothing was kept in clear",
    !["total", "toCsv", "loadOrder", "pen", "notebook", "empty order"].some((word) => text.includes(word)));
  check("the Idea is an opaque token", by.get(3)!.idea === session.idea(pTotal.key) && by.get(3)!.idea.length === 16);
  // the prototypes' shape: useIdea(goal) gives impact, and a result comes back
  check("useIdea(goal) is the probe; its impact is its call",
    useIdea(pTotal) === pTotal && pTotal.goal === pTotal.fn && pTotal.impact(order) === plainTotal);
  check("the result is the last passage of the Idea", same(pTotal.result, by.get(5))
    && useIdea(function never() { return 0; }).result === undefined);
  check("the last call's arguments are kept in memory, for the outside to re-execute",
    same(pTotal.args, [order]) && !JSON.stringify(pTotal.result).includes("pen"));

  // two calls at the same time are two passages, each with its own caller; a rejection is a failed passage
  const fetchTotal = useIdea(async function fetchTotal(n: number): Promise<number> {
    await new Promise((r) => setTimeout(r, 10 * n));
    return pTotal({ lines: [["pen", n, 1.0]] });
  });
  const failing = useIdea(async function failing(): Promise<never> { throw new TypeError("no"); });
  const aborted = useIdea(async function aborted(): Promise<never> {
    throw Object.assign(new Error("stopped"), { name: "AbortError" });
  });
  const tasks = new Session(SALT);
  const results = await tasks.run(async () => {
    const both = await Promise.all([fetchTotal(2), fetchTotal(1)]);
    await failing().catch(() => undefined);
    await aborted().catch(() => undefined);
    return both;
  });
  ps = tasks.passages();
  const outer = new Map(ps.filter((p) => p.idea === tasks.idea(fetchTotal.key)).map((p) => [p.id, p]));
  const inner = ps.filter((p) => p.idea === tasks.idea(pTotal.key));
  check("an async function resolves to the same", same(results, [2.4, 1.2]));
  check("two calls at once are two passages", outer.size === 2 && inner.length === 2);
  check("each inner passage has its own caller",
    same([...new Set(inner.map((p) => p.parent))].sort(), [...outer.keys()].sort())
    && inner.every((p) => outer.get(p.parent!)!.input !== p.input));
  check("a rejection is a failed passage; an abort is a cancelled one",
    same(ps.filter((p) => p.idea === tasks.idea(failing.key)).map((p) => p.state), ["failed"])
    && same(ps.filter((p) => p.idea === tasks.idea(aborted.key)).map((p) => p.state), ["cancelled"]));

  // the sign and the second run: the prototype `0 - useIdea.tsx`, without the extra argument
  const seen: unknown[] = [];
  const goal = useIdea(function goal(value: number, trigger: boolean) {
    seen.push(trigger ? result() : "no sign");
    return { value, return: trigger };
  });
  const agoal = useIdea(async function agoal(value: number): Promise<number> {
    await new Promise((r) => setTimeout(r, 5));
    seen.push(result());
    return value + 1;
  });
  check("outside a session the handle gives nothing and nothing runs again",
    same(goal(7, true), { value: 7, return: true }) && same(seen, [undefined]) && result() === undefined);
  seen.length = 0;
  const signs = new Session(SALT);
  const got = await signs.run(async () => {
    const inTrial = await signs.trial("the sign", async () => [goal(7, true), goal(7, false), await agoal(1)]);
    return [...inTrial, goal(7, true)]; // the last one: no trial, the sign is kept, nothing runs again
  });
  ps = signs.passages();
  const goals = ps.filter((p) => p.idea === signs.idea(goal.key));
  check("the function ran twice, and found its first return in the second run",
    same(seen.slice(0, 2), [undefined, { value: 7, return: true }]));
  check("the caller receives the first run's return", same(got[0], { value: 7, return: true }) && same(got[3], got[0]));
  check("two passages: the first made the sign, the second runs it again",
    goals[0].signalled === true && goals[1].again === goals[0].id && goals[1].signalled === undefined
    && goals[0].input === goals[1].input);
  check("a call that makes no sign runs once", goals.length === 4 && goals[2].signalled === undefined && seen[2] === "no sign");
  check("an async function too: second run, first return found",
    got[2] === 2 && same(seen.slice(3, 5), [undefined, 2])
    && same(ps.filter((p) => p.idea === signs.idea(agoal.key)).map((p) => p.again !== undefined), [false, true]));
  check("outside a trial the sign is kept and nothing runs again",
    goals[3].signalled === true && goals[3].again === undefined && same(seen.slice(5), [undefined]));
  check("the result of the Idea is its last run", same(goal.result, goals[3]));

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
