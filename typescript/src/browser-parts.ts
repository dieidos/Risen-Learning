// The path (Lane), the store (Store), and what a post keeps (Lexicon, Receipts) — apart from `browser.ts` so that each
// stays readable; `browser.ts` exports them as before.
import { normaliseBecause, RisenLearningError, type AddedAct, type Client, type Reading, type Transmission, type WhatIf } from "./browser.js";
import { receiptId } from "./held.js";
import { ANSWER_IN_WRITE, base64Length, ceiling, CHUNK_MAX, fromBase64, read as readWire, toBase64, write as writeWire, WIRE_BYTES } from "./held_wire.js";
import { Traces, type TraceValue } from "./traces.js";

function withBecause<T extends Record<string, any>>(a: T): T {
  const out: any = { ...a };
  for (const k of ["because", "because_after"]) if (k in a) out[k] = normaliseBecause(a[k]);
  return out;
}

/** One person on one task: each gesture is a request, written then read back. */
export class Lane {
  constructor(private readonly client: Client, readonly token: string, readonly idea: string) {}
  /** A path's request: its kind, this path, its fields, then the client's `context` when it has one. */
  #req<T extends Record<string, unknown>>(type: string, fields: T = {} as T): any {
    return { type, token: this.token, idea: this.idea, ...fields, ...(this.client.context ? { context: this.client.context } : {}) };
  }
  /** Every gesture goes here: a personal path is held on this machine (`heldLanes`), any other is asked as is. */
  #ask(type: string, fields: Record<string, unknown> = {}): Promise<any> {
    if (this.client.context !== "personal") return this.client.request(this.#req(type, fields));
    const held = this.client.heldLanes;
    if (!held) return Promise.reject(new RisenLearningError("SECURE_STORE_UNAVAILABLE", "a personal path is held on this machine: it needs Node and a secure store"));
    return held.ask(this, `${this.client.endpoint}/mcp`, this.client.session, type, fields, (f) => this.client.request(this.#req(type, f)));
  }
  /** One act on this path; the answer is the new words. `expectActs`: the number of acts the path holds now — sent
   *  again after a lost answer, the call seals at most once (`already: true` if the act landed; `ACTS_MOVED` if the
   *  path moved otherwise). Personal paths on ai.dieidos.io; the door keeps nothing, the path is the memory. */
  seal(verbId: number, outcome: -1 | 0 | 1, confidence?: number, o: { expectActs?: number } = {}): Promise<Reading> {
    return this.#ask("seal", { verb_id: verbId, outcome, ...(confidence === undefined ? {} : { confidence }),
      ...(o.expectActs === undefined ? {} : { expect_acts: o.expectActs }) }).then(withBecause);
  }
  /** This path's words. */
  read(): Promise<Reading> { return this.#ask("read").then(withBecause); }
  /** A « what if »: acts dropped or added, a master's path folded in — the new words, nothing written. */
  whatIf(o: { drop?: number[]; add?: AddedAct[]; master?: string } = {}): Promise<WhatIf> {
    return this.#ask("read", { drop: o.drop ?? [],
      ...(o.add ? { add: o.add } : {}), ...(o.master ? { master: o.master } : {}) }).then(withBecause);
  }
  /** The path's receipt and the public key that verifies it — verified with `risen-learning-verify`. */
  async transmit(): Promise<Transmission> {
    const a = await this.#ask("transmit");
    if (a.state !== "served") throw new RisenLearningError("ENGINE", `the path was not transmitted: ${a.state}`);
    const kept = await this.client.receipts.keep(a); // its id at the post, or null without one
    if (kept !== null) Object.defineProperty(a, "kept", { value: kept, enumerable: false });
    return a;
  }
  /** Erase this path (costs no token): the number of paths erased. */
  async erase(): Promise<number> { return (await this.#ask("erase")).erased; }
}

/** The twelve parameters of the data scientists' door, by gesture (decided). A school's `moment` is its own. */
export const PARAMETERS = {
  write: ["outcome", "confidence"], read: ["hypothesis", "omissions"], deliberate: ["acts", "fingerprint"],
  decide: ["receipt", "erratum"], administration: ["token", "session", "trail", "endpoint"],
} as const;

function outcomeOf(value: unknown): -1 | 0 | 1 {
  if (value !== -1 && value !== 0 && value !== 1) throw new RisenLearningError("INVALID_REQUEST", `an outcome is -1, 0 or 1, not ${String(value)}`);
  return value;
}

/** The data scientists' door: a trail of outcomes — no Verb, no Idea, no colour — four gestures with two keys each,
 *  and `forget`. On the wire the gestures are the door's (`seal`, `read`, `confront`, `transmit`, `verify`, `erratum`),
 *  the trail named by `trail`: the contract served once trinity and the engine read a trail without a
 *  Verb; refused by name until then. */
/** The schema and columns of a trail's table, as `traces-codes/1` names the Traces'. */
/** A trail is personal (S8): its `context` is implicit, whatever the client's. */
export const PERSONAL = "personal";
export const TABLE_SCHEMA = "trail-table/1";
export const TABLE_COLUMNS = ["rank", "outcome", "confidence", "rectifies"];
/** A trail's words, and its acts as a table read on this machine (a personal trail): `toRecords`, `toColumns`, `toCsv`. */
export type TrailReading = Reading & {
  toRecords(): Record<string, TraceValue>[];
  toColumns(): Record<string, TraceValue[]>;
  toCsv(): string;
};

/** The Security's bounds on a school (and its review): checked here first, so the refusal is named. */
/** Advice: 1 920 moments, the minute's rate, the door's and the engine's one limit. */
export const SCHOOL_MAX_ADVICE = 1920;
export const SCHOOL_MAX_DAY = 600;
export const SCHOOL_MAX_TRAITS = 64;
/** The Actions a school may declare, numbered as the Language lowers them: the twelve Actions. */
export const SCHOOL_ACTIONS = 12;
/** A school's declaration, its first writing: the axes its traits are read on, its Actions (numbered 1 to 12,
 *  ascending, each once), its seats; `sharedReward` when the seats share one reward; `adviseEverywhere` when it advises
 *  a moment it does not know (else it is silent there). */
export type School = { axes: string[]; actions: number[]; seats?: number; sharedReward?: boolean; adviseEverywhere?: boolean };
/** A moment lived: at `seat`, with these `traits` (1 to 64 numbers in [-1, 1]), the `action` taken among the `allowed`
 *  ones, its `reward`, its `origin`; `towards`, the traits it is observed towards; `decided`, the move the school
 *  decided, played and come back (it has no origin of its own). */
export type Moment = { seat: number; traits: number[]; action: number; allowed: number[]; reward: number; origin?: string;
  towards?: number[]; decided?: boolean };
/** A moment to advise (`deliberate({ acts })`) or to decide (`decide({ moment })`); with `decide`, `lived` carries the
 *  moments lived since the last call, and `governed` is a game master's trail's alone. */
export type Ask = { seat: number; traits: number[]; allowed: number[]; lived?: Moment[]; governed?: boolean };
/** A school's advice: one case per moment, an Action's number or null (silence); `audit_failed` says a silence is a
 *  failure, not « I do not know »; `deadline` that the advice was not given in time. */
export type Advice = { advice: (number | null)[]; audit_failed: boolean; deadline: boolean };

function traitsOf(t: unknown): number[] {
  if (!Array.isArray(t) || t.length < 1 || t.length > SCHOOL_MAX_TRAITS || !t.every((x) => typeof x === "number" && x >= -1 && x <= 1)) {
    throw new RisenLearningError("INVALID_REQUEST", `traits are 1 to ${SCHOOL_MAX_TRAITS} numbers in [-1, 1]`);
  }
  return t;
}

function isAction(x: unknown): x is number {
  return Number.isInteger(x) && (x as number) >= 1 && (x as number) <= SCHOOL_ACTIONS;
}

function actionOf(x: unknown): number {
  if (!isAction(x)) throw new RisenLearningError("INVALID_REQUEST", `an Action is numbered 1 to ${SCHOOL_ACTIONS}, not ${String(x)}`);
  return x;
}

function gesturesOf(g: unknown): number[] {
  if (!Array.isArray(g) || g.length < 1 || new Set(g).size !== g.length || !g.every(isAction)) {
    throw new RisenLearningError("INVALID_REQUEST", `the allowed Actions are distinct numbers 1 to ${SCHOOL_ACTIONS}, at least one`);
  }
  return g;
}

/** The declaration's Actions: 1 to 12 numbers from 1 to 12, ascending, each once. */
function actionsOf(a: unknown): number[] {
  if (!Array.isArray(a) || a.length < 1 || !a.every(isAction) || a.some((x, i) => i > 0 && a[i - 1] >= x)) {
    throw new RisenLearningError("INVALID_REQUEST", `a declaration's Actions are numbered 1 to ${SCHOOL_ACTIONS} (ascending, each once)`);
  }
  return a;
}

const wrong = (what: string, sense: string) => new RisenLearningError("INVALID_REQUEST", `${what}: ${sense}`);
const isRecord = (x: unknown): x is Record<string, unknown> => typeof x === "object" && x !== null && !Array.isArray(x);

/** A School, as the wire writes a declaration: `[axes, actions, seats, "own"|"shared", "known"|"any"]`. */
function declaration(s: School): unknown[] {
  const seats = s.seats ?? 1;
  if (!Array.isArray(s.axes) || s.axes.length < 1 || !Number.isInteger(seats) || seats < 1
      || ![undefined, true, false].includes(s.sharedReward as any) || ![undefined, true, false].includes(s.adviseEverywhere as any)) {
    throw wrong("a School", "axes named (at least one), seats 1 or more, sharedReward and adviseEverywhere true or false");
  }
  return [s.axes.map(String), actionsOf(s.actions), seats, s.sharedReward ? "shared" : "own", s.adviseEverywhere ? "any" : "known"];
}

/** A Moment, as the wire writes a lived moment: `[seat, traits, action, allowed, reward, origin(towards)]`. */
function lived(m: unknown, i: number): unknown[] {
  if (!isRecord(m) || Array.isArray(m) || !("action" in m)) throw wrong(`moment ${i}`, "a lived moment is a Moment { seat, traits, action, allowed, reward, origin }");
  const origin = m.origin ?? "", decided = m.decided ?? false;
  if (typeof decided !== "boolean" || typeof origin !== "string" || origin.startsWith("⟂") || Boolean(origin) === decided) {
    throw wrong(`moment ${i}`, "an origin (a text), or decided: true for the move the school decided, not both");
  }
  return [Number(m.seat), traitsOf(m.traits), actionOf(m.action), gesturesOf(m.allowed), Number(m.reward),
    decided ? "⟂decided" : origin, ...(m.towards === undefined ? [] : [traitsOf(m.towards)])];
}

function day(moments: unknown, room = 0): unknown[] {
  if (!Array.isArray(moments)) throw wrong("a day", "a list of Moment");
  if (moments.length + room > SCHOOL_MAX_DAY) throw wrong("a day", `at most ${SCHOOL_MAX_DAY} moments, not ${moments.length + room}`);
  return moments.map(lived);
}

function asked(a: unknown, i: number): unknown[] {
  if (!isRecord(a) || "action" in a) throw wrong(`moment ${i}`, "a moment to advise is an Ask { seat, traits, allowed }");
  if (a.lived !== undefined || a.governed !== undefined) throw wrong(`moment ${i}`, "lived and governed go with decide({ moment }) alone");
  return [Number(a.seat), traitsOf(a.traits), gesturesOf(a.allowed)];
}

function adviceOf(a: any): Advice {
  if (!Array.isArray(a?.advice)) throw new RisenLearningError("ENGINE", String(a?.error ?? a?.refused ?? "no advice"));
  if (!a.advice.every((c: unknown) => c === null || c === "silence" || isAction(c))) {
    throw new RisenLearningError("ENGINE", `advice out of the Actions: each case is a silence or numbered 1 to ${SCHOOL_ACTIONS}`);
  }
  return { advice: a.advice.map((c: unknown) => (c === "silence" ? null : c)), audit_failed: Boolean(a.audit_failed), deadline: Boolean(a.deadline) };
}

export class Trail {
  /** `token` and `idea` name the held file: the trail's name, and no Idea. */
  readonly token: string;
  readonly idea = "";
  constructor(private readonly client: Client, readonly name: string) {
    if (typeof name !== "string" || !name) throw new RisenLearningError("INVALID_REQUEST", "a trail is named by a non-empty text");
    this.token = name;
  }
  #req(type: string, fields: Record<string, unknown> = {}): any {
    return { type, trail: this.name, ...fields, context: PERSONAL };
  }
  // a trail is personal whatever the client's context (S8): held on this machine
  #ask(type: string, fields: Record<string, unknown> = {}): Promise<any> {
    const held = this.client.heldLanes;
    if (!held) return Promise.reject(new RisenLearningError("SECURE_STORE_UNAVAILABLE", "a personal trail is held on this machine: it needs Node and a secure store"));
    return held.ask(this, `${this.client.endpoint}/mcp`, this.client.session, type, fields, (f) => this.client.request(this.#req(type, f)));
  }
  /** Write: one act, its outcome and, if you have one, your confidence (0 to 1). The answer is the new words. On a
   *  school: a `School` declares it (its first writing), a list of `Moment` is a day lived, that teaches it. */
  write(o: { outcome: -1 | 0 | 1 | School | Moment[]; confidence?: number }): Promise<Reading> {
    if (typeof o.outcome === "object" && o.outcome !== null) {
      if (o.confidence !== undefined) throw wrong("confidence", "it goes with an act's outcome, never with a school");
      const receipt = Array.isArray(o.outcome) ? day(o.outcome) : declaration(o.outcome);
      return this.#ask("decide", { receipt }).then(withBecause); // the wire's form of today: nothing changes there
    }
    const fields: Record<string, unknown> = { outcome: outcomeOf(o.outcome) };
    if (o.confidence !== undefined) {
      if (typeof o.confidence !== "number" || !(o.confidence >= 0 && o.confidence <= 1)) {
        throw new RisenLearningError("INVALID_REQUEST", `a confidence is between 0 and 1, not ${String(o.confidence)}`);
      }
      fields.confidence = o.confidence;
    }
    return this.#ask("write", fields).then(withBecause);
  }
  /** Read: the trail's words; with `hypothesis` (outcomes supposed) or `omissions` (ranks left out), a « what if »:
   *  a hypothesis less its omissions, nothing written. */
  read(): Promise<TrailReading>;
  read(o: { hypothesis?: number[]; omissions?: number[] }): Promise<WhatIf>;
  read(o: { hypothesis?: number[]; omissions?: number[] } = {}): Promise<TrailReading | WhatIf> {
    if (o.hypothesis === undefined && o.omissions === undefined) return this.#readWithTable();
    const fields: Record<string, unknown> = { drop: (o.omissions ?? []).map(Number) };
    if (o.hypothesis !== undefined) fields.add = o.hypothesis.map((v) => ({ outcome: outcomeOf(v) }));
    return this.#ask("read", fields).then(withBecause);
  }
  /** Deliberate: with a fingerprint, is it the trail's (at `acts` acts)? The engine's state. On a school, `acts` a
   *  list of `Ask` (1 to 1 920): its advice. Nothing is written. */
  async deliberate(o: { fingerprint: string; acts?: number }): Promise<string>;
  async deliberate(o: { acts: Ask[] }): Promise<Advice>;
  async deliberate(o: { fingerprint?: string; acts?: number | Ask[] }): Promise<string | Advice> {
    if (o && "print" in o) throw new RisenLearningError("INVALID_REQUEST", "deliberate takes `fingerprint`, never `print`");
    if (o.fingerprint !== undefined) {
      if (typeof o.fingerprint !== "string") throw wrong("fingerprint", "64 hex; the moments to advise go in acts: [Ask, …]");
      if (o.acts !== undefined && !Number.isInteger(o.acts)) throw wrong("acts", "with a fingerprint, a number of acts");
      return (await this.#ask("deliberate", { fingerprint: o.fingerprint, ...(o.acts === undefined ? {} : { acts: o.acts }) })).state;
    }
    if (!Array.isArray(o.acts) || o.acts.length < 1 || o.acts.length > SCHOOL_MAX_ADVICE) {
      throw wrong("acts", `a fingerprint to compare, or 1 to ${SCHOOL_MAX_ADVICE} Ask to advise`);
    }
    return adviceOf(await this.#ask("deliberate", { fingerprint: o.acts.map(asked) }));
  }
  /** Decide: without a parameter, the signed receipt; with `receipt`, that receipt verified; with `erratum: [rank,
   *  outcome]`, the act at `rank` rectified by a sealed act (it stays written and stops counting). On a school,
   *  `moment: Ask`: the school decides that moment (after the moments `lived` since the last call), an `Advice` of one
   *  case. One parameter at a time. */
  async decide(o: { receipt?: Record<string, unknown>; erratum?: [number, -1 | 0 | 1]; moment?: Ask } = {}): Promise<any> {
    if ([o.receipt, o.erratum, o.moment].filter((x) => x !== undefined).length > 1) {
      throw wrong("decide", "one parameter at a time: receipt, erratum or moment");
    }
    if (o.moment !== undefined) {
      const m: unknown = o.moment;
      if (!isRecord(m) || "action" in m) throw wrong("moment", "an Ask { seat, traits, allowed, lived: [Moment, …] }");
      if (m.governed !== undefined && typeof m.governed !== "boolean") throw wrong("governed", "true or false");
      const receipt = [...day(m.lived ?? [], 1), [Number(m.seat), traitsOf(m.traits), gesturesOf(m.allowed), m.governed ? "⟂governed" : "⟂decided"]];
      return adviceOf(await this.#ask("decide", { receipt }));
    }
    if (o.receipt !== undefined && !isRecord(o.receipt)) {
      throw wrong("receipt", "a receipt to verify (an object); a school is written: write({ outcome: School })");
    }
    if (o.receipt !== undefined) {
      return this.client.request({ type: "decide", receipt: o.receipt, context: PERSONAL } as any);
    }
    if (o.erratum !== undefined) {
      const [rank, outcome] = o.erratum;
      if (!Number.isInteger(rank) || rank < 0) throw new RisenLearningError("INVALID_REQUEST", `an erratum names an act's rank (0 or more), not ${String(rank)}`);
      return this.#ask("decide", { erratum: { rank, outcome: outcomeOf(outcome) } }).then(withBecause);
    }
    const a = await this.#ask("decide");
    if (a.state !== "served") throw new RisenLearningError("ENGINE", `the trail was not transmitted: ${a.state}`);
    const kept = await this.client.receipts.keep(a);
    if (kept !== null) Object.defineProperty(a, "kept", { value: kept, enumerable: false });
    return a as Transmission;
  }
  /** The words, and (a personal trail) the acts as a table, read here from the held file by the shared core. */
  async #readWithTable(): Promise<TrailReading> {
    const words = withBecause(await this.#ask("read"));
    const lines: { rank: number; outcome: number; confidence: number | null }[] = await this.#ask("table");
    const table = new Traces(TABLE_COLUMNS, lines.map((t) => TABLE_COLUMNS.map((c) => (t as any)[c] as TraceValue)), TABLE_SCHEMA);
    const held = (): Traces => table;
    for (const [name, f] of [["toRecords", () => held().toRecords()], ["toColumns", () => held().toColumns()], ["toCsv", () => held().toCsv()]] as const) {
      Object.defineProperty(words, name, { value: f, enumerable: false });
    }
    return words as TrailReading;
  }
  /** Delete the trail's file on this machine (the engine keeps nothing): 1 if there was one, else 0. No key. */
  async forget(): Promise<number> {
    return (await this.#ask("erase")).erased;
  }
}

/** A store's sealed bytes on the wire (held-wire/1): one container of one HLAN, never in the JSON (WIRE § 9 bounds). */
const STORE_BOUNDS = { maxChunks: 1, maxBytes: ceiling(["HLAN"]) };

/** The sealed bytes a store's answer carries in its container (the result's blob), as base64 for the person; an
 *  answer whose JSON still carries `aimer` is refused HELD_NOT_AIMER. */
function storeBytes(a: any): any {
  if (a && typeof a === "object" && "aimer" in a && a.aimer !== null && a.aimer !== undefined) {
    throw new RisenLearningError("HELD_NOT_AIMER", "the door's answer carries the store's bytes in its JSON, not as .aimer: nothing kept");
  }
  const bytes: unknown = a?.[WIRE_BYTES];
  if (a && typeof a === "object" && bytes === undefined && "sealed" in a) {
    throw new RisenLearningError("HELD_NOT_AIMER", "the store was sealed and its bytes did not come as .aimer: nothing kept");
  }
  if (!a || typeof a !== "object" || bytes === undefined) return a;
  delete a[WIRE_BYTES];
  if (!(bytes instanceof Uint8Array)) throw new RisenLearningError("HELD_NOT_AIMER", "the answer's bytes are no container");
  const chunks = readWire(bytes, STORE_BOUNDS);
  if (chunks.length !== 1 || chunks[0][0] !== "HLAN") throw new RisenLearningError("HELD_NOT_AIMER", "a store's answer carries one HLAN, nothing else");
  a.aimer = toBase64(chunks[0][1]);
  return a;
}

/** The bytes a recall presents, checked here: standard base64 of an `.aimer` (`AIMR`), at most an HLAN's ceiling. */
function storeContainer(aimer: string): Uint8Array {
  const bytes = fromBase64(aimer, base64Length(CHUNK_MAX.HLAN)); // over an HLAN's ceiling: HELD_WIRE_TOO_LARGE, before decoding
  if (bytes.length < 4 || String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]) !== "AIMR") {
    throw new RisenLearningError("HELD_NOT_AIMER", "the store's bytes are no .aimer: nothing was sent");
  }
  return writeWire([["HLAN", bytes]]);
}

/** A store, named by its session: sealed and recalled. The door keeps nothing: `seal` hands the sealed bytes
 *  back (`aimer`, base64), you keep them, and `recall` presents them again. No path. */
export class Store {
  constructor(private readonly client: Client) {}
  /** A store's request: its kind, its fields, then the client's `context` when it has one (as a path's). */
  #req<T extends Record<string, unknown>>(type: string, fields: T): any {
    return { type, ...fields, ...(this.client.context ? { context: this.client.context } : {}) };
  }
  /** Seal a store; the answer carries its bytes (`aimer`), yours to keep — and kept at the post when there is one
   *  (`post` in the answer). `porrectionRate` is required: the engine has no default and the SDK chooses none
   *  (the door refuses a store without it, OFFER_REFUSED). */
  async seal(name: string, data: number[][], idea: number[], porrectionRate: number): Promise<any> {
    const a = storeBytes(await this.client.request({ ...this.#req("store", { data, idea, porrection_rate: porrectionRate }), [ANSWER_IN_WRITE]: true }, name));
    if (typeof a.aimer === "string" && a.aimer) { // the sealed bytes kept at the post
      const kept = await this.client.held("store/put", { name, sealed: a.aimer });
      if (kept) a.post = kept; // {name, size, digest, replaced}
    }
    return a;
  }
  /** Recall a store from the bytes `seal` handed back (`aimer`): the door keeps none, so they are presented. Without
   *  `aimer`, a post here gives the bytes it keeps (`store/get`; STORE_UNKNOWN when it has none); with no post either,
   *  AIMER_REQUIRED. */
  async recall(name: string, aimer?: string): Promise<any> {
    if (aimer === undefined) {
      const got = await this.client.held("store/get", { name });
      if (got === null) throw new RisenLearningError("AIMER_REQUIRED", "the door keeps no store and there is no post here: present the bytes `seal` handed back");
      aimer = String(got.sealed);
    }
    const container = storeContainer(aimer); // the bytes go beside the JSON, one HLAN (held-wire/1)
    return this.client.request({ ...this.#req("recall", {}), [WIRE_BYTES]: container, [ANSWER_IN_WRITE]: true }, name);
  }
  /** The stores kept at the post: `[{name, size, stored_at}]` (POST_ABSENT without a post). */
  async list(): Promise<{ name: string; size: number; stored_at: string }[]> { return (await atPost(this.client, "store/list")).stores ?? []; }
  /** A store kept at the post: `{name, sealed, size, digest, stored_at}` (`sealed`: the bytes, base64). */
  get(name: string): Promise<{ name: string; sealed: string; size: number; digest: string; stored_at: string }> {
    return atPost(this.client, "store/get", { name });
  }
  /** Delete a store kept at the post; true if there was one. */
  async delete(name: string): Promise<boolean> { return Boolean((await atPost(this.client, "store/delete", { name })).deleted); }
}

/** A route that lives at a post alone: POST_ABSENT without one. */
async function atPost(client: Client, route: string, body: Record<string, unknown> = {}): Promise<any> {
  const got = await client.held(route, body);
  if (got === null) throw new RisenLearningError("POST_ABSENT", `this lives at a post, and there is none here (${client.post?.absent ?? "NO_POST"})`);
  return got;
}

/** The personal lexicon at the post: one JSON object, replaced whole. Without a post it is not kept on this computer:
 *  `get()` gives null, `put()` keeps nothing and gives null. */
export class Lexicon {
  constructor(private readonly client: Client) {}
  async get(): Promise<Record<string, unknown> | null> {
    try { return (await this.client.held("lexicon/get"))?.lexicon ?? null; }
    catch (e) { if (e instanceof RisenLearningError && e.code === "LEXICON_ABSENT") return null; throw e; }
  }
  /** Keep `lexicon`: `{size, digest}`, or null without a post. */
  put(lexicon: Record<string | number, unknown>): Promise<{ size: number; digest: string } | null> {
    return this.client.held("lexicon/put", { lexicon });
  }
}

/** The receipts kept at the post (`receipts/*`). A receipt is never rewritten: kept twice, it is the same one. */
export class Receipts {
  constructor(private readonly client: Client) {}
  /** Keep a transmitted receipt (`{state, receipt, public}`): its id, or null without a post. */
  async keep(a: Transmission): Promise<string | null> {
    if (!this.client.post) return null;
    const id = await receiptId(a);
    const receipt = Object.fromEntries((["state", "receipt", "public"] as const).filter((k) => k in a).map((k) => [k, a[k]]));
    try { return (await this.client.held("receipts/put", { id, receipt })) === null ? null : id; }
    catch (e) { if (e instanceof RisenLearningError && e.code === "RECEIPT_EXISTS") return id; throw e; } // already kept: no error
  }
  /** `[{id, size, stored_at}]` (POST_ABSENT without a post). */
  async list(): Promise<{ id: string; size: number; stored_at: string }[]> { return (await atPost(this.client, "receipts/list")).receipts ?? []; }
  /** The kept receipt `id`: `{state, receipt, public}` (RECEIPT_UNKNOWN when the post has none). */
  async get(id: string): Promise<Transmission> { return (await atPost(this.client, "receipts/get", { id })).receipt; }
}
