import { existsSync, lstatSync, mkdirSync, realpathSync } from "node:fs";
import { join, relative, resolve, sep } from "node:path";
import { Approvals } from "./approvals.js";
import { prefix, readCode, readDoors } from "./code.js";
import { core, Held, ideaOf, isThenable, Session, type Frame, type SessionOptions } from "./ideas.js";
import { NATURE_SAYS, PLAIN, TeamMap, Thread, type Depth, type Trials, type TrialsOf } from "./team_map.js";
import { alone, around, boardSalt, checkSalt, forWhom, ignoreLocal, LAST_RUN, local, plainEntry, put, read, savedMap, STALE, writeMap } from "./board_parts.js";
export { ignoreLocal, judge, LAST_RUN } from "./board_parts.js";
import { observer } from "./observer.js";
import { git } from "./programs.js";
import { won } from "./trial_verdicts.js";

// Compare changes against the committed Map. A new call still needs review.

/** Something the Map sees since the committed one. With a `replay` (`duplicate`, `contradiction`, `silo`), it is a
 *  finding of the replay, which the agent corrects alone; without, it is new, for a person to decide in
 *  the AI tool. Read it, never decide it here. */
export interface Choice {
  id: string; nature: string; point: string; subject: string[]; thread: number[];
  trial: string | null; since: string | null; replay: string | null;
  /** The Choice in plain words, with the names this screen knows. */
  toString(): string;
}

/** Who runs this (a code, never a name), which code is under trial, and where the repository is. */
export interface BoardOptions extends SessionOptions {
  root?: string; code?: string | string[];
  /** The team's door: a `Client` (its `request`), or a function from a request to its answer. */
  door?: { request(req: any): Promise<any> } | ((req: any) => Promise<any>);
  /** Observe the calls around the probes (default true). Each probed call then reads V8's coverage twice: about a
   *  millisecond and a half a call, measured on. */
  observe?: boolean;
}

export class Board extends Session {
  readonly dir: string;
  private readonly salt: string;
  private readonly codeRoots: string[];
  private readonly observedRoots: string[];
  private readonly observing: boolean;
  /** The calls around the probes were observed during this Board's runs. */
  observed = false;
  private known: string | undefined;
  private readonly revision: string | undefined;

  private readonly door: ((req: any) => Promise<any>) | undefined;
  /** point → why a held call was not let in, as last read (`await board.admit(fn)`): said, never served. */
  private readonly held = new Map<string, string | undefined>();
  /** What a person decided, read at the door, in memory only. */
  private readonly approvals: Approvals;
  /** The code's functions, by token, once its index is read; and what could not be read. */
  private codeNames: Map<string, string> | undefined;
  unread: string[] = [];
  /** Named in `.risen-learning/doors`, absent from the code read. */
  unknownDoors: string[] = [];
  private pendingRanks: Record<string, number> = {};

  constructor(readonly team: string, options: BoardOptions = {}) {
    if ("hold" in options) throw new Error("hold: a held function is useChoice(fn) now");
    const dir = resolve(options.root ?? ".", ".risen-learning");
    const salt = boardSalt(dir);
    super(salt, { who: options.who, by: options.by, revision: options.revision, change: options.change });
    this.dir = dir, this.salt = salt;
    const door = options.door;
    this.door = door === undefined ? undefined : typeof door === "function" ? door : (req) => door.request(req);
    this.approvals = new Approvals(this.door);
    const code = options.code ?? options.root ?? ".";
    this.codeRoots = (Array.isArray(code) ? code : [code]).map((c) => resolve(c) + sep);
    // Node reports loaded modules by their real path, e.g. /private/var under macOS.
    // Keep the declared root for the Map's repository name and index lookup.
    this.observedRoots = this.codeRoots.map((root) => {
      try { return realpathSync(root) + sep; } catch { return root; }
    });
    this.observing = options.observe ?? true;
    this.revision = options.revision;
    const [known, refused] = savedMap(dir);
    this.known = known;
    checkSalt(this.ledger, this.known), this.checkLines(refused);
    // B.2: the precedents are read when the Board opens, as in Python; a call cannot wait on the network, so
    // a raised hand met before the door answers is Silence, and `await board.admit()` waits for the read
    if (this.door !== undefined) void this.approvals.readHands(() => this.handPoints());
  }

