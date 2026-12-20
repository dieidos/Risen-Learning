// Two processes sharing a sign-in must renew it only once.
// The loopback service revokes reused refresh tokens. Temporary files stand in for the secure store and lock.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { account, ERASED, erased, renewalLock, renewalLockPath, renewedKept, type SignInKeychain } from "../src/kept_sign_in.js";
import { LoginError, refusedByTheDoor, renewed, type Tokens } from "../src/oauth.js";

const CLIENT = "risen-learning-personal";
const checks: [string, boolean][] = [];
const check = (name: string, ok: boolean) => checks.push([name, ok]);

// A process of the person: the file secure store, the stand-in door, the moment both start; then a renewal, as the SDK
// does it (`lock`), or as it did before the lock (`bare`: read again, renew, keep).
const CHILD = `
require(${JSON.stringify(join(__dirname, "no-real-keychain.js"))});
const fs = require("fs");
const kept = require(${JSON.stringify(join(__dirname, "..", "src", "kept_sign_in.js"))});
const { renewed } = require(${JSON.stringify(join(__dirname, "..", "src", "oauth.js"))});
const [file, endpoint, mode, start, lanes] = process.argv.slice(1);
process.env.RISEN_LEARNING_LANES = lanes;
const read = () => (fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, "utf8")) : {});
const chain = {
  get: (a) => read()[a] ?? null,
  set: (a, v) => { const d = read(); d[a] = v; fs.writeFileSync(file + "." + process.pid, JSON.stringify(d)); fs.renameSync(file + "." + process.pid, file); },
  delete: (a) => { const d = read(); delete d[a]; fs.writeFileSync(file, JSON.stringify(d)); },
};
const current = kept.load(chain, endpoint, ${JSON.stringify(CLIENT)}, { token_endpoint: endpoint + "/token" });
(async () => {
  while (Date.now() < Number(start)) await new Promise((r) => setTimeout(r, 1));
  try {
    let t;
    if (mode === "lock") t = await kept.renewedKept(chain, endpoint, current, renewed);
    else { t = await renewed(kept.fresher(chain, endpoint, current) ?? current); kept.save(chain, endpoint, t); }
    console.log(JSON.stringify({ access: t.access }));
  } catch (e) {
    console.log(JSON.stringify({ refused: e.code ?? String(e) }));
  }
})();
`;

/** The token endpoint of a door that turns its refresh token: single-use, and a replay revokes the family. */
function door() {
  const state = { live: new Set(["r0"]), spent: new Set<string>(), revoked: false, renewals: 0, n: 0 };
  const server = createServer((req, res) => {
    let raw = "";
    req.on("data", (c) => (raw += c));
    req.on("end", () => setTimeout(() => { // a renewal takes its time on the wire: two processes are in flight together
      const token = new URLSearchParams(raw).get("refresh_token") ?? "";
      if (state.spent.has(token)) state.revoked = true;
      let status = 400, body: Record<string, unknown> = { error: "invalid_grant" };
      if (!state.revoked && state.live.has(token)) {
        state.live.delete(token);
        state.spent.add(token);
        state.n += 1;
        state.renewals += 1;
        state.live.add(`r${state.n}`);
        status = 200;
        body = { access_token: `a${state.n}`, refresh_token: `r${state.n}`, token_type: "Bearer", expires_in: 600 };
      }
      res.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(body));
    }, 150));
  });
  return { state, server };
}

async function twoProcesses(mode: string) {
  const { state, server } = door();
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const endpoint = `http://127.0.0.1:${(server.address() as any).port}`;
  const folder = mkdtempSync(join(tmpdir(), "risen-learning-tests-renewal-"));
  const file = join(folder, "keychain.json");
  writeFileSync(file, JSON.stringify({ [account(endpoint, CLIENT)]: JSON.stringify({ client_id: CLIENT, refresh: "r0" }) }));
  const start = String(Date.now() + 1500);
  const said = await Promise.all([0, 1].map(() => new Promise<any>((resolve) => {
    const child = spawn(process.execPath, ["-e", CHILD, file, endpoint, mode, start, join(folder, "lanes")]);
    let out = "";
    child.stdout.on("data", (c) => (out += c));
    child.on("close", () => resolve(JSON.parse(out.trim().split("\n").pop() || "{}")));
  })));
  server.close();
  return { state, said };
}

