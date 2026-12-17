// `AsyncClient.login` — the same OAuth as the connector of mcp.dieidos.io (« un seul écosystème »), against a
// stand-in authorisation server built on its contract (the Python SDK's `test_login.py`): discovery (RFC 9728, 8414),
// the fixed public client (never a registration, RFC 7591, from the terminal), the device grant (RFC 8628) and the browser on the local loopback (RFC 8252, PKCE S256),
// the refresh on a 401. No network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { createHash } from "node:crypto";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { AsyncClient, RisenLearningError } from "../src/index.js";
import { ENGINE_SENDS } from "../src/client.js";
import { CLIENT_ID_ENV, DEFAULT_CLIENT_ID, DEVICE_GRANT, deviceLogin, discover, hasDisplay, LoginError, openable, renewed, type Tokens } from "../src/oauth.js";
import { SYSTEM_OPENED } from "./no-real-keychain.js";
import { standInKeychain } from "./keychain_stand_in.js";
import { account as signInAccount, load as loadSignIn, readEntry, refusalSaid, save as keepSignIn, signInService } from "../src/kept_sign_in.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const state = { polls: 0, refreshed: 0, codes: new Map<string, string>(), clients: new Map<string, string[]>([[DEFAULT_CLIENT_ID, ["loopback", DEVICE_GRANT]]]), registrations: 0, calls: [] as [string | undefined, string][],
  sent: {} as Record<string, string | undefined>, authorizedBy: "", deviceBy: "", rotate: true, refreshSent: "", resource: undefined as string | undefined, issuer: undefined as string | undefined,
  redirect: undefined as string | undefined, movedHits: 0, page: undefined as string | undefined };
const body = (req: IncomingMessage) => new Promise<string>((ok) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => ok(s)); });
const send = (res: ServerResponse, status: number, o: unknown, h: Record<string, string> = {}) => {
  res.writeHead(status, { "Content-Type": "application/json", ...h });
  res.end(o === null ? "" : JSON.stringify(o));
};

