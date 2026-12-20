// risen-learning — the open client (TypeScript): four gestures on an evaluation log, over the service's two tools.
// `blackboard.write`, `blackboard.read`, with exactly the arguments the tools declare, over MCP streamable HTTP by hand, `fetch` only. A request is
// WRITTEN (its JSON in `write.content`) and its answer READ back in the session's entries, under
// `reply_to` = the write's `seq`. No pillar, no board, no engine tool: every call goes to
// https://ai.dieidos.io, never to the engine. Your account names your space; there is no path to give.

/** The door's address (`endpoint`) when none is given. */
export const DEFAULT_ENDPOINT = "https://ai.dieidos.io";
import { instantMs, Traces, TRACES_SCHEMA, type TraceValue } from "./traces.js";
import { forgetHere } from "./forget_here.js";
import { dueSignal, withinDue } from "./engine_due.js";
import { type HeldLanes, type PostEntry } from "./held.js";
import { PARAMETERS, Lane, Lexicon, Receipts, Store, Trail } from "./browser-parts.js";
import { contributionRefused, expiresWithin, freeTextRefused, LONGEST_WAIT_S, RENEW_BEFORE_S } from "./call_rules.js";
import { AIMER_MIME, ANSWER_IN_WRITE, ANSWER_BOUNDS, base64Length, fromBase64, toBase64, WIRE_BYTES } from "./held_wire.js";
export { PARAMETERS, Lane, Lexicon, Receipts, Store, Trail, type Advice, type Ask, type Moment, type School } from "./browser-parts.js";
export type { HeldLanes, PostEntry } from "./held.js";
const PROTOCOL_VERSION = "2025-06-18";
/** The two tools, as the door declares them. Decide & Deliberate are served by the dieidos plugin, in your AI tool — never by this client. */
export const TOOLS = {
  write: "blackboard.write",
  read: "blackboard.read",
} as const;
export type Tool = (typeof TOOLS)[keyof typeof TOOLS];

/** A refusal: UNAUTHORIZED, OFFER_REFUSED, TOKENS_EXHAUSTED, TOO_FAST, LEDGER_UNAVAILABLE, BUSY, ENGINE,
 *  CONTRIBUTION_THROUGH_DECIDE — the door's codes — or SESSION, TRANSPORT, PROTOCOL, UNKNOWN_TOOL, NO_ANSWER,
 *  POST_ABSENT on this side; or the post's (STORE_FULL, TOKEN_WRONG_FIRM…). Every code, its
 *  meaning and what to do: the README's « Errors ». */
export class RisenLearningError extends Error {
  /** For TOO_FAST from an HTTP 429: the seconds the door asks to wait (`Retry-After`), when it says so. */
  constructor(readonly code: string, message: string, readonly retryAfter: number | null = null) { super(`${code}: ${message}`); }
}

/** A request the door runs: written in `write.content`, answered in `read`'s entries. */
export type Request =
  | { type: "seal"; token: string; idea: string; verb_id: number; outcome: -1 | 0 | 1; confidence?: number }
  | { type: "store"; data: number[][]; idea: number[]; porrection_rate: number; context?: "personal" }
  | { type: "erase"; token: string; idea: string }
  | { type: "read"; token: string; idea: string; drop?: number[]; add?: AddedAct[]; master?: string }
  | { type: "credits.balance"; context?: "personal"; resume?: boolean }
  | { type: "credits.admit"; ref: string; accepted_price: number; context?: "personal" }
  | { type: "recall"; aimer: string; context?: "personal" }
  | { type: "confront"; token: string; idea: string; fingerprint: string; acts?: number }
  | { type: "transmit"; token: string; idea: string }
  | { type: "traces"; page: number; after?: number; sealed_before?: number };
export interface AddedAct { verb_id: number; outcome: number; confidence?: number }

/** A metered call's usage (`_meta["risen-learning/usage"]`): the price follows from it. */
export interface Usage { text_in: number; text_out: number; engine_calls: number; engine_units: number }
/** `write`'s own answer: the acknowledgement, its `seq`. */
export interface Ack { ok: boolean; ack: { seq: number } }
/** One entry of a session: a request written, or the answer to one (`content.reply_to`). */
export interface Entry { seq?: number; author: string; content: any }

/** A path's words, one code per modality: `sure` · `to_see` (« Maybe, if… », with its « if ») · `silence` (no precedent),
 *  or `unreadable` when the reading failed (contract 7.0.0; `raised_hand` is no longer a served word). */
