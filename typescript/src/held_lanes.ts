// A person's own paths, held on their machine (zero retention) — Node only: a browser has no secure store.
//
// Personal paths are sealed by the engine on bytes the client hands it (`held: true`) and come back as new bytes with the
// engine's seal (`tag`); nothing stays at the relay or the engine. They are kept here, one file per path, under
// `~/.risen-learning/lanes/` (`RISEN_LEARNING_LANES`), exactly as the Python and Rust SDKs keep them — same key entry,
// same file names, same layout: one person's paths are the same files in the three languages.
// - Encrypted at rest (AES-256-GCM, the probes' core), the file's place as associated data (`REST_UNOPENED` elsewhere).
// - The key lives in the secure store (`@napi-rs/keyring`), drawn once; without one, `SECURE_STORE_UNAVAILABLE`, never a
//   fallback to a file. It is drawn under the held paths' lock, once per process; two processes whose
//   `RISEN_LEARNING_LANES` differ but which share one secure store must have drawn it before they start together.
// - The file's name is an HMAC, under that key, of the door, the session, the path's token and its Idea.
// - Written whole or not at all: new bytes and seal replace the file in one rename, only over the file read before
//   (`ACTS_MOVED`); a seal without its `tag` is never written (`HELD_SEAL_UNTAGGED`).
// - At most once holds by itself (the engine keeps nothing): `expect_acts` is not sent. One machine, its own paths.
// - held-wire/1: what the engine compiles is never JSON. The file holds the `.aimer` container itself (HLAN +
//   HTAG for a trail or lane; for a school its state then its lessons, SST4 then SLE4 rank 1 … n); a file kept as JSON
//   before is refused HELD_NOT_AIMER, no transition; a school of a retired format (DSB2, SBLK, SST3, SLE3) SCHOOL_FORMAT_RETIRED.
//   A request's JSON carries no byte field (its tags stay): its bytes go in one container, beside it; an answer's come
//   back the same way.
import { randomBytes } from "node:crypto";
import { chmodSync, closeSync, existsSync, openSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { join } from "node:path";
import { ownFolder } from "./own_folder.js";
import { RisenLearningError } from "./browser.js";
import type { HeldLanes } from "./held.js";
import { core } from "./ideas.js";
import { readEntry } from "./kept_sign_in.js";
import { answered, containerOf, keptOf, keptSchool, schoolCounter, shownOf, type Kept } from "./held_records.js";
import { WIRE_BYTES, write as writeWire, type Chunk } from "./held_wire.js";

export const SERVICE = "risen-learning";
export const ACCOUNT = "held-lanes-v1";
// the school's pinned keys and its lesson check, served from here as before
export { replaceLessonKeysForTests, SCHOOL_LESSON_KEYS, verifiedLesson } from "./held_records.js";
/** The lock the at-rest secret is drawn under, beside the held paths' files (their names are hex: it names none of them). */
const KEY_LOCK = "at-rest-key";
/** Windows refuses a rename as access denied (EPERM, EACCES) while another process (an indexer, an antivirus) still
 *  holds the target open, for a few milliseconds: tried again within this bound, then refused as it came. */
const REPLACE_WAIT_MS = 5_000, REPLACE_PAUSE_MS = 40; // many agents may want the same file at once
/** @internal */
export function replaceFile(tmp: string, file: string): void { patiently(() => renameSync(tmp, file)); }
/** @internal A file another process is replacing refuses to be read too. */
export function patiently<T>(action: () => T): T {
  for (const until = Date.now() + REPLACE_WAIT_MS; ;) {
    try { return action(); } catch (e: any) {
      if (process.platform !== "win32" || !["EPERM", "EACCES"].includes(e?.code) || Date.now() >= until) throw e;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 2 + Math.random() * REPLACE_PAUSE_MS); // never all at the same instant again
    }
  }
}

const HELD = new Set(["seal", "read", "confront", "transmit", "erratum", "write", "deliberate", "decide"]);
/** Does this gesture write an act, whose answer's bytes and seal are kept? A lane's `seal` or `erratum`; a trail's
 *  `write`, or `decide` with an erratum (a sealed act, kept as a write is). */