  /** @internal R21: the committed Map's lines (`map.aimer`) are what its facts say, and every one is Dieidos. A file
   *  touched by hand is refused by its name: `FILE_REFUSED`, the Language's refusal, or `MAP_LINES_EDITED`. */
  protected checkLines(refused: string | null): void {
    const lines = join(this.dir, "map.aimer");
    if (refused === "MAP_LINES_EDITED") throw new Error(`${lines}: ${STALE}: ${refused}`);
    if (refused) throw new Error(`${lines}: ${refused}`);
  }

  /** @internal the run `useMap()` opens observes the calls around the probes too, as `run` does,
   *  until the program ends. */
  observeTheRun(): void {
    if (!this.observing) return;
    this.observed = observer.start(this) || this.observed;
    process.on("exit", () => observer.stop(this));
  }

  /** Run `body` inside this Board, observing the calls around the probes until it ends; then the run is kept. */
  override run<T>(body: () => T): T {
    const observing = this.observing;
    if (observing) this.observed = observer.start(this) || this.observed;
    const ended = () => { if (observing) observer.stop(this); this.keepRun(); };
    let returned: T;
    try {
      returned = super.run(body);
    } catch (raised) {
      ended();
      throw raised;
    }
    if (isThenable(returned)) return (returned as unknown as Promise<unknown>).finally(ended) as unknown as T;
    ended();
    return returned;
  }

  /** @internal The ledger of this run, kept on this machine for `risen-learning map anticipate`:
   *  fingerprints and shapes, trial labels and the codes given as `who`; never a value. Ignored by git. The Choices it
   *  opened go to `.risen-learning/outbox.json` at the same time, without a name, for the AI tool to read. */
  keepRun(): string | undefined {
    if (!existsSync(this.dir) || !this.passages().length) return undefined;
    return alone<string | undefined>(this.dir, () => this.writeRun(), () => { console.warn("Last run not kept: lock unavailable."); return undefined; });
  }
  private writeRun(): string {
    ignoreLocal(this.dir);
    const path = join(this.dir, LAST_RUN);
    put(join(this.dir, "verdicts.json"), "null\n");
    put(path, this.ledger.toJson());
    // each trial's verdict by its rank in the run, and nothing else: no label, no message, no duration; replaced at each
    // run
    const passages = this.passages() as any[];
    const order = [...new Set(passages.map((p) => p.trial).filter((t) => typeof t === "string"))] as string[];
    put(join(this.dir, "verdicts.json"), JSON.stringify(order.map((t, n) => [n + 1, won(this, t, passages)])) + "\n");
    this.saveOutbox(); // the Choices this run opened, ready for the plugin: never a name
    return path;
  }

  /** @internal The last run, read back under this Map's salt (`risen-learning map`). */
  openRun(text: string): void { Object.assign(this, { ledger: core().Ledger.fromJson(this.salt, text) }); }
  /** @internal How many functions the code read holds. */
  get functions(): number { return this.codeNames?.size ?? 0; }
  /** @internal Where an Idea or a function lies in the code, when its index was read. */
  codeKey(token: string): string | undefined {
    return this.codeNames?.get(token);
  }

  /** @internal: the functions of the code above a passage that starts, the nearest first. */
  climb(passage: number, keys: string[]): void {
    for (const k of keys) {
      const token = this.ledger.idea(k);
      if (!this.names.has(token)) this.names.set(token, k);
    }
    try { this.ledger.climb(passage, keys); } catch { /* the passage has ended, or climbed already */ }
  }

