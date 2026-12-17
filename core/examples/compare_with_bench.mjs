// R32 — the core's graph and the bench's count the same, function by function, on the same indexes and sources.
//
//   node core/examples/compare_with_bench.mjs <bench root> <graph_counts executable> [unit…]
//
// The bench root is a checkout with `.dev/scip/` filled (`npm run index:scip`). The bench's prohibited paths are never
// opened, by either side. A unit whose index is older than its code is compared all the same: both read the same text.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [root, counter, ...only] = process.argv.slice(2);
const load = (rel) => import(pathToFileURL(path.join(root, "scripts/ops", rel)).href);
const { callGraph, dynamicNamesOf, entryPoints, loadIndex, reachability } = await load("lib/scip.mjs");
const { UNITS } = await load("index-scip.mjs");
const { underProhibitedPath } = await load("explain-block.mjs");
const perimeter = JSON.parse(fs.readFileSync(path.join(root, "gouvernance/pilotage/state/PERIMETRE-INDEXATION.json"), "utf8"));
const forbidden = perimeter.interdits ?? perimeter.prohibited ?? perimeter.forbidden;
if (!forbidden?.length) throw new Error("the bench's perimeter names no prohibited path");

let differ = 0;
for (const u of UNITS.filter((u) => !only.length || only.includes(u.id))) {
  const scip = path.join(root, ".dev/scip", `${u.id}.scip`);
  if (!fs.existsSync(scip)) { console.log(`${u.id}: not indexed`); continue; }
  const index = loadIndex(scip);
  const spansFile = scip.replace(/\.scip$/, ".spans.json");
  const spans = fs.existsSync(spansFile) ? JSON.parse(fs.readFileSync(spansFile, "utf8")) : {};
  const graph = callGraph(index, (p) => spans[p]?.map(([line, end]) => ({ line, end })) ?? null);
  const full = (p) => (u.dir === "." ? p : `${u.dir}/${p}`);
  const skipped = index.documents.map((d) => d.path).filter((p) => underProhibitedPath(full(p), forbidden));
  const lines = (p) => {
    if (underProhibitedPath(full(p), forbidden)) return null;
    try { return fs.readFileSync(path.join(root, full(p)), "utf8").split(/\r?\n/); } catch { return null; }
  };
  const names = dynamicNamesOf(index.documents.map((d) => (lines(d.path) ?? []).join("\n")));
  const bench = reachability(graph, entryPoints(graph, lines, [], { library: Boolean(u.library) }), { dynamicNames: names });
  const args = [scip, path.join(root, u.dir), "--list", ...skipped.flatMap((p) => ["--skip", p])];
  if (fs.existsSync(spansFile)) args.push("--spans", spansFile);
  if (u.library) args.push("--library");
  const core = JSON.parse(execFileSync(counter, args, { maxBuffer: 1 << 29 }));
  const says = new Map(core.list.map(([s, v]) => [s, v === "unreached" ? "unreachable" : v]));
  const off = [...bench].filter(([s, v]) => says.get(s) !== v);
  const calls = [...graph.edges.values()].reduce((n, s) => n + s.size, 0);
  const same = !off.length && says.size === bench.size && calls === core.calls;
  differ += same ? 0 : 1;
  console.log(`${same ? "same " : "DIFFER"} ${u.id}: ${core.functions}/${bench.size} functions, ${core.calls}/${calls} calls, ${JSON.stringify(core.counts)}`);
  for (const [s, v] of off.slice(0, 5)) console.log(`    ${s}: bench ${v}, core ${says.get(s)}`);
}
process.exit(differ ? 1 : 0);
