// An access token near its end is renewed before the call, not after its 401 (the Python SDK's
// `test_a_token_near_its_end_is_renewed_before_the_call`): a door that refuses an expired token may cut a large body
// instead of answering 401. `exp` is read only to choose when; a token that is no JWT, or far from its end, is never
// renewed early; two calls at once renew once. A stand-in door on the loopback, no network, no real secure store.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import { AsyncClient } from "../src/index.js";

const jwt = (exp: number) => {
  const part = (o: object) => Buffer.from(JSON.stringify(o)).toString("base64url");
  return `${part({ alg: "EdDSA" })}.${part({ exp })}.sig`;
};
const now = () => Date.now() / 1000;

const carried: string[] = []; // the bearer of each tools/call
const body = (req: IncomingMessage) => new Promise<string>((ok) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => ok(s)); });
const server = createServer(async (req, res) => {
  const f = JSON.parse((await body(req)) || "{}");
  const reply = (status: number, o: unknown, h: Record<string, string> = {}) => {
    res.writeHead(status, { "Content-Type": "application/json", ...h });
    res.end(o === null ? "" : JSON.stringify(o));
  };
  if (f.method === "initialize") return reply(200, { jsonrpc: "2.0", id: f.id, result: {} }, { "mcp-session-id": "s" });
  if (f.method === "tools/call") {
    carried.push(String(req.headers.authorization));
    return reply(200, { jsonrpc: "2.0", id: f.id, result: { content: [{ type: "text", text: JSON.stringify({ entries: [], count: 0 }) }] } });
  }
  return reply(202, null);
});

async function main(): Promise<number> {
  await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
  const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const checks: [string, boolean][] = [];
  const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

  // a token near its end: renewed once, before the call; the call carries the renewed token
  let renewals = 0;
  const fresh = jwt(now() + 3600);
  const renew = async () => { renewals++; await new Promise((r) => setTimeout(r, 50)); return fresh; };
  const near = new AsyncClient(jwt(now() + 3), base, { refreshAccess: renew });
  await near.read("tableau");
  check("a token near its end is renewed before the call, and the call carries the renewed token",
    renewals === 1 && carried.at(-1) === `Bearer ${fresh}`);
  await near.read("tableau");
  check("a token far from its end is not renewed again", renewals === 1);

  // two calls at once, one client, a token near its end: one renewal, shared (a refresh token is spent once)
  renewals = 0;
  const both = new AsyncClient(jwt(now() + 3), base, { refreshAccess: renew });
  await Promise.all([both.read("tableau"), both.read("tableau")]);
  check("two calls at once renew it once", renewals === 1 && carried.slice(-2).every((b) => b === `Bearer ${fresh}`));

  // no `exp` near: never renewed early
  for (const [name, token] of [["an opaque token", "opaque-token"], ["three parts that are no JWT", "a.b.c"],
                               ["a JWT far from its end", jwt(now() + 3600)], ["a JWT without exp", "e30.e30.sig"]]) {
    let early = 0;
    const c = new AsyncClient(token, base, { refreshAccess: async () => { early++; return fresh; } });
    await c.read("tableau");
    check(`${name}: not renewed early`, early === 0 && carried.at(-1) === `Bearer ${token}`);
  }

  // without a refresh, nothing to renew: the token is sent as it is
  const bare = new AsyncClient(jwt(now() + 3), base);
  await bare.read("tableau");
  check("without a refresh, a token near its end is sent as it is", carried.at(-1)?.startsWith("Bearer ") && renewals === 1);

  server.close();
  for (const [n, ok] of checks) console.log(`${ok ? "✔" : "✘"} ${n}`);
  return checks.every(([, ok]) => ok) ? 0 : 1;
}

main().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
