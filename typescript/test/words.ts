// The eight words: recording calls and requesting a decision. No indexer, no network: the
// team's door is a stand-in. the terminal is played by the Python suite (`risen-learning map` is one command).
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { Board, ChoiceRefused, Held, useChoice, useIdea, useMap } from "../src/index.js";
import { Client, door as doorOf, keptClient } from "../src/client.js";
import { CONFIG_ENV } from "../src/post.js";
import { desktop, post, servePost } from "./standin-post.js";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { account } from "../src/kept_sign_in.js";
import { fixedClientId } from "../src/oauth.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The team's door: what a person decided at each point, or nothing. */
function door(decided: Record<string, Record<string, { open: boolean }>> = {}, fail = false) {
  const asked: string[] = [];
  const read = async (request: any) => {
    asked.push(request.point);
    if (fail) throw new Error("no network");
    return { ideas: decided[request.point] ?? {} };
  };
  return Object.assign(read, { asked });
}

function raised(run: () => unknown): unknown {
  try { run(); } catch (e) { return e; }
  return undefined;
}

function twice(x: number) { return x * 2; }
function double(x: number) { return x + x; }
function ship(order: { id: number; country?: string }) {
  if (order.country === undefined) useChoice("no country: which tax applies?");
  return `shipped ${order.id}`;
}

const EXAMPLE = `
const { useIdea, useChoice, useMap } = require(process.env.RL_SDK);
const map = useMap();
const total = useIdea(function total(lines) { return lines.reduce((s, [q, p]) => s + q * p, 0); });
const toCsv = useIdea(function toCsv(order) {
  if (order.country === undefined) useChoice("no country: which tax applies?");
  return "total;" + total(order.lines);
});
toCsv({ lines: [[3, 1.5]], country: "FR" });
toCsv({ lines: [[1, 4]] });
console.log(String(map.simulate()));
console.log(String(map.anticipate({ without: toCsv })));
for (const choice of useChoice()) console.log(String(choice));
`;

