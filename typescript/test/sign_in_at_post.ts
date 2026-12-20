// The sign-in kept by the dieidos NodeHost of this computer: one place, one renewal for every program, and a sign-out that
// leaves nothing. The NodeHost and the door are played here: nothing real is reached.
import "./no-real-keychain.js";
import { mkdtempSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Client, keptClient } from "../src/client.js";
import { account, save, type SignInKeychain } from "../src/kept_sign_in.js";
import { DEFAULT_CLIENT_ID as SDK } from "../src/oauth.js";
import { LocalPost, PostRefused, proveWait } from "../src/post.js";
import * as atPost from "../src/sign_in_at_post.js";
import { standInKeychain } from "./keychain_stand_in.js";

process.env.RISEN_LEARNING_LANES = mkdtempSync(join(tmpdir(), "rl-at-post-"));
atPost.restart.waitMs = 600;
let failures = 0;
function check(name: string, ok: boolean): void {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}`);
  if (!ok) failures++;
}
const jwt = (n: string, ttl = 600, clientId: string = SDK) =>
  `h.${Buffer.from(JSON.stringify({ n, client_id: clientId, exp: Date.now() / 1000 + ttl })).toString("base64url")}.s`;

/** What the NodeHost keeps, shared by the posts of every program. `down`: why it does not answer. */
const node = { kept: null as any, down: null as string | null, refuse: null as string | null };
class StandIn extends LocalPost {
  override get absent(): string | null { return node.down; }
  override async present(): Promise<boolean> { return node.down === null; }
  override async call(route: string, body: Record<string, any> = {}): Promise<any> {
    if (node.down) return null;
    if (route === "token/get") {
      if (!node.kept) throw new PostRefused("TOKEN_ABSENT", "none", 404);
      return { ...node.kept };
    }
    if (route === "token/put") {
      if (node.refuse) throw new PostRefused(node.refuse, "refused", 403);
      node.kept = { ...body, expires_at: Number(atPost.claims(body.access_token).exp) };
      return { kept: true };
    }
    const deleted = node.kept !== null;
    node.kept = null;
    return { deleted };
  }
}

/** The door: a refresh token serves once, and a second use ends the whole family. */
const door = { live: "r0", renewals: 0, ended: false, revoked: [] as string[], revokes: true, during: () => {} };
const server = createServer((req, res) => {
  let raw = "";
  req.on("data", (c) => (raw += c));
  req.on("end", async () => {
    const at = `http://127.0.0.1:${(server.address() as AddressInfo).port}`, form = new URLSearchParams(raw);
    const send = (status: number, body: unknown) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(body)); };
    if (req.url!.endsWith("oauth-protected-resource")) return send(200, { resource: at, authorization_servers: [at] });
    if (req.url!.endsWith("oauth-authorization-server")) {
      return send(200, { issuer: at, token_endpoint: at + "/token", revocation_endpoint: at + "/revoke", device_authorization_endpoint: at + "/device" });
    }
    if (req.url === "/revoke") { door.revoked.push(form.get("token")!); return send(door.revokes ? 200 : 503, {}); }
    if (req.url === "/device") return send(200, { device_code: "d", user_code: "U", verification_uri: at, interval: 0, expires_in: 5 });
    if (form.get("grant_type") !== "refresh_token") return send(200, { access_token: jwt("new"), refresh_token: "n0", token_type: "Bearer" });
    await new Promise((ok) => setTimeout(ok, 50));
    door.during();
    if (door.ended || form.get("refresh_token") !== door.live) { door.ended = true; return send(400, { error: "invalid_grant" }); }
    door.live = `r${++door.renewals}`;
    return send(200, { access_token: jwt(door.live), refresh_token: door.live, token_type: "Bearer" });
  });
});

