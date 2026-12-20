// `risen-learning` — the command line (NODEHOST-PERSONNEL § 11.5 ⑦): `login`, `logout`, `store list|get|delete`,
// `status`, against a stand-in post, a stand-in door and a stand-in authorisation server (the device grant). Then the
// built `dist/src/cli.js` run for real, as the installer's launcher runs it (`DIEIDOS_DESKTOP_CONFIG`).
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { main } from "../src/cli.js";
import { LocalPost } from "../src/index.js";
import { desktop, post, SEALED, servePost } from "./standin-post.js";
import { standInKeychain } from "./keychain_stand_in.js";
import type { SignInKeychain } from "../src/kept_sign_in.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

/** The door and its authorisation server: discovery (RFC 9728, 8414), registration, the device grant at once. */
async function serveAuth(): Promise<{ url: string; close: () => void }> {
  let base = "";
  const read = (req: IncomingMessage) => new Promise<string>((ok) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => ok(s)); });
  const send = (res: ServerResponse, o: unknown) => { res.writeHead(200, { "content-type": "application/json" }); res.end(JSON.stringify(o)); };
  const srv = createServer(async (req, res) => {
    await read(req);
    const u = new URL(req.url ?? "/", base);
    if (u.pathname === "/.well-known/oauth-protected-resource") return send(res, { resource: base, authorization_servers: [base] });
    if (u.pathname === "/.well-known/oauth-authorization-server")
      return send(res, { issuer: base, authorization_endpoint: `${base}/authorize`, token_endpoint: `${base}/token`, registration_endpoint: `${base}/register`,
        device_authorization_endpoint: `${base}/device` });
    if (u.pathname === "/register") return send(res, { client_id: "cl-1" });
    if (u.pathname === "/device") return send(res, { device_code: "dc", user_code: "ABCD-EFGH", verification_uri: `${base}/activate`, interval: 0, expires_in: 60 });
    if (u.pathname === "/token") return send(res, { access_token: "person-token", refresh_token: "refresh-1", token_type: "Bearer", expires_in: 600 });
    res.writeHead(404); res.end();
  });
  await new Promise<void>((ok) => srv.listen(0, "127.0.0.1", ok));
  base = `http://127.0.0.1:${(srv.address() as AddressInfo).port}`;
  return { url: base, close: () => { srv.closeAllConnections(); srv.close(); } };
}

const KEYCHAIN = standInKeychain(); // never the real secure store

async function run(argv: string[], config: string, env: NodeJS.ProcessEnv = {}, keychain: SignInKeychain | null = KEYCHAIN) {
  const out: string[] = [], err: string[] = [];
  const code = await main(argv, { out: (l) => out.push(l), err: (l) => err.push(l), env, keychain,
    post: new LocalPost({ path: config, say: (l) => err.push(l) }) });
  return { code, out: out.join("\n"), err: err.join("\n") };
}

