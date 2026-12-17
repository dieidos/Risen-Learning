// If renewal fails without a terminal, return the error without starting interactive sign-in.
// With a terminal, report the refusal before prompting. Keep tokens out of errors.
// Use a loopback service and a temporary credential store.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { spawnSync } from "node:child_process";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { AsyncClient } from "../src/index.js";
import { someoneHere } from "../src/oauth.js";
import { save as keepSignIn } from "../src/kept_sign_in.js";
import { standInKeychain } from "./keychain_stand_in.js";

const REFRESH = "rt-REFRESH-RECOGNISABLE-7f3a";
const ACCESS = "at-ACCESS-RECOGNISABLE-9c1e";
const LINE = "The kept sign-in was refused by the door: sign in again.";
const REFUSED = [400, { error: "invalid_grant", error_description: "refresh token unknown" }];

/** The door: its discovery, its token endpoint answering `answer` to a renewal (null: a cut), every other call counted. */
async function door(answer: [number, unknown] | null): Promise<{ base: string; seen: string[]; close: () => void }> {
  const seen: string[] = [];
  const body = (req: IncomingMessage) => new Promise<string>((r) => { let b = ""; req.on("data", (c) => (b += c)); req.on("end", () => r(b)); });
  const send = (res: ServerResponse, status: number, o: unknown) => { res.writeHead(status, { "Content-Type": "application/json" }); res.end(JSON.stringify(o)); };
  let base = "";
  const server = createServer(async (req, res) => {
    const raw = await body(req);
    const path = new URL(req.url ?? "/", "http://x").pathname;
    if (path === "/.well-known/oauth-protected-resource") return send(res, 200, { resource: `${base}/mcp`, authorization_servers: [base] });
    if (path === "/.well-known/oauth-authorization-server") {
      return send(res, 200, { issuer: base, authorization_endpoint: `${base}/oauth/authorize`, token_endpoint: `${base}/oauth/token`,
        device_authorization_endpoint: `${base}/oauth/device_authorization` });
    }
    seen.push(`${path} ${raw}`);
    if (path === "/oauth/token" && answer === null) { req.socket.destroy(); return; }
    if (path === "/oauth/token" && answer !== null) return send(res, answer[0], answer[1]);
    return send(res, 400, { error: "not_here" });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return { base, seen, close: () => server.close() };
}

/** `AsyncClient.login` on a kept sign-in held by its refresh token alone: what was said, sent, kept, and the error. */
async function login(answer: [number, unknown] | null, eraseFails = false): Promise<Record<string, any>> {
  const d = await door(answer);
  const chain = standInKeychain();
  if (eraseFails) chain.delete = () => { throw new Error("the secure store refused to erase"); };
  keepSignIn(chain, d.base, { access: "", refresh: REFRESH, clientId: "risen-learning-personal", tokenEndpoint: `${d.base}/oauth/token` });
  const said: string[] = [];
  const out: Record<string, any> = {};
  try {
    await AsyncClient.login(d.base, { keychain: chain, say: (l) => said.push(l), openUrl: () => { said.push("(the page opened)"); } });
    out.signedIn = true;
  } catch (e: any) {
    Object.assign(out, { code: e?.code ?? e?.name, text: String(e?.message ?? e), debug: `${String(e)} ${JSON.stringify(e)} ${e?.stack ?? ""}` });
  }
  d.close();
  return { ...out, said, seen: d.seen, kept: chain.store.size };
}

async function child(): Promise<void> {
  const mode = process.argv[3];
  const answer = mode === "cut" ? null : mode === "503" ? [503, { error: "temporarily_unavailable" }] : REFUSED;
  console.log("CHILD " + JSON.stringify({ here: someoneHere(), ...(await login(answer as any, mode === "erase-fails")) }));
  process.exit(0);
}

function spawned(mode: string): Record<string, any> {
  const r = spawnSync(process.execPath, ["-r", `${__dirname}/no-post.js`, __filename, "--child", mode],
    { stdio: ["pipe", "pipe", "pipe"], encoding: "utf8", timeout: 120_000, env: Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "RISEN_LEARNING_URL")) });
  const line = (r.stdout ?? "").split(/\r?\n/).find((l) => l.startsWith("CHILD "));
  if (!line) throw new Error(`no answer from the child: ${r.stdout}${r.stderr}`);
  return JSON.parse(line.slice(6));
}

async function main(): Promise<void> {
  const checks: [string, boolean][] = [];
  const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

  const i = spawned("refused");
  check("(i) without a terminal: nobody is here, as the child's own streams say", i.here === false);
  check("(i) the door's refusal is given back as it came: invalid_grant, no sign-in", i.code === "invalid_grant" && !i.signedIn);
  check("(i) the renewal alone was sent: no device request, nothing after the refusal (C5)",
    i.seen.length === 1 && i.seen[0].startsWith("/oauth/token") && i.seen[0].includes("grant_type=refresh_token"));
  check("(i) erased, then said, then the error (C5)", i.kept === 0 && JSON.stringify(i.said) === JSON.stringify([LINE]));
  check("C1: the error carries no token, in its text nor its debug form",
    [REFRESH, ACCESS, "refresh_token="].every((v) => !i.text.includes(v) && !i.debug.includes(v)));
  for (const mode of ["503", "cut"]) {
    const c = spawned(mode);
    check(`C2 (${mode}): without a terminal, the renewal's failure is given back, no device request, nothing said, kept`,
      !c.signedIn && c.code !== "invalid_grant" && c.seen.length === 1 && c.said.length === 0 && c.kept === 1);
  }
  const f = spawned("erase-fails");
  check("C5: the error is given back even when the erasure fails",
    f.code === "invalid_grant" && f.seen.length === 1 && JSON.stringify(f.said) === JSON.stringify([LINE]));

  // D2: a stream whose descriptor is closed or invalid throws when it is read: no terminal, and no exception
  const stdin = Object.getOwnPropertyDescriptor(process, "stdin")!;
  Object.defineProperty(process, "stdin", { configurable: true, get: () => { throw new Error("EBADF"); } });
  let thrown = false;
  let here: boolean | undefined;
  try { here = someoneHere(); } catch { thrown = true; }
  Object.defineProperty(process, "stdin", stdin);
  check("D2: a stdin that throws counts as no terminal, without an exception", here === false && !thrown);

  // (ii) a person at the terminal: the current path, the line then a new sign-in asked
  const was = process.stdout.isTTY;
  (process.stdout as any).isTTY = true;
  const ii = await login(REFUSED as any);
  (process.stdout as any).isTTY = was;
  check("(ii) with a terminal nothing changes: the line, then a new sign-in is asked",
    ii.said[0] === LINE && ii.seen.some((s: string) => s.startsWith("/oauth/device_authorization")));

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

if (process.argv[2] === "--child") child(); else main();
