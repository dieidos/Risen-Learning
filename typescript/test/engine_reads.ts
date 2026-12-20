// in TypeScript: with a sign-in kept on this machine, `await
// map.simulate()` presents the silos (one `graph` request) and the trials as games (one `game` request) to the engine;
// `await map.anticipate(...)` presents its trials to the engine; unawaited, nothing changes. No network: the engine is a
// stand-in that checks each request as the door does; the sign-in is a stand-in too. Never the real secure store.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Board, LiveMap, useIdea } from "../src/ideas.js";
import { ENGINE_WAIT, forgetEngine, keptDoorFrom, siloRequests, trialGames, type Presenter } from "../src/mapping.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

const shopJs = (total: string) => `function main(args) {
  return ${total}([args.length, 2]);
}
function ${total}(prices) {
  return module.exports.add(prices);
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
module.exports = { ${total}, add };
`;

const field = (n: number, body: Buffer): Buffer => {
  const size: number[] = [];
  let left = body.length;
  for (; left > 127; left >>= 7) size.push((left & 127) | 128);
  return Buffer.concat([Buffer.from([(n << 3) | 2, ...size, left]), body]);
};

/** `index.scip` of the shop: each definition with its extent, then each call. */
function handIndex(root: string, total: string): void {
  const occurrence = (line: number, name: string, end?: number) => field(2, Buffer.concat([
    field(1, Buffer.from([line, 4, 9])), field(2, Buffer.from(`scip-typescript npm shop 1.0.0 \`shop.js\`/${name}().`)),
    ...(end === undefined ? [] : [Buffer.from([3 << 3, 1]), field(7, Buffer.from([line, 0, end, 1]))])]));
  const defined: [string, number][] = [["main", 0], [total, 3], ["add", 6], ["old", 9], ["older", 12]];
  const called: [string, number][] = [[total, 1], ["add", 4], ["older", 10], ["main", 15]];
  const document = field(2, Buffer.concat([field(1, Buffer.from("shop.js")),
    ...defined.map(([n, l]) => occurrence(l, n, l + 2)), ...called.map(([n, l]) => occurrence(l, n))]));
  writeFileSync(join(root, "index.scip"), Buffer.concat([field(1, field(2, field(1, Buffer.from("scip-typescript")))), document]));
}

/** The shop's module, written and indexed under `root`, then loaded from there. */
function shop(root: string, total: string, index: (root: string, total: string) => void): any {
  mkdirSync(root, { recursive: true });
  writeFileSync(join(root, "shop.js"), shopJs(total));
  writeFileSync(join(root, "package.json"), '{"name": "shop", "version": "1.0.0", "private": true}\n');
  index(root, total);
  const require = createRequire(__filename);
  delete require.cache[require.resolve(join(root, "shop.js"))];
  return require(join(root, "shop.js"));
}


type Engine = Presenter & { graphs: any[]; games: any[] };

/** The door's two lanes, each request checked on its closed list; the graph answered as `graph.rs` does, the games as
 *  the engine does (the engine's analogue: a kept game after a full window; one the engine proposal). */
function engine(late = 0, refuse = false): Engine {
  const graphs: any[] = [], games: any[] = [];
  const small = (v: unknown, below: number) => Number.isInteger(v) && (v as number) >= 0 && (v as number) < below;
  return {
    context: "personal", graphs, games,
    async request(req: any) {
      if (late) await new Promise((r) => setTimeout(r, late));
      if (refuse) throw new Error("SECRET-TEXT of the engine's refusal");
      if (req.type === "graph") {
        graphs.push(req);
        const words = new Map<number, string>();
        const reached = new Set<number>(req.entries);
        for (let grew = true; grew;) {
          grew = false;
          req.edges.forEach(([a, b]: number[], i: number) => { if (!req.deduced.includes(i) && reached.has(a) && !reached.has(b)) { reached.add(b); grew = true; } });
        }
        for (const u of req.unreached) words.set(u, reached.has(u) ? "raised_hand" : "sure");
        return { ref: req.ref, verdicts: req.unreached.map((u: number) => ({ node: u, word: words.get(u) })) };
      }
      const keys = same(Object.keys(req).sort(), ["context", "games", "moves", "present", "type"]) && req.context === "personal";
      const refs = req.games.map((g: any) => g.ref);
      const steps = req.games.flatMap((g: any) => g.steps);
      const ok = keys && small(req.moves, 257) && req.moves >= 1 && req.games.length >= 1 && req.games.length <= 32
        && new Set(refs).size === refs.length && refs.includes(req.present)
        && req.games.every((g: any) => same(Object.keys(g).sort(), ["ref", "steps"]) && /^[0-9a-f]{32}$/.test(g.ref))
        && steps.length <= 256 && steps.every((s: any) => same(Object.keys(s).sort(), ["moves", "shape", "won"])
          && typeof s.won === "boolean" && s.moves.length >= 1 && s.moves.every((m: number) => small(m, req.moves))
          && s.shape.length === 10 && s.shape.every((n: number) => small(n, 256)));
      if (!ok) throw new Error("game: off the closed list");
      games.push(req);
      const other = refs.find((r: string) => r !== req.present) ?? req.present;
      const stepsOfTrial = req.games.find((g: any) => g.ref === other).steps;
      const present = req.games.find((g: any) => g.ref === req.present).steps.length;
      const at = Math.min(4, Math.max(2, present - 1)); // the first position after a full window
      const win = stepsOfTrial.slice(at).findIndex((s: any) => s.won);
      return { anticipation: { word: "analogue", game: other, at, won: win >= 0, ...(win >= 0 ? { in: win + 1 } : {}) },
        simulation: { episodes: 1, lesson: 1, proposals: [{ moves: [0], seen: false, won: false }] } };
    },
  };
}

