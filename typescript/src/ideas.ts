// `useIdea`: a probe on a function. The function works exactly as before; each call leaves a passage.
//
//   const total = useIdea(totalOf);              // nothing to name: the Idea is the function itself
//   const session = new Session(salt);           // the probes write only inside a session
//   session.run(() => session.trial("two lines", () => total(order)));
//   session.passages();                          // fingerprints and shapes, never a value
//
// A passage keeps the fingerprint of what went in and of what came out, their shapes, how the call ended, and which
// passage called it. It stays on this machine and seals nothing (see `core/src/ledger.rs`). Outside a session a
// probed function is the plain function.
//
// `Session` is the local half of what the team's `Board` will be: builds it alone, without the door.
//
// The wrapper keeps the shape of the first prototypes (`useIdea(goal)` gives `impact`, and a `result` comes back):
//   goal, the function                    idea.goal
//   impact(...args), the wrapped call     idea.impact(...args); calling the Idea is calling its impact
//   result, the goal's last argument      result(), called from inside the function
//   hook.setArgs(key, args)               idea.args: the last call's arguments, in memory only
//   { function, return }                  the Idea itself, and idea.result: its last passage
//   IdeasProvider, the context            Session, carried by the context of the call
//
// The sign and the second run. Inside a probed function, `result()` is the handle the prototypes passed as the last
// argument. In the first run it makes the sign (« run me again ») and gives nothing. The function never runs itself
// again: the outside does, with the same arguments, and in that second run `result()` gives what the first run
// returned. The caller receives the first run's return, as in the prototypes. A function that never calls `result()`
// runs once.
//
// The handle is not an argument: the function keeps its own signature. There is no `ideaKey` either: the Idea is the
// function, nothing is named. The second run is made only inside a trial (`session.trial(...)`): run twice, a function
// has its effects twice. Outside a trial the sign is kept on the passage, and nothing runs again.
import { loadNative } from "./native.js";
import { AsyncLocalStorage } from "node:async_hooks";
import { ProbeRefused, tree } from "./probe.js";
import { askedOnAwait, ended } from "./trial_verdicts.js";

import type { CoreLedger, CoreModule } from "./core_types.js";
export type { CoreLedger } from "./core_types.js";

/** @internal */
export function core(): CoreModule { return loadNative<CoreModule>(); }

let ledgerClass: (new (saltHex: string) => CoreLedger) | undefined;
function newLedger(salt: string): CoreLedger {
  ledgerClass ??= core().Ledger;
  try {
    return new ledgerClass!(salt);
  } catch (e) {
    throw new ProbeRefused(e instanceof Error ? e.message : String(e));
  }
}

/** The keys of every function a probe was put on in this process: so that a screen names an Idea the run did not
 *  reach (an access check gone round, say) by its name, not by its token. In memory only, never written. */
export const probedKeys = new Set<string>();

/** A passage, as the ledger says it. Absent facts are left out. */
export interface PassageRecord {
  id: number; idea: string; rank: number; input: string; input_shape: string;
  state: "pending" | "done" | "failed" | "cancelled";
  output?: string; output_shape?: string; who?: string; trial?: string; revision?: string; change?: string; parent?: number;
  /** The passage this one runs again, from the outside, after its sign. */
  again?: number;
  /** The function made the sign from the inside: it asked to be run again. */
  signalled?: true;
}

/** One run of a probed function: what `result()` needs to know from the inside. */
/** @internal */
export interface Run { passage: number; key: string; second: boolean; signalled: boolean; firstReturn: unknown }
/** @internal */
export interface Frame { session: Session; parent?: number; trial?: string; run?: Run }
/** @internal */
export const frames = new AsyncLocalStorage<Frame>();

/** Who runs this (a code, never a name; a function reads the application's end user at each call), whether it is a
 *  developer or an agent, and which code is under trial. */
export interface SessionOptions { who?: string | (() => string | undefined); by?: "developer" | "agent"; revision?: string; change?: string }