async function cli() {
  const p = await servePost(), auth = await serveAuth();
  const open = desktop({ state: "open", url: `${p.url}/sdk/v1/` }, undefined, { language: "fr", sdk_door: auth.url });
  const closed = desktop({ state: "closed", reason: "SDK_OWNER_UNKNOWN" }, undefined, { language: "en" });

  let r = await run(["--help"], open);
  check("help: the commands, in the language chosen at the install", r.code === 0 && r.out.includes("store list") && r.out.includes("quatre gestes") && !r.out.includes("Read & Write"));
  r = await run(["frobnicate"], open);
  check("an unknown command: said, exit 2", r.code === 2 && r.err.includes("Commande inconnue"));
  r = await run(["store"], open);
  check("store without its verb: the usage, exit 2", r.code === 2);

  r = await run(["login"], open);
  check("login: the device code said, the token kept at the post", r.code === 0 && r.err.includes("ABCD-EFGH") && r.err.includes("gardée par le poste dieidos")
    && post.items.get("token")?.refresh_token === "refresh-1");
  r = await run(["status"], open);
  check("status: the post ready, the sign-in kept", r.code === 0 && r.out.includes("Poste : prêt") && r.out.includes("Connexion : gardée"));

  post.items.set("store:mon-store", SEALED);
  r = await run(["store", "list"], open);
  check("store list: the stores the post keeps", r.code === 0 && r.out.startsWith("mon-store\t"));
  r = await run(["store", "list", "--json"], open);
  check("store list --json", r.code === 0 && JSON.parse(r.out)[0].name === "mon-store");
  const file = join(mkdtempSync(join(tmpdir(), "rl-cli-")), "mon-store.aimer");
  r = await run(["store", "get", "mon-store", "--out", file], open);
  check("store get --out: the sealed bytes, identical", r.code === 0 && readFileSync(file).equals(Buffer.from(SEALED, "base64")));
  r = await run(["store", "get", "absent"], open);
  check("store get of an unknown store: STORE_UNKNOWN by name, exit 1", r.code === 1 && r.err.startsWith("STORE_UNKNOWN"));
  r = await run(["store", "delete", "mon-store"], open);
  check("store delete", r.code === 0 && !post.items.has("store:mon-store"));
  post.refuse = "TOKEN_WRONG_FIRM";
  r = await run(["store", "list"], open);
  post.refuse = null;
  check("a refusal of the post is said by its name, exit 1", r.code === 1 && r.err.startsWith("TOKEN_WRONG_FIRM"));

  r = await run(["logout"], open);
  check("logout: the token erased at the post", r.code === 0 && !post.items.has("token") && r.err.includes("Déconnecté"));
  r = await run(["store", "list"], open);
  check("store list once logged out: TOKEN_ABSENT, by name", r.code === 1 && r.err.startsWith("TOKEN_ABSENT"));

  r = await run(["status"], closed);
  check("no post (a closed entry): status says why, in English", r.code === 0 && r.out.includes("NodeHost: none (SDK_OWNER_UNKNOWN)"));
  r = await run(["store", "list"], closed);
  check("no post: store is refused by name (POST_ABSENT), exit 1", r.code === 1 && r.err.startsWith("POST_ABSENT"));
  r = await run(["login", "--endpoint", auth.url], closed, {}, null);
  check("no post nor keychain: login keeps the token in memory, nothing on stdout", r.code === 0 && !r.out && r.err.includes("No secure store here"));
  r = await run(["login", "--endpoint", auth.url], closed);
  check("no post: login keeps the sign-in in the system keychain", r.code === 0 && KEYCHAIN.store.size === 1 && r.err.includes("secure store"));
  r = await run(["logout", "--endpoint", auth.url], closed);
  check("no post: logout erases the sign-in kept in the keychain", r.code === 0 && KEYCHAIN.store.size === 0 && r.err.includes("secure store is erased"));

  r = await run(["login", "--endpoint", "http://127.0.0.1:9"], closed, {}, null);
  check("login with no service there: one line, exit 1", r.code === 1 && r.err.startsWith("TRANSPORT: the sign-in service cannot be reached")
    && !r.err.includes("\n"));

  // `hello shop` and `hello accounts` from the folder of an ES module project: their code stays CommonJS
  const esm = mkdtempSync(join(tmpdir(), "rl-esm-"));
  writeFileSync(join(esm, "package.json"), `{"type": "module"}\n`);
  for (const example of ["shop", "accounts"]) for (const who of ["agent-a", "agent-b"]) {
    const ran = spawnSync(process.execPath, ["-r", join(__dirname, "no-real-keychain.js"), "-r", join(__dirname, "no-post.js"),
      join(__dirname, "..", "hello", `${example}.js`), "--handoff", who], { cwd: esm, encoding: "utf8" });
    check(`hello ${example} in an ES module project, ${who}`, ran.status === 0);
    if (ran.status !== 0) console.error(ran.stderr);
  }
  rmSync(esm, { recursive: true, force: true });

  // the built command line, run as the installer's launcher runs it
  const js = join(__dirname, "..", "src", "cli.js");
  check("dist/src/cli.js is built, with its shebang", existsSync(js) && readFileSync(js, "utf8").startsWith("#!/usr/bin/env node"));
  const pkg = JSON.parse(readFileSync(join(__dirname, "..", "..", "package.json"), "utf8"));
  check("package.json names it as the bin risen-learning, inside what it publishes",
    pkg.bin?.["risen-learning"] === "dist/src/cli.js" && pkg.files.includes("dist/src"));
  const env = { ...process.env, DIEIDOS_DESKTOP_CONFIG: open };
  post.items.set("token", { access_token: "person-token", refresh_token: null, expires_at: 4102444800, sub: "a" });
  post.items.set("store:from-the-launcher", SEALED);
  const listed = await new Promise<{ status: number | null; stdout: string }>((ok) => {
    const child = require("node:child_process").spawn(process.execPath, [js, "store", "list"], { env });
    let stdout = "";
    child.stdout.on("data", (c: Buffer) => (stdout += c));
    child.on("close", (status: number | null) => ok({ status, stdout }));
  });
  check("the built cli.js, with DIEIDOS_DESKTOP_CONFIG: store list at the post", listed.status === 0 && listed.stdout.includes("from-the-launcher"));
  const version = execFileSync(process.execPath, [js, "--version"], { env: { ...process.env, DIEIDOS_DESKTOP_CONFIG: closed } }).toString().trim();
  check("the built cli.js --version", version === "0.1.3");
  const bare = spawnSync(process.execPath, [js], { env: { ...process.env, DIEIDOS_DESKTOP_CONFIG: closed } });
  check("the built cli.js with no command: the usage, exit 2", bare.status === 2 && bare.stderr.toString().includes("risen-learning login"));

  // `risen-learning map`, in Node alone: no other program is looked for before the code asks for its indexer
  const help = spawnSync(process.execPath, [js, "map", "--help"], { env: { ...process.env, PATH: "" }, encoding: "utf8" });
  check("map --help: its options and its exit codes", help.status === 0 && help.stdout.includes("--accept") && help.stdout.includes("Exit codes"));
  const wrong = spawnSync(process.execPath, [js, "map", "--nope"], { env: { ...process.env, PATH: "" }, encoding: "utf8" });
  check("map with an unknown option: the usage, exit 2", wrong.status === 2 && wrong.stderr.includes("unknown option: --nope"));

  p.close(); auth.close();
}

cli().then(() => {
  const width = Math.max(...checks.map(([n]) => n.length));
  for (const [n, ok] of checks) console.log(`${ok ? "ok " : "FAIL"}  ${n.padEnd(width)}`);
  const failed = checks.filter(([, ok]) => !ok).length;
  console.log(`\n${checks.length - failed}/${checks.length} checks passed`);
  process.exitCode = failed ? 1 : 0;
}, (e) => { console.error(e); process.exitCode = 1; });
