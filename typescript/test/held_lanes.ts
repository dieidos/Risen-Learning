// a person's own paths held on their machine — encrypted at rest, the key in the secure store, written whole or not.
// The secure store and the door are stand-ins, as in the Python test (`test_held_lanes.py`).
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { createHmac } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawn, spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { RisenLearningError } from "../src/browser.js";
import { Client } from "../src/client.js";
import { ACCOUNT, NodeHeldLanes, SERVICE, SCHOOL_LESSON_KEYS, systemKeychain, verifiedLesson, type Keychain } from "../src/held_lanes.js";
import { read as readWire, WIRE_BYTES } from "../src/held_wire.js";
import { systemSignInKeychain } from "../src/kept_sign_in.js";
import { core } from "../src/ideas.js";
import { legacyOf, wireAnswer } from "./held_stand_in.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const ENGINE_KEY = "engine-held-lane-v1";
const tagOf = (aimer: string) => createHmac("sha256", ENGINE_KEY).update(aimer).digest("hex");

/** The door and the engine: `asked` is what crossed (the JSON, its container beside it under the symbol). */
class Door {
  asked: any[] = [];
  untagged = false;
  /** An engine still answering its bytes in JSON (before held-wire/1). */
  jsonBytes = false;
  async answer(crossed: any): Promise<any> {
    this.asked.push({ ...crossed });
    const req = legacyOf(crossed);
    if (req.aimer != null && req.tag !== tagOf(req.aimer)) throw new RisenLearningError("HELD_LANE_UNSEALED", "no valid seal");
    let acts = req.aimer ? Buffer.from(req.aimer, "base64").toString() : "";
    if (req.type === "seal") {
      acts += `${req.verb_id}:${req.outcome};`;
      const aimer = Buffer.from(acts).toString("base64");
      const a = { codes: { results: "silence" }, acts: acts.split(";").length - 1, fingerprint: "p", aimer, ...(this.untagged ? {} : { tag: tagOf(aimer) }) };
      return this.jsonBytes ? a : wireAnswer(a);
    }
    return { codes: { results: "silence" }, acts: acts.split(";").length - 1, fingerprint: "p", state: "matches" };
  }
}

async function code(p: Promise<unknown>): Promise<string> {
  try { await p; return ""; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); }
}