/** A sign-in kept here, as `useMap()`'s door reads it, and the process's Client not yet looked for. */
function kept(e: Engine | null): { made: number } {
  const counted = { made: 0 };
  keptDoorFrom.keychain = (() => ({ get: () => "{}", set() {}, delete() {} })) as any;
  keptDoorFrom.client = (async () => { counted.made++; return e && { request: e.request }; }) as any; // as the real one: no context of its own
  forgetEngine();
  return counted;
}

function none(): void {
  keptDoorFrom.keychain = (() => null) as any;
  keptDoorFrom.client = (async () => { throw new Error("a Client looked for"); }) as any;
  forgetEngine();
}

/** The shop, indexed, under three trials: one won, one lost (it throws), one won. */
function shopBoard(): Board {
  const root = mkdtempSync(join(tmpdir(), "rl-engine-"));
  const board = new Board("shop-team", { root });
  const m = shop(root, "total", handIndex);
  m.add = useIdea(m.add); // total calls add through the module: both probed, a flow total → add
  const total = useIdea(m.total);
  board.run(() => {
    const thrice = (lines: number[]) => { for (let i = 0; i < 3; i++) total(lines); }; // steps enough for the engine's window
    board.trial("two lines", () => thrice([1, 2]));
    try { board.trial("a broken line", () => { thrice([3]); throw new RangeError("broken"); }); } catch { /* lost */ }
    board.trial("one line", () => thrice([4]));
  });
  return board;
}

