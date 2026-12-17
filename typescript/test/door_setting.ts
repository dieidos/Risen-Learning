// `RISEN_LEARNING_URL`, the SDK's one setting for another door, and what follows the door —
// the Python suite's `test_door_setting.py`, the same vector (`vectors/door-origin-v1.json`). Stand-in secure stores and a
// stand-in door on the loopback; no network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync, readdirSync, mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Client, door } from "../src/client.js";
import { DEFAULT_ENDPOINT } from "../src/browser.js";
import { NodeHeldLanes } from "../src/held_lanes.js";
import { account } from "../src/kept_sign_in.js";
import { checkedDoor, DEFAULT_CLIENT_ID, discover, doorOrigin, LoginError } from "../src/oauth.js";
import { main as cli } from "../src/cli.js";
import { standInKeychain } from "./keychain_stand_in.js";
import { WIRE_BYTES } from "../src/held_wire.js";
import { wireAnswer } from "./held_stand_in.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const refused = (f: () => unknown, code: string) => { try { f(); return false; } catch (e) { return e instanceof LoginError && e.code === code; } };
const vector = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "door-origin-v1.json"), "utf8"));

function standInDoor(foreignTokenEndpoint = false) {
  const seen = { auth: [] as (string | undefined)[], paths: [] as string[] };
  const srv = createServer((req, res) => {
    seen.auth.push(req.headers.authorization); seen.paths.push(req.url ?? "");
    const base = `http://127.0.0.1:${(srv.address() as AddressInfo).port}`;
    const send = (status: number, body: unknown, headers: Record<string, string> = {}) => {
      res.writeHead(status, { "Content-Type": "application/json", ...headers }); res.end(JSON.stringify(body));
    };
    let raw = "";
    req.on("data", (c) => { raw += c; });
    req.on("end", () => {
      if (req.url === "/.well-known/oauth-protected-resource") return send(200, { resource: `${base}/mcp`, authorization_servers: [base] });
      if (req.url === "/.well-known/oauth-authorization-server") {
        return send(200, { issuer: base, token_endpoint: foreignTokenEndpoint ? "https://elsewhere.test/token" : `${base}/token`,
          device_authorization_endpoint: `${base}/device_authorization` });
      }
      if (req.url === "/device_authorization") {
        return send(200, { device_code: "d", user_code: "BCDF-GHJK", interval: 0, expires_in: 60, verification_uri: "http://127.0.0.1/device" });
      }
      if (req.url === "/token") return send(200, { access_token: "bench-at", token_type: "Bearer" });
      if (req.url === "/mcp") {
        if (req.headers.authorization !== "Bearer bench-at") return send(401, { error: "invalid_token" });
        const body = JSON.parse(raw);
        if (body.method === "initialize") return send(200, { jsonrpc: "2.0", id: body.id, result: {} }, { "mcp-session-id": "s" });
        if (body.method === "tools/call") {
          return send(200, { jsonrpc: "2.0", id: body.id, result: { content: [{ type: "text", text: JSON.stringify({ entries: [], count: 0 }) }] } });
        }
        return send(202, {});
      }
      send(404, {});
    });
  });
  return new Promise<{ url: string; seen: typeof seen; close: () => void }>((ok) =>
    srv.listen(0, "127.0.0.1", () => ok({ url: `http://127.0.0.1:${(srv.address() as AddressInfo).port}`, seen, close: () => srv.close() })));
}