async function main(): Promise<void> {
  await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
  const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const err: string[] = [];
  atPost.told.err = (line) => { err.push(line); };
  let chain: SignInKeychain & { store: Map<string, string> };
  const fresh = (ttl: number | null = 600, clientId?: string) => {
    Object.assign(door, { live: "r0", renewals: 0, ended: false, revoked: [], revokes: true, during: () => {} });
    Object.assign(node, { kept: ttl === null ? null : { access_token: jwt("a0", ttl, clientId), refresh_token: "r0", expires_at: Date.now() / 1000 + ttl },
      down: null, refuse: null });
    chain = standInKeychain() as typeof chain;
    err.length = 0;
  };
  const login = (said: string[] = [], openUrl: (u: string) => unknown = () => {}) =>
    Client.login(url, { post: new StandIn(), keychain: chain, say: (l) => { said.push(l); }, openUrl });
  const code = async (act: () => Promise<unknown>) => { try { await act(); return "none"; } catch (e: any) { return `${e.code} ${e.message}`; } };
  const inStore = () => save(chain, url, { access: "old", refresh: "old", clientId: SDK, tokenEndpoint: url + "/token" });

  fresh();
  let said: string[] = [];
  let client = await login(said);
  check("a second program finds the sign-in without a code", client.token === node.kept.access_token && door.renewals === 0
    && said.length === 1 && said[0].startsWith("Kept on this machine"));

  fresh(600, "another");
  client = await login(said = []);
  check("another client's sign-in is never taken: a code is asked", node.kept.refresh_token === "n0" && said.some((l) => l.includes("U")));

  fresh(-5);
  const all = await Promise.all([login(), login(), login()]);
  check("programs that renew together renew once", door.renewals === 1 && !door.ended && all.every((c) => c.token === all[0].token)
    && node.kept.refresh_token === "r1");

  fresh();
  const [one, other] = [await login(), await login()];
  check("a sign-out erases and ends the sign-in at the door", (await one.logout()) && door.revoked.join() === "r0" && node.kept === null);
  check("a sign-out is never undone by an open program", (await code(() => (other as any).refreshAccess())).startsWith("UNAUTHORIZED")
    && other.token === undefined && node.kept === null && door.renewals === 0);

  fresh();
  client = await login();
  door.during = () => { node.kept = null; };
  check("a sign-out during the exchange is not undone", (await code(() => (client as any).refreshAccess())).startsWith("UNAUTHORIZED") && node.kept === null);

  fresh();
  client = await login();
  door.during = () => { node.down = "POST_STOPPED"; setTimeout(() => { node.down = null; }, 200); };
  await (client as any).refreshAccess();
  check("a NodeHost that restarts during a renewal keeps the new sign-in", node.kept.refresh_token === "r1" && !err.length && !chain!.store.size);

  fresh();
  client = await login();
  door.during = () => { node.down = "POST_UNREACHABLE"; };
  await (client as any).refreshAccess();
  check("one that stays silent is said, and the secure store never takes its place", err.join() === atPost.NOT_KEPT && !chain!.store.size);
  door.during = () => {};
  node.down = null;
  await (client as any).refreshAccess();
  check("the spent token it still shows is never used again", node.kept.refresh_token === "r2" && !door.ended);
  node.down = "POST_UNREACHABLE";
  check("silent before a renewal: nothing is spent", (await code(() => (client as any).refreshAccess())).startsWith("POST_ABSENT") && door.renewals === 2);

  fresh(null);
  inStore();
  node.down = "POST_STOPPED";
  const before = chain!.store.get(account(url, SDK));
  client = await login(said = []);
  check("a silent NodeHost is never replaced by the secure store", said.at(-1) === atPost.NOT_ANSWERING && chain!.store.get(account(url, SDK)) === before);

  fresh(null);
  inStore();
  await login();
  check("a new sign-in leaves one place", node.kept.refresh_token === "n0" && !chain!.store.size);

  fresh(null);
  node.refuse = "TOKEN_WRONG_FIRM";
  check("the wrong account is told which one", (await code(() => login())).includes("the account that opens your Wall"));

  fresh();
  inStore();
  client = await login();
  check("a sign-out empties both places and ends both at the door", (await client.logout()) && node.kept === null && !chain!.store.size
    && door.revoked.sort().join() === "old,r0");
  check("a second one has nothing left", !(await client.logout()) && door.revoked.length === 2);

  fresh();
  client = await login();
  inStore();
  node.down = "POST_UNREACHABLE";
  const named = await code(() => client.logout());
  check("a sign-out names the place that may still keep it, and empties the other", named.startsWith("LOGOUT_INCOMPLETE") && named.includes("dieidos NodeHost") && !chain!.store.size);

  fresh();
  client = await login();
  door.revokes = false;
  check("a door that does not answer is said, and everything is erased", (await client.logout()) && err.join() === atPost.NOT_REVOKED && node.kept === null);

  check("no NodeHost and nothing kept: no client", (await keptClient(standInKeychain(), url)) === null);

  let proofs = 0;
  const busy = createServer((req, res) => { req.resume(); proofs++; res.writeHead(429); res.end("{}"); });
  await new Promise<void>((ok) => busy.listen(0, "127.0.0.1", ok));
  Object.assign(proveWait, { ms: 120, stepMs: 20 });
  const post = new LocalPost({ desktop: { url: `http://127.0.0.1:${(busy.address() as AddressInfo).port}/sdk/v1/`, key: "k", header: "X" } });
  await post.present();
  check("too many starts are asked again, and never read as no NodeHost", proofs > 1 && post.absent === "RATE_LIMITED" && atPost.silent(post));
  busy.close();
  server.closeAllConnections();
  server.close();
  console.log(failures ? `${failures} FAILED` : "all passed");
  process.exitCode = failures ? 1 : 0;
}

void main();
