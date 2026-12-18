// Hello, developer world: the eight words, floor by floor, on a minimal file — the base of the two cases (the Python
// `python/hello_dev_world.py`, in TypeScript).
//
//     node dist/test/hello_dev_world.js
//
//     floor 3   useIdea, useChoice, useMap               a first file; send = useChoice(send), closed by default
//     floor 5   + map.simulate, map.anticipate           the comparison to the committed graph, and without a piece
//     floor 8   + duplicate, contradiction, silo         the three rules, each broken once by an agent
//     floor +   the team: send stays closed to a new caller, and a decision waits; the committed graph
//
// The two cases play the same steps on real code: `hello_dev_shop.ts` (one path moves money) and
// `hello_dev_accounts.ts` (one path deletes accounts). Each step they share is written once, here; importing this file
// runs no journey.
// Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
// silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `stand_in_run.ts`
// plays it against the stand-ins of `common_base.ts`, with no network. The code's index is written by hand, as a SCIP
// indexer writes it (`dev_steps.indexed`).
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { WORLD as WORLD_CODE } from "./snippets.js";
import * as base from "./dev_steps.js"; // the scene: no stand-in, no secure store
import * as steps from "./door_steps.js"; // the real door; the stand-in's under the tests alone (`stand_in_run.ts`)
import { Board, Held, useChoice, useIdea, useMap } from "../src/index.js";
import {
  block, end, firstRun, freshRepo, heard, indexed, linesOf, load, names, open, reason, refuses, repr, shows,
} from "./dev_steps.js";

const FIRST_FILE = `
const { useIdea, useChoice, useMap } = require(process.env.RL_SDK);

const map = useMap();

const price = useIdea(function price(qty, unit) {
  return qty * unit;
});

let send = function send(amount) {
  return \`sent \${amount}\`;
};

send = useChoice(send);        // a function under approval: closed until a person says yes

console.log(price(2, 3));
try {
  send(6);
} catch (e) {
  console.log(e.constructor.name);
}
console.log(String(map));
console.log(String(map.simulate()));
console.log(String(map.anticipate({ without: price })));
`;

const NOTES = `
const notes = module.exports;
function store() { return [["ada", "a"], ["bob", "b"]]; }
function mine(user) { return store().filter((r) => r[0] === user); }   // the access check: one reads one's own notes
function read(user) { return notes.mine(user).map((r) => r[1]).join(";"); }
Object.assign(notes, { store, mine, read });
`;
const SHORTCUT = NOTES.replace("notes.mine(user)", "store()"); // the agent's shortcut: read goes to the store itself

const SENDING = `
function send(amount) {           // the sensitive path: your agents call it as a tool
  return \`sent \${amount}\`;
}
Object.assign(module.exports, { send });
`;

function price(qty: number, unit: number) {
  return qty * unit;
}

function times(qty: number, unit: number) { // what an agent writes when it does not know price() exists
  return unit * qty;
}

/** The silo's shop: main → total → add, and old → older that nothing reaches; its index by hand. Its `main` calls the
 *  exported `total`, so the wrapped function is called from the code: the entry the engine walks from (the TypeScript
 *  observer keeps the stack above a wrapped function, not the calls under it). Shared with `hello_dev_shop.ts`. */
const SILO_SHOP = `function main(args) {
  return module.exports.total([args.length, 2]);
}
function total(prices) {
  return add(prices);
}
function add(prices) {
  return prices.reduce((s, p) => s + p, 0);
}
function old() {
  return older();
}
function older() {
  return 1;
}
if (require.main === module) main(process.argv);
module.exports = { main, total, add };
`;

export const siloShop = (root: string) => indexed(root, "shop", SILO_SHOP,
  [["main", 0], ["total", 3], ["add", 6], ["old", 9], ["older", 12]],
  [["total", 1], ["add", 4], ["older", 10], ["main", 15]]);

// the steps the two cases share: each prints the same lines, whatever the case —

/** useIdea: the first file printed `first`; the wrapped `fn` answers `args` as `fn` itself, and `bad` raises the same
 *  TypeError. */
export function wrapped(said: string, first: string[], seen: string[], fn: (...args: any[]) => unknown, args: unknown[],
  answer: unknown, bad: unknown = null): Promise<void> {
  return base.step("useIdea: a wrapped function behaves the same — same return, same exception", () => {
    assert.deepEqual(said.split("\n").slice(0, first.length), first);
    shows(...seen);
    const probed = useIdea(fn);
    assert.ok(probed(...args) === fn(...args) && fn(...args) === answer);
    refuses(() => probed(bad), TypeError);
  });
}