async function main(): Promise<number> {
  const saved = process.env.RISEN_LEARNING_URL;
  // (f) the vector: one normalisation in the three SDKs
  check("the vector's origins", vector.origins.every((c: any) => doorOrigin(c.endpoint) === c.origin));
  check("the vector's doors: accepted or refused alike", vector.checked.every((c: any) =>
    c.door === null ? refused(() => checkedDoor(c.url), "DOOR_REFUSED") : checkedDoor(c.url) === c.door));
  const named = new NodeHeldLanes({ keychain: { get: () => "11".repeat(32), set: () => {} } });
  const names = vector.held_lanes.endpoints.map((e: string) => named.place("11".repeat(32), e, "s", "t", "i"));
  check("the vector's held paths: one file name per door", new Set(names).size === names.length);
  // (a) the variable, checked before any call
  delete process.env.RISEN_LEARNING_URL;
  check("unset: the door is https://ai.dieidos.io", door() === DEFAULT_ENDPOINT);
  process.env.RISEN_LEARNING_URL = "http://localhost:18835";
  check("http on a name is refused by name", refused(() => new Client(), "DOOR_REFUSED"));
  process.env.RISEN_LEARNING_URL = "http://127.1:18835";
  check("the loopback not written in digits is refused", refused(() => door(), "DOOR_REFUSED"));
  process.env.RISEN_LEARNING_URL = "http://127.0.0.1:18835";
  check("the loopback in digits is the door", door() === "http://127.0.0.1:18835");
  check("an endpoint given wins", door("https://given.example.test") === "https://given.example.test");
  // (b) the server's addresses on its issuer's origin
  const foreign = await standInDoor(true);
  try { await discover(foreign.url); check("a token endpoint on another origin is refused", false); }
  catch (e) { check("a token endpoint on another origin is refused", e instanceof LoginError && e.code === "DISCOVERY"); }
  foreign.close();
  // (c), (d) a kept sign-in never goes to another door; the door said with the code
  const d = await standInDoor();
  const chain = standInKeychain();
  const real = account(DEFAULT_ENDPOINT, DEFAULT_CLIENT_ID);
  chain.store.set(real, JSON.stringify({ access: "real-at", refresh: "real-rt", client_id: DEFAULT_CLIENT_ID }));
  const touched: string[] = [];
  const spy = { ...chain, get: (a: string) => { touched.push(a); return chain.get(a); }, set: (a: string, v: string) => { touched.push(a); chain.set(a, v); } };
  process.env.RISEN_LEARNING_URL = d.url;
  const said: string[] = [];
  const c = await Client.login({ say: (l) => said.push(l), keychain: spy, post: null });
  await c.read();
  check("the door is said first, with the code", said[0] === `service: ${d.url}` && said.some((l) => l.includes("BCDF-GHJK")));
  check("no Authorization of ai.dieidos.io reaches the other door", !d.seen.auth.some((a) => a?.includes("real")));
  check("ai.dieidos.io's entry neither read nor written", !touched.includes(real) && chain.store.get(real)?.includes("real-at"));
  d.close();
  // (g) a held path's file is the door's own: under door B, the same session, token and Idea never open door A's
  let kept = "";
  const dir = mkdtempSync(join(tmpdir(), "door-setting-"));
  const held = new NodeHeldLanes({ keychain: { get: () => kept || null, set: (v) => { kept = v; } }, root: dir });
  const sent: Record<string, unknown>[] = [];
  const seal = async (f: Record<string, unknown>) => { sent.push(f); return wireAnswer({ acts: 1, aimer: Buffer.from("x").toString("base64"), tag: "ab" }); };
  await held.ask({ token: "t", idea: "i" }, "http://127.0.0.1:18835/mcp", "s", "seal", {}, seal);
  await held.ask({ token: "t", idea: "i" }, "http://127.0.0.1:18836/mcp", "s", "seal", {}, seal);
  check("under door B, door A's path is not loaded", !("tag" in sent[1]) && (sent[1] as any)[WIRE_BYTES] === undefined
    && readdirSync(dir).filter((f) => f.endsWith(".lane")).length === 2);
  rmSync(dir, { recursive: true, force: true });
  // Security's A, B, C: an endpoint given checked alike, the server's scheme, an ASCII host
  check("an endpoint given is checked like the variable", ["http://localhost:18835", "http://example.test", "https://u:p@example.test",
    "https://example.test/other", "https://bücher.example", "http://127.1:1"].every((u) => refused(() => new Client("t", u), "DOOR_REFUSED")));
  check("an endpoint given may name /mcp", door("https://example.test/mcp") === "https://example.test/mcp" && door("http://127.0.0.1:18835") === "http://127.0.0.1:18835");
  const realFetch = globalThis.fetch;
  const asked: string[] = [];
  globalThis.fetch = (async (url: string) => { asked.push(String(url)); return new Response(JSON.stringify(String(url).endsWith("oauth-protected-resource")
    ? { resource: "https://door.example.test/mcp", authorization_servers: ["http://door.example.test"] }
    : { issuer: "http://door.example.test", token_endpoint: "http://door.example.test/token" }), { status: 200 }); }) as typeof fetch;
  try { await discover("https://door.example.test"); check("an https door naming an http server is refused", false); }
  catch (e) { check("an https door naming an http server is refused", e instanceof LoginError && e.code === "DISCOVERY"); }
  finally { globalThis.fetch = realFetch; }
  check("refused before any call to that server", !asked.some((u) => u.startsWith("http://")));
  // the command line: a bad variable refused by name
  process.env.RISEN_LEARNING_URL = "http://example.test";
  const errs: string[] = [];
  const code = await cli(["logout"], { out: () => {}, err: (l) => errs.push(l), env: process.env, keychain: standInKeychain(), post: null as any });
  check("the command line refuses a bad variable", code === 1 && errs.some((l) => l.includes("DOOR_REFUSED")));
  if (saved === undefined) delete process.env.RISEN_LEARNING_URL; else process.env.RISEN_LEARNING_URL = saved;
  for (const [n, ok] of checks) console.log(`  ${ok ? "ok " : "NON"} ${n}`);
  const failed = checks.filter(([, ok]) => !ok).length;
  console.log(failed ? `${failed} failed` : `all ${checks.length} hold`);
  return failed ? 1 : 0;
}

main().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