const sealed = (type: string, fields: Record<string, unknown>): boolean =>
  type === "seal" || type === "erratum" || type === "write" || (type === "decide" && fields.erratum !== undefined);

/** Where the at-rest secret is kept: the secure store by default. */
export interface Keychain { get(): string | null; set(value: string): void }

/** The secure store of the at-rest secret; `native` and `platform` are given by the suites, with a stand-in module. */
export function systemKeychain(native: any = createRequire(__filename)("@napi-rs/keyring"), platform: string = process.platform): Keychain {
  const { Entry } = native;
  // On Windows the entry is named as Python's `keyring` names it (target = the service, user = the account): one key,
  // and so the same files, for the three SDKs on one machine. macOS and Linux already name it so. Read only as the
  // kept sign-in reads it (`readEntry`): on Windows `Entry.withTarget(…)`, built alone, creates the entry empty or
  // empties the one present, so an entry object is built only to write a drawn key. An entry
  // present whose value does not read is refused by name, and nothing is drawn over it.
  const get = (): string | null => {
    const value = readEntry(native, SERVICE, ACCOUNT, platform);
    if (value === null && platform === "win32"
      && (native.findCredentials(SERVICE, SERVICE) as { account: string }[]).some((c) => c.account === ACCOUNT)) {
      throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", PRESENT_UNREAD);
    }
    return value;
  };
  const set = (v: string): void => {
    if (!KEY_FORM.test(v)) throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", NEVER_WRITTEN);
    (platform === "win32" ? Entry.withTarget(SERVICE, SERVICE, ACCOUNT) : new Entry(SERVICE, ACCOUNT)).setPassword(v);
  };
  return { get, set };
}

/** What an at-rest secret is: 64 hex, as it was drawn. Anything else in its entry is present but unread (D2). */
const KEY_FORM = /^[0-9a-f]{64}$/;
/** Said when an entry holds no key of its form: nothing is drawn over it. */
const PRESENT_UNREAD = "an at-rest secret is present but unread: none drawn over it";
/** Said when a value that is not a drawn key would be written (D2). */
const NEVER_WRITTEN = "only a drawn at-rest secret (64 hex) is ever written: an empty or other value is never kept";

function sleep(ms: number): void { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms); }

export class NodeHeldLanes implements HeldLanes {
  constructor(private readonly opts: { keychain?: Keychain; root?: string } = {}) {}

  root(): string { return this.opts.root ?? process.env.RISEN_LEARNING_LANES ?? join(homedir(), ".risen-learning", "lanes"); }

  /** The key, once read under the lock, kept in memory: the secure store is read once. */
  #drawn?: string;