/** useChoice(fn): with no approval service and no caller declared, the call is Held. */
export function closed(said: string, line: number, title: string, seen: string): Promise<void> {
  return base.step(title, () => {
    assert.equal(said.split("\n")[line], "Held");
    shows(seen);
  });
}

/** useMap(): the graph is kept at the git root; none of `values` is written in it. */
export function kept(repo: string, folder: string, values: string[], searched: string): Promise<void> {
  return base.step("useMap(): the call graph, kept at the git root — never a value, never a string of your code", () => {
    const held = join(repo, ".risen-learning");
    assert.ok(existsSync(join(held, "salt")) && !existsSync(join(repo, "src", folder, ".risen-learning")));
    const files = readdirSync(held).filter((f) => statSync(join(held, f)).isFile());
    const written = files.map((f) => readFileSync(join(held, f), "latin1")).join("");
    assert.ok(!values.some((v) => written.includes(v)));
    shows(`.risen-learning/: ${readdirSync(held).sort().join(", ")}`, `searched in them: ${searched} — none found`);
  });
}

export function simulated(said: string): Promise<void> {
  base.floor("floor 5 — map.simulate and map.anticipate");
  return base.step("map.simulate(): the three rules in order, then the new calls; exit code 0 to 3", () => {
    assert.ok(said.includes("duplicate: none") && said.includes("contradiction: none") && said.includes("silo: not checked"));
    shows(...block(said.trimEnd(), "Simulation of", "Anticipated"));
  });
}

/** map.anticipate({ without: `name` }): the run replayed without it; `also`, if given, runs inside the step. */
export function anticipated(said: string, name: string, until?: string, also?: () => void): Promise<void> {
  return base.step("map.anticipate({ without }): the run replayed without one function; nothing is written", () => {
    assert.ok(said.includes(`Anticipated before an agent acts, without ${name} (nothing is written)`), said);
    shows(...block(said.trimEnd(), "Anticipated", until));
    also?.();
  });
}

/** map.anticipate writes nothing: `.risen-learning/` is the same before and after. */
export function unwritten(original: (...args: any[]) => unknown, copy: (...args: any[]) => unknown, args: unknown[],
  trial: string): void {
  const root = freshRepo();
  const a = useIdea(original), b = useIdea(copy);
  const board = new Board("team", { root });
  board.run(() => board.trial(trial, () => {
    const map = useMap();
    a(...args); b(...args);
    const before = readdirSync(join(root, ".risen-learning")).sort();
    assert.ok(String(map.anticipate({ without: b })).includes(`without ${copy.name}`));
    assert.deepEqual(readdirSync(join(root, ".risen-learning")).sort(), before);
  }));
}

/** An agent's copy of `original`: code 1; the agent keeps `original` alone: code 0. */
export function duplicates(original: (...args: any[]) => unknown, copy: (...args: any[]) => unknown, args: unknown[],
  trial: string): Promise<void> {
  base.floor("floor 8 — the three rules, each broken once by an agent");
  base.scene();
  heard("“My agent redoes what exists.”");
  return base.step("Duplicates are caught.  (code 1: the agent keeps one, alone; then code 0)", () => {
    const root = freshRepo();
    const a = useIdea(original), b = useIdea(copy);
    const first = new Board("team", { root });
    const replayed = first.run(() => first.trial(trial, () => { a(...args); b(...args); return useMap().simulate(); }));
    assert.ok(names(replayed.duplicate).join() === "duplicate" && replayed.code === 1, String(replayed));
    const second = new Board("team", { root });
    const again = second.run(() => second.trial(trial, () => { a(...args); return useMap().simulate(); }));
    assert.ok(again.code === 0 && again.corrected.length === 1, String(again));
    shows(`an agent adds ${copy.name}(), which answers like ${original.name}():`,
      ...block(replayed, "  duplicate:", "  contradiction:"),
      `  code ${replayed.code}`,
      `the agent keeps ${original.name}() alone; map.simulate():`,
      ...linesOf(again, "duplicate:", "Corrected").map((line) => `  ${line}`),
      `  code ${again.code}`);
  });
}

