// The Board (local half), the Map and the Choices, against the vectors every language reads. No network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { spawn } from "node:child_process";
import { mkdirSync, renameSync, copyFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Board, judge, TeamMap, useChoice, useIdea } from "../src/ideas.js";

const root = join(__dirname, "..", "..", "..");
const vec = JSON.parse(readFileSync(join(root, "vectors", "probe-map-v1.json"), "utf8"));
const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const core = require("../src/native.js").loadNative();

function played(steps: any[]): any {
  const ledger = new core.Ledger(vec.salt);
  for (const s of steps) {
    if (s.do === "observe") ledger.observe(s.id, s.key);
    else if (s.do === "enter") ledger.enter(s.key, JSON.stringify(s.input), JSON.stringify(s.context));
    else ledger.leave(s.id, s.state, JSON.stringify(s.output));
  }
  return ledger;
}

// a small shop, as a coding agent might have left it
type Order = { lines: [string, number, number][] };
function loadOrder(n: number): Order { return { lines: [["pen", n, 1.5], ["notebook", 1, 4.0]] }; }
let total = function total(order: Order): number {
  return Math.round(order.lines.reduce((s, [, q, p]) => s + q * p, 0) * 100) / 100;
};
let formatAmount = function formatAmount(x: number): string { return x.toFixed(2); };
let formatTotal = function formatTotal(x: number): string { return x.toFixed(2); };
function toCsv(order: Order): string {
  const first = total(order), again = total(order); // repeated work, as agents leave it
  return `total;${formatAmount(first)};${formatTotal(again)}`;
}

function linesSum(n: number): number { return n * 1.5; }
function priced(n: number): number { return Math.round(linesSum(n) * 1.2 * 100) / 100; }
function exportCsv(n: number): string { return `subtotal;${linesSum(n)}`; } // goes round the pricing door

