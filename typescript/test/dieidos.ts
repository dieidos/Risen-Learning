// The Dieidos face of the TypeScript client: the pangram's round trip, the receipt in lines from its facts,
// and the grammar judging a request before anything is sent. No network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { answer, Bound, parse, receipt, Refused } from "../src/dieidos.js";

const root = join(__dirname, "..", "..", "..");
const vec = JSON.parse(readFileSync(join(root, "dieidos", "vectors", "dieidos-v3.json"), "utf8"));
const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

async function main() {
  const text: string = vec.pangram.glyph;
  const b = parse(text);
  check("the pangram is canonical", b.toDieidos() === text);
  check("keyboard form", b.toDieidos("keyboard") === vec.pangram.keyboard && parse(vec.pangram.keyboard).toDieidos() === text);
  // 7.0.0 (« Mains levées »): `main-levée(2,4)` is READ as `à-voir(2,4)`, source `refused`, never written.
  for (const a of vec.aliases) {
    const old = parse(a.read);
    check("an old raised hand is read as « à-voir », and never written", old.toDieidos() === a.written
      && parse(a.keyboard).toDieidos() === a.written && !old.toDieidos("keyboard").includes("raised_hand"));
  }
  let code = "";
  try { parse("[cœur] [cabinet c]   Ⓨa ⇆t1:13 Ⓣi\n"); } catch (e) { code = e instanceof Refused ? e.code : ""; }
  check("a refusal by its name", code === "ACTION_OUT_OF_RANGE");

  const facts = JSON.parse(readFileSync(join(root, "dieidos", "vectors", "receipt-facts", "pangram.json"), "utf8"));
  const r = receipt({ state: "served", facts });
  check("the receipt from its facts, public register", r.block.toDieidos().startsWith("[service]") && !r.block.toDieidos().includes("cœur"));
  check("every seal holds", r.verified.length === 9);
  const seal = receipt({ receipt: { seal: "AB12", kid: "ed25519-0a1b" } });
  check("a receipt without facts: its seal alone", seal.block.toDieidos() === "[service] [empreinte ab12] [clé ed25519-0a1b]\n");
  const v6 = receipt({ receipt: { version: 6, seal: "AB12", signer_id: "ed25519-0a1b", kid: "ed25519-ffff" } });
  check("a v6 receipt names its signer signer_id", v6.block.toDieidos() === "[service] [empreinte ab12] [clé ed25519-0a1b]\n");

  const p = parse("[vous -> service]   (Y)a <>:3 (T)i").proposals;
  check("a proposal is found", p.length === 1);
  const sent: unknown[] = [];
  const fake = { request: async (req: unknown) => { sent.push(req); return { dieidos: "[service]   (Y)a <>t9:3 (T)i +h\n" }; } };
  const dd = new Bound(fake as any);
  let refused = "";
  try { await dd.ask("? <>? (T)i %"); } catch (e) { refused = e instanceof Refused ? e.code : ""; }
  check("an ill-formed request is never sent", refused === "LINE_REFUSED" && sent.length === 0);
  await dd.ask("? <>? (T)i");
  check("ask: a named request by write/read", JSON.stringify(sent[0]) === JSON.stringify({ type: "dieidos", op: "ask", lines: "[vous -> service]   ? <>? (T)i" }));
  const written = await dd.validate(p[0], "h");
  check("validate: the line with its validator", (sent[1] as any).lines === "[vous -> service]   (Y)a <>:3 (T)i +h\n" && written.toDieidos().includes("✓h"));

  // the door answers in facts, as transmit (Langage § 4, SPEC § 10.2): one reading for both
  const door: unknown[] = [];
  const facing = new Bound({ request: async (req: unknown) => { door.push(req); return { facts, rank: 7 }; } } as any);
  const asked = await facing.ask("? <>? (T)i", "tokw");
  check("the door's facts and transmit's: one reading", asked.toDieidos() === r.block.toDieidos());
  check("ask names its lane", (door[0] as any).token === "tokw");
  const board: unknown[] = [];
  const cabinet = new Bound({ request: async (req: unknown) => { board.push(req); return { facts, rank: 9, lexicon: { "3": "réviser" } }; } } as any);
  const day = await cabinet.journal(undefined, undefined, "tableau-equipe");
  check("a board's journal comes with the cabinet's words", JSON.stringify(board[0]) === JSON.stringify({ type: "dieidos", op: "journal", board: "tableau-equipe" })
    && day.lexicon?.[3] === "réviser");
  check("journal: the lane on an Idea", (await facing.journal("tokw", "i")).toDieidos() === r.block.toDieidos()
    && JSON.stringify(door[1]) === JSON.stringify({ type: "dieidos", op: "journal", token: "tokw", idea: "i" }));
  let byName = "";
  try { answer({ refused: "OFFER_REFUSED" }); } catch (e) { byName = e instanceof Refused ? e.code : ""; }
  check("the door refuses by name", byName === "OFFER_REFUSED");

  // the local door: a step with nothing new is `{"facts": {"receipts": []}, "rank": null}` — nothing is yielded,
  // the rank is kept, and the listening waits before asking again
  const steps: unknown[] = [];
  const quiet = new Bound({ request: async (req: unknown) => {
    steps.push(req);
    return steps.length === 2 ? { facts, rank: 7 } : { facts: { receipts: [] }, rank: null };
  } } as any);
  const heard: string[] = [];
  const t0 = Date.now();
  for await (const b of quiet.listen("? <>? (T)i", 5, "2s", "tokw")) heard.push(b.toDieidos());
  check("a listening waits on a step with nothing new", heard.length === 1 && Date.now() - t0 >= 1000 && steps.length <= 4
    && (steps[2] as any).after === 7);
  check("the first step names no rank: rank 0 is not skipped", !("after" in (steps[0] as any)) && !("after" in (steps[1] as any)));

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