/** Where the probes write: one ledger of passages, on this machine. `salt`: the repository's salt, in hex. */
export class Session {
  /** @internal */
  protected readonly ledger: CoreLedger;
  private readonly facts: Record<string, string>;
  /** Idea or caller token → its key or code: in memory only, for this screen. */
  protected readonly names = new Map<string, string>();
  private readonly user: (() => string | undefined) | undefined;
  private readonly by: string;
  /** What a mark is about, token → words: in memory only too. */
  private readonly words = new Map<string, string>();

  constructor(salt: string, options: SessionOptions = {}) {
    this.ledger = newLedger(salt);
    const { who, by, ...facts } = options;
    this.user = typeof who === "function" ? who : undefined;
    this.by = by ?? "developer";
    this.facts = Object.fromEntries(Object.entries({ ...facts, who: this.user ? undefined : who }).filter(([, v]) => v !== undefined)) as Record<string, string>;
    if (typeof who === "string") this.names.set(this.ledger.who(who), who);
  }

  /** @internal Who calls now: the code given once, or the end user read at this call. */
  caller(): string | undefined {
    return this.user ? this.user() : this.facts.who;
  }

  /** @internal A held function (`useChoice(fn)`) is called from the outside: a session without a team lets nobody
   *  in; the team's Board reads its door for the caller. */
  admitOutside(key: string, args: unknown[], frame: Frame, _goal?: Function): void {
    this.leave(this.enter(key, args, frame), "cancelled");
    throw new Held(`held: ${this.name(this.idea(key))} does not run: no team's Board to let its caller in`);
  }

  /** @internal What a person already decided at a raised hand's point: "yes", "no", or nothing (Silence). A session
   *  without a team knows no precedent. */
  precedent(_point: string): "yes" | "no" | undefined {
    return undefined;
  }

  /** The short name of an Idea or caller seen in this session, for this screen only; its token otherwise. */
  name(token: string): string {
    const words = this.words.get(token);
    if (words !== undefined) return words;
    let key = this.names.get(token);
    if (key === undefined) { // probed in this process, not run this time: its token is found from its key, here only
      for (const k of probedKeys) if (this.idea(k) === token) { key = k; this.names.set(token, k); break; }
    }
    return key === undefined ? token : key.split(":").pop()!.split(".").pop()!;
  }

  /** Run `body` inside this session: the probes it reaches, now or later (promises, timers), write here. */
  run<T>(body: () => T): T {
    return frames.run({ session: this }, body);
  }

  /** @internal What a token stands for, on this screen only. */
  say(about: string, words: string): void {
    this.words.set(this.ledger.idea(about), words);
  }

  /** @internal */
  mark(passage: number, mark: string, about: string, words: string): void {
    this.say(about, words);
    this.ledger.mark(passage, mark, about);
  }

  /** @internal The point a mark is read at, the same on every machine of the team. */
  markPoint(key: string, about: string): string {
    return this.ledger.markPoint(key, about);
  }

  /** The passages made by `body` belong to this trial (a test, a run). It is won when it ends without an error. */
  trial<T>(label: string, body: () => T): T {
    let out: T;
    try {
      out = frames.run({ ...(frames.getStore() ?? { session: this }), session: this, trial: label }, body);
    } catch (e) {
      ended(this, label, false);
      throw e;
    }
    if (isThenable(out)) {
      return (out as unknown as Promise<unknown>).then((v) => { ended(this, label, true); return v; },
        (e) => { ended(this, label, false); throw e; }) as unknown as T;
    }
    ended(this, label, true);
    return out;
  }

  /** The opaque token of an Idea, from its key. */
  idea(key: string): string {
    return this.ledger.idea(key);
  }

  /** What the probes kept, in the order the calls started. */
  passages(): PassageRecord[] {
    return JSON.parse(this.ledger.toJson());
  }

  /** @internal */
  enter(key: string, input: unknown[], frame: Frame, again?: number): number {
    const token = this.ledger.idea(key);
    if (!this.names.has(token)) this.names.set(token, key);
    const context: Record<string, unknown> = { ...this.facts };
    const who = this.caller();
    if (who !== undefined) Object.assign(context, { who, by: this.user ? "user" : this.by });
    if (frame.trial !== undefined) context.trial = this.outsideTrial(frame.trial, frame.parent, again);
    if (frame.parent !== undefined) context.parent = frame.parent;
    if (again !== undefined) context.again = again;
    const passage = this.ledger.enter(key, JSON.stringify(tree(input)), JSON.stringify(context));
    if (typeof context.trial === "string" && context.trial !== this.runTrial) this.outsideOf.set(passage, context.trial);
    return passage;
  }

