// 1.v in TypeScript: the engine proves the silos. No network:
// `engine` checks each request as the door does (`personal_graph.graph_checked`) and answers as `graph.rs` does.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import type { Choice } from "../src/team_board.js";
import { proveSilos, siloRequests, type Presenter } from "../src/mapping.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const KEYS = ["context", "deduced", "edges", "entries", "nodes", "ref", "type", "unreached"];

function engine(context = "personal", ref?: string): Presenter & { asked: any[] } {
  const asked: any[] = [];
  return {
    context, asked,
    async request(req: any) {
      const n = req.nodes;
      const ok = same(Object.keys(req).sort(), KEYS) && req.type === "graph" && /^[0-9a-f]{32}$/.test(req.ref)
        && req.edges.every((e: number[]) => e.length === 2 && e.every((x) => Number.isInteger(x) && x >= 0 && x < n))
        && new Set(req.edges.map(String)).size === req.edges.length && req.entries.length && req.unreached.length <= 12
        && !req.entries.some((e: number) => req.unreached.includes(e)) && req.deduced.every((d: number) => d < req.edges.length);
      if (!ok) throw new Error("graph_asked: off the closed list");
      asked.push(req);
      const deduced = new Set<number>(req.deduced);
      const reached = (walk: (i: number) => boolean) => {
        const out = new Set<number>(req.entries), next = new Map<number, number[]>();
        req.edges.forEach(([a, b]: number[], i: number) => { if (walk(i)) next.set(a, [...(next.get(a) ?? []), b]); });
        const queue = [...out];
        while (queue.length) for (const m of next.get(queue.shift()!) ?? []) if (!out.has(m)) { out.add(m); queue.push(m); }
        return out;
      };
      const walked = reached((i) => !deduced.has(i)), every = reached(() => true);
      const word = (u: number) => (walked.has(u) ? "raised_hand" : every.has(u) ? "to_see" : "sure");
      return { ref: ref ?? req.ref, verdicts: req.unreached.map((u: number) => ({ node: u, word: word(u) })) };
    },
  };
}

const choice = (id: string, nature: string, token: string) => ({ id, nature, subject: [token] }) as unknown as Choice;
/** main → total walked; total → add deduced; `old` and `lone` alone; `twin` reached by a walk. */
const facts = {
  graph: [["main", "total", 1], ["main", "twin", 1]], flows: [], callers: [],
  code: { places: { iTotal: "total" }, deduced: [["iTotal", "add"]], unreached: ["old", "lone", "add", "twin"] },
};

async function main() {
  const e = engine();
  const found = await proveSilos(e, facts, [choice("c-old", "never_reached", "old"), choice("c-add", "never_reached", "add"),
    choice("c-twin", "never_reached", "twin"), choice("c-prune", "pruning", "total")]);
  check("nothing of the graph reaches it: proven", same(found.proven, ["c-old"]));
  check("a walked call reaches it: not a silo", same(found.notSilo, ["c-twin"]));
  check("only a deduced call, or another nature: to look at", same(found.toLookAt, ["c-add", "c-prune"]));
  check("one request", e.asked.length === 1 && found.unasked === null);

  const { requests, numberings } = siloRequests(facts, ["old", "add"]);
  const sent = JSON.stringify(requests);
  check("nothing names anything", ["old", "add", "total", "main", "twin", "lone", "iTotal"].every((n) => !sent.includes(`"${n}"`)));
  check("the numbering stays here", same([...numberings[0].values()].sort(), ["add", "main", "old", "total", "twin"]));

  const many = Array.from({ length: 30 }, (_, i) => `f${String(i).padStart(2, "0")}`);
  const asked = siloRequests(facts, many).requests;
  check("one request of twelve: the others stay to look at", same(asked.map((r) => r.unreached.length), [12]));
  check("a ref for each request", siloRequests(facts, many).requests[0].ref !== asked[0].ref);
  const once = engine();
  const thirty = await proveSilos(once, facts, many.map((t) => choice(`c-${t}`, "never_reached", t)));
  check("one request, and the others said", once.asked.length === 1 && thirty.unasked === "18 beyond the engine's 12 per request: not presented");

  // Security: the edges' order is the facts' order, which may echo the files'; each group is drawn anew
  const chain = Array.from({ length: 20 }, (_, i) => [`w${String(i).padStart(2, "0")}`, `w${String(i + 1).padStart(2, "0")}`, 1]);
  const ded = Array.from({ length: 10 }, (_, i) => [`w${String(i).padStart(2, "0")}`, `d${String(i).padStart(2, "0")}`]);
  const big = { graph: chain, flows: [], callers: [], code: { places: {}, deduced: ded, unreached: [] } };
  const twice = [0, 1].map(() => {
    const { requests: [r], numberings: [n] } = siloRequests(big, ["w05x"]);
    return { r, named: r.edges.map(([a, b]: number[]) => `${n.get(a)}>${n.get(b)}`) };
  });
  check("the deduced stay one range of indices", twice.every(({ r }) => same(r.deduced, Array.from({ length: 10 }, (_, i) => 20 + i))));
  check("the walked first, then the deduced", twice.every(({ named }) => named.slice(0, 20).every((e: string) => e.includes(">w")) && named.slice(20).every((e: string) => e.includes(">d"))));
  check("two requests of the same graph never carry the same list of edges", !same(twice[0].r.edges, twice[1].r.edges));
  check("nor the same order of edges, read back in the code's names", !same(twice[0].named, twice[1].named));
  check("the facts' order does not leave", twice.some(({ named }) => !same(named.slice(0, 20), [...named.slice(0, 20)].sort())));

  const bare = { graph: [], flows: [], callers: [], code: { places: {}, deduced: [], unreached: ["old"] } };
  const none = engine();
  const alone = await proveSilos(none, bare, [choice("c-old", "never_reached", "old")]);
  check("without an entry nothing is presented", !alone.proven.length && same(alone.toLookAt, ["c-old"]) && alone.unasked && !none.asked.length);

  const refusedBy = async (p: Presenter) => { try { await proveSilos(p, facts, [choice("c-old", "never_reached", "old")]); } catch (x: any) { return x.code ?? x.message; } return undefined; };
  check("only on the developer's own space", (await refusedBy(engine("firm"))) === "NOT_HELD");
  check("an answer to another request is refused", (await refusedBy(engine("personal", "0".repeat(32)))) === "OUT_REFUSED");

  const failed = checks.filter(([, ok]) => !ok);
  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"} ${n}`);
  console.log(`${checks.length - failed.length}/${checks.length}`);
  if (failed.length) process.exit(1);
}

main().catch((e) => { console.error(e); process.exit(1); });