const server = createServer(async (req, res) => {
  const raw = await body(req);
  let u = new URL(req.url ?? "/", base);
  if (u.pathname.startsWith("/moved/")) { state.movedHits++; u = new URL(u.pathname.slice("/moved".length), base); } // where a redirection would lead
  else if (state.redirect && u.pathname === state.redirect) return send(res, 302, null, { Location: `${base}/moved${u.pathname}` });
  const f: Record<string, any> = (req.headers["content-type"] ?? "").startsWith("application/json") ? (raw ? JSON.parse(raw) : {})
    : Object.fromEntries(new URLSearchParams(raw));
  if (u.pathname === "/.well-known/oauth-protected-resource") return send(res, 200, { resource: state.resource ?? `${base}/mcp`, authorization_servers: [base] });
  if (u.pathname === "/.well-known/oauth-authorization-server")
    return send(res, 200, { issuer: state.issuer ?? base, authorization_endpoint: `${base}/oauth/authorize`, token_endpoint: `${base}/oauth/token`,
      registration_endpoint: `${base}/oauth/register`, device_authorization_endpoint: `${base}/oauth/device_authorization` });
  if (u.pathname === "/oauth/authorize") { // the person consents at once: the code goes back to the loopback
    const q = u.searchParams;
    const allowed = state.clients.get(q.get("client_id")!) ?? []; // a fixed client: any port of the loopback (RFC 8252 §7.3)
    const redirect = q.get("redirect_uri")!;
    if (!(allowed.includes(redirect) || (allowed.includes("loopback") && redirect.startsWith("http://127.0.0.1:")))
        || q.get("code_challenge_method") !== "S256") return send(res, 400, {});
    state.authorizedBy = q.get("client_id")!;
    state.codes.set("c1", q.get("code_challenge")!);
    state.sent.authorize = q.get("resource") ?? undefined;
    return send(res, 302, null, { Location: `${q.get("redirect_uri")}?code=c1&state=${q.get("state")}` });
  }
  if (u.pathname === "/oauth/register") {
    state.registrations++;
    const cid = `cl-${state.clients.size}`;
    state.clients.set(cid, f.redirect_uris);
    return send(res, 200, { client_id: cid });
  }
  if (u.pathname === "/oauth/device_authorization") {
    if (!state.clients.get(f.client_id)?.includes(DEVICE_GRANT)) return send(res, 400, { error: "invalid_client" });
    state.sent.device_authorization = f.resource;
    state.deviceBy = f.client_id;
    return send(res, 200, { device_code: "dev-1", user_code: "BCDF-GHJK", interval: 0, verification_uri: "https://as/oauth/device",
      expires_in: 60, verification_uri_complete: state.page ?? "https://as/oauth/device?user_code=BCDFGHJK" });
  }
  if (u.pathname === "/oauth/token") {
    state.sent[f.grant_type] = f.resource;
    if (f.grant_type === DEVICE_GRANT) {
      state.polls++;
      if (state.polls === 1) return send(res, 400, { error: "authorization_pending" });
      if (state.polls === 2) return send(res, 400, { error: "slow_down" });
      return send(res, 200, { access_token: "at-device", refresh_token: "rt-1", token_type: "Bearer" });
    }
    if (f.grant_type === "authorization_code") {
      const chal = createHash("sha256").update(f.code_verifier).digest("base64url");
      const kept = state.codes.get(f.code);
      state.codes.delete(f.code);
      if (kept !== chal) return send(res, 400, { error: "invalid_grant" });
      return send(res, 200, { access_token: "at-browser", refresh_token: "rt-2", token_type: "Bearer" });
    }
    if (f.grant_type === "refresh_token") {
      if (f.refresh_token === "rt-dead") return send(res, 400, { error: "invalid_grant" }); // unknown here: dead
      state.refreshed++;
      state.refreshSent = f.refresh_token;
      return send(res, 200, { access_token: "at-renewed", token_type: "Bearer", ...(state.rotate ? { refresh_token: "rt-3" } : {}) });
    }
  }
  if (u.pathname === "/mcp") { // the door: 401 to the first token, then a session
    state.calls.push([req.headers.authorization, f.method]);
    if (req.headers.authorization !== "Bearer at-renewed") return send(res, 401, { error: "invalid_token" });
    if (f.method === "initialize") return send(res, 200, { jsonrpc: "2.0", id: f.id, result: {} }, { "mcp-session-id": "s" });
    if (f.method === "tools/call")
      return send(res, 200, { jsonrpc: "2.0", id: f.id, result: { content: [{ type: "text", text: JSON.stringify({ entries: [], count: 0 }) }] } });
    return send(res, 202, null);
  }
  return send(res, 404, {});
});
let base = "";