  /** @internal: the trial of the run `useMap` opened, where each call from the outside is a
   *  trial of its own. */
  runTrial: string | undefined;
  private readonly outsideOf = new Map<number, string>();

  /** Under the run `useMap()` opened, each call from the outside is `<run> <n>`, and what it calls belongs to it; any
   *  other trial is kept as it is. */
  private outsideTrial(trial: string, parent: number | undefined, again: number | undefined): string {
    if (trial !== this.runTrial) return trial;
    const from = parent ?? again;
    if (from !== undefined) return this.outsideOf.get(from) ?? trial;
    return `${trial} ${new Set(this.outsideOf.values()).size + 1}`;
  }

  /** @internal */
  signal(id: number): void {
    this.ledger.signal(id);
  }

  /** @internal A function without a probe ran while this passage was the innermost probe running. */
  observe(id: number, key: string): void {
    const token = this.ledger.idea(key);
    if (!this.names.has(token)) this.names.set(token, key);
    try { this.ledger.observe(id, key); } catch { /* the passage has ended: a late call is not the door's */ }
  }

  /** @internal */
  leave(id: number, state: "done" | "failed" | "cancelled", output?: unknown): void {
    this.ledger.leave(id, state, state === "cancelled" ? undefined : JSON.stringify(tree(output)));
  }
}

/** A probed function: call it as the function. `.goal` is the function itself; `.key` what names it here. */
export type Idea<F extends (...args: any[]) => any> = F & {
  /** The function itself. */
  readonly goal: F;
  /** The same, under its plain name. */
  readonly fn: F;
  /** The wrapped call: the goal runs as it would, and its passage is kept. Calling the Idea is calling this. */
  readonly impact: F;
  readonly key: string;
  /** The last passage of this Idea; undefined before any call in a session. */
  readonly result: PassageRecord | undefined;
  /** The last call's arguments: in memory only, never written. */
  readonly args: Parameters<F> | undefined;
  /** Held (`useChoice(fn)`): a call from the outside runs only for a caller the team has let in. */
  held: boolean;
};

/**
 * The handle of the prototypes, from inside a probed function. In the first run: makes the sign (« run me again »)
 * and returns undefined. In the second run: returns what the first run returned. Outside a probed call in a session:
 * undefined, and nothing happens.
 */
export function result<T = unknown>(): T | undefined {
  const frame = frames.getStore();
  const run = frame?.run;
  if (!frame || !run) return undefined;
  if (run.second) return run.firstReturn as T;
  if (!run.signalled) {
    frame.session.signal(run.passage);
    run.signalled = true;
  }
  return undefined;
}

/** @internal */
export function isThenable(value: unknown): value is PromiseLike<unknown> {
  return value !== null && typeof value === "object" && typeof (value as PromiseLike<unknown>).then === "function"
    && !(askedOnAwait in value); // a Simulation or a Map whose `await` asks the engine is a value here
}

/** A probed function that did not run: held until a person lets its caller in (`useChoice(fn)`). */
export class Held extends Error {
  override name = "Held";
}

/** @internal The Boards opened without a frame (`useMap()`), the last one in use: a probe outside `board.run` writes
 *  there, as Python's `with Board(…)` does. */
export const opened: Frame[] = [];

/** @internal The frame of this call: the one `run` opened, else the Board `useMap()` opened. */
export function currentFrame(): Frame | undefined {
  return frames.getStore() ?? opened[opened.length - 1];
}

// `useIdea` lives in `use_idea.ts` (the file-length rule), re-exported here.
export { ideaOf, useIdea } from "./use_idea.js";
// The team's Board lives in `team_board.ts` (the file-length rule); re-exported last, once `Session` is defined.
export { Board, judge, TeamMap, Thread } from "./team_board.js";
export { ChoiceRefused, useChoice } from "./choice.js";
export { LiveMap, Simulation, useMap } from "./mapping.js";
export type { BoardOptions, Choice, Trials } from "./team_board.js";