async function main() {
  const dir = mkdtempSync(join(tmpdir(), "rl-held-"));
  try {
    const chain = new Map<string, string>();
    const keychain: Keychain = { get: () => chain.get(`${SERVICE}/${ACCOUNT}`) ?? null, set: (v) => { chain.set(`${SERVICE}/${ACCOUNT}`, v); } };
    const broken: Keychain = { get: () => { throw new Error("no keychain"); }, set: () => { throw new Error("no keychain"); } };
    const door = new Door();
    const make = (k: Keychain) => {
      const c = new Client("t", "http://127.0.0.1:1", { context: "personal", session: "notes", post: null, heldLanes: new NodeHeldLanes({ keychain: k, root: dir }) });
      (c as any).request = (req: any) => door.answer(req);
      return c;
    };

    check("without a keychain: SECURE_STORE_UNAVAILABLE, and nothing is sent",
      (await code(make(broken).lane("alice", "i").read())) === "SECURE_STORE_UNAVAILABLE" && door.asked.length === 0);

    // on Windows an at-rest secret present but read empty is refused by name, never drawn over
    {
      const fake = (listed: { account: string; password: string }[]) => {
        const set: string[] = [];
        const Entry = class { getPassword() { return ""; } setPassword(v: string) { set.push(v); listed.push({ account: ACCOUNT, password: v }); } };
        return { set, mod: { Entry: Object.assign(Entry, { withTarget: () => new Entry() }),
          findCredentials: (s: string, t: string) => s === SERVICE && t === SERVICE ? listed : [] } };
      };
      const unread = fake([{ account: ACCOUNT, password: "" }]);
      let refusal: unknown;
      try { new NodeHeldLanes({ keychain: systemKeychain(unread.mod, "win32"), root: mkdtempSync(join(dir, "r1-")) }).key(); }
      catch (e) { refusal = e; }
      check("a key present but read empty: refused by name, and nothing drawn over it",
        refusal instanceof RisenLearningError && refusal.code === "SECURE_STORE_UNAVAILABLE"
        && refusal.message.includes("present but unread") && unread.set.length === 0);
      const kept = "a".repeat(64);
      const present = fake([{ account: "other", password: "x" }, { account: ACCOUNT, password: kept }]);
      check("a key present and read: used, never written again",
        new NodeHeldLanes({ keychain: systemKeychain(present.mod, "win32"), root: mkdtempSync(join(dir, "r1-")) }).key() === kept
        && present.set.length === 0);
      // D2: an entry read "" (or any value not of a key's form) is refused, nothing drawn over it
      for (const present of ["", "not a key", "CD".repeat(32), "cd".repeat(31)]) {
        let wrote = 0;
        const chain: Keychain = { get: () => present, set: () => { wrote += 1; } };
        let said: unknown;
        try { new NodeHeldLanes({ keychain: chain, root: mkdtempSync(join(dir, "d2-")) }).key(); } catch (e) { said = e; }
        check(`an entry present as ${JSON.stringify(present.slice(0, 9))}: refused by name, nothing drawn over it`,
          said instanceof RisenLearningError && said.code === "SECURE_STORE_UNAVAILABLE" && said.message.includes("present but unread") && wrote === 0);
      }
      const never = fake([]);
      const refusals = ["", "a".repeat(63), "A".repeat(64)].map((v) => { try { systemKeychain(never.mod, "win32").set(v); return ""; } catch (e) { return (e as RisenLearningError).code; } });
      check("an empty or other value is never written", refusals.every((c) => c === "SECURE_STORE_UNAVAILABLE") && never.set.length === 0);
      // S1–S2: on Windows an Entry built alone creates or empties the entry — counted here
      const counted = (listed: { account: string; password: string }[]) => {
        const built: string[] = [];
        const Entry = class { constructor(..._: unknown[]) { built.push("new"); } getPassword() { return ""; }
          setPassword(v: string) { listed.push({ account: ACCOUNT, password: v }); } deletePassword() { return true; } };
        return { built, mod: { Entry: Object.assign(Entry, { withTarget: () => { built.push("withTarget"); return Object.create(Entry.prototype); } }),
          findCredentials: (s: string, t: string) => s === t ? listed : [] } };
      };
      const none = counted([]);
      check("an absent key read: no entry object built", systemKeychain(none.mod, "win32").get() === null && none.built.length === 0);
      const firstKey = new NodeHeldLanes({ keychain: systemKeychain(none.mod, "win32"), root: mkdtempSync(join(dir, "s2-")) }).key();
      check("an absent key drawn: one entry object, built to write it", firstKey.length === 64 && none.built.join() === "withTarget");
      const there = counted([{ account: ACCOUNT, password: "cd".repeat(32) }]);
      check("a present key read: no entry object built", new NodeHeldLanes({ keychain: systemKeychain(there.mod, "win32"),
        root: mkdtempSync(join(dir, "s2-")) }).key() === "cd".repeat(32) && there.built.length === 0);
      const signIn = counted([]);
      check("a kept sign-in absent, read: no entry object built",
        systemSignInKeychain(() => signIn.mod, "win32")?.get("sign-in-v1:" + "0".repeat(32)) === null && signIn.built.length === 0);
      const absent = fake([]);
      const drawn = new NodeHeldLanes({ keychain: systemKeychain(absent.mod, "win32"), root: mkdtempSync(join(dir, "r1-")) }).key();
      check("no key yet: drawn once, then read again", drawn.length === 64 && absent.set.length === 1 && absent.set[0] === drawn);
    }

    const lane = make(keychain).lane("alice", "i");
    await lane.seal(3, 1, undefined, { expectActs: 0 });
    const first = door.asked.at(-1);
    check("a new path goes held, without bytes, tag or container", first.held === true && !("aimer" in first) && !("tag" in first)
      && first[WIRE_BYTES] === undefined);
    check("expect_acts is not sent on a held path", !("expect_acts" in first));
    check("the key was drawn once into the keychain", (chain.get(`${SERVICE}/${ACCOUNT}`) ?? "").length === 64);
    const files = readdirSync(dir).filter((f) => f.endsWith(".lane"));
    const raw = files.length ? readFileSync(join(dir, files[0])) : Buffer.alloc(0);
    check("one file, named by no one", files.length === 1 && !files[0].includes("alice") && !files[0].includes("notes"));
    check("encrypted at rest", !raw.includes("3:1") && !raw.includes(Buffer.from("3:1;").toString("base64")) && !raw.includes("tag")
      && !raw.includes("HLAN"));
    {
      const k = new NodeHeldLanes({ keychain, root: dir }).key();
      const plain = core().openAtRest(Buffer.from(k, "hex"), files[0].slice(0, -5), raw);
      const chunks = readWire(plain);
      check("at rest, the container itself: HLAN, then HTAG in ASCII hex", chunks.map(([c]) => c).join() === "HLAN,HTAG"
        && Buffer.from(chunks[0][1]).toString() === "3:1;" && Buffer.from(chunks[1][1]).toString("latin1") === tagOf(Buffer.from("3:1;").toString("base64")));
    }

    const reading = await lane.seal(4, -1);
    const second = door.asked.at(-1);
    const kept2 = legacyOf(second).aimer;
    check("the next gesture carries the kept bytes in its container (HLAN) and their seal in its JSON",
      !("aimer" in second) && kept2 === Buffer.from("3:1;").toString("base64") && second.tag === tagOf(kept2)
      && readWire(second[WIRE_BYTES]).map(([c]) => c).join() === "HLAN");
    check("the answer is read as before, without the bytes", reading.acts === 2 && !("aimer" in reading) && !("tag" in reading)
      && (reading as any)[WIRE_BYTES] === undefined);
    await lane.read();
    check("a read carries them too", door.asked.at(-1).type === "read" && Boolean(door.asked.at(-1).tag));

    door.untagged = true;
    const before = readFileSync(join(dir, files[0]));
    check("a seal without its tag is never written",
      (await code(lane.seal(5, 1))) === "HELD_SEAL_UNTAGGED" && readFileSync(join(dir, files[0])).equals(before));
    door.untagged = false;
    door.jsonBytes = true;
    check("an answer carrying its bytes as JSON is refused HELD_NOT_AIMER, nothing kept",
      (await code(lane.seal(5, 1))) === "HELD_NOT_AIMER" && readFileSync(join(dir, files[0])).equals(before));
    door.jsonBytes = false;

    const store = new NodeHeldLanes({ keychain, root: dir });
    const key = store.key();
    const name = store.place(key, "http://127.0.0.1:1/mcp", "notes", "alice", "i");
    const old = store.load(key, name);
    await lane.seal(6, 1);
    const now = store.load(key, name);
    let moved = "";
    try { store.save(key, name, now.record!, old.raw); } catch (e) { moved = (e as RisenLearningError).code; }
    check("written only over the file that was read: ACTS_MOVED", moved === "ACTS_MOVED" && store.load(key, name).raw!.equals(now.raw!));

    const otherName = store.place(key, "http://127.0.0.1:1/mcp", "notes", "bob", "i");
    writeFileSync(join(dir, `${otherName}.lane`), now.raw!);
    check("a file moved to another path does not open", (await code(make(keychain).lane("bob", "i").read())) === "REST_UNOPENED");
    rmSync(join(dir, `${otherName}.lane`));

    let unopened = "";
    try { store.load("00".repeat(32), name); } catch (e) { unopened = (e as RisenLearningError).code; }
    check("under another key, the file does not open", unopened === "REST_UNOPENED");

    await new NodeHeldLanes({ keychain, root: dir }).ask({ token: "bob", idea: "i" }, "http://127.0.0.1:1/mcp", "notes", "read", { drop: [], master: "alice" }, (f) => door.answer({ type: "read", ...f }));
    const m = door.asked.at(-1);
    const ml = legacyOf(m);
    check("a « what if » with a master here carries the master's bytes (HMST) and seal", m.master === "alice" && !("master_aimer" in m)
      && ml.master_aimer && m.master_tag === tagOf(ml.master_aimer) && readWire(m[WIRE_BYTES]).map(([c]) => c).join() === "HMST");
    const before2 = door.asked.length;
    check("a master not held here: MASTER_NOT_HELD, nothing sent", (await code(new NodeHeldLanes({ keychain, root: dir }).ask({ token: "bob", idea: "i" }, "http://127.0.0.1:1/mcp", "notes", "read", { drop: [], master: "nobody" }, (f) => door.answer(f)))) === "MASTER_NOT_HELD" && door.asked.length === before2);
    const cons = make(keychain);
    await cons.consolidate([["alice", "i"], ["carl", "i"]]);
    const c = door.asked.at(-1);
    const cl = legacyOf(c);
    check("consolidate sends each path's seal in its JSON, its bytes as one HPNT each (an empty one empty), and writes nothing",
      c.type === "consolidate" && c.held === true && c.context === "personal" && c.points[0].token === "alice"
      && !("aimer" in c.points[0]) && c.points[0].tag === tagOf(cl.points[0].aimer)
      && JSON.stringify(c.points[1]) === JSON.stringify({ token: "carl", idea: "i", tag: null })
      && readWire(c[WIRE_BYTES]).map(([k, p]) => `${k}:${p.length > 0}`).join() === "HPNT:true,HPNT:false");
    const asked = door.asked.length;
    check("erasing is the holder's: the file goes, nothing is asked",
      (await lane.erase()) === 1 && door.asked.length === asked && !existsSync(join(dir, `${name}.lane`)));

    const cabinet = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: new NodeHeldLanes({ keychain, root: dir }) });
    (cabinet as any).request = (req: any) => door.answer(req);
    await cabinet.lane("alice", "i").read();
    check("a cabinet's path is not held here", !("held" in door.asked.at(-1)));
    const browserLike = new Client("t", "http://127.0.0.1:1", { context: "personal", post: null, heldLanes: null });
    check("without a held store (a browser): SECURE_STORE_UNAVAILABLE", (await code(browserLike.lane("a", "i").read())) === "SECURE_STORE_UNAVAILABLE");
    const v = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "held-lane-v1.json"), "utf8"));
    const vs = new NodeHeldLanes({ keychain, root: dir });
    check("the vector: the same file name in the three SDKs", vs.place(v.key, v.url, v.session, v.token, v.idea) === v.name);
    writeFileSync(join(dir, `${v.name}.lane`), Buffer.from(v.sealed_hex, "hex"));
    let jsonKept = { code: "", message: "" };
    try { vs.load(v.key, v.name); } catch (e) { jsonKept = { code: (e as RisenLearningError).code, message: (e as Error).message }; }
    check("the vector: a file kept as JSON (before held-wire/1) opens, and is refused HELD_NOT_AIMER with its remedy",
      jsonKept.code === "HELD_NOT_AIMER" && jsonKept.message.includes("erase") && jsonKept.message.includes("seal it again"));
    // the same, met by a gesture: nothing is sent; erased, the path is sealed again
    const dora = store.place(key, "http://127.0.0.1:1/mcp", "notes", "dora", "i");
    writeFileSync(join(dir, `${dora}.lane`), core().sealAtRest(Buffer.from(key, "hex"), Buffer.alloc(12, 7), dora,
      Buffer.from(JSON.stringify({ aimer: Buffer.from("1:1;").toString("base64"), tag: tagOf(Buffer.from("1:1;").toString("base64")) }))));
    const doraLane = make(keychain).lane("dora", "i");
    const sentBefore = door.asked.length;
    check("a JSON file met by a gesture: HELD_NOT_AIMER, nothing sent, no transition",
      (await code(doraLane.read())) === "HELD_NOT_AIMER" && door.asked.length === sentBefore);
    check("erased, the path is sealed again as a container", (await doraLane.erase()) === 1
      && (await doraLane.seal(1, 1)).acts === 1 && readWire(core().openAtRest(Buffer.from(key, "hex"), dora,
        readFileSync(join(dir, `${dora}.lane`)))).map(([c]) => c).join() === "HLAN,HTAG");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  // the at-rest secret drawn once, under the lock, read again; never written again
  const race = mkdtempSync(join(tmpdir(), "rl-held-key-"));
  try {
    const lanesAt = join(race, "lanes");
    let reads = 0, sets = 0, kept: string | null = null;
    const counting: Keychain = { get: () => { reads += 1; return kept; }, set: (v) => { sets += 1; kept = v; } };
    const one = new NodeHeldLanes({ keychain: counting, root: lanesAt });
    const drawn = one.key();
    const readsAfter = reads;
    check("drawn once, then kept in memory — the second use reads no keychain",
      drawn.length === 64 && sets === 1 && one.key() === drawn && reads === readsAfter);
    check("the lock is not left behind", !readdirSync(lanesAt).some((f) => f.endsWith(".lock")));
    let sets3 = 0;
    const present = "cd".repeat(32);
    const k3 = new NodeHeldLanes({ keychain: { get: () => present, set: () => { sets3 += 1; } }, root: lanesAt }).key();
    check("a key present is never written again", k3 === present && sets3 === 0);
    let r2 = 0, k2: string | null = null;
    const other = "ab".repeat(32);
    const again = new NodeHeldLanes({ keychain: { get: () => { r2 += 1; return r2 >= 2 ? other : k2; }, set: (v) => { k2 = v; } }, root: lanesAt }).key();
    check("only the value read again is used", again === other);
    // two processes, one secure store (a file), one place, a first use each at the same instant
    const chainFile = join(race, "keychain.json");
    const child = join(race, "child.cjs");
    writeFileSync(child, `
const fs = require("node:fs");
const [, , lib, chainFile, lanes, start, i] = process.argv;
const { NodeHeldLanes } = require(lib);
const nap = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
const read = () => { try { return JSON.parse(fs.readFileSync(chainFile, "utf8")); } catch { return {}; } };
const chain = { get: () => { nap(50); return read().key ?? null; }, set: (v) => { nap(50); fs.writeFileSync(chainFile, JSON.stringify({ key: v, sets: (read().sets ?? 0) + 1 })); } };
while (Date.now() < Number(start)) nap(1);
const held = new NodeHeldLanes({ keychain: chain, root: lanes });
const key = held.key();
const name = held.place(key, "http://127.0.0.1:1", "notes", "path-" + i, "i");
held.save(key, name, { lane: Buffer.from("act " + i), tag: "a".repeat(64) }, null);
process.stdout.write("KEY=" + key);
`);
    const lib = join(__dirname, "..", "src", "held_lanes.js");
    const start = String(Date.now() + 1500);
    const runs = [0, 1].map((i) => new Promise<string>((done) => {
      const p = spawn(process.execPath, [child, lib, chainFile, lanesAt, start, String(i)]);
      let out = "";
      p.stdout.on("data", (d) => { out += d; });
      p.stderr.on("data", (d) => { out += d; });
      p.on("close", () => done(out));
    }));
    const outs = await Promise.all(runs);
    const kc = JSON.parse(readFileSync(chainFile, "utf8"));
    const reader = new NodeHeldLanes({ keychain: { get: () => kc.key, set: () => {} }, root: lanesAt });
    const acts = [0, 1].map((i) => reader.load(kc.key, reader.place(kc.key, "http://127.0.0.1:1", "notes", `path-${i}`, "i")).record);
    check("two processes at their first use draw one key, both take it, and both acts are read again",
      kc.sets === 1 && outs.every((o) => o.includes(`KEY=${kc.key}`))
      && acts.every((r, i) => r?.lane !== undefined && Buffer.from(r.lane).toString() === `act ${i}`));
  } finally {
    rmSync(race, { recursive: true, force: true });
  }
  // on Windows a lock being removed refuses its creation as access denied
  // (EPERM) — now tried again within the bound; a folder truly forbidden ends refused by name
  const k6 = mkdtempSync(join(tmpdir(), "rl-held-k6-"));
  try {
    const lanesK6 = join(k6, "lanes");
    mkdirSync(lanesK6);
    const taker = join(k6, "taker.cjs");
    writeFileSync(taker, `
const [, , lib, lanes] = process.argv;
const { NodeHeldLanes } = require(lib);
const kept = "ef".repeat(32);
let refused = 0;
for (let n = 0; n < 200; n++) {
  try { new NodeHeldLanes({ keychain: { get: () => kept, set: () => {} }, root: lanes }).key(); } catch { refused += 1; }
}
process.stdout.write("REFUSED=" + refused);
`);
    const lib = join(__dirname, "..", "src", "held_lanes.js");
    const outs = await Promise.all(Array.from({ length: 8 }, () => new Promise<string>((done) => {
      const p = spawn(process.execPath, [taker, lib, lanesK6]);
      let out = "";
      p.stdout.on("data", (d) => { out += d; });
      p.stderr.on("data", (d) => { out += d; });
      p.on("close", () => done(out));
    })));
    const refused = outs.map((o) => Number(/REFUSED=(\d+)/.exec(o)?.[1] ?? NaN)).reduce((a, b) => a + b, 0);
    check(`eight processes take the lock 1 600 times without a refusal (${refused})`, refused === 0);
    const forbidden = join(k6, "forbidden");
    mkdirSync(forbidden);
    const who = process.env.USERNAME ?? "";
    const forbid = process.platform === "win32"
      ? spawnSync("icacls", [forbidden, "/deny", `${who}:(OI)(CI)(W,AD,WD)`])
      : spawnSync("chmod", ["500", forbidden]);
    const start = Date.now();
    let said = "";
    try {
      new NodeHeldLanes({ keychain: { get: () => "ef".repeat(32), set: () => {} }, root: forbidden }).key();
    } catch (e) {
      said = (e as RisenLearningError).code;
    }
    const took = Date.now() - start;
    if (process.platform === "win32") spawnSync("icacls", [forbidden, "/remove:d", who]);
    else spawnSync("chmod", ["700", forbidden]);
    const root = process.platform !== "win32" && process.getuid?.() === 0;
    check(`a forbidden folder is refused by name within 6 s (${said}, ${took} ms)`,
      forbid.status === 0 && (root || (said === "ACTS_MOVED" && took < 6000)));
  } finally {
    rmSync(k6, { recursive: true, force: true });
  }
  // A signed school lesson (CONCEPTION-SCEAU-ECOLE § 8), against the vectors the engine and the three SDKs read: the
  // RFC 8032 test key, never the service's.
  const lessons = JSON.parse(readFileSync(join(__dirname, "..", "..", "..", "vectors", "school-lesson-v4.json"), "utf8"));
  const testKeys = { [lessons.test_key.kid]: lessons.test_key.public_hex };
  for (const v of lessons.valid) {
    let binding = "";
    try { binding = verifiedLesson(Buffer.from(v.lesson_hex, "hex"), BigInt(v.rank), testKeys).toString("hex"); } catch { /* checked below */ }
    check(`a signed lesson holds: ${v.name}`, binding === lessons.binding.sha256_hex);
  }
  const codeOf = (f: () => unknown) => { try { f(); return "kept"; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); } };
  for (const v of lessons.refused) {
    check(`a lesson is refused ${v.code}: ${v.name}`, codeOf(() => verifiedLesson(Buffer.from(v.lesson_hex, "hex"), 1n, testKeys)) === v.code);
  }
  check("a lesson at another rank than its state's counter is refused",
    codeOf(() => verifiedLesson(Buffer.from(lessons.valid[0].lesson_hex, "hex"), 2n, testKeys)) === "SCHOOL_BLOCK_REFUSED");
  check("the service key alone is pinned (kid 1, c683cd09): the test key's lesson does not hold on it",
    Object.values(SCHOOL_LESSON_KEYS).every((key) => key !== lessons.test_key.public_hex)
    && codeOf(() => verifiedLesson(Buffer.from(lessons.valid[0].lesson_hex, "hex"), 1n)) === "SCHOOL_BLOCK_REFUSED");

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
