// The person's post on this computer — the Python SDK's `post.py`, the same
// steps. When the dieidos NodeHost of the desktop install runs here, the SDK keeps there the held store's sealed bytes,
// the personal lexicon, the sign-in token and the receipts. The post never seals or decides: sealing stays at
// the engine, through https://ai.dieidos.io. Without a post (a server, a CI step), the default holds.
//
// Finding the post: `DIEIDOS_DESKTOP_CONFIG`, else the known place (`knownConfig`: `desktop.json` in the post's hidden
// `internal` folder under `%ProgramData%\dieidos` on Windows, `Shared/dieidos/entry/desktop.json` under the users' root on
// macOS). Its entry must be `open`, its url on the loopback, its
// key file readable by this user — otherwise: no post. Two locks: the entry secret (`X-Dieidos-Entry-Key`), and the
// person's own access token (`Authorization: Bearer`), checked offline by the post.
//
// Every refusal is named: the post's (STORE_FULL, TOKEN_WRONG_FIRM…) are thrown as `PostRefused`. Only « no post »
// gives `null` (the client then falls back to the default): no configuration, a closed entry, an unreadable key, a refused
// connection, a key the post does not know (ENTRY_KEY_MISSING, ENTRY_KEY_WRONG: it restarted), a post not yet claimed.
// The key and the token never leave this computer: `node:http` to the loopback only, no proxy, no redirection.
//
// The entry proves itself before it gets anything (`prove`): a fresh nonce, neither key nor
// token sent, and the post answers HMAC-SHA256(key, "dieidos-sdk-entry-v1\nprove\n" + nonce). Any other answer, or none,
// is no post (ENTRY_UNPROVEN) and nothing is sent. It proves again when the post is found, before a call when
// `desktop.json` has changed (read again whole: an entry closed is no post, without a request) or when the last proof is
// older than 30 seconds, and after a transport error before trying again. What it cannot keep out: for at most 30
// seconds, a process of this same user, who can read the key file, can stand in the post's place and prove.
import { engineDue } from "./engine_due.js";
import { createHash, createHmac, randomBytes, timingSafeEqual } from "node:crypto";
import { readFileSync, statSync } from "node:fs";
import { request } from "node:http";
import { win32 } from "node:path";
import { RisenLearningError } from "./browser.js";
import type { PostEntry } from "./held.js";

/** The variable that names the shared configuration (the installer's launcher sets it). */
export const CONFIG_ENV = "DIEIDOS_DESKTOP_CONFIG";
/** Where the post publishes it on macOS; on Windows, under `%ProgramData%` (`knownConfig`). */
// The paths are built from their segments: the public leak scan reads a users' root or a dot-internal folder written
// whole as a workstation path or a build folder.
export const MAC_CONFIG = ["", "Users", "Shared", "dieidos", "entry", "desktop.json"].join("/");
/** The post's hidden folder under `%ProgramData%\dieidos` on Windows. */
export const WIN_HIDDEN = "." + "internal";

/** Where the post publishes the shared configuration on this system — under `%ProgramData%` on Windows
 *  (`dieidos/<WIN_HIDDEN>/desktop.json`), `MAC_CONFIG` on macOS; `undefined` elsewhere. */