async function main() {
  // without a kept sign-in: nothing is asked, awaited or not
  none();
  const alone = shopBoard();
  const local = await new LiveMap(alone).simulate();
  check("without a kept sign-in, nothing is asked", local.silo.length === 1 && local.proven.length === 0 && local.code === new LiveMap(alone).simulate().code);

  // A, B: one request of each; the code does not move
  const e = engine();
  const counted = kept(e);
  const board = shopBoard();
  const unawaited = new LiveMap(board).simulate();
  check("unawaited, the local Map as before: nothing asked", e.graphs.length === 0 && e.games.length === 0 && unawaited.silo.length === 1);
  const simulation = await new LiveMap(board).simulate();
  const said = String(simulation);
  check("A: one graph request, the silo proven", e.graphs.length === 1 && simulation.proven.length === 1 && said.includes("proven by the engine"));
  check("G4: the engine asked on its own never changes the code", simulation.code === unawaited.code);
  check("B: one game request", e.games.length === 1 && e.games[0].games.length === 3);
  const req = e.games[0];
  check("B1: won is said at the last step alone", req.games.every((g: any) => g.steps.slice(0, -1).every((s: any) => s.won === false)));
  check("B1: the broken trial is lost", same(req.games.map((g: any) => g.steps[g.steps.length - 1].won).sort(), [false, true, true]));
  check("B4: the engine said here, in the names known here", said.includes("The last trial looks like") && said.includes("The engine proposes 1 trial(s)") && said.includes("plays none"));
  // A random 128-bit reference can contain "add". Keep every other field and any malformed reference visible.
  const sent = JSON.stringify([e.graphs, e.games], (key, value) =>
    (key === "ref" || key === "present") && typeof value === "string" && /^[0-9a-f]{32}$/.test(value)
      ? "<ref>" : value);
  check("nothing of a trial crosses but numbers", ["two lines", "broken", "one line", "total", "add", "old", "RangeError"].every((w) => !sent.includes(w)));
  check("G2: one Client per process", counted.made === 1);
  await new LiveMap(board).simulate();
  check("B1: refs drawn anew for each request", e.games.length === 2
    && !e.games[1].games.some((g: any) => e.games[0].games.some((h: any) => h.ref === g.ref)));
  const orders = new Set<string>();
  for (let i = 0; i < 12; i++) orders.add(JSON.stringify(trialGames(board).games!.request.games.map((g: any) => g.steps[g.steps.length - 1].won)));
  check("B1: the games' order is drawn", orders.size > 1);
  check("asked by hand, as before", (await new LiveMap(board).simulate().prove(engine())).code === 1);

  // the SDK's own runs give it back as a value, never a promise
  const ran = board.run(() => new LiveMap(board).simulate());
  check("board.run(() => map.simulate()) gives the Simulation itself", typeof (ran as any).finally === "undefined" && "silo" in ran);

  // one graph request, twelve silos at most, the others said
  const many = Array.from({ length: 30 }, (_, i) => `f${String(i).padStart(2, "0")}`);
  const facts = { graph: [["main", "total", 1]], flows: [], callers: [], code: { places: {}, deduced: [], unreached: many } };
  check("A1: one request of twelve", same(siloRequests(facts, many).requests.map((r) => r.unreached.length), [12]));

  // B2: the verdicts kept here
  const path = board.keepRun()!.replace("last-run.json", "verdicts.json");
  const text = readFileSync(path, "utf8");
  check("B2: a rank and a bit, nothing else", same(JSON.parse(text), [[1, true], [2, false], [3, true]]) && !/two|broken|one line|Range/.test(text));
  check("B2: out of git", readFileSync(join(board.dir, ".gitignore"), "utf8").includes("verdicts.json"));

  // B3: past the bounds, nothing sent, one fixed line
  const big = engine();
  kept(big);
  const root = mkdtempSync(join(tmpdir(), "rl-engine-"));
  const wide = new Board("shop-team", { root });
  const total = useIdea(shop(root, "total", handIndex).total);
  wide.run(() => { for (let n = 0; n < 33; n++) wide.trial(`t${n}`, () => total([n])); });
  const beyond = String(await new LiveMap(wide).simulate());
  check("B3: nothing sent past 32 trials", big.games.length === 0);
  check("B3: the fixed line", beyond.includes("The engine was not asked: 33 trials, ") && beyond.includes("at most 32 trials and 256 steps"));

  // Silence within the wait; a refusal's text never said
  const slow = engine(5000);
  const once = kept(slow);
  ENGINE_WAIT.ms = 300;
  const start = Date.now();
  const lateBoard = shopBoard();
  const late = await new LiveMap(lateBoard).simulate();
  await new LiveMap(shopBoard()).simulate();
  check("G2: never past the wait", Date.now() - start < 2000 && late.proven.length === 0 && late.code === new LiveMap(lateBoard).simulate().code);
  check("G2: one attempt per process", once.made === 1);
  // a slow graph, then no game request, even in the background after Silence was said
  const inner = engine();
  const slowGraph: Engine = { ...inner, async request(req: any) {
    if (req.type === "graph") await new Promise((r) => setTimeout(r, 600));
    return inner.request(req);
  } };
  kept(slowGraph);
  await new LiveMap(shopBoard()).simulate();
  await new Promise((r) => setTimeout(r, 1000)); // the graph has answered by now: had the work gone on, a game would be here
  check("a slow graph, then no game request past the wait", inner.graphs.length === 1 && inner.games.length === 0);
  ENGINE_WAIT.ms = 8000;
  kept(inner);
  await new LiveMap(shopBoard()).simulate();
  check("in time, the same board asks its games", inner.games.length === 1);
  //, § 4: every await asks, even an implicit one — an async function that returns map.simulate
  const implicit = engine();
  kept(implicit);
  const simulated = async () => new LiveMap(shopBoard()).simulate();
  await simulated();
  check("an async function returning map.simulate() asks the engine: the await is implicit", implicit.graphs.length === 1);
  ENGINE_WAIT.ms = 300;
  ENGINE_WAIT.ms = 8000;
  kept(engine(0, true));
  const refused = String(await new LiveMap(shopBoard()).simulate());
  check("G2: a refusal is Silence, its text never said", !refused.includes("SECRET-TEXT") && refused.includes("to look at, not proven"));

  // C: anticipate asks the engine of the trials it keeps; the Map stays here
  const c = engine();
  kept(c);
  const three = shopBoard();
  const anticipated = String(await new LiveMap(three).anticipate({ without: "one line" }));
  check("C: the trials it keeps, and those alone", c.games.length === 1 && c.games[0].games.length === 2);
  check("C: the engine said, no graph sent", anticipated.includes("The last trial looks like") && c.graphs.length === 0);

  const failed = checks.filter(([, ok]) => !ok);
  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"} ${n}`);
  console.log(`${checks.length - failed.length}/${checks.length}`);
  process.exit(failed.length ? 1 : 0);
}

main().catch((e) => { console.error(e); process.exit(1); });
