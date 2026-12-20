// The post on this computer (NODEHOST-PERSONNEL § 11.3–11.5), against a stand-in post and a stand-in door
// (the Python SDK's `test_post.py`): the store's sealed bytes, the lexicon, the token and the receipts go to the post when
// its entry answers; without a post, the default; every refusal of the post is named, and only « no post » falls back.
// And on a firm's board a contribution throws CONTRIBUTION_THROUGH_DECIDE, never believed inscribed.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { AsyncClient, LocalPost, PostRefused, RisenLearningError } from "../src/index.js";
import { receiptId } from "../src/held.js";
import { desktop, door, FIRM, KEY, post, SEALED, serveDoor, servePost } from "./standin-post.js";
import { standInHeld } from "./held_stand_in.js";
import { read as readWire } from "../src/held_wire.js";


const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const code = async (f: () => Promise<unknown>) => { try { await f(); return null; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); } };
const say: string[] = [];

async function main() {
  const d = await serveDoor(), p = await servePost();
  const at = (c: string) => new AsyncClient("person-token", d.url, { session: "s", context: "personal", heldLanes: standInHeld(), post: new LocalPost({ path: c, say: (l) => say.push(l) }) });

  // ── no post: the default ────────────────────────────────────────────────────────────────
  process.env.DIEIDOS_DESKTOP_CONFIG = join(tmpdir(), "rl-absent", "desktop.json");
  let rl = new AsyncClient("person-token", d.url, { session: "s", context: "personal", heldLanes: standInHeld() });
  let got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
  check("no post: the sealed bytes come back to the client, nothing else", got.aimer === SEALED && !("post" in got) && rl.post?.absent === "NO_CONFIG");
  check("no post: the stores kept at a post are refused by name", (await code(() => rl.store.list())) === "POST_ABSENT");
  check("no post: the lexicon is not kept here", (await rl.lexicon.get()) === null && (await rl.lexicon.put({ 4: "mesurer" })) === null);
  const lone = await rl.lane("me", "task").transmit();
  check("no post: a receipt transmitted is not kept here", (lone as any).kept === undefined && lone.state === "served");
  check("no post: resume is refused by name", (await code(() => AsyncClient.resume(d.url))) === "POST_ABSENT");
  check("no post: logout forgets the token in memory", (await rl.logout()) === false && rl.token === undefined);
  check("a browser-shaped client has no post at all", new AsyncClient("k", d.url, { post: null }).post === null);

  for (const [name, entry, key, reason] of [
    ["a closed entry", { state: "closed", reason: "SDK_OWNER_UNKNOWN" }, KEY, "SDK_OWNER_UNKNOWN"],
    ["an entry off this computer", { state: "open", url: "http://192.0.2.1:50052/sdk/v1/" }, KEY, "ENTRY_NOT_LOOPBACK"],
    ["an unreadable key", { state: "open", url: `${p.url}/sdk/v1/` }, null, "KEY_UNREADABLE"],
    ["a post that does not answer", { state: "open", url: "http://127.0.0.1:9/sdk/v1/" }, KEY, "POST_UNREACHABLE"],
    ["a key the post does not hold: it cannot prove it", { state: "open", url: `${p.url}/sdk/v1/` }, "x".repeat(64), "ENTRY_UNPROVEN"],
  ] as const) {
    rl = at(desktop(entry, key));
    got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
    check(`${name}: no post (${reason})`, rl.post?.absent === reason && got.aimer === SEALED && !("post" in got));
  }
  const silent = new LocalPost({ path: desktop({ state: "open", url: "http://127.0.0.1:9/sdk/v1/" }, KEY) });
  const told = await AsyncClient.resume(d.url, { post: silent }).catch((e) => e);
  check("a NodeHost that does not answer is to be started, never called absent", told.code === "POST_ABSENT" && told.message.includes("start it, then try again"));
  const open = desktop({ state: "open", url: `${p.url}/sdk/v1/` });
  post.firm = null;
  rl = at(open);
  await rl.store.seal("mon-store", [[1]], [1], 0.3);
  check("a post not yet claimed: said, then as no post", rl.post?.absent === "POST_UNCLAIMED" && say.some((l) => l.includes("icône dieidos")));
  post.firm = FIRM;

  // ── a post: the store, the lexicon, the token, the receipts ─────────────────────────────
  rl = at(open);
  post.seen.length = 0;
  got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
  const put = post.seen[post.seen.length - 1];
  check("a post: the sealed bytes go to store/put, identical, with the entry key and the person's token",
    put.route === "store/put" && JSON.stringify(put.body) === JSON.stringify({ name: "mon-store", sealed: SEALED })
    && put.headers["x-dieidos-entry-key"] === KEY && put.headers.authorization === "Bearer person-token" && got.post?.name === "mon-store");
  check("the Host is this computer's", String(put.headers.host).startsWith("127.0.0.1:"));
  door.written.length = 0;
  await rl.store.recall("mon-store");
  check("a recall without bytes presents the ones the post keeps (store/get)", door.written.at(-1).type === "recall"
    && !("aimer" in door.written.at(-1)) && Buffer.from(readWire(Buffer.from(door.wires.at(-1)!, "base64"))[0][1]).toString("base64") === SEALED);
  check("store list and get", JSON.stringify((await rl.store.list()).map((s) => s.name)) === '["mon-store"]' && (await rl.store.get("mon-store")).sealed === SEALED);
  check("store delete, then the post knows it no more", (await rl.store.delete("mon-store")) && (await code(() => rl.store.recall("mon-store"))) === "STORE_UNKNOWN");
  await rl.lexicon.put({ 4: "mesurer" });
  check("the lexicon kept and read back", JSON.stringify(await rl.lexicon.get()) === '{"4":"mesurer"}');
  const t = await rl.lane("me", "task").transmit();
  const kept = (t as any).kept;
  check("a receipt transmitted is kept, by its digest", kept === (await receiptId(t)) && (await rl.receipts.get(kept)).public === "ab".repeat(32));
  check("a receipt's id is the Python SDK's (receipt_id)", kept === "r-86ce899ec0feea27f29b17b69ceaba87419720bfce4b8c7ffc7e073b7638efef");
  const again = await rl.lane("me", "task").transmit();
  check("transmitted twice: RECEIPT_EXISTS is no error", (again as any).kept === kept && (await rl.receipts.list()).length === 1);

  // ── the token: kept at the post, resumed, logged out ───────────────────────────────────
  await rl.post!.call("token/put", { access_token: "person-token", refresh_token: "refresh-1" }, "person-token");
  const back = await AsyncClient.resume(d.url, { post: new LocalPost({ path: open }) }); // not expired; discovery fails: kept as it is
  check("resume: the sign-in the post keeps", back.token === "person-token" && back.context === "personal");
  check("logout: token/delete at the post", (await back.logout()) && !post.items.has("token"));
  check("resume once logged out: TOKEN_ABSENT, by name", (await code(() => AsyncClient.resume(d.url, { post: new LocalPost({ path: open }) }))) === "TOKEN_ABSENT");

  // ── every refusal named; only « no post » falls back ───────────────────────────────────
  for (const c of ["STORE_FULL", "TOKEN_WRONG_FIRM", "POST_UNCLAIMED"]) {
    rl = at(open);
    await rl.post!.call("health", {});
    post.refuse = c;
    let e: unknown = null;
    try { await rl.store.seal("mon-store", [[1]], [1], 0.3); } catch (err) { e = err; }
    post.refuse = null;
    check(`${c}: said by its name, never a fallback`, e instanceof PostRefused && e.code === c && rl.post?.absent === null);
  }
  rl = new AsyncClient("someone-else", d.url, { session: "s", post: new LocalPost({ path: open }) });
  check("another person's token: TOKEN_REFUSED, by its name", (await code(() => rl.store.seal("x", [[1]], [1], 0.3))) === "TOKEN_REFUSED");
  rl = at(open);
  await rl.post!.call("health", {});
  post.refuse = "ENTRY_KEY_WRONG"; // the post restarted: its key changed
  got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
  post.refuse = null;
  check("the post restarted (ENTRY_KEY_WRONG): no post from now on, the bytes stay with the client", rl.post?.absent === "ENTRY_KEY_WRONG" && got.aimer === SEALED);
  check("the key is never sent off this computer", (await new LocalPost({ desktop: { url: "http://example.com/sdk/v1/", key: KEY, header: "X-Dieidos-Entry-Key" } }).present()) === false);
  for (const url of ["http://localhost:50052/sdk/v1/", "http://127.0.0.1/sdk/v1/", "https://127.0.0.1:50052/sdk/v1/", "http://u@127.0.0.1:50052/sdk/v1/", "http://127.0.0.2:50052/sdk/v1/"]) {
    const lp = new LocalPost({ desktop: { url, key: KEY, header: "X-Dieidos-Entry-Key" } });
    check(`an entry by a name, without a port, or off the loopback in digits is no post: ${url}`, (await lp.present()) === false && lp.absent === "ENTRY_NOT_LOOPBACK");
  }

  // ── prove: the entry proves it holds the key before it gets anything ────────────
  const opened = () => desktop({ state: "open", url: `${p.url}/sdk/v1/` });
  const nothingGiven = () => post.seen.every((s) => s.route === "prove" && s.headers["x-dieidos-entry-key"] === undefined && s.headers.authorization === undefined);
  post.seen.length = 0;
  let lp = new LocalPost({ path: opened() });
  const first = (await lp.present(), post.seen[0]);
  check("a good proof is accepted: the post found proves first, with a nonce of 32 bytes and nothing else",
    lp.provenAt !== null && first.route === "prove" && first.body.nonce.length === 64 && Object.keys(first.body).join() === "nonce"
    && first.headers["x-dieidos-entry-key"] === undefined && first.headers.authorization === undefined);
  for (const how of ["wrong", "404", "v1", "short", "upper", "long", "307", "array"]) {
    rl = at(opened());
    post.proveAs = how;
    post.seen.length = 0;
    got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
    post.proveAs = null;
    check(`a proof ${how}: ENTRY_UNPROVEN, no post, neither key nor token given`, rl.post?.absent === "ENTRY_UNPROVEN" && got.aimer === SEALED && nothingGiven());
  }
  post.seen.length = 0;
  rl = at(desktop({ state: "open", url: `${p.url}/sdk/v1/` }, KEY, { version: 1 }));
  await rl.store.seal("mon-store", [[1]], [1], 0.3);
  check("desktop.json version 1: ENTRY_UNPROVEN, without a request", rl.post?.absent === "ENTRY_UNPROVEN" && post.seen.length === 0);

  // c. the proof older than 30 seconds is renewed before a call (the clock injected)
  let now = 1_000_000;
  lp = new LocalPost({ path: opened(), clock: () => now });
  await lp.present();
  post.seen.length = 0;
  await lp.call("health");
  const fresh = post.seen.map((s) => s.route).join();
  now += 31_000;
  post.seen.length = 0;
  await lp.call("health");
  const stale = post.seen.map((s) => s.route).join();
  check("a proof of 30 seconds serves; past it, the entry proves again before the call", fresh === "health" && stale === "prove,health");
  now += 31_000;
  post.heldKey = "y".repeat(64); // another process stands where the post was
  post.seen.length = 0;
  const unproven = await lp.call("health");
  post.heldKey = KEY;
  check("a stale proof that no longer holds: ENTRY_UNPROVEN, the call not sent", unproven === null && lp.absent === "ENTRY_UNPROVEN" && nothingGiven());

  // b. desktop.json changed between two calls: read again whole; closed is no post, without a request
  let path = opened();
  rl = at(path);
  await rl.store.seal("mon-store", [[1]], [1], 0.3);
  writeFileSync(path, JSON.stringify({ version: 2, post: "dieidos", entry: { state: "closed", reason: "POST_STOPPED" } }));
  post.seen.length = 0;
  got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
  check("the entry closed between two calls (POST_STOPPED): no post, without any request", rl.post?.absent === "POST_STOPPED" && post.seen.length === 0 && got.aimer === SEALED);

  // the entry replaced by a false one: another url, another key file, a post that does not hold its key
  path = opened();
  rl = at(path);
  await rl.store.seal("mon-store", [[1]], [1], 0.3);
  const falsePost = await servePost();
  const falseKey = join(dirname(path), "false.key");
  writeFileSync(falseKey, "z".repeat(64));
  writeFileSync(path, JSON.stringify({ version: 2, post: "dieidos", entry: { state: "open", url: `${falsePost.url}/sdk/v1/`, key_file: falseKey } }));
  post.seen.length = 0;
  got = await rl.store.seal("mon-store", [[1]], [1], 0.3);
  falsePost.close();
  check("the entry replaced by a false one: read again, unproven, neither key nor token given", rl.post?.absent === "ENTRY_UNPROVEN" && nothingGiven() && got.aimer === SEALED);

  // d. after a transport error, the entry proves again before trying again
  const moving = await servePost();
  path = desktop({ state: "open", url: `${moving.url}/sdk/v1/` });
  lp = new LocalPost({ path });
  await lp.present();
  moving.close();
  post.seen.length = 0;
  const lost = await lp.call("health");
  check("after a transport error with nothing to answer: prove again, which finds nothing — no post, nothing sent twice",
    lost === null && lp.absent === "POST_UNREACHABLE" && post.seen.length === 0);

  // ── a firm's board takes no contribution from the SDK ──────────────────────────────────
  door.firmBoard = true;
  rl = new AsyncClient("firm-token", d.url, { session: "tableau-equipe", post: null });
  check("a contribution on a firm's board throws CONTRIBUTION_THROUGH_DECIDE", (await code(() => rl.fact("ci", "failed"))) === "CONTRIBUTION_THROUGH_DECIDE");
  check("so does a store there", (await code(() => rl.store.seal("x", [[1]], [1], 0.3))) === "CONTRIBUTION_THROUGH_DECIDE");
  check("the reading still runs there", (await rl.lane("me", "task").transmit()).state === "served");
  door.firmBoard = false;

  d.close(); p.close();
  const width = Math.max(...checks.map(([n]) => n.length));
  for (const [n, ok] of checks) console.log(`${ok ? "ok " : "FAIL"}  ${n.padEnd(width)}`);
  const failed = checks.filter(([, ok]) => !ok).length;
  console.log(`\n${checks.length - failed}/${checks.length} checks passed`);
  process.exitCode = failed ? 1 : 0;
}

main().catch((e) => { console.error(e); process.exitCode = 1; });