  /** @internal The key of a function without a probe, when it is code under probes. */
  keyOf(path: string, name: string): string | undefined {
    for (const [i, root] of this.codeRoots.entries()) {
      const location = path.startsWith(root) ? root : this.observedRoots[i];
      if (path.startsWith(location)) {
        return `${prefix(root, this.codeRoots)}${relative(location, path).split(sep).join("/")}:${name}`;
      }
    }
    return undefined;
  }
  /** @internal The repositories' indexes, once; then where each function seen here lies: the one of that name, if any. */
  readTheCode(): void {
    if (this.codeNames === undefined) {
      const read = readCode(this.ledger, this.codeRoots.map((r) => r.slice(0, -1)));
      this.codeNames = read.names;
      this.unread = read.unread;
      this.unknownDoors = readDoors(this.ledger, this.dir);
    }
    if (!this.codeNames.size) return;
    const short = (key: string) => key.slice(key.lastIndexOf(":") + 1);
    const places = new Map<string, string | undefined>();
    for (const key of this.codeNames.values()) places.set(short(key), places.has(short(key)) ? undefined : key);
    for (const key of this.names.values()) {
      const place = places.get(short(key));
      if (place !== undefined) this.ledger.place(key, place);
    }
  }

  override name(token: string): string {
    const key = this.names.has(token) ? undefined : this.codeNames?.get(token);
    return key === undefined ? super.name(token) : key.split(":").pop()!.split(".").pop()!;
  }

  /** The trials a Map is made of: labels, or probed functions standing for the trials they ran in. */
  private selection(options: Trials): string | undefined {
    if (options.only === undefined && options.without === undefined) return undefined;
    const labels = (what: TrialsOf): string[] => {
      const out = new Set<string>();
      for (const item of Array.isArray(what) ? what : [what]) {
        const passages = this.passages();
        // a string: a trial's label, or a probed function's name or key standing for the trials it ran in, as in Python and Rust
        const ran = typeof item === "string"
          ? passages.filter((p) => this.name(p.idea) === item || p.idea === this.idea(item))
          : passages.filter((p) => p.idea === this.idea(ideaOf(item).key));
        if (typeof item === "string" && (!ran.length || passages.some((p) => p.trial === item))) out.add(item);
        for (const p of ran) if (p.trial !== undefined) out.add(p.trial);
      }
      return [...out].sort();
    };
    return JSON.stringify({
      with: options.only === undefined ? null : labels(options.only),
      without: options.without === undefined ? [] : labels(options.without),
    });
  }

  get committed(): boolean { return this.known !== undefined; } // a Map is committed (`.risen-learning/map.json`)

  /** @internal What this run shows that the committed Map does not know: the findings of the three rules, then what
   *  is new. `change`: only those it opened; `only`, `without`: of some trials only. `useChoice()` reads the
   *  new ones; `useMap().simulate()` all of them. */
  found(options: { change?: string } & Trials = {}): Choice[] {
    this.readTheCode();
    const raw = JSON.parse(this.ledger.choicesJson(this.known, this.revision, this.selection(options))) as Omit<Choice, "toString">[];
    const passages = this.passages();
    const name = (t: string) => this.name(t);
    const out: Choice[] = raw.map((c) => ({ ...c, replay: c.replay ?? null, since: c.since ?? (this.committed ? "the committed Map" : null), toString(this: Choice) {
      const fresh = this.replay === null ? "new" : "seen";
      const when = this.since ? `${fresh} since ${this.since}` : `${fresh}: no Map committed yet`;
      return `${NATURE_SAYS[this.nature](this, name)} (${when})`;
    } }));
    return options.change === undefined ? out
      : out.filter((c) => c.thread.some((i) => passages[i - 1].change === options.change));
  }