async function main() {
  const tmp = mkdtempSync(join(tmpdir(), "rl-words-"));
  try {
    // three words are enough; useMap() opens the run at the git root, and keeps it when the run ends
    execFileSync("git", ["init", "-q", tmp]);
    const deep = join(tmp, "src", "shop");
    mkdirSync(deep, { recursive: true });
    writeFileSync(join(deep, "app.js"), EXAMPLE);
    const said = execFileSync(process.execPath, ["app.js"], { cwd: deep, encoding: "utf8",
      env: { ...process.env, RL_SDK: join(__dirname, "..", "src", "index.js") } });
    check("the team is the repository's folder", said.includes(`Simulation of ${basename(tmp)}`));
    check("the three rules, said", said.includes("duplicate: none") && said.includes("contradiction: none") && said.includes("silo: not checked"));
    check("no door: the silo not checked, never « none »", !said.includes("silo: none"));
    check("the raised hand waits", said.includes("raised hand: toCsv: no country: which tax applies?"));
    check("what if, nothing written", said.includes("Anticipated before an agent acts, without toCsv (nothing is written)"));
    check("at the root of the repository, wherever it starts", existsSync(join(tmp, ".risen-learning", "salt"))
      && existsSync(join(tmp, ".risen-learning", "last-run.json")) && !existsSync(join(deep, ".risen-learning")));

    // (defect D.3): under useMap, each call from the outside is a trial, and what it calls belongs to it
    const d3 = join(tmp, "d3");
    mkdirSync(d3);
    writeFileSync(join(d3, "app.js"), [
      "const { useIdea, useMap } = require(process.env.RL_SDK);",
      "const f = useIdea(function f(n) { return n + 1; });",
      "const g = useIdea(function g(n) { return f(n) * 2; });",
      "const map = useMap();",
      "f(1); g(2); f(3);",
      "const counts = opts => Object.values(map.anticipate(opts).facts.ideas).sort();",
      "console.log(JSON.stringify([counts({without:g}), counts({only:g}), counts({only:f})]));",
    ].join("\n"));
    const kept = JSON.parse(execFileSync(process.execPath, ["app.js"], { cwd: d3, encoding: "utf8",
      env: { ...process.env, RL_SDK: join(__dirname, "..", "src", "index.js") } }).trim().split("\n").pop()!);
    check("D.3: removing g keeps both independent calls", same(kept[0], [2]));
    check("D.3: selecting g keeps its nested f", same(kept[1], [1, 1]));
    check("D.3: selecting f includes all trials that reached it", same(kept[2], [1, 3]));

    // the replay says the three rules, then what is new; what if writes nothing
    const a = useIdea(twice), b = useIdea(double);
    const r69 = new Board("t", { root: join(tmp, "r69") });
    r69.run(() => r69.trial("doubles", () => {
      const map = useMap();
      a(3); b(3);
      const replayed = map.simulate();
      check("a duplicate", same(replayed.duplicate.map((c) => c.nature), ["duplicate"]) && !replayed.contradiction.length && !replayed.silo.length);
      check("a rule broken is code 1, the agent corrects it alone", replayed.code === 1);
      const text = String(replayed);
      check("the rules, then what is new", text.indexOf("duplicate: 1, to correct") < text.indexOf("contradiction")
        && text.indexOf("silo") < text.indexOf("Nothing new to decide."));
      const before = readdirSync(join(tmp, "r69", ".risen-learning")).sort();
      check("what if, without", String(map.anticipate({ without: b })).startsWith("Anticipated before an agent acts, without double (nothing is written)"));
      check("nothing is written", same(readdirSync(join(tmp, "r69", ".risen-learning")).sort(), before));
      check("only a trial", same(map.anticipate({ only: "doubles" }).facts, map.facts));
      check("a function's short name stands for its trials", same(map.anticipate({ without: "double" }).facts, map.anticipate({ without: b }).facts));
      check("what if needs only or without", raised(() => (map as any).anticipate({})) instanceof TypeError);
      check("the readings, focus and level", String(useMap({ focus: b })).includes("double")
        && String(raised(() => useMap({ level: "line" as any }))).includes("level"));
      check("a finding of the rules is never a Choice", useChoice().length === 0);
    }));
    const ignore = join(tmp, "r69", ".risen-learning", ".gitignore");
    writeFileSync(ignore, "own-line\n");
    r69.saveOutbox();
    check("what stays here is named in .gitignore, even one written first",
      same(readFileSync(ignore, "utf8").split("\n").filter(Boolean), ["own-line", "last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"]));

    // the raised hand gives nothing back, blocks nothing, runs nothing again
    const runs: number[] = [];
    const pack = useIdea(function pack(order: number) {
      runs.push(order);
      check("it gives nothing back", useChoice("the customer's address") === undefined);
      return "packed";
    });
    const r33 = new Board("t", { root: join(tmp, "r33") });
    const waiting = r33.run(() => { check("the code goes on", pack(1) === "packed"); return useChoice(); });
    check("it runs nothing again", same(runs, [1]));
    check("a Choice opens, in words on this screen", waiting.length === 1
      && String(waiting[0]) === "raised hand: pack: the customer's address (new: no Map committed yet)");
    check("the words stay on this screen", !JSON.stringify(r33.outbox()).includes("address"));
    check("outside a probed call, nothing", useChoice("outside") === undefined);
    // the run that ends writes the outbox the plugin reads, with no call of the developer's
    const posted = join(tmp, "r33", ".risen-learning", "outbox.json");
    check("165: the raised hand leaves with the run, for the plugin", existsSync(posted)
      && same(JSON.parse(readFileSync(posted, "utf8")).map((e: any) => e.choice.nature), ["raised_hand"]));
    check("165: without the words", existsSync(posted) && !readFileSync(posted, "utf8").includes("address"));
    r33.run(() => pack(2));
    check("165: a run that raises its hand again keeps it in the outbox", existsSync(posted)
      && JSON.parse(readFileSync(posted, "utf8")).length === 1);

    // with a sign-in kept on this machine, useMap opens its Board at that door, asked only when needed
    const kd = mkdtempSync(join(tmpdir(), "rl-kept-door-")); // a folder of its own: no repository above it
    const dist = join(__dirname, "..").replace(/\\/g, "/");
    const keptRun = (amount: number, mode: "kept" | "gone" | "none" | "logout") => {
      writeFileSync(join(kd, "run.js"), [
        `require("${dist}/test/no-real-keychain.js");`,
        `const m = require("${dist}/src/mapping.js");`,
        `const { useIdea, useChoice, useMap, ChoiceRefused } = require("${dist}/src/index.js");`,
        "const asked = []; let made = 0;",
        `m.keptDoorFrom.keychain = () => ${mode === "none" ? "null" : "({ get: () => '{}', set() {}, delete() {} })"};`,
        `m.keptDoorFrom.client = async () => { made++; return ${mode === "gone" ? "null" : mode === "logout" ? "{ token: undefined, request: async (r) => { asked.push(r); throw new Error('UNAUTHORIZED'); } }" : "{ request: async (r) => { asked.push(r); return { ideas: { 6: { open: false } } }; } }"}; };`,
        "const refund = useIdea(function refund(a) { if (a > 400) useChoice('refund above the limit: who approves?'); return a; });",
        "(async () => {",
        "  useMap();",
        "  await new Promise((r) => setTimeout(r, 200)); // the precedents are read ahead, asynchronously",
        `  let out; try { out = refund(${amount}); } catch (e) { out = e instanceof ChoiceRefused ? 'refused' : String(e); }`,
        "  console.log(JSON.stringify({ out, made, asked }));",
        "})();",
      ].join("\n"));
      return JSON.parse(execFileSync(process.execPath, ["run.js"], { cwd: kd, encoding: "utf8" }).trim().split("\n").pop()!);
    };
    const quiet = keptRun(10, "kept");
    check("270: a run that asks nothing of the door makes no Client and sends nothing", quiet.out === 10 && quiet.made === 0 && quiet.asked.length === 0);
    const handRun = keptRun(480, "kept");
    check("270: no precedent known yet: the hand is raised, the code goes on", handRun.out === 480 && handRun.asked.length === 0);
    const refusedRun = keptRun(480, "kept");
    check("270: its point read once at the kept sign-in's door, a « no »: refused", refusedRun.out === "refused" && refusedRun.made === 1
      && refusedRun.asked.length === 1 && same(Object.keys(refusedRun.asked[0]).sort(), ["point", "type"]));
    const ahead = keptRun(10, "kept");
    check("270: a raised hand known, the run reads it ahead as it starts, even raising none: one Client, one read",
      ahead.out === 10 && ahead.made === 1 && ahead.asked.length === 1);
    const gone = keptRun(480, "gone");
    check("270: kept, then refused or gone: Silence, never a sign-in", gone.out === 480 && gone.made === 1);
    // after a logout said by the renewal, the kept door is not tried again for the Board's life
    writeFileSync(join(kd, ".risen-learning", "outbox.json"), JSON.stringify([
      ...JSON.parse(readFileSync(join(kd, ".risen-learning", "outbox.json"), "utf8")),
      { content: "x", choice: { id: "a".repeat(32), nature: "raised_hand", point: "b".repeat(16), trial: 1 } }]));
    const out = keptRun(480, "logout");
    check("270: a logout said by the renewal: one Client, one read, then not tried again",
      out.out === 480 && out.made === 1 && out.asked.length === 1);
    const none = keptRun(480, "none");
    check("270: no sign-in kept: no door, as before", none.out === 480 && none.made === 0);
    rmSync(kd, { recursive: true, force: true });
    // an entry kept by its refresh token alone is Silence for the run: no network, no renewal
    const entries2 = new Map<string, string>([[account(doorOf(), fixedClientId()), JSON.stringify({ access: "", refresh: "r0", client_id: fixedClientId() })]]);
    const fetched: string[] = [];
    const fetch0 = globalThis.fetch;
    globalThis.fetch = (async (url: any) => { fetched.push(String(url)); throw new Error("no network in the suites"); }) as typeof fetch;
    const refreshOnly = await keptClient({ get: (a: string) => entries2.get(a) ?? null, set: (a: string, v: string) => { entries2.set(a, v); }, delete: (a: string) => entries2.delete(a) });
    globalThis.fetch = fetch0;
    check("C2 (b): kept by its refresh token alone, no Client, nothing sent, nothing renewed",
      refreshOnly === null && fetched.length === 0 && JSON.parse(entries2.get(account(doorOf(), fixedClientId()))!).refresh === "r0");
    // the real `keptClient`, at a stand-in door and post on the loopback; never the real store
    {
      // the door's discovery alone (RFC 9728, RFC 8414): the kept Client is made, nothing else is asked of it
      const discovery = createServer((req, res) => {
        const base = `http://127.0.0.1:${(discovery.address() as AddressInfo).port}`;
        const body = req.url === "/.well-known/oauth-protected-resource" ? { resource: `${base}/mcp`, authorization_servers: [base] }
          : req.url === "/.well-known/oauth-authorization-server" ? { issuer: base, token_endpoint: `${base}/oauth/token` } : null;
        res.writeHead(body ? 200 : 404, { "Content-Type": "application/json" }).end(JSON.stringify(body ?? {}));
      });
      await new Promise<void>((r) => discovery.listen(0, "127.0.0.1", r));
      const d = { url: `http://127.0.0.1:${(discovery.address() as AddressInfo).port}`, close: () => { discovery.closeAllConnections(); discovery.close(); } };
      const p = await servePost();
      const config0 = process.env[CONFIG_ENV];
      const held = (access: string) => {
        const m = new Map<string, string>([[account(d.url, fixedClientId()), JSON.stringify({ access, refresh: "r0", client_id: fixedClientId() })]]);
        return { m, chain: { get: (a: string) => m.get(a) ?? null, set: (a: string, v: string) => { m.set(a, v); }, delete: (a: string) => m.delete(a) } };
      };
      try {
        process.env[CONFIG_ENV] = desktop({ state: "open", url: `${p.url}/sdk/v1/` });
        const before = held("a0");
        check("C9: with a post here that keeps none, no kept door: never the secure store's", (await keptClient(before.chain, d.url)) === null
          && JSON.parse(before.m.get(account(d.url, fixedClientId()))!).access === "a0");
        const atPost = `h.${Buffer.from(JSON.stringify({ client_id: fixedClientId() })).toString("base64url")}.s`;
        post.items.set("token", { access_token: atPost, refresh_token: "r0", expires_at: 4102444800 });
        check("C9: the sign-in the post keeps is the kept door's", (await keptClient(before.chain, d.url))?.token === atPost);
        post.items.delete("token");
        process.env[CONFIG_ENV] = join(tmpdir(), "risen-learning-tests-no-post", "desktop.json");
        const { m, chain } = held("a0");
        const found = await keptClient(chain, d.url);
        check("C10: an access token kept: its Client, nothing asked, nothing renewed, the entry as it was",
          found !== null && found.token === "a0" && JSON.parse(m.get(account(d.url, fixedClientId()))!).access === "a0");
        // a logout made elsewhere, met at the renewal — the sign-in leaves this process's memory, and
        // nothing goes to the post, even one whose `present()` failed at the login (a post that counts its requests)
        const routes: string[] = [];
        const oddPost = { absent: null, present: async () => { throw new Error("an odd failure, not PostAbsent"); },
          call: async (route: string) => { routes.push(route); return { deleted: true }; } };
        const c11 = held("a0");
        const signed = await Client.login(d.url, { keychain: c11.chain, post: oddPost as any, say: () => {} });
        c11.m.clear(); // `logout` in another terminal
        const ended = await (signed as any).refreshAccess().then(() => "renewed", (e: any) => e?.code ?? String(e));
        check("C11: erased elsewhere: UNAUTHORIZED, the token forgotten here, no request to the post",
          ended === "UNAUTHORIZED" && signed.token === undefined && routes.length === 0 && c11.m.size === 0);
        check("C10: nothing kept: no Client", (await keptClient(held("").chain, d.url)) === null
          && (await keptClient({ get: () => null, set() {}, delete: () => false }, d.url)) === null);
      } finally {
        if (config0 === undefined) delete process.env[CONFIG_ENV]; else process.env[CONFIG_ENV] = config0;
        d.close(); p.close();
      }
    }
    // an outbox written with names keeps no word once the next run writes it
    const c1 = mkdtempSync(join(tmpdir(), "rl-c1-"));
    const named = new Board("c1", { root: c1 });
    named.run(() => pack(1));
    named.saveOutbox({ names: true });
    const box = join(c1, ".risen-learning", "outbox.json");
    const entries = JSON.parse(readFileSync(box, "utf8"));
    entries[0].choice.note = "added by hand";
    writeFileSync(box, JSON.stringify([...entries, { content: "secret words", choice: { ...entries[0].choice, id: "not an id" } }]));
    const again = new Board("c1", { root: c1 });
    const calm = useIdea(function calm(n: number) { return n; });
    again.run(() => calm(1)); // a probed call that raises nothing: the run is kept, and the earlier hand with it
    const after = readFileSync(box, "utf8");
    check("C1: no word of an outbox written with names, nor a field added by hand, after the next run",
      !after.includes("address") && !after.includes("added by hand") && !after.includes("secret") && JSON.parse(after).length === 1);
    rmSync(c1, { recursive: true, force: true });

    // alone, then together
    const root = join(tmp, "r70");
    const pShip = useIdea(ship);
    const first = new Board("t", { root });
    const hand = first.run(() => { pShip({ id: 1 }); return useChoice().find((c) => c.nature === "raised_hand")!; });
    first.saveOutbox();
    const yes = door({ [hand.point]: { 6: { open: true } } });
    const b1 = new Board("t", { root, door: yes });
    await b1.admit();
    b1.run(() => {
      check("a yes, the agent goes on alone", pShip({ id: 2 }) === "shipped 2" && !useChoice().some((c) => c.nature === "raised_hand"));
      pShip({ id: 3 });
    });
    await b1.admit();
    check("the precedents are read at the opening, then at each admit()", same(yes.asked, [hand.point, hand.point]));
    const no = door({ [hand.point]: { 6: { open: false } } });
    const b2 = new Board("t", { root, door: no });
    await b2.admit();
    const refused = b2.run(() => raised(() => pShip({ id: 4 })));
    check("a no, refused with its source", refused instanceof ChoiceRefused && refused.source === hand.point);
    check("a call that raises no hand runs", b2.run(() => pShip({ id: 5, country: "FR" })) === "shipped 5");
    // B.2: the precedents are read when the Board opens; no admit needed once the door has answered
    const opened = new Board("t", { root, door: door({ [hand.point]: { 6: { open: false } } }) });
    await new Promise((r) => setImmediate(r));
    check("B.2: read at the opening, a no refuses without admit()", opened.run(() => raised(() => pShip({ id: 7 }))) instanceof ChoiceRefused);
    const silent = new Board("t", { root, door: door({}, true) });
    await silent.admit();
    check("no network is Silence, nothing refused", silent.run(() => pShip({ id: 6 }) === "shipped 6"
      && same(useChoice().map((c) => c.nature), ["raised_hand"])));

    // the held function
    const held = useChoice(useIdea(function deleteAccount(user: string) { return `deleted ${user}`; }));
    check("held, the function itself", held.held && held.goal.name === "deleteAccount");
    check("no Map open, held", raised(() => held("ada")) instanceof Held);
    const lone = new Board("t", { root: join(tmp, "held"), who: "agent-a" });
    check("no door, held", lone.run(() => raised(() => held("ada"))) instanceof Held);
    const point = lone.found().find((c) => c.nature === "first_caller")!.point;
    const letIn = new Board("t", { root: join(tmp, "held"), who: "agent-a", door: door({ [point]: { 6: { open: true } } }) });
    await letIn.admit(held);
    check("let in, it runs", letIn.run(() => held("ada")) === "deleted ada");

    // the rules' findings have an exit code and open no Choice
    const r = new Board("t", { root: join(tmp, "rules") });
    r.run(() => r.trial("doubles", () => { a(4); b(4); }));
    check("a finding of the rules", same(r.found().filter((c) => c.replay).map((c) => c.nature), ["duplicate"]));
    check("the plugin never sees a finding", r.outbox().every((e) => e.choice.nature !== "duplicate"));
    check("its code", r.run(() => useMap().simulate().code) === 1);

    // C.2: the next simulation says what the agent corrected; the findings stay here, without a name
    const c2 = join(tmp, "c2");
    const simulated = (calls: () => void, trial = true) => {
      const board = new Board("t", { root: c2 });
      return board.run(() => { if (trial) board.trial("doubles", calls); return useMap().simulate(); });
    };
    const acceptanceRoot = join(tmp, "accepted");
    const saveFinding = (save: boolean) => {
      const current = new Board("t", { root: acceptanceRoot });
      return current.run(() => {
        current.trial("doubles", () => { a(4); b(4); });
        const sim = useMap().simulate();
        if (save) current.saveMap();
        return sim;
      });
    };
    check("save reports the original finding", saveFinding(true).code === 1);
    const afterSave = saveFinding(false);
    check("accepting a duplicate is not correcting it", afterSave.code === 0 && !afterSave.corrected.length
      && String(afterSave).includes("Accepted in the Map: 1"));
    check("acceptance is reported once", !String(saveFinding(false)).includes("Accepted in the Map"));
    const firstSim = simulated(() => { a(4); b(4); });
    check("C.2: a finding, nothing corrected yet", firstSim.code === 1 && firstSim.corrected.length === 0);
    const keptFindings = readFileSync(join(c2, ".risen-learning", "findings.json"), "utf8");
    check("C.2: ids and tokens, never a name", !["twice", "double", "doubles"].some((w) => keptFindings.includes(w)));
    const secondSim = simulated(() => { a(4); });
    check("C.2: the corrected duplicate is said", secondSim.code === 0
      // still probed in this process (b), so named here; a process that no longer probes it says « an Idea no longer run »
      && same(secondSim.corrected, ["duplicate: double and twice give the same results"])
      && String(secondSim).includes("Corrected since the last simulation: 1"));
    check("C.2: said once", simulated(() => { a(4); }).corrected.length === 0);
    simulated(() => { a(5); b(5); });
    check("C.2: no trial, a duplicate is not checked, so not said corrected", simulated(() => {}, false).corrected.length === 0);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