function main() {
  // the binding says what the core says
  const d1 = vec.day1, d2 = vec.day2;
  const first = played(d1.steps);
  const facts1 = first.factsJson("r1");
  check("the facts of day 1", same(JSON.parse(facts1), d1.facts));
  check("the Choices of day 1, against no Map", same(JSON.parse(first.choicesJson(undefined, "r1")), d1.choices));
  check("the lines of the Map", core.lines(facts1) === d1.lines);
  check("every line is decided Dieidos", judge(d1.lines).every((v) => v[1] === "D"));
  check("the thread, by the fingerprints alone", same(JSON.parse(first.threadJson(2)), d1.thread.is));
  const second = played(d2.steps);
  check("the Choices of day 2, against the committed Map", same(JSON.parse(second.choicesJson(facts1, "r2")), d2.choices));
  check("the merged Map", same(JSON.parse(core.merged(facts1, second.factsJson("r2"))), d2.merged));
  let refused = "";
  try { core.merged("{}", facts1); } catch (e) { refused = e instanceof Error ? e.message : String(e); }
  check("a committed Map that is not one is refused by name", refused === "MAP_MALFORMED");

  // the Board, on a real repository folder
  const [pLoad, pTotal, pAmount, pFTotal, pCsv] = [loadOrder, total, formatAmount, formatTotal, toCsv].map((f) => useIdea(f as any));
  const plain = { total, formatAmount, formatTotal };
  total = pTotal; formatAmount = pAmount; formatTotal = pFTotal;
  const repo = mkdtempSync(join(tmpdir(), "rl-board-"));
  try {
    const physical = mkdtempSync(join(repo, "physical-"));
    const alias = join(repo, "alias");
    symlinkSync(physical, alias, "junction");
    const linked = new Board("linked", { root: repo, code: [alias, join(repo, "second")] });
    const modulePath = join(realpathSync(physical), "shop.js");
    check("observed modules keep the declared repository name through a link",
      linked.keyOf(modulePath, "orders") === "alias/shop.js:orders" &&
      linked.keyOf(join(alias, "shop.js"), "orders") === "alias/shop.js:orders" &&
      linked.keyOf(join(realpathSync(physical) + "-outside", "shop.js"), "orders") === undefined);
    let held = "";
    try { new Board("shop-team", { root: repo, hold: "caller" } as any); } catch (e) { held = String(e); }
    check("hold is refused by name: a held function is useChoice(fn)", held.includes("useChoice(fn)"));

    const board = new Board("shop-team", { root: repo, who: "alice", revision: "r1" });
    const { day1, open1, waiting1 } = board.run(() => {
      board.trial("two lines", () => pCsv(pLoad(3)));
      const day1 = board.draw() as TeamMap, open1 = board.found(), waiting1 = useChoice();
      return { day1, open1, waiting1 };
    });
    const salt = readFileSync(join(repo, ".risen-learning", "salt"), "utf8").trim();
    check("the salt is made once, in the repository", salt.length === 64);
    check("day 1: everything is new", same(open1.map((c) => c.nature).sort(),
      ["duplicate", "first_caller", "first_caller", "first_flow", "first_flow", "first_flow", "repeated_work"]));
    check("useChoice() gives what waits for a person; the rules' findings are the agent's", same(waiting1.map((c) => c.nature).sort(),
      ["first_caller", "first_caller", "first_flow", "first_flow", "first_flow"]));
    check("a Choice is read in plain words on this screen",
      open1.some((c) => `${c}` === "duplicate: formatAmount and formatTotal give the same results (seen: no Map committed yet)"));
    check("the Map reads in names on this screen", `${day1}`.includes("toCsv → total") && `${day1}`.includes("New, to decide: 5"));
    check("the Map's lines hold tokens, never a name", !day1.lines.includes("total") && day1.lines.startsWith("[sdk] [voix i"));
    check("the thread of the export: it comes from the loaded order", `${board.draw({ focus: pCsv })}` === "toCsv#1 <- loadOrder#1");

    board.saveMap();
    check("the committed Map is two files beside the salt; the last run and the outbox stay out of git",
      same(readdirSync(join(repo, ".risen-learning")).sort(), [".gitignore", "last-run.json", "map.aimer", "map.json", "outbox.json", "salt", "save.lock", "trials.json", "verdicts.json"]));
    const files = ["map.aimer", "map.json", "salt"];
    const text = files.map((f) => readFileSync(join(repo, ".risen-learning", f), "utf8")).join("");
    check("nothing in the files is a name or a value", !["total", "pen", "notebook", "alice", "toCsv"].some((w) => text.includes(w)));
    check("once saved, nothing is new any more", board.found().length === 0 && board.run(() => useChoice()).length === 0);

    // a line of the committed Map touched by hand is refused by its name
    const linesFile = join(repo, ".risen-learning", "map.aimer");
    const keptLines = readFileSync(linesFile);
    const fewer = JSON.parse(readFileSync(join(repo, ".risen-learning", "map.json"), "utf8"));
    fewer.flows = fewer.flows.slice(0, -1);
    for (const [touched, name] of [[Buffer.from(keptLines.toString("latin1").replace("[sdk.", "[sdk "), "latin1"), "FILE_REFUSED"],
      [core.mapFile(JSON.stringify(fewer)), "MAP_LINES_EDITED"]] as const) {
      writeFileSync(linesFile, touched);
      let said = "";
      try { new Board("shop-team", { root: repo }); } catch (e) { said = String(e); }
      check(`a hand-touched line is refused (${name})`, said.endsWith(name));
    }
    // a merge took one file and not the other: `map.json` moves, `map.aimer` stays behind
    const mapFile = join(repo, ".risen-learning", "map.json"), keptMap = readFileSync(mapFile);
    writeFileSync(linesFile, keptLines);
    writeFileSync(mapFile, JSON.stringify(fewer));
    let advice = "";
    try { new Board("shop-team", { root: repo }); } catch (e) { advice = String(e); }
    check("a Map that lost its lines in a merge says what to do", advice.includes("one changed without the other")
      && advice.includes("risen-learning map --save") && advice.endsWith("MAP_LINES_EDITED"));
    writeFileSync(linesFile, core.mapFile(JSON.stringify(fewer))); // what `risen-learning map --save` writes again
    new Board("shop-team", { root: repo }); // read again
    writeFileSync(mapFile, keptMap);
    writeFileSync(linesFile, keptLines);

    // a merge lost a file of the saved Map: refused, and nothing is written (0.1.1 wrote a smaller Map, or drew a salt)
    const folder = join(repo, ".risen-learning");
    const intact = () => same(readdirSync(folder).map((f) => [f, readFileSync(join(folder, f), "base64")]), now);
    let now: string[][] = [];
    for (const [missing, code] of [[["map.json"], "MAP_MALFORMED"], [["salt"], "SALT_MALFORMED"],
      [["salt", "map.json"], "SALT_MALFORMED"], [["salt", "map.aimer"], "SALT_MALFORMED"]] as const) {
      const kept = missing.map((f) => [f, readFileSync(join(folder, f))] as const);
      for (const f of missing) rmSync(join(folder, f));
      now = readdirSync(folder).map((f) => [f, readFileSync(join(folder, f), "base64")]);
      let said = "";
      try { new Board("shop-team", { root: repo }).saveMap(); } catch (e) { said = String(e); }
      check(`without ${missing.join(" and ")}: refused, nothing written`,
        said.endsWith(code) && said.includes("from git") && missing.every((f) => f === "map.aimer" || said.includes(f)) && intact());
      for (const [f, data] of kept) writeFileSync(join(folder, f), data);
    }
    // lines kept under another name, by an earlier version or a merge tool: a Map was saved here all the same
    writeFileSync(join(folder, "map.older"), keptLines);
    rmSync(linesFile), rmSync(mapFile);
    now = readdirSync(folder).map((f) => [f, readFileSync(join(folder, f), "base64")]);
    let older = "";
    try { new Board("shop-team", { root: repo }).saveMap(); } catch (e) { older = String(e); }
    check("map.json gone, other lines left: refused, nothing written", older.endsWith("MAP_MALFORMED") && intact());
    rmSync(join(folder, "map.older")), writeFileSync(mapFile, keptMap), writeFileSync(linesFile, keptLines);

    // two agents open the same Map: the second to save is refused, and writes nothing (0.1.1 lost the first one's)
    const shared = join(repo, "two-agents");
    const agents = [1, 2].map(() => new Board("shop-team", { root: shared, observe: false }));
    agents[0].run(() => agents[0].trial("one", () => pTotal(loadOrder(3))));
    agents[1].run(() => agents[1].trial("two", () => pLoad(3)));
    agents[0].saveMap(), agents[0].saveMap(); // its own save is what it knows
    const first = readFileSync(join(shared, ".risen-learning", "map.json"));
    let moved = "";
    try { agents[1].saveMap(); } catch (e) { moved = String(e); }
    check("another agent saved meanwhile: refused, nothing written", moved.includes("nothing was saved") && moved.endsWith("ACTS_MOVED")
      && readFileSync(join(shared, ".risen-learning", "map.json")).equals(first));

    // a save in progress, whatever the age of its file: refused; a salt replaced since, or another Map's: refused
    const aside = join(shared, ".risen-learning"), attempt = (fn: () => unknown) => { try { fn(); return ""; } catch (e) { return String(e); } };
    const originalLock = core.takeLock;
    const runFile = join(aside, "last-run.json"), verdicts = join(aside, "verdicts.json");
    try {
      core.takeLock = () => ({ held: false, release() {} });
      check("a disk without locks keeps the run", agents[0].keepRun() === runFile);
      core.takeLock = () => null;
      check("a busy writer cannot be overwritten", agents[1].keepRun() === undefined);
    } finally { core.takeLock = originalLock; }
    renameSync(runFile, join(shared, "earlier"));
    mkdirSync(runFile);
    check("interrupted pair invalidates the verdict first", attempt(() => agents[1].keepRun()) !== ""
      && readFileSync(verdicts, "utf8").trim() === "null");
    renameSync(runFile, join(shared, "interrupted"));
    check("the next run restores its verdict", agents[1].keepRun() === runFile
      && readFileSync(verdicts, "utf8").trim() === "[[1,true]]");
    const holder = core.takeLock(join(aside, "save.lock"), 0)!;
    utimesSync(join(aside, "save.lock"), 1, 1);
    const busy = attempt(() => agents[0].saveMap());
    check("another save in progress: said so, nothing written", busy.includes("another save is in progress") && busy.endsWith("ACTS_MOVED"));
    holder.release();
    check("the lock released: saved", attempt(() => agents[0].saveMap()) === "");
    // opened between the two files of a save: waited for while another program holds the lock, refused when none does
    const finished = join(shared, "finished");
    copyFileSync(join(aside, "map.aimer"), finished);
    writeFileSync(join(aside, "map.aimer"), keptLines);
    const open = () => attempt(() => new Board("shop-team", { root: shared, observe: false }));
    check("a save that stopped between its two files: refused", open().endsWith("MAP_LINES_EDITED"));
    const slow = core.takeLock(join(aside, "save.lock"), 0)!, late = open();
    slow.release();
    check("a save slower than the wait: said as it is", late.includes("another save is in progress") && late.endsWith("ACTS_MOVED"));
    spawn(process.execPath, ["-e", `const held = require(process.argv[1]).loadNative().takeLock(process.argv[2] + "/save.lock", 0);
      require("node:fs").writeFileSync(process.argv[3] + ".held", "");
      setTimeout(() => { require("node:fs").copyFileSync(process.argv[3], process.argv[2] + "/map.aimer"); held.release(); }, 1000);`,
      require.resolve("../src/native.js"), aside, finished], { stdio: "inherit" });
    while (!existsSync(`${finished}.held`)) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
    check("a save in progress between its two files: waited for", open() === "");
    // another program reads a local file for a while: waited for, the run is kept
    if (process.platform === "win32") for (const name of ["last-run.json", "trials.json", "outbox.json", "verdicts.json"]) {
      const file = join(aside, name), open = join(shared, `${name}.open`);
      spawn("powershell", ["-NoProfile", "-Command", `$f=[IO.File]::Open('${file}','Open','Read','Read'); New-Item '${open}' | Out-Null; Start-Sleep -m 800; $f.Close()`], { stdio: "ignore" });
      while (!existsSync(open)) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
      const late = new Board("shop-team", { root: shared, observe: false });
      check(`${name} read by another program for a while: the run is kept`, attempt(() => late.run(() => late.trial("late", () => pLoad(3)))) === "");
    }
    const ownSalt = readFileSync(join(aside, "salt"));
    writeFileSync(join(aside, "salt"), "ab".repeat(32));
    const swapped = attempt(() => agents[0].saveMap()), foreign = attempt(() => new Board("shop-team", { root: shared }));
    check("the salt replaced before the save: refused", swapped.includes("salt changed") && swapped.endsWith("ACTS_MOVED"));
    check("a Map and another one's salt: refused at the opening", foreign.includes("same commit") && foreign.endsWith("SALT_MALFORMED"));
    writeFileSync(join(aside, "salt"), ownSalt);
    const left = readdirSync(aside).filter((f) => f.endsWith(".tmp"));
    check("nothing half written is left", left.length === 0);

    rmSync(linesFile);
    new Board("shop-team", { root: repo }).saveMap();
    check("without map.aimer: written again, the same", readFileSync(linesFile).equals(keptLines) && readFileSync(mapFile).equals(keptMap));

    // day 2: an agent changes total, and runs the export itself
    (pTotal as any).fn; // the probe keeps its Idea; its goal changes below
    const discounted = useIdea(function total(order: Order): number {
      return Math.round(order.lines.reduce((s, [, q, p]) => s + q * p, 0) * 0.9 * 100) / 100;
    });
    total = discounted; // same function name: the same Idea, a changed body
    const board2 = new Board("shop-team", { root: repo, who: "agent-a", revision: "r2", change: "pr-7" });
    board2.run(() => board2.trial("two lines", () => pCsv(pLoad(3))));
    const open2 = board2.found();
    check("day 2: only what is new — the new caller and the changed result", same(open2.map(String).sort(), [
      "changed result: total now returns something else, in « two lines » (seen since r1)",
      "new caller: agent-a runs loadOrder (new since r1)",
      "new caller: agent-a runs toCsv (new since r1)",
    ]));
    check("the Choices of a change", board2.found({ change: "pr-7" }).length === 3 && board2.found({ change: "pr-8" }).length === 0);
    check("the same Choice has the same id on every machine",
      same(open2.map((c) => c.id).sort(), board2.found().map((c) => c.id).sort()));
  } finally {
    ({ total, formatAmount, formatTotal } = plain);
    rmSync(repo, { recursive: true, force: true });
  }
  check("outside a Board, useChoice() has nothing to say", useChoice().length === 0);

  // around the probes: what a door reaches without a probe, and the bypassed check
  const pDoor = useIdea(priced), pExport = useIdea(exportCsv);
  const repo2 = mkdtempSync(join(tmpdir(), "rl-observe-"));
  try {
    const here = __dirname;
    const b = new Board("shop-team", { root: repo2, code: here, who: "dev-1", revision: "r1" });
    b.run(() => b.trial("observed", () => { pDoor(3); pExport(3); }));
    const seen = `${b.draw()}`;
    const says = b.found().map(String);
    check("a door's module: what it reaches without a probe", b.observed && seen.includes("Modules: priced ⊃ linesSum"));
    check("a bypassed check opens a Choice",
      says.includes("bypassed check: exportCsv reaches linesSum without passing through priced (seen: no Map committed yet)"));
    let refused = "";
    try { b.saveMap(); } catch (e) { refused = (e as Error).message; }
    check("a bypass never enters the Map: the save is refused by name",
      refused === "BYPASS_NOT_SAVED" && !existsSync(join(repo2, ".risen-learning", "map.json")));
    const again = new Board("shop-team", { root: repo2, code: here, revision: "r2" });
    again.run(() => again.trial("observed", () => { pDoor(3); pExport(3); }));
    check("nothing was saved: the same bypass is shown again", again.found().some((c) => c.nature === "bypassed_door"));

    // the Map of some trials only, compared, with nothing written
    const two = new Board("shop-team", { root: join(repo2, "r16"), code: here });
    two.run(() => { two.trial("pricing", () => pDoor(3)); two.trial("export", () => pExport(3)); });
    const count = two.passages().length;
    const onlyPricing = two.draw({ only: "pricing" }) as TeamMap, noExport = two.draw({ without: pExport }) as TeamMap;
    check("only: the Map of one trial", same(Object.values(onlyPricing.facts.ideas), [1])
      && !onlyPricing.choices.some((c) => c.nature === "bypassed_door"));
    check("without a probed function: the trials it ran in are left out", same(onlyPricing.facts, noExport.facts));
    check("the whole run still shows the bypass", two.found().some((c) => c.nature === "bypassed_door"));
    check("nothing was written", two.passages().length === count && !existsSync(join(repo2, "r16", ".risen-learning", "map.json")));
  } finally {
    rmSync(repo2, { recursive: true, force: true });
  }

  // the real stack above a probe, up to the entry, kept as the graph's upstream
  const pShopTotal = useIdea(function shopTotal(n: number) { return n * 2; });
  function shopHandler(n: number) { return pShopTotal(n); }
  function shopMain() { return shopHandler(3); }
  const repo3 = mkdtempSync(join(tmpdir(), "rl-climb-"));
  try {
    const b = new Board("graph-team", { root: repo3, code: __dirname });
    b.run(() => b.trial("one call", () => shopMain()));
    const ledger = (b as any).ledger;
    const facts = JSON.parse(ledger.factsJson());
    const token = (name: string) => ledger.idea(b.keyOf(join(__dirname, "board_local.js"), name)!);
    const around = JSON.parse(core.around(JSON.stringify(facts), ledger.idea("shopTotal")));
    const up: string[] = around.upstream;
    check("upstream: the real stack, from the entry down to the probe",
      same(up.slice(-2), [token("shopMain"), token("shopHandler")]));
    check("the upstream is in the graph", (facts.graph ?? []).some(([a, c]: string[]) => a === token("shopMain") && c === token("shopHandler")));
    // (E1): the Map around one function says the upstream, and that the downstream's order is not read
    const drawn = String(b.draw({ focus: pShopTotal, level: "module" }));
    check("E1: the upstream, from the entry", drawn.includes("  Upstream, from the entry: ") && drawn.includes("shopMain → shopHandler"));
    check("E1: the downstream's order, said not read", drawn.includes("  Downstream, its order not read in TypeScript: "));
  } finally {
    rmSync(repo3, { recursive: true, force: true });
  }

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
