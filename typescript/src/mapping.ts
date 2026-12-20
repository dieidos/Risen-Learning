// useMap() reuses the active Board or opens one at the Git root. The stored sign-in is optional.
// simulate() reports duplicates, contradictions and silos. anticipate() previews changes locally.
// prove(client) sends a graph with request-local numbers. A missing proof leaves a silo open for review.
//
// const map = useMap();
// const changes = map.simulate();
// const preview = map.anticipate({ without: toCsv });
import { existsSync, readFileSync, statSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { AsyncLocalStorage } from "node:async_hooks";
import { engineDue, withinDue } from "./engine_due.js";
import { RisenLearningError } from "./browser.js";
import { alone, local, put } from "./board_parts.js";
import { core, currentFrame, opened } from "./ideas.js";
import { git } from "./programs.js";
import { askedOnAwait, engineSaid, unknown, won } from "./trial_verdicts.js";
import { Board, ignoreLocal, type Choice } from "./team_board.js";
import { door } from "./client.js";
import { keptDoor, keptDoorFrom, signInHere } from "./kept_door.js";
export { keptDoorFrom } from "./kept_door.js";
import { fixedClientId } from "./oauth.js";
import { codeUnread, NATURE_SAYS, type Depth, type TeamMap, type Thread, type TrialsOf } from "./team_map.js";

/** The three rules, in the order the replay says them. */
export const THREE = ["duplicate", "contradiction", "silo"] as const;
/** The rules' findings of the last simulation, kept on this machine: ids and tokens, never a name. */
export const FINDINGS = "findings.json";

function gitRoot(): string {
  return resolve(git(["rev-parse", "--show-toplevel"], ".")?.trim() || "."); // not a repository: here
}

/** The Board in use: one running, else the one `useMap()` opened, else a new one at the git root. */
function board(): Board {
  const session = currentFrame()?.session;
  if (session instanceof Board) return session;
  const root = gitRoot();
  const made = new Board(basename(root), { root, door: keptDoor() });
  const trial = basename(process.argv[1] ?? "run");
  opened.push({ session: made, trial }); // the trial follows the run
  made.runTrial = trial; // each call from the outside is a trial of its own
  made.observeTheRun(); // as Python's `use_map()` does
  process.on("exit", () => made.keepRun()); // it keeps the run
  return made;
}

/** The Map. With no reading, the live Map of this run; with one, what it reads. */
export function useMap(): LiveMap;
export function useMap(reading: { focus?: Function; at?: string; level?: Depth; change?: string }): TeamMap | Thread;
export function useMap(reading: { focus?: Function; at?: string; level?: Depth; change?: string } = {}): LiveMap | TeamMap | Thread {
  const used = board();
  const { focus, at, level, change } = reading;
  if (focus === undefined && at === undefined && level === undefined && change === undefined) return new LiveMap(used);
  return used.draw({ focus, at, level, change });
}

/** The Map of the run: drawn again each time it is read, from the passages so far. */
export class LiveMap {
  constructor(private readonly board: Board) {}

  private drawn(): TeamMap {
    return this.board.draw() as TeamMap;
  }

  toString(): string {
    return String(this.drawn());
  }

  /** The Map in Dieidos lines, judged by the Language. */
  get lines(): string {
    return this.drawn().lines;
  }

  /** What the Map knows: fingerprints and tokens, never a value or a name. */
  get facts(): any {
    return this.drawn().facts;
  }

  /** The Map replayed against the committed one: the three rules, then what is new; its `code`. */
  simulate(): Simulation {
    const simulation = new Simulation(this.board, this.drawn());
    return awaitable(simulation, () => engineReads(simulation, this.board)); // `await map.simulate()`: the engine (271)
  }

  /** The Map of some trials only — trial labels, or probed functions standing for the trials they ran in. Would it give
   *  the same without this piece? Nothing is written, and nothing is taken out of the code. */
  anticipate(trials: { only?: TrialsOf; without?: TrialsOf }): TeamMap {
    const { only, without } = trials ?? {};
    if (only === undefined && without === undefined) throw new TypeError("anticipate: only or without");
    const items = [only ?? without].flat() as (string | Function)[];
    const said = items.map((x) => (typeof x === "string" ? x : x.name)).join(", ");
    const title = `Anticipated before an agent acts, ${only === undefined ? "without" : "only"} ${said} (nothing is written)`;
    const drawn = this.board.draw({ only, without, title }) as TeamMap;
    return awaitable(drawn, () => anticipated(this.board, drawn, only, without)); // `await`: the engine (271)
  }
}

type Proof = { proven: string[]; notSilo: string[]; unasked: string | null };
let provedBy: (simulation: Simulation, found: Proof) => void;
let drawnOf: (simulation: Simulation) => TeamMap;

/** What the replay finds: the three rules (`duplicate`, `contradiction`, `silo`), then what is new (`new`). */
export class Simulation {
  readonly duplicate: Choice[];
  readonly contradiction: Choice[];
  silo: Choice[];
  /** Silos the engine proved: nothing of the graph reaches them. */
  proven: Choice[] = [];
  /** Silos a walked call reaches: the Map's « never reached » was wrong. */
  notSilo: Choice[] = [];
  /** Why no proof was asked, when none was. */
  proof: string | null = null;
  readonly new: Choice[];
  readonly unread: string[];
  readonly trials: boolean;
  /** A silo is what no door reaches: without a door, nothing was checked. */
  readonly #doors: boolean;
  /** What the agent corrected since the last simulation, in plain words. */
  readonly corrected: string[];
  private readonly accepted: string[] = [];
  /** The proof asked by hand (`prove`): only then may it change the code. */
  #asked = false;

  constructor(private readonly board: Board, private readonly drawn: TeamMap) {
    const of = (word: string) => drawn.choices.filter((c) => c.replay === word);
    this.duplicate = of("duplicate");
    this.contradiction = of("contradiction");
    this.silo = of("silo");
    this.new = drawn.new;
    this.unread = codeUnread(board);
    this.trials = Object.keys(drawn.facts.ideas ?? {}).length > 0;
    this.#doors = (drawn.facts.code?.doors ?? []).length > 0;
    this.corrected = this.unread.length ? [] : corrected(board, [...this.duplicate, ...this.contradiction, ...this.silo], this.trials, this.accepted);
  }

  /** The silos presented to the engine (`proveSilos`): each proven, still to look at, or not a silo. */
  async prove(client: Presenter): Promise<Simulation> {
    this.#proved(await proveSilos(client, this.drawn.facts, this.silo));
    this.#asked = true;
    return this;
  }

  #proved(found: Proof): void {
    this.proven.push(...this.silo.filter((c) => found.proven.includes(c.id)));
    this.notSilo.push(...this.silo.filter((c) => found.notSilo.includes(c.id)));
    this.silo = this.silo.filter((c) => !found.proven.includes(c.id) && !found.notSilo.includes(c.id));
    this.proof = found.unasked;
  }

  static {
    // for the engine asked on its own, in this module alone: no word of the SDK
    provedBy = (simulation, found) => simulation.#proved(found);
    drawnOf = (simulation) => simulation.drawn;
  }

  /** 0, everything holds; 1, a rule is broken, the agent corrects it alone; 2, a Choice waits for a person; 3, the
   *  code could not be read, so nothing is said. A silo not proven closes nothing. */
  get code(): 0 | 1 | 2 | 3 {
    if (this.unread.length) return 3;
    // a proven silo, taken out alone (160) — when the proof was asked by hand: the engine asked on its own never changes
    // what the code means, and never fails a green run
    if (this.duplicate.length || this.contradiction.length || (this.proven.length && this.#asked)) return 1;
    return this.new.length ? 2 : 0;
  }

  /** The replay, line by line: each rule, then what is new, each finding with where it lies. */
  lines(): string[] {
    const said = (c: Choice) => {
      const key = c.subject.length ? this.board.codeKey(c.subject[0]) : undefined;
      return `    - ${c}` + (key ? `\n        at ${key}` : "");
    };
    const out: string[] = [];
    if (this.unread.length) out.push(`  Not replayed: the code of ${this.unread.join(", ")} was not read; index it, then replay.`);
    for (const word of THREE) {
      const found = this[word];
      if (word === "silo" && this.proven.length) out.push(`  silo: ${this.proven.length} proven by the engine, to take out`, ...this.proven.map(said));
      if (word === "silo" && this.notSilo.length) {
        out.push(`  not a silo: ${this.notSilo.length}, a walked call reaches it (the Map said never reached)`, ...this.notSilo.map(said));
      }
      if (found.length && word === "silo") out.push(`  silo: ${found.length} to look at, not proven: nothing is taken out` + (this.proof ? ` (${this.proof})` : ""));
      else if (found.length) out.push(`  ${word}: ${found.length}, to correct`);
      else if (word === "silo" && (this.proven.length || this.notSilo.length)) continue;
      else if (word !== "silo" && !this.trials) out.push(`  ${word}: not checked. It takes trials run under the probes; the code alone does not say it.`);
      else if (word === "silo" && !this.#doors) out.push("  silo: not checked. It takes a door, named in .risen-learning/doors or accepted with map --accept."); // without a door: never « none »
      else out.push(`  ${word}: none` + (this.trials ? "" : ", in what the code says of itself"));
      out.push(...found.map(said));
    }
    if (this.accepted.length) {
      out.push(`  Accepted in the Map: ${this.accepted.length}`);
      out.push(...this.accepted.map(said => `    - ${said}`));
    }
    if (this.corrected.length) {
      out.push(`  Corrected since the last simulation: ${this.corrected.length}`);
      out.push(...this.corrected.map((said) => `    - ${said}`));
    }
    out.push(...(engineSaid.get(this) ?? [])); // the engine, when the engine was asked (271): to look at, never a rule
    out.push(this.new.length ? `  New, to decide: ${this.new.length}` : "  Nothing new to decide.");
    out.push(...this.new.map(said));
    return out;
  }

  toString(): string {
    return [`Simulation of ${this.board.team}: what changed since the committed Map`, ...this.lines()].join("\n");
  }
}

type Kept = { accepted?: boolean; id: string; nature: string; replay: string | null; subject: string[] };

/** What the agent corrected since the last simulation: a finding of the rules then, gone now. A
 *  duplicate or a contradiction is said gone only when trials ran (without them, it was not checked, and stays kept).
 *  The findings are kept in `.risen-learning/findings.json`, on this machine: ids, natures and tokens, never a name. */
const corrected = (board: Board, found: Choice[], trials: boolean, accepted: string[]): string[] =>
  alone(board.dir, () => correct(board, found, trials, accepted));
function correct(board: Board, found: Choice[], trials: boolean, accepted: string[]): string[] {
  const path = join(board.dir, FINDINGS);
  let before: Kept[] = [];
  try { before = JSON.parse(local(board.dir, FINDINGS) ?? "[]") as Kept[]; } catch { before = []; }
  const now = new Set(found.map((c) => c.id));
  // an Idea taken out of the code, or not run this time, has no name here
  const named = (token: string) => { const name = board.name(token); return name === token ? "an Idea no longer run" : name; };
  const gone: string[] = [], kept: Kept[] = [];
  for (const f of before) {
    if (now.has(f.id)) continue;
    if (f.replay !== "silo" && !trials) { kept.push(f); continue; } // not checked this time
    const says = NATURE_SAYS[f.nature];
    (f.accepted === true ? accepted : gone).push(says ? says({ ...f, trial: null } as unknown as Choice, named) : f.nature);
  }
  if (existsSync(board.dir) && statSync(board.dir).isDirectory()) {
    ignoreLocal(board.dir);
    kept.push(...found.map((c) => ({ id: c.id, nature: c.nature, replay: c.replay, subject: [...c.subject] })));
    put(path, JSON.stringify(kept, null, 1) + "\n");
  }
  return gone;
}

// ------------------------------------------------------------------------------------- the engine proves the silos

/** What presents a request to the engine: a `Client` on the developer's own space. */
export interface Presenter { readonly context?: string; request(req: any): Promise<any> }

/** Numberings are local. Only the request is presented. */
export function siloRequests(facts: any, unreached: string[]): { requests: any[]; numberings: Map<number, string>[] } {
  const pairs: [any, string[]][] = JSON.parse(core().prepare("graph", JSON.stringify([facts, unreached])) ?? "[]");
  return { requests: pairs.map(([r]) => r), numberings: pairs.map(([, order]) => new Map(order.entries())) };
}

export async function proveSilos(client: Presenter, facts: any, silos: Choice[]):
    Promise<{ proven: string[]; toLookAt: string[]; notSilo: string[]; unasked: string | null }> {
  const out = { proven: [] as string[], toLookAt: silos.map((c) => c.id), notSilo: [] as string[], unasked: null as string | null };
  const head = new Map(silos.filter((c) => c.nature === "never_reached" && c.subject.length).map((c) => [c.subject[0], c.id] as const));
  if (!head.size) return out;
  if (client.context !== "personal") throw new RisenLearningError("NOT_HELD", "a call graph is presented by its own developer, on their own space");
  const { requests, numberings } = siloRequests(facts, [...head.keys()]);
  const req = requests[0] ?? null;
  const got = req ? await client.request(req) : null;
  const data = [req, req ? [...numberings[0].values()] : [], got, [...head], out.toLookAt];
  const reply = core().reply("graph", JSON.stringify(data));
  if (!reply) throw new RisenLearningError("OUT_REFUSED", "the engine's answer is not the one asked for");
  const { proven, to_look_at: toLookAt, not_silo: notSilo, unasked } = JSON.parse(reply);
  return { proven, toLookAt, notSilo, unasked };
}

// -------------------------------------------------- the engine, asked on its own (;)

/** How long an awaited simulation or anticipation waits for the engine, everything included (the sign-in found, the
 *  graph, the games): past it, the local Map is what is said, as without a network. */
export const ENGINE_WAIT = { ms: 8000 };
/** The kept sign-in's Client, looked for once per process. */
let engine: Promise<Presenter | null> | undefined;

/** @internal For the suites: the process's Client forgotten, as in a new process. */
export function forgetEngine(): void {
  engine = undefined;
}

const dueOf = new AsyncLocalStorage<number>();
engineDue.at = () => dueOf.getStore();

function engineClient(): Promise<Presenter | null> {
  engine ??= (async () => {
    withinDue(ENGINE_WAIT.ms);
    const chain = keptDoorFrom.keychain();
    const made = await keptDoorFrom.client(chain);
    return made && { context: "personal", request: (req: any) => made.request(req) }; // the developer's own requests
  })().catch(() => null);
  return engine;
}

/** Whether a sign-in is kept on this machine: read here alone, never a sign-in asked, never the network. */
function keptSignInHere(): boolean {
  try {
    return signInHere(keptDoorFrom.keychain());
  } catch {
    return false;
  }
}

/** `work()` waited for `ENGINE_WAIT` at most; whatever it throws is kept here: its text is never said. */
async function within(work: () => Promise<void>): Promise<void> {
  const due = Date.now() + ENGINE_WAIT.ms; // one deadline for the whole work, read by every request
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<void>((done) => { timer = setTimeout(done, ENGINE_WAIT.ms); timer.unref?.(); });
  try {
    await Promise.race([dueOf.run(due, work).catch(() => undefined), late]);
  } finally {
    clearTimeout(timer);
  }
}

/** The object itself, which `await` resolves once the engine was asked (or not, or did not answer in time): its type
 *  does not change, and `String()` of it, unawaited, is the local Map as before. */
function awaitable<T extends object>(target: T, ask: () => Promise<void>): T {
  const plain = { configurable: true, enumerable: false, writable: true, value: undefined };
  Object.defineProperty(target, askedOnAwait, { value: true }); // a value for the SDK's own runs, not a promise
  Object.defineProperty(target, "then", {
    ...plain,
    value(fulfilled?: (v: T) => unknown, rejected?: (e: unknown) => unknown) {
      Object.defineProperty(target, "then", plain); // asked once; then a plain value, resolved as itself
      return ask().catch(() => undefined).then(() => target).then(fulfilled, rejected);
    },
  });
  return target;
}

type Games = { request: any; byRef: Record<string, string>; byNumber: string[] };

export function trialGames(board: Board, labels?: string[]): { games: Games | null; why: string | null } {
  const all = board.passages() as any[];
  const rows = all.filter(p => typeof p.trial === "string" && (!labels || labels.includes(p.trial)))
    .map(p => [p.trial, p.idea, p.output_shape ?? ""]);
  const trials = new Set(rows.map(([label]) => label));
  if ([...trials].some((t) => unknown.get(board)?.has(t))) {
    return { games: null, why: "Trial verdicts unknown. Run the tests again before asking for advice." };
  }
  const verdicts = Object.fromEntries([...trials].map(t => [t, won(board, t, all)]));
  const [game, why] = JSON.parse(core().prepare("game", JSON.stringify([rows, verdicts])) ?? "[null,null]");
  return { games: game && { request: game[0], byRef: game[1], byNumber: game[2] }, why };
}

function gamesSaid(board: Board, got: any, { byRef, byNumber, request }: Games): string[] {
  const data = [got, byRef, byNumber.map(t => board.name(t)), request];
  return JSON.parse(core().reply("game", JSON.stringify(data)) ?? "[]");
}

/**, `await map.simulate`: with a sign-in kept on this machine, the silos presented to the engine
 *  (`graph`) and the trials as games (`game`), at most one request of each, within `ENGINE_WAIT`. Without a sign-in
 *  kept, nothing is asked; an engine that does not answer in time, or refuses, is Silence. */
export async function engineReads(simulation: Simulation, board: Board): Promise<void> {
  if (simulation.unread.length || !keptSignInHere()) return;
  const said: string[] = [];
  const { games, why } = trialGames(board);
  if (why) said.push(`  ${why}`);
  engineSaid.set(simulation, said);
  const silos = simulation.silo.filter((c) => c.nature === "never_reached" && c.subject.length);
  let graph: Awaited<ReturnType<typeof proveSilos>> | undefined;
  const game: string[] = [];
  await within(async () => {
    const client = await engineClient();
    if (!client) return;
    if (silos.length) {
      withinDue(ENGINE_WAIT.ms);
      graph = await proveSilos(client, drawnOf(simulation).facts, simulation.silo);
    }
    if (games) {
      withinDue(ENGINE_WAIT.ms); // a slow graph: past the wait, no game request starts, even after Silence
      game.push(...gamesSaid(board, await client.request(games.request), games));
    }
  });
  if (graph) provedBy(simulation, graph);
  said.push(...game);
}

/** `await map.anticipate(...)`: the Map redrawn here, and nothing of it leaves; with a sign-in kept on this machine, the
 *  trials it keeps are presented to the engine as games, within `ENGINE_WAIT`. */
export async function anticipated(board: Board, drawn: TeamMap, only?: TrialsOf, without?: TrialsOf): Promise<void> {
  if (!keptSignInHere()) return;
  // the trials the anticipation keeps, as the Map was drawn from them
  const chosen = JSON.parse((board as any).selection({ only, without }) ?? "null") as { with: string[] | null; without: string[] } | null;
  const every = [...new Set((board.passages() as any[]).map((p) => p.trial).filter((t) => typeof t === "string"))] as string[];
  const kept = every.filter((t) => (chosen?.with ?? every).includes(t) && !(chosen?.without ?? []).includes(t));
  const { games, why } = trialGames(board, kept);
  const said: string[] = why ? [`  ${why}`] : [];
  engineSaid.set(drawn, said);
  if (!games) return;
  const got: string[] = [];
  await within(async () => {
    const client = await engineClient();
    if (client) {
      withinDue(ENGINE_WAIT.ms);
      got.push(...gamesSaid(board, await client.request(games.request), games));
    }
  });
  said.push(...got);
}