export interface Reading { codes: Record<string, string>; acts: number; fingerprint: string; verbs?: Record<string, number[]>; emerged?: string[]; because?: Because;
  /** A retried `seal(…, { expectActs })` whose act had already landed: nothing was sealed twice. */
  already?: boolean;
  /** A trail's: the ranks its errata rectified (0-based), in the order they were sealed; `[]` when none. */
  rectified?: number[] }
/** Per modality, the reason of its word and its ORDERED sources (§ 10 D4): an alert's (`refused_p`, `ceiling`…) or a
 *  silence's (`nothing_elected`, D5); `null` where the modality has none. */
export type Because = Record<string, { filled?: number; followed?: number; source: string[] } | null>;
/** `because` as the client gives it: each `source` a list. During the 7.0.0 sas, one string reads as a one-element list. */
export function normaliseBecause(b: unknown): Because | undefined {
  if (!b || typeof b !== "object") return undefined;
  const out: Because = {};
  for (const [m, r] of Object.entries(b as Record<string, any>)) {
    out[m] = r == null ? null : { ...r, source: typeof r.source === "string" ? [r.source] : Array.isArray(r.source) ? [...r.source] : [] };
  }
  return out;
}
/** The ordered sources of a modality's word: the first is the one the screen says. */
export const sources = (r: { because?: Because }, modality: string): string[] => r.because?.[modality]?.source ?? [];
/** A « what if »: the words before and after, nothing written. */
export interface WhatIf { codes: Record<string, string>; after: Record<string, string>; emerged: string[]; acts: number; fingerprint: string; because?: Because; because_after?: Because }
/** A transmission: the receipt and the public key that verifies it. */
export interface Transmission { state: string; receipt?: Record<string, unknown>; public?: string; [k: string]: unknown }