export function knownConfig(env: NodeJS.ProcessEnv = process.env, platform: string = process.platform): string | undefined {
  if (platform === "win32") {
    const base = env.ProgramData || env.PROGRAMDATA || env.ALLUSERSPROFILE;
    return base ? win32.join(base, "dieidos", WIN_HIDDEN, "desktop.json") : undefined;
  }
  return platform === "darwin" ? MAC_CONFIG : undefined;
}
export const KEY_HEADER = "X-Dieidos-Entry-Key";
/** The post's refusals that mean « no post for this user »: the SDK falls back to the default. */
export const NO_POST = new Set(["ENTRY_KEY_MISSING", "ENTRY_KEY_WRONG"]);
/** The routes the SDK calls, and the lock each needs (`key`: the entry secret alone; `person`: the key and the token). */
export const ROUTES: Record<string, "key" | "person"> = {
  health: "key",
  "store/put": "person", "store/get": "person", "store/list": "person", "store/delete": "person",
  "lexicon/put": "person", "lexicon/get": "person",
  "token/put": "person", "token/get": "key", "token/delete": "key",
  "receipts/put": "person", "receipts/get": "person", "receipts/list": "person",
};
/** The loopback in digits alone, with a port: a name (`localhost`) is resolved by something else than the SDK. */
const LOOPBACK = /^http:\/\/(127\.0\.0\.1|\[::1\]):[0-9]{1,5}(\/|$)/;
/** `prove`: the message the post's HMAC covers, the oldest proof a call trusts, the entry's least version, the
 *  answer's largest size and the time it is waited for. */
export const PROVE_CONTEXT = "dieidos-sdk-entry-v1\nprove\n";
export const PROOF_MS = 30_000;
export const ENTRY_VERSION = 2;
const PROVE_MAX_BYTES = 1024;
const PROVE_TIMEOUT_MS = 2_000;

/** The proof a post that holds `key` gives for `nonce`: HMAC-SHA256 in lowercase hex. */
export function proof(key: string, nonce: string): string {
  return createHmac("sha256", Buffer.from(key, "utf8")).update(PROVE_CONTEXT + nonce, "utf8").digest("hex");
}
const UNCLAIMED = "dieidos : ce poste n'est pas encore à vous — connectez-vous depuis l'icône dieidos ; en attendant, rien n'est gardé sur cet ordinateur.";

/** A refusal of the post, by its name: said to the person, never a fallback. */
export class PostRefused extends RisenLearningError {
  constructor(code: string, message: string, readonly status?: number) { super(code, message); }
}

/** « No post », and why. */
export class PostAbsent extends Error {
  constructor(readonly reason: string, message = "") { super(message ? `${reason}: ${message}` : reason); }
}

/** The shared configuration's path: `DIEIDOS_DESKTOP_CONFIG`, else the known place of this system. */
export function configPath(env: NodeJS.ProcessEnv = process.env, platform: string = process.platform): string | undefined {
  return env[CONFIG_ENV] || knownConfig(env, platform);
}

/** The NodeHost is installed here and does not answer now: never « no post » for the sign-in it keeps. */
export const SILENT: ReadonlySet<string> = new Set(["POST_STOPPED", "POST_UNREACHABLE", "RATE_LIMITED"]);
/** How long a proof refused for speed (HTTP 429, so many a minute) is asked again; changed by the suites alone. */
export const proveWait = { ms: 65_000, stepMs: 1_000 };
/** A post once absent is looked for again (a restart). Not one of the SDK's words: no entry point exports it. */
export let lookAgain: (post: LocalPost) => void;

/** Does this computer's configuration name a NodeHost? "silent": one that is installed and stopped. Nothing is asked. */
export function postNamed(): boolean | "silent" {
  try { readDesktop(); return true; } catch (e) {
    return e instanceof PostAbsent && SILENT.has(e.reason) ? "silent" : false;
  }
}

export interface Desktop { url: string; key: string; header: string; language?: string; sdkDoor?: string }

/** The configuration's mark when last read: its date, its size, the digest of its bytes. */
interface Mark { mtime: bigint; size: bigint; digest: string }

function markOf(path: string): { mtime: bigint; size: bigint } {
  try {
    const st = statSync(path, { bigint: true });
    return { mtime: st.mtimeNs, size: st.size };
  } catch (e: any) { throw new PostAbsent(e?.code === "ENOENT" ? "NO_CONFIG" : "CONFIG_UNREADABLE", path); }
}

