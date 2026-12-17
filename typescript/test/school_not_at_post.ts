// No path of the SDK writes a school at the post (what the SDK needs is kept with the person — in the
// storage the application gives, never the post nor the core). Three proofs: the post's routes name no school; a route
// outside them is ROUTE_UNKNOWN; a school declared, asked for advice and taught sends the post nothing.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { AsyncClient, LocalPost, RisenLearningError } from "../src/index.js";
import { ROUTES } from "../src/post.js";
import { read as readWire } from "../src/held_wire.js";
import { core } from "../src/ideas.js";
import type { PostEntry } from "../src/held.js";
import { desktop, servePost } from "./standin-post.js";
import { standInHeld, viaWire } from "./held_stand_in.js";
import { signedLesson, useTestLessonKey } from "./lesson_key.js";

useTestLessonKey(); // the stand-in engine signs with the test key, in this process alone

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

const part = (prefix: string, n: number) => { const c = Buffer.alloc(8); c.writeBigUInt64BE(BigInt(n));
  return Buffer.concat([Buffer.from(prefix, "latin1"), Buffer.from([1]), c, Buffer.from("a school, sealed".repeat(3))]).toString("base64"); };

async function main() {
  // (a) the routes the SDK may call at the post: none is a school's
  check("(a) ROUTES names no school route", Object.keys(ROUTES).length > 0
    && Object.keys(ROUTES).every((r) => !/school|sst3|sle3|lesson|aimer\//i.test(r)));

  // (b) a route outside ROUTES is refused by name, before anything is sent
  const p = await servePost();
  try {
    const entry = new LocalPost({ path: desktop({ state: "open", url: `${p.url}/sdk/v1/` }), say: () => {} });
    let refused = "";
    try { await entry.call("school/put", { place: "x", aimer: "QUlNUg==" }, "person-token"); }
    catch (e) { refused = e instanceof RisenLearningError ? e.code : String(e); }
    check("(b) a route not in ROUTES is ROUTE_UNKNOWN", refused === "ROUTE_UNKNOWN" && entry.absent === null);
  } finally { p.close(); }

  // (c) a recording post: a school declared, Deliberate, then Decide send it nothing (the token aside)
  const calls: { route: string; body: unknown }[] = [];
  const recording: PostEntry = { absent: null, call: async (route, body) => { calls.push({ route, body }); return route.startsWith("token/") ? { kept: true } : {}; } };
  const held = standInHeld();
  const c = new AsyncClient("t", "http://127.0.0.1:1", { session: "notes", post: recording, heldLanes: held });
  let counter = 0;
  (c as any).request = viaWire(async (req: any) => {
    if (req.type === "deliberate") return { advice: [2], audit_failed: false, deadline: false };
    const n = req.school ? counter + 1 : 0;
    counter = n;
    return { codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: part("DSS4", n), ...(n > 0 ? { lesson: signedLesson(n).toString("base64") } : {}) };
  });
  const school = c.trail("kept-here");
  await school.write({ outcome: { axes: ["food", "near", "ground"], actions: [2, 5, 9], seats: 2 } });
  await school.deliberate({ acts: [{ seat: 0, traits: [0.5, 0.5, 1], allowed: [2, 5, 9] }] });
  await school.write({ outcome: [{ seat: 0, traits: [0.5, -1, 1], action: 5, allowed: [2, 5, 9], reward: 1, origin: "lived" }] });
  const others = calls.filter((x) => !x.route.startsWith("token/"));
  check("(c) a school declared, Deliberate then Decide: no call to the post", others.length === 0);
  const sent = JSON.stringify(calls.map((x) => x.body));
  check("(c) no body sent to the post carries SST4 or SLE4",
    !["SST4", "SLE4", "DSS4", "DSL4", Buffer.from("DSS4").toString("base64").slice(0, 4)].some((m) => sent.includes(m)));
  const key = held.key(), name = held.place(key, "http://127.0.0.1:1/mcp", "notes", "kept-here", "");
  const files = readdirSync(held.root()).filter((f) => f.endsWith(".lane"));
  const kept = readWire(core().openAtRest(Buffer.from(key, "hex"), name, readFileSync(join(held.root(), `${name}.lane`))));
  check("(c) the school stays in the storage given: SST4 then its SLE4", files.length === 1
    && kept.map(([k]) => k).join() === "SST4,SLE4" && Buffer.from(kept[0][1]).toString("base64") === part("DSS4", 1));

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