export interface ClientOptions {
  /** Renew an expired personal access token in memory. */
  refreshAccess?: () => Promise<string>;
  /** The session your paths use (`session_id`). */
  session?: string;
  /** Who writes (`author`). */
  author?: string;
  /** How long to look for an answer in the session's entries. */
  answerForMs?: number;
  /** `"personal"`: your paths are your own, on your account's space (a personal sign-in on ai.dieidos.io,
   *  `Client.login({ context: "personal" })`). Each path's request then carries it. */
  context?: string;
  /** How many times a call refused for speed (TOO_FAST, HTTP 429) waits and is sent again — a refused call did
   *  nothing (8 by default). */
  maxWaits?: number;
  /** The person's post on this computer, where the store's bytes, the token, the lexicon and the receipts are
   *  kept; `null`: none. The Node client finds the one of this computer; a browser has none. */
  post?: PostEntry | null;
  /** where a person's own paths are held, encrypted, on this machine — the Node client's by default; none in a
   *  browser, where a personal path is then refused (SECURE_STORE_UNAVAILABLE). */
  heldLanes?: HeldLanes | null;
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** An answer as the client gives it: without `type` and `reply_to`; an error alone is thrown by its text, a refusal
 *  alone by its name (`LANE_NOT_YOURS`) — `named = false` leaves it to the Dieidos module. */
function replied(c: Record<string, any>, named = true): any {
  const { type: _t, reply_to: _r, ...answer } = c;
  if (typeof answer.error === "string" && Object.keys(answer).length === 1) throw new RisenLearningError("ENGINE", answer.error);
  // a refusal alone, or with its HTTP status (a school's `SCHOOL_RATE` 429, `SCHOOL_BUSY` 409): thrown by its name, never
  // read as an answer — a school's declaration or day refused that way kept no block, silently (providence; the
  // Python SDK's `_answer` since)
  if (named && answer.refused !== undefined && Object.keys(answer).every((k) => k === "refused" || k === "status")) {
    throw new RisenLearningError(String(answer.refused),
      answer.status === undefined ? "the door refuses this lane" : `the door refuses it (${answer.status})`);
  }
  return answer;
}
const known = new Set<string>(Object.values(TOOLS));

export class Client<ApplicationRequest extends { type: string } = never> {
  /** Tokens left, when the door says them (`_meta`), after the last call. */
  tokensRemaining: number | null = null;
  /** The price of the last call, as the door shows it — metered: text tokens plus the engine's work (an erasure is free). */
  lastPrice: number | null = null;
  /** What the last call used (a path's request): text tokens in and out, engine calls and units. */
  lastUsage: Usage | null = null;
  readonly store: Store;
  readonly session: string;
  readonly author: string;
  /** The context each path's request carries (`"personal"`), or none. */
  readonly context: string | undefined;
  /** How many times a call refused for speed waits and is sent again. */
  readonly maxWaits: number;
  #mcpSession: string | null = null;
  #initialized = false;
  #id = 0;
  #token: string | undefined;
  /** The `write` arguments that carry a held container (`aimer`, written by this client): spliced into the body as is. */
  readonly #wired = new WeakSet<object>();
  #renewing?: Promise<void>;
  protected refreshAccess?: () => Promise<string>;
  readonly #endpoint: string;
  readonly #url: string;
  readonly #answerForMs: number;
  /** The person's post on this computer, or `null` (the sealed bytes come back to you). */
  readonly post: PostEntry | null;
  /** Where a person's own paths are held on this machine, or `null`. */
  readonly heldLanes: HeldLanes | null;
  /** The address of the door this client calls (its tools answer at `endpoint + "/mcp"`). */
  get endpoint(): string { return this.#endpoint; }
  /** The access token held for this client's calls. */
  get token(): string | undefined { return this.#token; }

  /** `token`: the access token of your sign-in, the one `Client.login` holds; `endpoint`: the door's address. */
  constructor(token?: string, endpoint: string = DEFAULT_ENDPOINT, opts: ClientOptions = {}) {
    this.#token = token;
    this.refreshAccess = opts.refreshAccess;
    this.#endpoint = endpoint.replace(/\/$/, "");
    this.#url = this.#endpoint + "/mcp";
    this.session = opts.session ?? "default";
    this.author = opts.author ?? "sdk";
    this.context = opts.context || undefined;
    this.maxWaits = opts.maxWaits ?? 8;
    this.#answerForMs = opts.answerForMs ?? 5_000;
    this.store = new Store(this);
    this.post = opts.post ?? null;
    this.heldLanes = opts.heldLanes ?? null;
  }

  // ── the two tools, as declared ────────────────────────────────────────────────────────
  /** `blackboard.write(session_id, author, content, space)`: a request, its acknowledgement. */
  async write(content: string | Request | ApplicationRequest, session: string = this.session): Promise<Ack> {
    const text = typeof content === "string" ? content : JSON.stringify(content);
    freeTextRefused(this.context, text);
    const args: Record<string, unknown> = { session_id: session, author: this.author, content: text, space: "public" };
    // held-wire/1: a held request's bytes, one container, base64 once, beside its JSON (never in it)
    const wire = typeof content === "object" ? (content as { [WIRE_BYTES]?: Uint8Array })[WIRE_BYTES] : undefined;
    if (wire instanceof Uint8Array) { args.aimer = toBase64(wire); this.#wired.add(args); }
    return contributionRefused(await this.call(TOOLS.write, args));
  }
  /** Code → Harness (act III): a signal of the code — a CI run, a production error — written on the board as a
   *  FACT, tied to its PR and its agent. A fact is NOT a verdict: it alerts, and never moves a lane's word; a person
   *  turns it into a verdict, in their Claude. On a firm's board, a contribution, written in Claude
   *  with the plugin: the SDK door refuses it there (`CONTRIBUTION_THROUGH_DECIDE`), a trial door too. */
  fact(source: string, signal: string, about: { pr?: string; agent?: string; [k: string]: unknown } = {}, session: string = this.session): Promise<Ack> {
    return this.write({ type: "fact", source, signal, ...about } as unknown as Request, session);
  }
  /** `blackboard.read(session_id)`: the session's entries — each request written and its answer. A firm's board
   *  not yet attached is refused by name (`SESSION_NOT_ATTACHED`): it is attached in your AI tool, with the dieidos
   *  plugin — never from this client. */
  read(session: string = this.session): Promise<{ entries: Entry[]; count: number }> { return this.call(TOOLS.read, { session_id: session }); }

  /** A request, run: written, then its answer read back by `reply_to` (without `type` and `reply_to`). */
  async request(req: Request | ApplicationRequest, session: string = this.session): Promise<any> {
    const written: Ack & { answer?: Record<string, unknown> } = await this.write(req, session);
    // a door that answers in `write`'s own result (ai.dieidos.io: a person's lanes, a firm's board) is read there, nothing polled
    const named = (req as { type?: string }).type !== "dieidos"; // a Dieidos refusal stays dd's Refused
    if (written.answer && typeof written.answer === "object") {
      const answer = replied(written.answer, named);
      const bytes = (written as { [WIRE_BYTES]?: Uint8Array })[WIRE_BYTES]; // held-wire/1: the answer's container
      if (bytes !== undefined && answer && typeof answer === "object") answer[WIRE_BYTES] = bytes;
      return answer;
    }
    if ((req as { [ANSWER_IN_WRITE]?: boolean })[ANSWER_IN_WRITE]) { // a store's answer: in write's result, never read back
      throw new RisenLearningError("NO_ANSWER", "the store's answer did not come in write's result: the session is not read again");
    }
    const { ack } = written;
    const deadline = Date.now() + withinDue(this.#answerForMs); // never past the engine's wait
    for (;;) {
      const { entries } = await this.read(session);
      for (const e of entries ?? []) {
        const c = e.content;
        if (e.author === "trust" && c && typeof c === "object" && c.reply_to === ack.seq) return replied(c, named);
      }
      if (Date.now() >= deadline) throw new RisenLearningError("NO_ANSWER", `no answer to request ${ack.seq} in session ${session}`);
      await sleep(100);
    }
  }
  /** The firm's Traces in codes, every page followed (the request `traces` of the team's door): a `Traces`, with
   *  `.toRecords()`, `.toColumns()`, `.toCsv()`. `sealedBefore`: only the lines sealed before this instant
   *  (milliseconds, a `Date` or an ISO string; UTC without an offset) — the « as of » of a retro-test. The firm's
   *  direction alone may ask (`TRACES_DIRECTION_ONLY`); codes only ever come back, never a text. */
  async traces(o: { sealedBefore?: number | Date | string | null; page?: number; session?: string } = {}): Promise<Traces> {
    const page = o.page ?? 5000;
    if (!Number.isInteger(page) || page < 1) throw new RangeError("a page is a positive integer");
    const before = instantMs(o.sealedBefore);
    const ask = { type: "traces" as const, page, ...(before === null ? {} : { sealed_before: before }) };
    let columns: string[] | null = null;
    const rows: TraceValue[][] = [];
    let after: number | null = null;
    for (;;) {
      const got = await this.request({ ...ask, ...(after === null ? {} : { after }) }, o.session ?? this.session);
      const cols: string[] = Array.isArray(got.columns) ? got.columns.map(String) : [];
      if (columns !== null && JSON.stringify(cols) !== JSON.stringify(columns)) {
        throw new RisenLearningError("ENGINE", "the columns changed between two pages: read again");
      }
      columns = cols;
      rows.push(...((got.rows ?? []) as TraceValue[][]));
      const next = got.next ?? null;
      if (next === null) return new Traces(columns, rows, typeof got.schema === "string" ? got.schema : TRACES_SCHEMA);
      if (typeof next !== "number" || (after !== null && next <= after)) {
        throw new RisenLearningError("ENGINE", `the pages did not move forward (${after} → ${next})`);
      }
      after = next;
    }
  }

  /** A path: one person (`token`) on one task (`idea`). */
  lane(token: string, idea: string): Lane { return new Lane(this, token, idea); }
  /** The data scientists' door: a trail of outcomes, no Verb and no Idea (`Trail`). */
  trail(name: string): Trail { return new Trail(this, name); }
  /** the engine's consolidation of your own held paths (`[[token, idea]]`, 1 to 32), in transit: the engine rebuilds
   *  the memories from their bytes, gives the forms and keeps nothing. Personal paths only, on a client that holds them. */
  async consolidate(paths: [string, string][]): Promise<any> {
    if (this.context !== "personal") throw new RisenLearningError("NOT_HELD", "only a person's own paths are consolidated in transit");
    if (!this.heldLanes) throw new RisenLearningError("SECURE_STORE_UNAVAILABLE", "a personal path is held on this machine: it needs Node and a secure store");
    return this.heldLanes.consolidate(this.#url, this.session, paths, (req) => this.request({ ...req, context: this.context } as any));
  }

  // ── the post on this computer (NODEHOST-PERSONNEL § 11.5) ─────────────────────────────────
  /** One route of the post with this person's sign-in; `null` without a post. The post's refusals are thrown by
   *  their name; an expired access token is renewed once, by its refresh token. */
  async held(route: string, body: Record<string, unknown> = {}): Promise<any | null> {
    if (!this.post) return null;
    try {
      return await this.post.call(route, body, this.#token);
    } catch (e) {
      if (!(e instanceof RisenLearningError) || e.code !== "TOKEN_REFUSED" || !this.refreshAccess || route === "token/put") throw e;
      const before = this.#token;
      this.#renewing ??= this.refreshAccess().then(key => {
        this.#token = key;
        this.#initialized = false;
        this.#mcpSession = null;
      }).finally(() => { this.#renewing = undefined; });
      await this.#renewing;
      if (this.#token === before) throw e;
      return this.post.call(route, body, this.#token);
    }
  }
  static {
    // memory alone, never a route of the post (`forget_here.ts`, exported by no entry point)
    forgetHere.inMemory = (client) => (client as Client).#forget();
  }
  #forget(): void {
    this.#token = undefined;
    this.refreshAccess = undefined;
    this.#initialized = false;
    this.#mcpSession = null;
  }
  /** Forget the sign-in: the token leaves memory and, with a post, the post (`token/delete`). True if the post held one. */
  async logout(): Promise<boolean> {
    this.#forget();
    return Boolean((await this.post?.call("token/delete", {}))?.deleted);
  }
  /** The personal lexicon (A3 bis), kept at the post: `get()` at the start, `put(lexicon)` at each change. */
  get lexicon(): Lexicon { return new Lexicon(this); }
  /** The receipts kept at the post: each one transmitted is kept there (`Lane.transmit`). */
  get receipts(): Receipts { return new Receipts(this); }

  /** One of the two tools, by name; any other name (`blackboard.decide`, `blackboard.deliberate` among them) is
   *  refused here, before the wire (`UNKNOWN_TOOL`).
   *  `TOO_FAST` is waited out and sent again, up to `maxWaits` times: at the start of the next second when the door
   *  counts per clock second, after `Retry-After` (or 1, 2, 4… s, at most 30) when it answers HTTP 429. A call
   *  refused for speed did nothing and costs no token. */
  async call(tool: Tool | string, args: Record<string, unknown>): Promise<any> {
    if (!known.has(tool)) throw new RisenLearningError("UNKNOWN_TOOL", `${tool} is not one of the two tools`);
    let waits = 0;
    // one renewal per call, whether the expired token is met at the first send or after a wait (a 429 waited out past
    // the token's end); and, once per call, a token near its end renewed before it is sent
    let renewed = false;
    let early = false;
    for (;;) {
      const previousKey = this.#token;
      if (!early && this.refreshAccess && expiresWithin(previousKey, RENEW_BEFORE_S)) {
        early = true;
        await this.#renew(previousKey);
        continue;
      }
      try {
        return await this.#callOnce(tool, args);
      } catch (e) {
        if (e instanceof RisenLearningError && e.code === "UNAUTHORIZED" && this.refreshAccess && !renewed) {
          renewed = true;
          await this.#renew(previousKey);
          continue;
        }
        if (!(e instanceof RisenLearningError) || e.code !== "TOO_FAST" || waits >= this.maxWaits) throw e;
        await this.wait(e.retryAfter !== null ? Math.min(e.retryAfter, LONGEST_WAIT_S) * 1000
          : e.message.startsWith("TOO_FAST: 429") ? Math.min(2 ** waits, 30) * 1000
          : 1020 - (Date.now() % 1000));
        waits++;
      }
    }
  }

  /** Renews the access token `previousKey`, unless another call of this client renewed it meanwhile: one renewal at a
   *  time, shared, so that a refresh token is never spent twice. */
  async #renew(previousKey: string | undefined): Promise<void> {
    if (previousKey !== this.#token || !this.refreshAccess) return;
    this.#renewing ??= this.refreshAccess().then(key => {
      this.#token = key;
      this.#initialized = false;
      this.#mcpSession = null;
    }).finally(() => { this.#renewing = undefined; });
    await this.#renewing;
  }

  /** How a call refused for speed waits (milliseconds) before it is sent again. */
  protected wait(ms: number): Promise<void> { return sleep(ms); }

  // ── the wire ──────────────────────────────────────────────────────────────────────────
  async #post(body: unknown, text?: string): Promise<{ msg: any; headers: Headers; status: number }> {
    const headers: Record<string, string> = { "Content-Type": "application/json", Accept: "application/json, text/event-stream" };
    if (this.#token) headers.Authorization = `Bearer ${this.#token}`;
    if (this.#mcpSession) headers["mcp-session-id"] = this.#mcpSession;
    const payload = text ?? JSON.stringify(body);
    let res: Response;
    let raw: string;
    try {
      res = await fetch(this.#url, { method: "POST", headers, body: payload, signal: dueSignal() });
      raw = await res.text();
    } catch {
      throw new RisenLearningError("TRANSPORT", "the connection ended before a response was received");
    }
    if (res.status === 401) throw new RisenLearningError("UNAUTHORIZED", "the sign-in was refused");
    if (res.status === 429) {
      // the door counts calls per window: the seconds it asks to wait, when it says so
      const said = res.headers.get("retry-after");
      const after = said === null || said.trim() === "" ? NaN : Number(said);
      throw new RisenLearningError("TOO_FAST", "429: too many calls", Number.isFinite(after) ? Math.max(0, after) : null);
    }
    if (res.status >= 500) throw new RisenLearningError("TRANSPORT", `the door returned HTTP ${res.status}`);
    if (!raw.trim()) return { msg: null, headers: res.headers, status: res.status };
    if ((res.headers.get("content-type") ?? "").startsWith("text/event-stream")) {
      const data = raw.split(/\r?\n/).filter((l) => l.startsWith("data:")).map((l) => l.slice(5).trim()).filter(Boolean);
      return { msg: data.length ? JSON.parse(data[data.length - 1]) : null, headers: res.headers, status: res.status };
    }
    return { msg: JSON.parse(raw), headers: res.headers, status: res.status };
  }

  async #open(): Promise<void> {
    this.#initialized = false;
    this.#mcpSession = null;
    const { msg, headers } = await this.#post({ jsonrpc: "2.0", id: ++this.#id, method: "initialize",
      params: { protocolVersion: PROTOCOL_VERSION, capabilities: {}, clientInfo: { name: "risen-learning-ts", version: "0.1.3" } } });
    if (!msg || msg.error) throw new RisenLearningError("SESSION", `the server refused the session: ${JSON.stringify(msg)}`);
    this.#mcpSession = headers.get("mcp-session-id");
    await this.#post({ jsonrpc: "2.0", method: "notifications/initialized" });
    this.#initialized = true;
  }

  async #callOnce(tool: string, args: Record<string, unknown>): Promise<any> {
    if (!this.#initialized) await this.#open();
    const body = () => ({ jsonrpc: "2.0", id: ++this.#id, method: "tools/call", params: { name: tool, arguments: args } });
    // a held container (its base64 needs no JSON escaping) is spliced as the last argument, never scanned
    const blob = this.#wired.has(args) ? String(args.aimer) : null;
    const send = () => {
      if (blob === null) return this.#post(body());
      const { aimer: _a, ...rest } = args;
      const json = JSON.stringify({ jsonrpc: "2.0", id: ++this.#id, method: "tools/call", params: { name: tool, arguments: rest } });
      return this.#post(null, `${json.slice(0, -3)},"aimer":"${blob}"}}}`);
    };
    let { msg, status } = await send();
    if (status === 404) { await this.#open(); ({ msg } = await send()); }
    if (!msg) throw new RisenLearningError("TRANSPORT", "an empty answer to a tool call");
    if (msg.error) throw new RisenLearningError("PROTOCOL", JSON.stringify(msg.error));
    const result = msg.result;
    const meta = result._meta ?? {};
    if ("risen-learning/price" in meta) this.lastPrice = meta["risen-learning/price"];
    if ("risen-learning/usage" in meta) this.lastUsage = meta["risen-learning/usage"];
    if ("risen-learning/tokens_remaining" in meta) this.tokensRemaining = meta["risen-learning/tokens_remaining"];
    const text = (result.content ?? []).filter((c: any) => c.type === "text").map((c: any) => c.text).join("");
    let out: any = {};
    try { out = text ? JSON.parse(text) : {}; } catch { out = { text }; }
    if (result.isError) {
      const said = String(out.error ?? text);
      // a refusal the door names in its text (« SESSION_NOT_ATTACHED: … ») is raised by that name
      throw new RisenLearningError(out.code ?? /^([A-Z][A-Z0-9_]{2,})(?::|$)/.exec(said.trim())?.[1] ?? "REFUSED", said);
    }
    // held-wire/1: an answer's bytes come back as MCP's own blob resource, one container
    const held = (result.content ?? []).find((c: any) => c?.type === "resource" && c.resource?.mimeType === AIMER_MIME);
    if (held && out && typeof out === "object") {
      if (typeof held.resource.blob !== "string") throw new RisenLearningError("HELD_NOT_AIMER", "the answer's resource carries no blob");
      out[WIRE_BYTES] = fromBase64(held.resource.blob, base64Length(ANSWER_BOUNDS.maxBytes)); // its total, before decoding
    }
    return out;
  }
}

export { beginLogin, finishLogin } from "./web-login.js";

export { Client as AsyncClient };
