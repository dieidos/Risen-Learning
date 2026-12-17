// `AsyncClient.traces` against a stand-in cabinet's door (no network) — the Python client's own test
// (`python/test_traces.py`): the request `traces` written, one page per answer in `write`'s own result, every page
// followed; codes only; the door's refusals come back by their names; the table at the developer's.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { AsyncClient, instantMs, RisenLearningError, Traces } from "../src/index.js";

const COLUMNS = ["seq", "rank", "sealed_at", "op", "id", "agent_id", "idea_id", "verb_id", "action"];
const LINES = Array.from({ length: 7 }, (_, s) => [s, s, 1000 * s, "put", `tr-${s.toString(16).padStart(16, "0")}`, "ag-00000000000000aa", "26", "9", "intention"]);

/** A cabinet's door: `write` answers in its own result, as mcp.dieidos.io does; what was asked is kept. */
function cabinet(o: { refuse?: string; answers?: Map<number | null, unknown> } = {}) {
  const asked: any[] = [];
  const c = new AsyncClient("token-of-the-direction", "http://127.0.0.1:9");
  (c as any).write = async (req: any) => {
    asked.push({ ...req });
    if (o.refuse) return { ack: { seq: 0 }, answer: { refused: o.refuse } };
    const after: number | null = req.after ?? null;
    const rest = LINES.filter((r) => after === null || (r[0] as number) > after);
    const served = rest.slice(0, req.page);
    const next = rest.length > req.page ? served[served.length - 1][0] : null;
    const answer = { type: "answer", schema: "traces-codes/1", columns: COLUMNS, rows: served, next };
    return { ack: { seq: 0 }, answer: o.answers?.has(after) ? o.answers.get(after) : answer };
  };
  return { c, asked };
}

async function main() {
  const checks: [string, boolean][] = [];
  const check = (name: string, ok: unknown) => checks.push([name, Boolean(ok)]);
  const refusedBy = async (p: Promise<unknown>) => { try { await p; return null; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); } };

  let { c, asked } = cabinet();
  const t = await c.traces({ page: 3 });
  check("every page followed, every line once, in order", JSON.stringify([...t].map((r) => r.seq)) === JSON.stringify([0, 1, 2, 3, 4, 5, 6]));
  check("the request is `traces`, one page each, after the last seq served",
    JSON.stringify(asked.map((a) => [a.type, a.after ?? null, a.page])) === JSON.stringify([["traces", null, 3], ["traces", 2, 3], ["traces", 5, 3]]));
  check("a Traces: its length, its schema, its columns", t.length === 7 && t.schema === "traces-codes/1" && JSON.stringify(t.columns) === JSON.stringify(COLUMNS));
  check("codes only: no field the core does not serve", t.toRecords().every((r) => JSON.stringify(Object.keys(r)) === JSON.stringify(COLUMNS)));

  ({ c, asked } = cabinet());
  await c.traces({ sealedBefore: "2026-11-01T00:00:00Z" });
  check("an ISO instant crosses as UTC milliseconds", asked[0].sealed_before === 1_793_491_200_000);
  ({ c, asked } = cabinet());
  await c.traces();
  check("no instant, no field", !("sealed_before" in asked[0]) && asked[0].page === 5000);
  check("instants: number, Date, day, offset, no offset is UTC",
    instantMs(5) === 5 && instantMs(new Date(2000)) === 2000 && instantMs("1970-01-02") === 86_400_000
    && instantMs("1970-01-01T01:00:00+01:00") === 0 && instantMs("1970-01-01T00:00:02") === 2000 && instantMs(null) === null);
  let bad = false;
  try { instantMs("hier"); } catch (e) { bad = e instanceof TypeError; }
  check("a word is not an instant", bad);

  for (const code of ["TRACES_DIRECTION_ONLY", "TRACES_ON_THE_POST"]) {
    check(`the door's refusal comes back by its name: ${code}`, (await refusedBy(cabinet({ refuse: code }).c.traces())) === code);
  }
  const moved = { schema: "traces-codes/1", columns: ["seq"], rows: [[3]], next: 3 };
  check("columns that change between two pages are refused",
    (await refusedBy(cabinet({ answers: new Map<number | null, unknown>([[2, { ...moved, columns: ["other"] }]]) }).c.traces({ page: 3 }))) === "ENGINE");
  check("pages that do not move forward are refused",
    (await refusedBy(cabinet({ answers: new Map<number | null, unknown>([[2, { ...moved, columns: COLUMNS, next: 1 }]]) }).c.traces({ page: 3 }))) === "ENGINE");

  const csv = new Traces(["seq", "action"], [[1, "a,b"], [2, null]]).toCsv();
  check("CSV: the schema first, the columns, an empty cell for null, quoted when needed", csv === '# traces-codes/1\r\nseq,action\r\n1,"a,b"\r\n2,\r\n');
  check("a 32-bit confidence as its shortest decimal, the same text as Python and Rust (essai DS, 11/12)",
    new Traces(["confidence"], [[Math.fround(0.8)], [0.1 + 0.2], [1]]).toCsv()
      === "# traces-codes/1\r\nconfidence\r\n0.8\r\n0.30000000000000004\r\n1\r\n");
  check("columns for Arrow or a dataframe", JSON.stringify(new Traces(["seq"], [[1], [2]]).toColumns()) === '{"seq":[1,2]}');

  let failed = 0;
  for (const [name, ok] of checks) { console.log(`${ok ? "OK  " : "FAIL"} ${name}`); if (!ok) failed++; }
  console.log(`${checks.length - failed}/${checks.length}`);
  process.exit(failed ? 1 : 0);
}
main().catch((e) => { console.error(e); process.exit(1); });