async function main() {
  const locked = await twoProcesses("lock");
  check("two processes renew the kept sign-in once, and the second takes the first's tokens",
    locked.state.renewals === 1 && !locked.state.revoked && locked.said.every((s) => s.access === "a1"));

  const bare = await twoProcesses("bare");
  check("without the lock, two processes revoke the family",
    bare.state.revoked && bare.said.some((s) => "refused" in s));

  const lanes = mkdtempSync(join(tmpdir(), "risen-learning-tests-renewal-lanes-"));
  process.env.RISEN_LEARNING_LANES = join(lanes, "absent"); // the folder made when missing
  const endpoint = "https://ai.example.test";
  const lock = renewalLockPath(endpoint, CLIENT);
  const store = new Map<string, string>();
  const chain: SignInKeychain = { get: (a) => store.get(a) ?? null, set: (a, v) => void store.set(a, v), delete: (a) => store.delete(a) };
  const current: Tokens = { access: "", refresh: "r0", clientId: CLIENT, tokenEndpoint: endpoint + "/token" };
  let during: string[] = [], modes: number[] = [];
  const renew = async (t: Tokens): Promise<Tokens> => {
    during = readdirSync(join(lanes, "absent"));
    modes = [join(lanes, "absent"), lock].map((path) => statSync(path).mode & 0o777);
    return { ...t, access: "a1", refresh: "r1" };
  };
  const fresh = await renewedKept(chain, endpoint, current, async (t) => {
    const r = await renew(t);
    check("the lock holds nothing: an empty file, named by the entry's digest alone",
      statSync(lock).size === 0 && during.length === 1 && during[0].startsWith("sign-in-") && !during[0].includes("risen"));
    return r;
  });
  if (process.platform !== "win32") check("the folder and the lock are the person's alone", modes[0] === 0o700 && modes[1] === 0o600);
  check("the lock is let go once the renewal is kept", fresh.access === "a1" && !existsSync(lock));

  writeFileSync(lock, "");
  const old = (Date.now() - renewalLock.deadMs - 5000) / 1000;
  utimesSync(lock, old, old);
  const began = Date.now();
  await renewedKept(chain, endpoint, { ...current, refresh: "r1" }, renew);
  check("a dead lock is taken away at once", Date.now() - began < 2000 && !existsSync(lock)
    && !readdirSync(join(lanes, "absent")).some((f) => f.endsWith(".dead")));

  writeFileSync(lock, "");
  renewalLock.waitMs = 300;
  const late = await renewedKept(chain, endpoint, { ...current, refresh: "r1" }, renew);
  check("a young lock is waited for, never touched; past the wait, renewed without it",
    late.access === "a1" && existsSync(lock) && statSync(lock).size === 0);

  writeFileSync(join(lanes, "a-file"), "");
  process.env.RISEN_LEARNING_LANES = join(lanes, "a-file", "lanes"); // N1: under a file, never made
  const atOnce = Date.now();
  const made = await renewedKept(chain, endpoint, { ...current, refresh: "r9" }, renew);
  check("a folder that cannot be made is no lock, never a refusal (N1)", made.access === "a1" && Date.now() - atOnce < 2000);

  // a kept sign-in the door refuses (400 invalid_grant) is erased; nothing else erases it
  process.env.RISEN_LEARNING_LANES = join(lanes, "dead");
  renewalLock.waitMs = 10_000;
  const answering = async (answer: [number, string] | null) => {
    const server = createServer((req, res) => {
      req.resume();
      req.on("end", () => {
        if (!answer) return req.socket.destroy(); // a cut: no answer at all
        res.writeHead(answer[0], { "Content-Type": "application/json" }).end(answer[1]);
      });
    });
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    return { server, base: `http://127.0.0.1:${(server.address() as { port: number }).port}` };
  };
  const deadAnswers: [string, [number, string] | null, boolean][] = [
    ["400 invalid_grant", [400, JSON.stringify({ error: "invalid_grant" })], true],
    ["503", [503, JSON.stringify({ error: "temporarily_unavailable" })], false],
    ["a cut", null, false],
    ["400 invalid_client", [400, JSON.stringify({ error: "invalid_client" })], false],
    ["an unreadable answer", [400, "<html>bad gateway</html>"], false],
    ["401 invalid_grant", [401, JSON.stringify({ error: "invalid_grant" })], false],
    ["200 invalid_grant", [200, JSON.stringify({ error: "invalid_grant" })], false],
  ];
  for (const [name, answer, erased] of deadAnswers) {
    const { server, base } = await answering(answer);
    const one = new Map<string, string>();
    const c: SignInKeychain = { get: (a) => one.get(a) ?? null, set: (a, v) => void one.set(a, v), delete: (a) => one.delete(a) };
    one.set(account(base, CLIENT), JSON.stringify({ client_id: CLIENT, refresh: "r0", access: "a0" }));
    let thrown: unknown = null;
    try {
      await renewedKept(c, base, { access: "a0", refresh: "r0", clientId: CLIENT, tokenEndpoint: base + "/token" }, renewed);
    } catch (e) {
      thrown = e;
    }
    server.close();
    check(`${name}: the kept sign-in is ${erased ? "erased" : "kept"}`,
      thrown !== null && refusedByTheDoor(thrown) === erased && (one.size === 0) === erased);
  }
  const meanwhile = new Map<string, string>();
  const mc: SignInKeychain = { get: (a) => meanwhile.get(a) ?? null, set: (a, v) => void meanwhile.set(a, v), delete: (a) => meanwhile.delete(a) };
  const keep = (refresh: string, access = "") => meanwhile.set(account(endpoint, CLIENT), JSON.stringify({ client_id: CLIENT, refresh, access }));
  const { LoginError } = await import("../src/oauth.js");
  keep("r0", "a0");
  await renewedKept(mc, endpoint, { ...current, access: "a0" }, async () => {
    keep("r1", "a1"); // another process, past the lock's wait, kept its renewal meanwhile
    throw new LoginError("invalid_grant", "refresh token unknown");
  }).catch(() => undefined);
  check("an entry another process renewed meanwhile is kept", JSON.parse([...meanwhile.values()][0]).refresh === "r1");
  keep("r5");
  const sent: (string | undefined)[] = [];
  await renewedKept(mc, endpoint, { ...current, access: "a0" }, async (t) => {
    sent.push(t.refresh);
    throw new LoginError("invalid_grant", "refresh token unknown");
  }).catch(() => undefined);
  check("the token compared is the one sent, from a fresher entry", sent[0] === "r5" && meanwhile.size === 0);

  // a logout is never undone by a renewal
  const gone = new Map<string, string>();
  const gc: SignInKeychain = { get: (a) => gone.get(a) ?? null, set: (a, v) => { gone.set(a, v); }, delete: (a) => gone.delete(a) };
  const renewedTo = { ...current, access: "a1", refresh: "r1" };
  let renewals = 0;
  const erasedBefore = await renewedKept(gc, endpoint, { ...current, access: "a0" }, async () => { renewals++; return renewedTo; }, true)
    .then(() => "renewed", (e) => (e instanceof LoginError ? e.code : String(e)));
  check("C4: an entry erased before the renewal: ERASED, nothing renewed nor written", erasedBefore === ERASED && renewals === 0 && gone.size === 0);
  gone.set(account(endpoint, CLIENT), JSON.stringify({ access: "a0", refresh: "r0", client_id: CLIENT }));
  const erasedDuring = await renewedKept(gc, endpoint, { ...current, access: "a0" }, async () => { gone.clear(); return renewedTo; }, true)
    .then(() => "renewed", (e) => (e instanceof LoginError ? e.code : String(e)));
  check("C4: an entry erased during the exchange is not written back", erasedDuring === ERASED && gone.size === 0);
  const never = await renewedKept(gc, endpoint, { ...current, access: "a0" }, async () => renewedTo);
  check("C4: a sign-in the store never kept is renewed as before", never.access === "a1" && JSON.parse(gone.get(account(endpoint, CLIENT))!).refresh === "r1");
  const failing: SignInKeychain = { get: () => { throw new Error("busy"); }, set: () => {}, delete: () => false };
  check("C4: a failing store is no logout", erased(failing, endpoint, CLIENT) === false);

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