async function main(): Promise<number> {
  await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;

  const checks: [string, boolean][] = [];
  const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

  delete process.env[CLIENT_ID_ENV];
  const said: string[] = [];
  await AsyncClient.login(base, { keychain: standInKeychain(), say: (l) => said.push(l) });
  check("by default, the device grant: a code to type, the poll kept and slowed, the tokens",
    state.polls === 3 && said.some((l) => l.includes("BCDF-GHJK") && l.includes("user_code=")));
  check("with no client given, none in the environment: the fixed public client, no registration",
    state.deviceBy === "risen-learning-personal" && state.registrations === 0);
  check("the sign-in kept here says, once, what will leave", said.filter((l) => l === ENGINE_SENDS).length === 1
    && ENGINE_SENDS.includes("never a value"));
  const browse = (u: string) => fetch(u);
  state.clients.set("sdk-env", ["loopback", DEVICE_GRANT]);
  state.clients.set("sdk-arg", ["loopback"]);
  const known = new Set(state.clients.keys());
  const unregistered = () => state.clients.size === known.size;
  process.env[CLIENT_ID_ENV] = "sdk-env";
  try {
    await AsyncClient.login(base, { keychain: standInKeychain(), device: false, openUrl: browse });
    check("RISEN_LEARNING_CLIENT_ID: the browser and the loopback with that client, no registration",
      state.authorizedBy === "sdk-env" && unregistered());
    await AsyncClient.login(base, { keychain: standInKeychain(), device: false, clientId: "sdk-arg", openUrl: browse });
    check("an explicit clientId wins over RISEN_LEARNING_CLIENT_ID, still no registration", state.authorizedBy === "sdk-arg" && unregistered());
    const polls = state.polls;
    state.polls = 2; // granted at the next poll
    await AsyncClient.login(base, { keychain: standInKeychain(), device: true, say: (l) => said.push(l) });
    check("device: true with RISEN_LEARNING_CLIENT_ID: the code grant, that client, no registration",
      state.polls === 3 && state.deviceBy === "sdk-env" && unregistered());
    state.polls = polls;
  } finally {
    delete process.env[CLIENT_ID_ENV];
  }
  check("DEFAULT_CLIENT_ID is the SDK's fixed public client", DEFAULT_CLIENT_ID === "risen-learning-personal");
  const rl = await AsyncClient.login(base, { keychain: standInKeychain(), device: false, openUrl: browse });
  check("device: false: the browser and the loopback, under the fixed public client, no registration",
    state.authorizedBy === DEFAULT_CLIENT_ID && unregistered() && state.registrations === 0);
  check("the session reads the cabinet's door", JSON.stringify(await rl.read("tableau")) === JSON.stringify({ entries: [], count: 0 }));
  check("the browser and the loopback, then a 401 renews the access token once, by its refresh token",
    state.refreshed === 1 && state.calls[0][0] === "Bearer at-browser" && state.calls.at(-1)![0] === "Bearer at-renewed");
  // without a post, the sign-in is kept in the secure store, found by the next process
  const chain = standInKeychain();
  const first = await AsyncClient.login(base, { keychain: chain, device: false, openUrl: browse });
  check("the sign-in is kept in the keychain, named by no door and no person",
    chain.store.size === 1 && [...chain.store.keys()][0].startsWith("sign-in-v1:") && ![...chain.store.keys()][0].includes("127.0.0.1"));
  const stateBefore = JSON.stringify(state);
  const found = await AsyncClient.login(base, { keychain: chain, device: false, openUrl: () => { throw new Error("asked again"); } });
  check("another process signs in by the kept sign-in: nothing asked again", found.token === first.token && JSON.stringify(state) === stateBefore);
  const [entryName, entryText] = [...chain.store.entries()][0];
  check("the entry keeps no address: the refresh goes where the door's discovery says",
    JSON.stringify(Object.keys(JSON.parse(entryText)).sort()) === JSON.stringify(["access", "client_id", "refresh"]));
  chain.store.set(entryName, JSON.stringify({ ...JSON.parse(entryText), tokenEndpoint: "https://elsewhere.test/token" }));
  const forged = await AsyncClient.login(base, { keychain: chain, device: false, openUrl: () => { throw new Error("asked again"); } });
  check("an address slipped into the entry is never used", forged.token === first.token && JSON.parse(chain.store.get(entryName)!).tokenEndpoint === "https://elsewhere.test/token");
  check("logout erases the kept sign-in", (await found.logout()) === true && chain.store.size === 0);
  // Windows Credential Manager holds 2,560 bytes (1,280 UTF-16 characters): a stand-in that keeps the same bound
  const bounded = standInKeychain();
  const boundedSet = bounded.set;
  bounded.set = (a, v) => { if (v.length > 1280) throw new Error("CredWrite: the stub received bad data"); boundedSet(a, v); };
  const long: Tokens = { access: "a".repeat(1500), refresh: "rt-2", clientId: "risen-learning-personal", tokenEndpoint: `${base}/oauth/token` };
  check("a real-size access token: the refresh token alone is kept, within the bound",
    keepSignIn(bounded, base, long) && !("access" in JSON.parse([...bounded.store.values()][0])));
  const refreshedBefore = state.refreshed;
  const short = await AsyncClient.login(base, { keychain: bounded, device: false, openUrl: () => { throw new Error("asked again"); } });
  check("then the next sign-in renews it by the refresh token, asks nothing, and keeps the new one",
    short.token === "at-renewed" && state.refreshed === refreshedBefore + 1 && [...bounded.store.values()][0].includes("at-renewed"));
  // a sign-in kept by its refresh token alone that the door refuses is erased, then asked anew
  const dead = standInKeychain();
  keepSignIn(dead, base, { ...long, access: "", refresh: "rt-dead" });
  let erasedFirst = false;
  const deadSaid: string[] = [];
  const wasTTY = process.stdout.isTTY;
  (process.stdout as any).isTTY = true; // a person at the terminal: asked anew
  const anew = await AsyncClient.login(base, { keychain: dead, device: false, say: (l) => deadSaid.push(l),
    openUrl: (url) => { erasedFirst = dead.store.size === 0; deadSaid.push("(the page opened)"); return browse(url); } });
  (process.stdout as any).isTTY = wasTTY;
  check("the refusal is said before the new sign-in is asked",
    deadSaid[0] === "The kept sign-in was refused by the door: sign in again." && deadSaid.at(-2) === "(the page opened)"
    && deadSaid.at(-1) === ENGINE_SENDS); // kept anew, it says what will leave
  check("a kept sign-in the door refuses is erased, then a new sign-in is asked and kept",
    erasedFirst && anew.token === "at-browser" && [...dead.store.values()][0].includes("rt-2"));
  // a renewal the door refuses says why, in the text of its UNAUTHORIZED alone
  const ending = standInKeychain();
  keepSignIn(ending, base, { ...long, access: "at-old", refresh: "rt-dead" });
  const ended = await AsyncClient.login(base, { keychain: ending, device: false, openUrl: () => { throw new Error("asked again"); } });
  let endedSaid = "";
  try { await (ended as any).refreshAccess(); } catch (e) { endedSaid = e instanceof RisenLearningError && e.code === "UNAUTHORIZED" ? e.message : String(e); }
  check("a renewal the door refuses keeps its cause in the text: (invalid_grant), no new code",
    endedSaid.includes("the session ended (invalid_grant): AsyncClient.login() again") && !endedSaid.includes("rt-dead"));
  check("an entry past the bound even without its access token is not kept",
    !keepSignIn(bounded, base, { ...long, access: "a", refresh: "r".repeat(1500) }));
  // the same entry in the three SDKs (vectors/kept-sign-in-v1.json)
  const vector = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "kept-sign-in-v1.json"), "utf8"));
  check("the kept entry is the one vector the three SDKs read", vector.cases.every((c: any) => {
    const one = standInKeychain(new Map([[c.account, c.entry]]));
    const got = loadSignIn(one, c.endpoint, c.client_id, { token_endpoint: `${base}/oauth/token` });
    return signInAccount(c.endpoint, c.client_id) === c.account && signInService(c.account) === c.keychain[0]
      && c.keychain[1] === c.account && got !== null && got.access === c.access && got.refresh === c.refresh;
  }));
  // two processes, one sign-in: the second takes the tokens the first renewed, and renews nothing (a refresh token
  // already turned, replayed, would revoke the whole family at the door)
  const shared = standInKeychain();
  const one = await AsyncClient.login(base, { keychain: shared, device: false, openUrl: browse });
  const two = await AsyncClient.login(base, { keychain: shared, device: false, openUrl: () => { throw new Error("asked again"); } });
  await one.read("tableau");
  const renewedOnce = state.refreshed;
  await two.read("tableau");
  check("a second process takes the renewed sign-in from the keychain, renews nothing",
    state.refreshed === renewedOnce && two.token === "at-renewed");
  state.refreshed = refreshedBefore; // the renewal counted below is the 401's alone
  const locked = { ...standInKeychain(), set: () => { throw new Error("locked"); } };
  const lockedTold: string[] = [];
  await AsyncClient.login(base, { keychain: locked, device: false, openUrl: browse, say: (l) => lockedTold.push(l) });
  check("a keychain that refuses to keep the sign-in: said, memory only", lockedTold.some((l) => l.includes("refused to keep")));
  check("G1: not kept here, nothing said of the engine", !lockedTold.includes(ENGINE_SENDS));
  check("the refusal says the keychain's own reason", lockedTold.some((l) => l.includes("refused to keep the sign-in (locked)")));
  const leaky = { ...standInKeychain(), set: (_a: string, v: string) => { throw new Error(`cannot keep ${v}\u0007`); } };
  const leakyTold: string[] = [];
  await AsyncClient.login(base, { keychain: leaky, device: false, openUrl: browse, say: (l) => leakyTold.push(l) });
  const refusedLine = leakyTold.find((l) => l.includes("refused to keep")) ?? "";
  check("a reason that holds the sign-in is not said, nor any token", refusedLine !== "" && !refusedLine.includes("(")
    && !leakyTold.some((l) => l.includes("cannot keep") || l.includes("at-")));
  check("a reason is cut at 200 characters, without control characters",
    refusalSaid(new Error(`x\u0000y${"z".repeat(300)}`), []) === `x y${"z".repeat(197)}`);
  // On Windows `@napi-rs/keyring` 2.1.2 reads an empty string from a new entry object: the entry is found by
  // its service, target and account instead; elsewhere, as before
  const native = (listed: { account: string; password: string }[], own: string | null) => ({
    findCredentials: (service: string, target: string) => service === "s" && target === "s" ? listed : [],
    Entry: class { getPassword() { return own; } },
  });
  check("on Windows the entry is read by service, target and account, never by a new entry object",
    readEntry(native([{ account: "b", password: "pb" }, { account: "a", password: "pa" }], ""), "s", "a", "win32") === "pa"
    && readEntry(native([{ account: "b", password: "pb" }], "stale"), "s", "a", "win32") === null
    && readEntry(native([{ account: "a", password: "" }], null), "s", "a", "win32") === null);
  check("elsewhere the entry is read as before; an empty one is none",
    readEntry(native([], "pa"), "s", "a", "linux") === "pa" && readEntry(native([], ""), "s", "a", "darwin") === null);
  const told: string[] = [];
  await AsyncClient.login(base, { keychain: null, say: (l) => told.push(l) });
  check("without a keychain, the sign-in stays in memory, said plainly", told.some((l) => l.includes("No secure store")));
  let refused = false;
  try { await new AsyncClient("k", base).read("x"); } catch (e) { refused = e instanceof RisenLearningError && e.code === "UNAUTHORIZED"; }
  check("a key, not signed in, is refused without a renewal", refused && state.refreshed === 1);
  const door = `${base}/mcp`;
  check("RFC 8707: the resource sent to the authorisation, the code, the device grant, its poll and the refresh",
    ["authorize", "authorization_code", "device_authorization", DEVICE_GRANT, "refresh_token"].every((k) => state.sent[k] === door));
  state.rotate = false;
  const before: Tokens = { access: "at-browser", refresh: "rt-3", clientId: "cl-1", tokenEndpoint: `${base}/oauth/token`, resource: door };
  const kept = await renewed(before);
  check("a refresh with no new refresh token keeps the previous one (tolerant rotation)",
    kept.access === "at-renewed" && kept.refresh === "rt-3" && kept.resource === door);
  const again = await renewed(kept);
  check("... and the next refresh still sends it", again.refresh === "rt-3" && state.refreshSent === "rt-3" && state.sent.refresh_token === door);
  state.rotate = true;
  const refusedDiscovery = async () => {
    try { await discover(base); return false; } catch (e) { return e instanceof LoginError && e.code === "DISCOVERY"; }
  };
  for (const [name, foreign] of [["another host", "https://plugin.example.test/mcp"], ["another port", "http://127.0.0.1:1/mcp"],
    ["another path", `${base}/other`], ["no resource", ""]]) {
    state.resource = foreign;
    check(`discovery refuses a foreign resource (${name})`, await refusedDiscovery());
  }
  state.resource = `${base}/`;
  check("discovery accepts the door's root as its resource", (await discover(base)).resource === `${base}/`);
  state.resource = undefined;
  state.issuer = "https://auth.example.test";
  check("discovery refuses metadata whose issuer is not the server the door names", await refusedDiscovery());
  state.issuer = undefined;
  for (const step of ["/.well-known/oauth-protected-resource", "/.well-known/oauth-authorization-server"]) {
    state.redirect = step;
    check(`discovery refuses a redirection (302 at ${step})`, await refusedDiscovery());
  }
  state.redirect = undefined;
  check("... and never follows it", state.movedHits === 0);
  check("discovery accepts direct metadata", (await discover(base)).issuer === base);

  // the device page: said, then opened once, by the opener given, else the system's (refused here, recorded)
  check("O6: no sign-in above opened the system's browser (its page was not the device endpoint's origin)", SYSTEM_OPENED.length === 0);
  const meta = await discover(base);
  const page = `${base}/oauth/device?user_code=BCDFGHJK`;
  const events: string[] = [];
  state.page = page; state.polls = 0;
  await deviceLogin(meta, (l) => events.push(`say ${l}`), undefined, (u) => events.push(`open ${u}`));
  check("O4: the line said first, then the page opened ONCE, across authorization_pending and slow_down",
    events.length === 2 && events[0].startsWith("say ") && events[1] === `open ${page}` && state.polls === 3);
  state.polls = 0;
  await deviceLogin(meta, () => {});
  check("no opener given: the system's, once, when there is a screen (here refused and recorded by the guard)",
    JSON.stringify(SYSTEM_OPENED) === JSON.stringify(hasDisplay() ? [page] : []));
  SYSTEM_OPENED.length = 0;
  state.polls = 0;
  const toldNoop: string[] = [];
  await AsyncClient.login(base, { keychain: null, say: (l) => toldNoop.push(l), openUrl: () => {} });
  check("O5: an opener that does nothing opens nothing (no variable needed)", SYSTEM_OPENED.length === 0 && toldNoop.some((l) => l.includes("BCDF-GHJK")));
  const port = new URL(base).port;
  const refusedPages: Record<string, string> = {
    "http off the loopback": "http://dieidos.io/oauth/device?user_code=BCDFGHJK",
    "another origin (https)": "https://as/oauth/device?user_code=BCDFGHJK",
    "localhost.evil": `http://localhost.evil:${port}/oauth/device?user_code=BCDFGHJK`,
    "user@": `http://user@127.0.0.1:${port}/oauth/device?user_code=BCDFGHJK`,
    "a space": `${base}/oauth/device?user_code=BCDF GHJK`,
    "an unencoded &": `${base}/oauth/device?user_code=BCDFGHJK&x=1`,
    "a quote": `${base}/oauth/device?user_code="BCDFGHJK`,
    "a control character": `${base}/oauth/device?user_code=BCDF\u0007GHJK`,
    "another port": `http://127.0.0.1:${Number(port) + 1}/oauth/device?user_code=BCDFGHJK`,
  };
  for (const [why, bad] of Object.entries(refusedPages)) {
    const opened: string[] = [], told: string[] = [];
    state.page = bad; state.polls = 0;
    await deviceLogin(meta, (l) => told.push(l), undefined, (u) => opened.push(u));
    check(`O1/O2: not opened, ${why}; the line still said`, opened.length === 0 && told.length === 1 && SYSTEM_OPENED.length === 0);
  }
  state.page = undefined;
  check("O1: re-serialised, never passed raw (scheme lower-cased, fragment dropped)",
    openable(`HTTP://127.0.0.1:${port}/oauth/device?user_code=AB#x`, `${base}/oauth/device_authorization`) === `http://127.0.0.1:${port}/oauth/device?user_code=AB`);
  const savedEnv = Object.fromEntries(["SSH_CONNECTION", "SSH_TTY", "DISPLAY", "WAYLAND_DISPLAY"].map((k) => [k, process.env[k]]));
  for (const k of Object.keys(savedEnv)) delete process.env[k];
  process.env.SSH_CONNECTION = "192.0.2.1 22 192.0.2.2 22";
  const overSsh = hasDisplay();
  delete process.env.SSH_CONNECTION;
  if (process.platform !== "win32" && process.platform !== "darwin") process.env.DISPLAY = ":0";
  const here = hasDisplay();
  for (const [k, v] of Object.entries(savedEnv)) { if (v === undefined) delete process.env[k]; else process.env[k] = v; }
  check("O5: no screen over SSH (and none on a Unix without DISPLAY / WAYLAND_DISPLAY); a screen here", overSsh === false && here === true);
  server.close();

  const width = Math.max(...checks.map(([n]) => n.length));
  for (const [n, ok] of checks) console.log(`${ok ? "ok " : "FAIL"}  ${n.padEnd(width)}`);
  const failed = checks.filter(([, ok]) => !ok).length;
  console.log(`\n${checks.length - failed}/${checks.length} checks passed`);
  return failed ? 1 : 0;
}
main().then((code) => process.exit(code));