  /** @internal The Map, as `useMap(…)` reads it: lines, facts and Choices. `focus`: an Idea, for the thread of its last
   *  result instead; with `level`, the Map around this Idea only. `level`: "module" (by default) or "function", down
   *  to each function nothing reaches. `at`: a revision, for the Map as it was committed there; nothing runs. `only`,
   *  `without`: the Map of some trials only — labels, or probed functions; nothing is written. */
  draw(options: { focus?: Function; at?: string; level?: Depth; change?: string; title?: string } & Trials = {}): TeamMap | Thread {
    const { at, level: depth } = options;
    if (depth !== undefined && depth !== "module" && depth !== "function") throw new Error(`level: "module" or "function", not ${String(depth)}`);
    this.readTheCode();
    if (at !== undefined) {
      if (at.startsWith("-")) throw new Error(`no Map committed at ${at}`);
      const facts = git(["show", "--end-of-options", `${at}:./map.json`], this.dir);
      if (facts === undefined) throw new Error(`no Map committed at ${at}`);
      return new TeamMap(this, JSON.parse(facts), core().lines(facts), [], depth, at);
    }
    if (options.focus !== undefined && depth === undefined) {
      const idea = ideaOf(options.focus);
      const last = idea.result;
      if (last === undefined) throw new Error(`${idea.key}: no passage in this session`);
      return new Thread(JSON.parse(this.ledger.threadJson(last.id)), (t) => this.name(t));
    }
    const facts = this.ledger.factsJson(this.revision, this.selection(options));
    const map = new TeamMap(this, JSON.parse(facts), core().lines(facts), this.found(options), depth, undefined, options.title);
    return options.focus === undefined ? map : around(this, this.idea(ideaOf(options.focus).key), map, depth);
  }


  /**
   * Reads the team's door, ahead: what a person decided at the raised hands this Board knows (the committed Map's
   * and the outbox's), and, for these held functions (`useChoice(fn)`), whether this Board's caller (`who`) is let in.
   * A call cannot wait on the network, so what is not read ahead is Silence for a raised hand, and held for a held
   * function. A yes serves 30 seconds: past them, the same, until the next `await board.admit(fn)`. The door answers
   * `{"ideas": {"6": {"open": true}}, …}`: a held call runs only when every Idea returned
   * is open; anything else holds it — no Idea, a closed one, an error, a silent door, a rate limit, no `who`.
   */
  async admit(...fns: Function[]): Promise<void> {
    await this.approvals.readHands(() => this.handPoints());
    for (const fn of fns) {
      const idea = ideaOf(fn), who = this.caller();
      if (who === undefined) continue;
      const point = this.ledger.callerPoint(idea.key, who);
      this.held.set(point, await this.approvals.reason(point, String(idea.goal), true));
    }
  }

  /** @internal The probe's hook for a held function called from the outside: held unless let in. */
  override admitOutside(key: string, args: unknown[], frame: Frame, goal?: Function): void {
    this.admitNow(key, args, frame, goal);
  }
  /** The points of the raised hands this Board knows: the committed Map's, this run's, the outbox's. */
  private handPoints(): Set<string> {
    const points = new Set<string>(JSON.parse(this.ledger.handPoints(this.known)));
    try {
      for (const c of JSON.parse(local(this.dir, "outbox.json") ?? "[]")) if (c.choice.nature === "raised_hand") points.add(c.choice.point);
    } catch { /* an outbox touched by hand: its points are not read, and nothing is refused */ }
    return points;
  }
  /** @internal What a person decided at a raised hand's point, as last read (the Board's opening, `await board.admit()`). */
  override precedent(point: string): "yes" | "no" | undefined { return this.approvals.hand(point, () => this.handPoints()); }
  /** @internal Let a call from the outside run, or hold it: a cancelled passage, then `Held`. */
  admitNow(key: string, args: unknown[], frame: any, goal?: Function): void {
    let reason: string;
    const who = this.caller();
    if (who === undefined) reason = "no caller (who) to read the door for";
    else {
      const point = this.ledger.callerPoint(key, who);
      if (this.approvals.open(point, String(goal))) return;
      reason = this.held.get(point) ?? (this.held.has(point) ? "read more than 30 seconds ago (await board.admit(fn))"
        : "not read ahead (await board.admit(fn))");
    }
    const passage = this.enter(key, args, frame); // the « first caller » Choice opens from it
    this.leave(passage, "cancelled");
    throw new Held(`held: ${this.name(this.idea(key))} does not run${forWhom(who)}: ${reason}`);
  }

  private ranks(): Record<string, number> {
    return JSON.parse(local(this.dir, "trials.json") ?? "{}");
  }