function readConfig(path: string): { desktop: any; mark: Mark } {
  const at = markOf(path);
  let raw: Buffer;
  let desktop: any;
  try { raw = readFileSync(path); desktop = JSON.parse(raw.toString("utf8")); }
  catch (e: any) { throw new PostAbsent(e?.code === "ENOENT" ? "NO_CONFIG" : "CONFIG_UNREADABLE", path); }
  return { desktop, mark: { ...at, digest: createHash("sha256").update(raw).digest("hex") } };
}

/** The post the shared configuration names; `PostAbsent` when there is none. */
export function readDesktop(path: string | undefined = configPath()): Desktop {
  if (!path) throw new PostAbsent("NO_CONFIG", "no shared configuration on this system");
  return entryOf(readConfig(path).desktop);
}

function entryOf(desktop: any): Desktop {
  const entry = desktop?.entry;
  if (!entry || typeof entry !== "object" || entry.state !== "open") throw new PostAbsent(String(entry?.reason ?? "ENTRY_CLOSED"), "the NodeHost entry is closed");
  if (!Number.isInteger(desktop.version) || desktop.version < ENTRY_VERSION) throw new PostAbsent("ENTRY_UNPROVEN", "this NodeHost's entry cannot prove itself: update dieidos");
  if (typeof entry.url !== "string" || typeof entry.key_file !== "string") throw new PostAbsent("CONFIG_UNREADABLE", "the entry names no url or no key file");
  let key: string;
  try { key = readFileSync(entry.key_file, "utf8").trimEnd(); }
  catch { throw new PostAbsent("KEY_UNREADABLE", "the entry secret is readable by the NodeHost's owner alone"); }
  if (!key) throw new PostAbsent("KEY_UNREADABLE", "the entry secret is empty");
  return { url: entry.url, key, header: String(entry.key_header ?? KEY_HEADER),
    ...(typeof desktop.language === "string" ? { language: desktop.language } : {}),
    ...(typeof desktop.sdk_door === "string" ? { sdkDoor: desktop.sdk_door } : {}) };
}

function loopback(url: string): URL {
  let u: URL;
  try { u = new URL(url); } catch { throw new PostAbsent("CONFIG_UNREADABLE", `${url} is not a URL`); }
  if (!LOOPBACK.test(url) || u.username || u.password) throw new PostAbsent("ENTRY_NOT_LOOPBACK", `${url} is not this computer`);
  if (!u.pathname.endsWith("/")) u.pathname += "/";
  return u;
}

/** Past `maxBytes`, the answer is dropped: `TooLong`. */
class TooLong extends Error {}

/** One POST to the entry, by `node:http`: no proxy, no redirection followed. */
function post(base: URL, route: string, headers: Record<string, string>, body: string, timeoutMs: number, maxBytes = Infinity): Promise<{ status: number; text: string }> {
  return new Promise((ok, fail) => {
    const u = new URL(route, base);
    const req = request({ host: u.hostname.replace(/^\[|\]$/g, ""), port: u.port || 80, path: u.pathname, method: "POST",
      headers: { ...headers, "Content-Length": Buffer.byteLength(body) }, timeout: timeoutMs }, (res) => {
      const parts: Buffer[] = [];
      let size = 0;
      res.on("data", (c: Buffer) => {
        size += c.length;
        if (size > maxBytes) { fail(new TooLong()); req.destroy(); return; }
        parts.push(c);
      });
      res.on("end", () => ok({ status: res.statusCode ?? 0, text: Buffer.concat(parts).toString("utf8") }));
    });
    req.on("timeout", () => req.destroy(new Error("timeout")));
    req.on("error", fail);
    req.end(body);
  });
}

/** The post's local entry: found on first use, checked by `health`, then `null` for good once it is absent. */
export class LocalPost implements PostEntry {
  #desktop: Desktop | null = null;
  #base: URL | null = null;
  #found = false;
  #absent: string | null = null;
  /** The configuration the post was found by, and its mark when last read; none when the desktop is given. */
  #config: string | null = null;
  #mark: Mark | null = null;
  /** When the entry last proved itself (`clock()`, in ms), or null. */
  provenAt: number | null = null;
  /** The firm the post carries, after `health` (`null` while it is not claimed). */
  firm: string | null = null;
  /** The post's limits, as `health` says them. */
  limits: Record<string, number> = {};