  /**
   * Load the local encryption key from the secure store and cache it in memory.
   * Create a key only if the entry is absent. Reject empty or malformed entries without overwriting them.
   * Hold the file lock through creation and verification. Use only the value read back from the store.
   * Processes sharing a store but using different RISEN_LEARNING_LANES directories have separate locks.
   * Initialise the key before starting those processes concurrently.
   */
  key(): string {
    if (this.#drawn) return this.#drawn;
    let kept: string | null;
    try {
      const chain = this.opts.keychain ?? systemKeychain();
      try {
        ownFolder(this.root());
      } catch (e) {
        // Windows can deny the directory itself before we try to create the lock.
        const code = (e as NodeJS.ErrnoException)?.code;
        if (code === "EPERM" || code === "EACCES") {
          throw new RisenLearningError("ACTS_MOVED", "the held folder is not accessible");
        }
        throw e;
      }
      // Never replace an entry that exists but cannot be read.
      kept = this.#locked(KEY_LOCK, () => {
        const present = chain.get();
        if (present === null || present === undefined) {
          const drawn = randomBytes(32).toString("hex");
          if (!KEY_FORM.test(drawn)) throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", NEVER_WRITTEN);
          chain.set(drawn);
        } else if (!KEY_FORM.test(present)) {
          throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", PRESENT_UNREAD);
        }
        return chain.get();
      });
    } catch (e) {
      if (e instanceof RisenLearningError) throw e; // the lock held beyond its bound: refused by its own name
      throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", `no secure store for the held paths (${(e as Error)?.name ?? "error"}): nothing was sent`);
    }
    if (typeof kept !== "string" || kept.length !== 64) throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", "the secure store did not keep the at-rest secret");
    this.#drawn = kept;
    return kept;
  }

  /** The path's file name, from the shared core (an HMAC under the name's sub-key): it names no one. */
  place(key: string, url: string, session: string, token: string, idea: string): string {
    return core().laneName(Buffer.from(key, "hex"), url, session, token, idea);
  }

  load(key: string, name: string): { record: Kept | null; raw: Buffer | null } {
    const file = join(this.root(), `${name}.lane`);
    if (!existsSync(file)) return { record: null, raw: null };
    const raw = patiently(() => readFileSync(file));
    let plain: Uint8Array;
    try {
      plain = core().openAtRest(Buffer.from(key, "hex"), name, raw);
    } catch (e) {
      throw new RisenLearningError("REST_UNOPENED", `this held path does not open here (${(e as Error)?.message})`);
    }
    return { record: keptOf(plain), raw };
  }

  #locked<T>(name: string, body: () => T): T {
    const lock = join(this.root(), `${name}.lock`);
    const deadline = Date.now() + 5000;
    let fd: number;
    for (;;) {
      try { fd = openSync(lock, "wx", 0o600); break; } catch (e: any) {
        // on Windows a lock being removed refuses its creation as access denied,
        // not as present — tried again within the same bound; a folder truly forbidden ends refused by name
        if (!["EEXIST", "EPERM", "EACCES"].includes(e?.code)) throw e;
        if (Date.now() > deadline) throw new RisenLearningError("ACTS_MOVED", "another gesture is writing this path: read it again");
        sleep(20);
      }
    }
    try { return body(); } finally { closeSync(fd); rmSync(lock, { force: true }); }
  }

  /** Replace the path's file, in one rename, only if it is still `expected` (null: still absent). */
  save(key: string, name: string, record: Kept, expected: Buffer | null): void {
    const dir = this.root();
    ownFolder(dir);
    const file = join(dir, `${name}.lane`);
    const sealed = core().sealAtRest(Buffer.from(key, "hex"), randomBytes(12), name, containerOf(record));
    this.#locked(name, () => {
      const current = existsSync(file) ? patiently(() => readFileSync(file)) : null;
      const same = current === null ? expected === null : expected !== null && current.equals(expected);
      if (!same) throw new RisenLearningError("ACTS_MOVED", "this path changed since it was read: read it again");
      const tmp = join(dir, `${name}.${randomBytes(4).toString("hex")}.tmp`);
      try {
        writeFileSync(tmp, sealed, { mode: 0o600 });
        try { chmodSync(tmp, 0o600); } catch { /* the profile's own rights apply on Windows */ }
        replaceFile(tmp, file);
      } finally { rmSync(tmp, { force: true }); } // a rename that failed leaves no sealed copy beside the path
    });
  }

  /** the engine's consolidation of held paths, in transit: each path's seal in the JSON (null for an empty one), its
   *  bytes as one HPNT each, in order (empty for an empty one); nothing is written here. */
  async consolidate(url: string, session: string, paths: [string, string][], send: (req: Record<string, unknown>) => Promise<any>): Promise<any> {
    const key = this.key();
    const kept = paths.map(([token, idea]) => this.load(key, this.place(key, url, session, token, idea)).record);
    const school = kept.findIndex((r) => r?.state !== undefined);
    if (school >= 0) throw new RisenLearningError("INVALID_REQUEST", `\`${paths[school][0]}\` is a school: a school is not consolidated`);
    const points = paths.map(([token, idea], i) => ({ token, idea, tag: kept[i]?.lane ? kept[i]!.tag ?? null : null }));
    const chunks: Chunk[] = kept.map((r) => ["HPNT", r?.lane ?? new Uint8Array(0)]);
    const wire = chunks.some(([, p]) => p.length > 0) ? { [WIRE_BYTES]: writeWire(chunks) } : {};
    return shownOf(await send({ type: "consolidate", held: true, points, ...wire }));
  }

  async ask(path: { token: string; idea: string }, url: string, session: string, type: string, fields: Record<string, unknown>,
    send: (fields: Record<string, unknown>) => Promise<any>): Promise<any> {
    const key = this.key();
    const name = this.place(key, url, session, path.token, path.idea);
    if (type === "erase") { // the holder erases: nothing to ask the engine, which keeps nothing
      const file = join(this.root(), `${name}.lane`);
      if (!existsSync(this.root())) return { erased: 0 };
      return this.#locked(name, () => {
        const gone = existsSync(file);
        rmSync(file, { force: true });
        // a sealed copy a failed rename left behind goes with the path
        for (const left of readdirSync(this.root())) if (left.startsWith(`${name}.`) && left.endsWith(".tmp")) rmSync(join(this.root(), left), { force: true });
        return { erased: gone ? 1 : 0 };
      });
    }
    if (type === "table") { // read here from the kept bytes by the shared core: nothing sent (question 19)
      const { record } = this.load(key, name);
      if (record === null || !record.lane) return [];
      try { return JSON.parse(core().trailTable(record.lane)); } catch (e) {
        throw new RisenLearningError("TABLE_UNREAD", `the kept bytes are not a readable trace: ${(e as Error).message}`);
      }
    }
    if (!HELD.has(type)) throw new RisenLearningError("NOT_HELD", `\`${type}\` is not served on a held path`);
    const { record, raw } = this.load(key, name);
    const { expect_acts: _dropped, ...rest } = fields; // at most once holds by itself (see above)
    // the JSON keeps the tags; the bytes go in one container (held-wire/1): a trail's (HLAN) or a school's state alone
    // (SST4, to Deliberate as to Decide: its lessons never leave this machine), then a « what if »'s master (HMST)
    const tags: Record<string, unknown> = {};
    const chunks: Chunk[] = [];
    if (record?.state !== undefined) { // a kept state that is no school state, or too large, never crosses
      schoolCounter(record.state);
      chunks.push(["SST4", record.state]);
    } else if (record?.lane) {
      chunks.push(["HLAN", record.lane]);
      tags.tag = record.tag;
    }
    if (typeof rest.master === "string") { // a « what if » folding in another path: its bytes and seal go too
      const master = this.load(key, this.place(key, url, session, rest.master, path.idea)).record;
      if (master === null) throw new RisenLearningError("MASTER_NOT_HELD", "the master path is not held on this machine: nothing was sent");
      if (master.lane) { chunks.push(["HMST", master.lane]); tags.master_tag = master.tag; }
    }
    if (chunks.some(([k]) => k === "SLE4")) { // by construction never; said by its name if it ever were
      throw new RisenLearningError("SCHOOL_LESSONS_REFUSED", "a school's lessons never go down: nothing was sent");
    }
    const answer = await send({ ...rest, held: true, ...tags, ...(chunks.length ? { [WIRE_BYTES]: writeWire(chunks) } : {}) });
    const bytes = answered(answer, type === "decide" && record?.state !== undefined);
    if (bytes.state !== undefined) { // a school's state (declared, taught or rotated): recomposed here, the file replaced whole
      this.save(key, name, keptSchool(record, bytes.state, bytes.lesson), raw);
      return shownOf(answer);
    }
    if (sealed(type, rest)) {
      const tag = answer?.tag;
      if (!bytes.lane?.length || typeof tag !== "string" || !tag) {
        throw new RisenLearningError("HELD_SEAL_UNTAGGED", "the engine's answer carries no bytes or no seal: nothing kept");
      }
      this.save(key, name, { lane: bytes.lane, tag }, raw);
    }
    return shownOf(answer ?? {});
  }
}