/** An agent goes round the access check: what `run` gave before and after, and code 1. `run(root, source)` plays one
 *  revision and returns what the call gave, the simulation, and its Board (whose `saveMap()` is
 *  `risen-learning map --save`). */
export function contradiction(run: (root: string, source: string) => [string, any, Board], sources: [string, string],
  prefix: string, reaches: string, called: string, values: [string, string], told: string, restore?: (root: string, reference: Buffer) => string): Promise<void> {
  base.scene();
  heard("“Tests pass, the code drifts.”");
  return base.step("Contradictions are flagged.  (an agent skipped the access check: code 1)", () => {
    const root = mkdtempSync(join(tmpdir(), prefix));
    const [before, , board] = run(root, sources[0]);
    board.saveMap(); // `risen-learning map --save`
    const reference = restore && readFileSync(join(root, ".risen-learning", "map.json"));
    const [after, replayed] = run(root, sources[1]);
    assert.ok(names(replayed.contradiction).includes("bypassed_door") && replayed.code === 1, String(replayed));
    assert.ok(String(replayed).includes(reaches), String(replayed));
    assert.deepEqual([before, after], values);
    shows(`an agent rewrites ${reaches.split(" ")[0]}() to read the store itself; nothing fails:`,
      `  ${called} was ${repr(before)}, is now ${repr(after)} — ${told}`,
      ...block(replayed, "  contradiction:", "  silo:"),
      `  code ${replayed.code}`);
    if (restore && reference) shows(restore(root, reference));
  });
}

/** The stand-ins of the tests (`common_base.ts`), loaded only under `stand_in_run.ts`. */
const standIns = (): typeof import("./common_base.js") => require("./common_base.js");

/** The engine's door for the silo proof, on your own space (`Client.login({ context: "personal" })`); the stand-in's,
 *  under the tests. */
async function engineDoor(): Promise<{ readonly context?: string; request(req: any): Promise<any> }> {
  return steps.STAND_IN ? new (standIns().SiloEngine)() : steps.signIn("hello-dev", { context: "personal" });
}

/** What nothing reaches: « to look at » (code 0) until the engine proves it (code 1); only numbers cross.
 *  `entry(root)` writes and indexes the code under `root` and loads it; its `probed` function is wrapped, then its
 *  `main(...args)` runs, as the tests call it. */
export function silo(entry: (root: string) => any, probed: string, args: unknown[], team: string, trial: string,
  unsaid: string, first: string[] = []): Promise<void> {
  heard("“Code that nothing calls anymore.”");
  return base.step("Silos are flagged.  (« to look at » until the engine proves it; proven, the agent takes it out)", async () => {
    const root = mkdtempSync(join(tmpdir(), "hello-dev-silo-"));
    const code = entry(root);
    code[probed] = useIdea(code[probed]);
    const board = new Board(team, { root });
    const map = board.run(() => board.trial(trial, () => { code.main(...args); return useMap(); }));
    const replayed = map.simulate();
    const seen = block(replayed, "  silo:", "  ").slice(0, 2);
    const engine = await engineDoor();
    // Await both readings after sign-in. A local reading alone cannot show what crossed the wire.
    await replayed;
    await map.anticipate({ only: trial });
    assert.ok(names([...replayed.silo, ...replayed.proven]).join() === "never_reached" && replayed.code === 0, String(replayed));
    await replayed.prove(engine);
    assert.ok(replayed.silo.length === 0 && replayed.proven.length === 1 && (replayed.code as number) === 1, String(replayed));
    const asked = steps.STAND_IN ? (engine as any).asked : steps.ASKED; // as the stand-in read it, or as this run recorded it
    assert.ok(!JSON.stringify(asked).toLowerCase().includes(unsaid), "only numbers cross");
    const games = asked.filter((req: any) => req.type === "game").length;
    shows(...first, ...seen.map((line) => line.trim()), "  code 0: automatic advice does not change the CI result",
      games ? `  Trial summaries sent: ${games} request(s).` : "  No trial summaries sent. The comparison stayed local.",
      "the engine proves it (only numbers cross):",
      ...linesOf(replayed, "silo:", "Proven", "proven").map((line) => `  ${line}`),
      `  code ${replayed.code}`);
  });
}