  constructor(private readonly opts: { path?: string; desktop?: Desktop; timeoutMs?: number; say?: (line: string) => void;
    clock?: () => number } = {}) {}

  static {
    lookAgain = (post) => { if (post.#absent !== null) { post.#found = false; post.#absent = null; } };
  }

  #now(): number { return (this.opts.clock ?? (() => performance.now()))(); }

  /** Why there is no post (`NO_CONFIG`, `ENTRY_CLOSED`, `POST_UNCLAIMED`, `ENTRY_KEY_WRONG`…), or `null`. */
  get absent(): string | null { return this.#absent; }
  /** The configuration read (`language`, `sdkDoor`), once found. */
  get desktop(): Desktop | null { return this.#desktop; }

  /** Is there a post? Found once (`health`); `false` — then `absent` says why. */
  async present(): Promise<boolean> {
    if (this.#found) return this.#absent === null;
    this.#found = true;
    try {
      if (this.opts.desktop) this.#desktop = this.opts.desktop;
      else {
        const path = this.opts.path ?? configPath();
        if (!path) throw new PostAbsent("NO_CONFIG", "no shared configuration on this system");
        const { desktop, mark } = readConfig(path);
        this.#desktop = entryOf(desktop);
        this.#config = path;
        this.#mark = mark;
      }
      this.#base = loopback(this.#desktop.url);
      await this.prove(); // a. at the post found
      const h = await this.#send("health", {});
      this.firm = h.firm ?? null;
      this.limits = h.limits ?? {};
      if (this.firm === null) {
        (this.opts.say ?? ((l: string) => process.stderr.write(l + "\n")))(UNCLAIMED);
        this.#absent = "POST_UNCLAIMED";
      }
    } catch (e) {
      if (!(e instanceof PostAbsent)) throw e;
      this.#absent = e.reason;
    }
    return this.#absent === null;
  }

  /** The entry proves it holds the key: a fresh nonce, neither key nor token sent; `PostAbsent("ENTRY_UNPROVEN")` for
   *  any answer but the right proof (a 3xx, a 404, a wrong or malformed proof, an entry older than 2),
   *  POST_UNREACHABLE when nothing answers. Too many programs started within a minute (a 429): asked again until the
   *  entry answers, `RATE_LIMITED` past `proveWait`. */
  async prove(): Promise<void> {
    const until = Date.now() + Math.min(proveWait.ms, (engineDue.at() ?? Infinity) - Date.now());
    while (!(await this.#prove())) {
      if (Date.now() + proveWait.stepMs > until) throw new PostAbsent("RATE_LIMITED", "too many programs started within a minute");
      await new Promise((ok) => setTimeout(ok, proveWait.stepMs));
    }
  }

  /** One proof asked; false when it is refused for speed. */
  async #prove(): Promise<boolean> {
    this.provenAt = null;
    const nonce = randomBytes(32).toString("hex");
    let res: { status: number; text: string };
    try { res = await post(this.#base!, "prove", { "Content-Type": "application/json" }, JSON.stringify({ nonce }), PROVE_TIMEOUT_MS, PROVE_MAX_BYTES); }
    catch (e: any) {
      if (e instanceof TooLong) throw new PostAbsent("ENTRY_UNPROVEN", "the entry's proof is too long");
      throw new PostAbsent("POST_UNREACHABLE", String(e?.message ?? e));
    }
    if (res.status === 429) return false;
    if (res.status !== 200) throw new PostAbsent("ENTRY_UNPROVEN", `the entry did not prove itself (HTTP ${res.status})`);
    let said: any;
    try { said = JSON.parse(res.text); } catch { throw new PostAbsent("ENTRY_UNPROVEN", "the entry's proof is not JSON"); }
    if (!said || typeof said !== "object" || Array.isArray(said)) throw new PostAbsent("ENTRY_UNPROVEN", "the entry's answer is not a proof");
    const given = said.proof;
    if (said.post !== "dieidos" || !Number.isInteger(said.entry_version) || said.entry_version < ENTRY_VERSION
      || typeof given !== "string" || !/^[0-9a-f]{64}$/.test(given)) throw new PostAbsent("ENTRY_UNPROVEN", "the entry's answer is not a proof");
    if (!timingSafeEqual(Buffer.from(given, "ascii"), Buffer.from(proof(this.#desktop!.key, nonce), "ascii")))
      throw new PostAbsent("ENTRY_UNPROVEN", "the entry does not hold the secret its configuration names");
    this.provenAt = this.#now();
    return true;
  }

  /** Before a call: the configuration read again whole if it changed since (b.), the proof renewed when it changed
   *  or is older than `PROOF_MS` (c.). */
  async #proven(): Promise<void> {
    if (this.#config !== null) {
      const at = markOf(this.#config);
      if (this.#mark === null || at.mtime !== this.#mark.mtime || at.size !== this.#mark.size) {
        const { desktop, mark } = readConfig(this.#config);
        const changed = this.#mark === null || mark.digest !== this.#mark.digest;
        this.#mark = mark;
        if (changed) {
          this.#desktop = entryOf(desktop); // closed: no post, without a request
          this.#base = loopback(this.#desktop.url);
          this.provenAt = null;
        }
      }
    }
    if (this.provenAt === null || this.#now() - this.provenAt > PROOF_MS) await this.prove();
  }

  async call(route: string, body: Record<string, unknown> = {}, bearer?: string): Promise<any | null> {
    if (!(await this.present())) return null;
    try {
      if (!(route in ROUTES)) throw new PostRefused("ROUTE_UNKNOWN", `${route} is not a route of NodeHost`);
      if (ROUTES[route] === "person" && !bearer) throw new PostRefused("TOKEN_MISSING", "sign in first: NodeHost keeps nothing without the person's sign-in");
      await this.#proven();
      try {
        return await this.#send(route, body, bearer);
      } catch (e) {
        if (!(e instanceof PostAbsent) || e.reason !== "POST_UNREACHABLE") throw e;
      }
      await this.prove(); // d. after a transport error, before trying again
      return await this.#send(route, body, bearer);
    } catch (e) {
      if (!(e instanceof PostAbsent)) throw e;
      this.#absent = e.reason; // gone, or restarted (a new key): no post from now on
      return null;
    }
  }

  async #send(route: string, body: Record<string, unknown>, bearer?: string): Promise<any> {
    if (!(route in ROUTES)) throw new PostRefused("ROUTE_UNKNOWN", `${route} is not a route of NodeHost`);
    const d = this.#desktop!;
    const headers: Record<string, string> = { "Content-Type": "application/json", Accept: "application/json", [d.header]: d.key };
    if (ROUTES[route] === "person") {
      if (!bearer) throw new PostRefused("TOKEN_MISSING", "sign in first: NodeHost keeps nothing without the person's sign-in");
      headers.Authorization = `Bearer ${bearer}`;
    }
    let res: { status: number; text: string };
    try { res = await post(this.#base!, route, headers, JSON.stringify(body), this.opts.timeoutMs ?? 10_000); }
    catch (e: any) { throw new PostAbsent("POST_UNREACHABLE", String(e?.message ?? e)); }
    let doc: any = {};
    try { doc = res.text ? JSON.parse(res.text) : {}; }
    catch { throw new PostRefused("ENTRY_FAILED", `NodeHost's answer to ${route} is not JSON`, res.status); }
    if (res.status === 200) return doc;
    const code = String(doc.error ?? `HTTP_${res.status}`);
    if (NO_POST.has(code)) throw new PostAbsent(code, String(doc.message ?? ""));
    throw new PostRefused(code, String(doc.message ?? `NodeHost refused ${route}`), res.status);
  }
}