  /** The open Choices as the plugin posts them: `{content, choice: {id, nature, point, trial, trial_end?}}`. A trial's
   *  rank is the UTC millisecond its first Choice leaves, kept in `.risen-learning/trials.json`, always greater than
   *  the ranks before it; the last Choice of a trial says `trial_end`. No label, and no name unless `names`. */
  outbox(options: { names?: boolean } = {}): { content: string; choice: Record<string, unknown> }[] {
    const ranks = this.ranks();
    const choices = this.found().filter((c) => c.replay === null); // the findings of the rules are the agent's (164)
    for (const label of new Set(choices.map((c) => c.trial ?? ""))) {
      if (!(label in ranks)) ranks[label] = Math.max(Date.now(), ...Object.values(ranks).map((r) => r + 1));
    }
    this.pendingRanks = ranks;
    return choices.map((c, i) => {
      const label = c.trial ?? "";
      const choice: Record<string, unknown> = { id: c.id, nature: c.nature, point: c.point, trial: ranks[label] };
      if (choices.slice(i + 1).every((d) => (d.trial ?? "") !== label)) choice.trial_end = true;
      return { content: options.names ? String(c) : `${PLAIN[c.nature]} (point ${c.point})`, choice };
    });
  }

  /** Writes the open Choices, ready for the plugin, to `.risen-learning/outbox.json`, and keeps the trials' ranks. */
  saveOutbox(options: { names?: boolean } = {}): string { return alone(this.dir, () => this.writeOutbox(options)); }
  private writeOutbox(options: { names?: boolean }): string {
    const out = this.outbox(options);
    mkdirSync(this.dir, { recursive: true });
    ignoreLocal(this.dir); // the outbox and the trials' labels stay on this machine
    const sorted = Object.fromEntries(Object.entries(this.pendingRanks).sort(([a], [b]) => (a < b ? -1 : 1)));
    put(join(this.dir, "trials.json"), JSON.stringify(sorted, null, 1) + "\n");
    const path = join(this.dir, "outbox.json");
    put(path, JSON.stringify([...out, ...this.handsKept(out)], null, 1) + "\n");
    return path;
  }

  /** The Choices an earlier run put in the outbox that only a person settles, in the AI tool: a raised hand, a new
   *  caller. `map --save` settles neither. They stay until a person did: a raised hand once its
   *  precedent is read AND the committed Map holds it, which reads it from then on (after a yes, a run that
   *  does not raise it again must not make the next « no » Silence); a new caller once the door lets it in. */
  private handsKept(out: { choice: Record<string, unknown> }[]): unknown[] {
    try {
      const before: any[] = JSON.parse(local(this.dir, "outbox.json") ?? "[]");
      const committed = new Set<string>(JSON.parse(this.ledger.handPoints(this.known)));
      const settled = (choice: any) => choice.nature === "raised_hand"
        ? committed.has(choice.point) && this.approvals.decided(choice.point)
        : this.approvals.letIn(choice.point);
      const ids = new Set(out.map((e) => e.choice.id));
      return before.map(plainEntry).filter((e): e is NonNullable<typeof e> => e !== null && !ids.has(e.choice.id) && !settled(e.choice));
    } catch {
      return []; // an outbox touched by hand: written anew
    }
  }

  /** @internal What is seen now becomes known: writes the committed Map's two files (`risen-learning map --save`, the
   *  one way). Commit them with the code. */
  saveMap(): string {
    this.readTheCode();
    const facts = this.ledger.committedJson(this.known, this.revision);
    writeMap(this.dir, this.salt, this.known, facts, core().mapFile(facts));
    const history = join(this.dir, "findings.json");
    if (existsSync(history)) alone(this.dir, () => {
      const ids = new Set(this.found().filter(c => c.replay).map(c => c.id));
      try {
        if (lstatSync(history).isFile()) {
          const rows = JSON.parse(read(history));
          if (Array.isArray(rows)) {
            for (const row of rows) if (row && ids.has(row.id)) row.accepted = true;
            put(history, JSON.stringify(rows, null, 1) + "\n");
          }
        }
      } catch { /* Local history is optional. The Map was saved. */ }
    });
    this.known = facts;
    return this.dir;
  }
}

export { TeamMap, Thread, type Depth, type Trials };