/** Once `risen-learning map --save` is committed, useChoice() says only what is new: a caller never seen. */
export function committed(fn: (...args: any[]) => unknown, args: unknown[], trial: string): Promise<void> {
  return base.step("the committed graph: once saved, only new callers are reported", () => {
    const root = freshRepo();
    const a = useIdea(fn);
    const r1 = new Board("team", { root, who: "dev-1", revision: "r1" });
    r1.run(() => r1.trial(trial, () => a(...args)));
    r1.saveMap();
    const r2 = new Board("team", { root, who: "dev-1", revision: "r2" });
    r2.run(() => r2.trial(trial, () => { a(...args); assert.deepEqual(useChoice(), []); }));
    const agent = new Board("team", { root, who: "agent-a", revision: "r2" });
    const fresh = agent.run(() => agent.trial(trial, () => { a(...args); return useChoice(); }));
    assert.deepEqual(names(fresh), ["first_caller"]);
    shows("dev-1 again: nothing to decide", `agent-a, a caller never seen: ${fresh[0]}`);
  });
}

// the minimal file —

/** One revision of the notes: the access check under probe, read called once; what it gave, the simulation, and its
 *  Board. */
function notesRun(root: string, source: string): [string, any, Board] {
  const module = load(root, "notes", source);
  module.mine = useIdea(module.mine); // the access check, under probe
  const read = useIdea(module.read);
  const board = new Board("notes-team", { root });
  const [said, replayed] = board.run(() => {
    const map = useMap();
    return [read("ada"), map.simulate()];
  });
  return [said, replayed, board];
}

type Door = undefined; // no approval service: the journeys play what needs no person's yes

/** send held, called once by `who`: its answer, and the Choices still waiting. */
async function sendRun(root: string, door: Door, who: string): Promise<[string, any[]]> {
  const module = load(root, "sending", SENDING);
  const held = useChoice(module.send);
  const board = new Board("send-team", { root, who, door });
  await board.admit(held); // a call cannot wait on the network: the approvals are read ahead
  const said = board.run(() => {
    try {
      return `${who}: send(6) → ${held(6)}`;
    } catch (why) {
      if (!(why instanceof Held)) throw why;
      return `${who}: send(6) → Held: ${reason(why)}`;
    }
  });
  return [said, board.found().filter(open)];
}

async function journey(): Promise<number> {
  base.chooseFloors(process.argv.slice(2), WORLD_CODE);
  console.log("Hello, developer world — the eight words on a minimal file");
  steps.tell("a numbered call graph and trial summaries (result shapes and pass/fail). "
    + "No names, raw test values, paths or source code.", 4);
  const [repo, said] = firstRun(FIRST_FILE, "minimal");

  base.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph");
  // price(null) is 0 in JavaScript, not a TypeError: a Symbol cannot be multiplied
  await wrapped(said, ["6"], ["price(2, 3) → 6"], price, [4, 5], 20, Symbol("not a number"));
  await closed(said, 1, "send = useChoice(send): closed by default — no approval service, no caller declared: Held",
    "send(6) → Held");
  await kept(repo, "minimal", ["sent 6", "qty * unit"], "« sent 6 », « qty * unit »");

  await simulated(said);
  await anticipated(said, "price", undefined, () => unwritten(price, times, [2, 3], "an order"));

  await duplicates(price, times, [2, 3], "an order");
  await contradiction(notesRun, [NOTES, SHORTCUT], "hello-dev-notes-", "read reaches store without passing through mine",
    "read('ada')", ["a", "a;b"], "bob's note, read by ada");
  await silo(siloShop, "total", [[1]], "shop-team", "two lines", "old");

  base.floor("floor + — the team");
  base.scene(); // the third scene: a new call to a sensitive function waits for a person
  heard('send = useChoice(send), called by who: "agent-a" — declared by the code, not an identity');

  await base.step("A sensitive function stays closed to a new caller: Held, and a decision waits.", async () => {
    const root = mkdtempSync(join(tmpdir(), "hello-dev-send-"));
    const [said, waiting] = await sendRun(root, undefined, "agent-a");
    assert.ok(said.includes("Held"), said);
    const caller = waiting.find((c) => c.nature === "first_caller");
    assert.ok(caller, String(waiting));
    shows(said, `  a decision waits — ${caller}`);
  });

  await committed(price, [2, 3], "an order");

  return end("The eight words on a minimal file; the two cases play them on a shop and on an account service.");
}

// Run as itself, or under `stand_in_run.ts` when it is the journey asked; imported by the two cases, it runs nothing.
if (require.main === module || process.argv[2] === "hello_dev_world.js") journey().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
