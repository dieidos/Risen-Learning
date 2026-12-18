// What a Board reads and keeps beside its class (moved out of team_board.ts on, at its 400-line limit): its
// folder's files, its salt, the Language's verdicts, the Map around one Idea, the door's answers.
import { randomBytes } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { threadId } from "node:worker_threads";
import { join, sep } from "node:path";
import { readBounded } from "./code.js";
import { patiently, replaceFile } from "./held_lanes.js";
import { core } from "./ideas.js";
import { PLAIN, TeamMap, type Depth } from "./team_map.js";
import type { Board } from "./team_board.js";

type Door = (req: any) => Promise<any>;

/** The ledger of the last run, kept on this machine for `risen-learning map anticipate`: never committed. */
export const LAST_RUN = "last-run.json";
/** What stays on this machine, never committed: the last run, the outbox, the trials' labels and ranks. */
const LOCAL_ONLY = [LAST_RUN, "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"];

/** @internal A file of the folder, waited for while another agent replaces it. */
export const bytes = (file: string): Buffer => patiently(() => readFileSync(file));
export const read = (file: string): string => bytes(file).toString("utf8");

const mine: string[] = [];
/** @internal The local files are read and written again one agent at a time, under the lock of a save; a call inside
 *  another goes through. They are never worth stopping a run: without the lock after the wait, it goes on. */
export function alone<T>(dir: string, write: () => T, busy?: () => T): T {
  let lock: ReturnType<ReturnType<typeof core>["takeLock"]> = null;
  if (!mine.includes(dir)) try { lock = core().takeLock(join(dir, "save.lock"), 5_000); } catch { /* no folder yet, or one that cannot be written */ }
  if (busy && !mine.includes(dir) && !lock) return busy();
  if (busy && lock && !lock.held) console.warn(NO_LOCK);
  mine.push(dir);
  try { return write(); } finally { mine.pop(), lock?.release(); }
}
const present = <T>(read: () => T): T | undefined => { try { return read(); } catch (e: any) { if (e?.code === "ENOENT") return undefined; throw e; } };
/** @internal A file of the folder as text, or undefined without one. Windows can show a file absent while it is
 *  replaced: looked for again with no agent writing. */
export function local(dir: string, name: string): string | undefined {
  const again = () => present(() => read(join(dir, name)));
  return again() ?? (mine.includes(dir) || !existsSync(join(dir, "save.lock")) ? undefined : alone(dir, again));
}

/** `.risen-learning/.gitignore` names what stays on this machine; a line missing from an existing one is added. */
export function ignoreLocal(dir: string): void {
  const lines = () => (local(dir, ".gitignore") ?? "").split(/\r?\n/).filter((l) => l !== "");
  const missing = (kept: string[]) => LOCAL_ONLY.filter((name) => !kept.includes(name));
  if (missing(lines()).length) alone(dir, () => {
    const kept = lines(), more = missing(kept);
    if (more.length) put(join(dir, ".gitignore"), [...kept, ...more].map((l) => l + "\n").join(""));
  });
}
const SALT_BYTES = 1024; // a salt comes with a clone (it is 65 bytes); 0600 on Unix, the folder's rights on Windows

/** A Map was saved here when a `map.*` file is there, whatever its version or a merge tool named it: its salt and
 *  `map.json` are then expected, or going on would write a smaller Map over it, or draw another salt. `map.aimer` alone
 *  is written again from `map.json`. */
function checkComplete(dir: string): void {
  const gone = (): string[] => {
    const lost = ["salt", "map.json"].filter((name) => !existsSync(join(dir, name)));
    return lost.length && existsSync(dir) && readdirSync(dir).some((name) => name.startsWith("map.")) ? lost : [];
  };
  let lost = gone();
  if (lost.length && existsSync(join(dir, "save.lock"))) lost = alone(dir, gone); // looked at again, with no save replacing them
  if (lost.length) throw new Error(`${lost.join(" and ")} ${LOST}: ${lost.includes("salt") ? "SALT_MALFORMED" : "MAP_MALFORMED"}`);
}

/** @internal A Board's salt, drawn here once and kept in its folder; a link or a file too long is refused. */
export function boardSalt(dir: string): string {
  const path = join(dir, "salt");
  const away = (p: string) => existsSync(p) && (lstatSync(p).isSymbolicLink() || !realpathSync(p).startsWith(realpathSync(join(dir, "..")) + sep));
  if (away(dir) || away(path)) throw new Error(`${path}: a link, refused (read in the repository only)`);
  checkComplete(dir);
  const data = existsSync(path) ? readBounded(path, SALT_BYTES) : undefined;
  if (data === null) throw new Error(`${path}: not a file of at most ${SALT_BYTES} bytes, refused`);
  if (data) return data.toString("utf8").trim();
  mkdirSync(dir, { recursive: true });
  const salt = randomBytes(32).toString("hex");
  writeFileSync(path, salt + "\n", { mode: 0o600, flag: "wx" });
  return salt;
}

/** @internal Writes a file of the folder whole or not at all: an agent reading it meanwhile never meets half of it. */
export function put(file: string, data: string | Uint8Array): void {
  const whole = `${file}.${process.pid}-${threadId}.tmp`;
  try {
    writeFileSync(whole, data);
    replaceFile(whole, file);
  } finally { rmSync(whole, { force: true }); }
}

/** @internal The Map says which salt it was saved with, since 0.1.2: under another one, nothing of it would match. */
export function checkSalt(ledger: { idea(key: string): string }, known: string | undefined): void {
  let kept: unknown;
  try { kept = known && JSON.parse(known)?.salt_mark; } catch { return; } // no Map at all: refused by its name, where its lines are read
  if (kept && kept !== ledger.idea("risen-learning: the salt of this Map")) throw new Error(`${FOREIGN}: SALT_MALFORMED`);
}

/** @internal The committed `map.json` as a Board opens it, and why its `map.aimer` is refused, if it is. The two files
 *  change one after the other: when they do not match, or there is none, they are read again once the save in progress is over. */
export function savedMap(dir: string): [known: string | undefined, refused: string | null] {
  const path = join(dir, "map.json"), lines = join(dir, "map.aimer"), busy = join(dir, "save.lock");
  const both = (): [string | undefined, string | null] => {
    const known = present(() => read(path)), aimer = known === undefined ? undefined : present(() => bytes(lines));
    return [known, aimer === undefined ? null : core().mapFileRefusal(known!, aimer)];
  };
  const seen = both();
  if ((seen[0] !== undefined && seen[1] !== "MAP_LINES_EDITED") || !existsSync(busy)) return seen;
  let lock: ReturnType<ReturnType<typeof core>["takeLock"]>;
  try { lock = core().takeLock(busy, 5_000); } catch { return seen; } // a folder that cannot be written: no save is in progress
  if (lock === null) throw new Error(`${BUSY}: ACTS_MOVED`);
  try { return both(); } finally { lock.release(); }
}

/** @internal Writes `map.json` and `map.aimer`, if the salt is still `salt` and `map.json` still `known` (undefined: still
 *  absent) or already `facts`; otherwise another save or a merge came first, and nothing is written. */
export function writeMap(dir: string, salt: string, known: string | undefined, facts: string, lines: Uint8Array): void {
  const path = join(dir, "map.json"), kept = join(dir, "salt");
  const same = (text: string | undefined) => text?.replaceAll("\r\n", "\n"); // a Map git gives back may carry other line ends
  ignoreLocal(dir);
  const lock = core().takeLock(join(dir, "save.lock"), 5_000); // the system releases it with the process
  if (lock === null) throw new Error(`${BUSY}: ACTS_MOVED`);
  if (!lock.held) console.warn(NO_LOCK);
  try {
    const there = same(existsSync(path) ? read(path) : undefined);
    if ((there !== same(known) && there !== same(facts)) || !existsSync(kept) || read(kept).trim() !== salt)
      throw new Error(`${MOVED}: ACTS_MOVED`);
    put(path, facts);
    put(join(dir, "map.aimer"), lines);
  } finally {
    lock.release();
  }
}

/** The verdicts of the Language's one analyser on some lines: `[line, level, codes]`. */
export function judge(text: string): [number, string, string[]][] {
  return JSON.parse(core().judge(text));
}

/** Of the Map, what touches one Idea: everything run that leads to it, up to the entry, and what it
 *  leads to; its flows, its module, its Choices. The order of the downstream is not read in TypeScript:
 *   V8's coverage says what ran under a probe, not who called it. */
export function around(board: Board, token: string, { facts, lines, choices }: TeamMap, depth?: Depth): TeamMap {
  const around = JSON.parse(core().around(JSON.stringify(facts), token)) as { upstream: string[]; downstream: string[]; cycles: string[][] };
  const graph = (facts.graph ?? []) as string[][];
  const near = new Set([token, ...around.upstream, ...around.downstream]);
  if (!graph.length) { // nothing observed: the flows that touch it, one step
    for (const f of facts.flows as string[][]) if (f.slice(0, 2).includes(token)) { near.add(f[0]); near.add(f[1]); }
  }
  const inside = (edge: string[]) => near.has(edge[0]) && near.has(edge[1]);
  const kept = (object: Record<string, unknown>, keep: (key: string, value: unknown) => boolean) =>
    Object.fromEntries(Object.entries(object ?? {}).filter(([k, v]) => keep(k, v)));
  return new TeamMap(board, {
    ...facts, flows: (facts.flows as string[][]).filter(inside), graph: graph.filter(inside),
    ideas: kept(facts.ideas, (t) => near.has(t)), modules: kept(facts.modules, (_, door) => door === token),
    cycles: around.cycles.filter((c) => c.some((t) => near.has(t))),
    upstream: around.upstream, downstream: around.downstream,
    code: { ...facts.code, unreached: [], deduced: ((facts.code?.deduced ?? []) as string[][]).filter((f) => f.includes(token)) },
  }, lines, choices.filter((c) => c.subject.includes(token)), depth);
}

/** @internal What the door says of one point: undefined when every Idea is open, else why it holds. */
export async function readPoint(door: Door | undefined, point: string): Promise<string | undefined> {
  if (door === undefined) return "no approval service (door)";
  let answer: any;
  try {
    answer = await door({ type: "read", point });
  } catch (e) {
    return `the approval service did not answer (${(e as any)?.code ?? (e instanceof Error ? e.name : typeof e)})`;
  }
  const ideas = answer?.ideas;
  if (ideas === null || typeof ideas !== "object" || !Object.keys(ideas).length) return "nobody has let this caller in yet";
  const closed = Object.entries(ideas).filter(([, v]) => (v as any)?.open !== true).map(([i]) => i).sort();
  return closed.length ? `not open under Idea ${closed.join(", ")}` : undefined;
}

/** @internal What a person decided at each point: « yes » when every Idea is open, « no » when one is
 *  closed; nothing for Silence (no answer, nobody decided yet). */
export async function decided(door: Door, points: Set<string>): Promise<Map<string, "yes" | "no">> {
  const out = new Map<string, "yes" | "no">();
  for (const point of [...points].sort()) {
    let answer: any;
    try { answer = await door({ type: "read", point }); } catch { continue; }
    const ideas = answer?.ideas;
    if (ideas === null || typeof ideas !== "object" || !Object.keys(ideas).length) continue;
    const opened = Object.values(ideas).map((v: any) => v?.open);
    if (opened.some((o) => o === false)) out.set(point, "no");
    else if (opened.every((o) => o === true)) out.set(point, "yes");
  }
  return out;
}

/** @internal Rebuild previous choices from allowed fields only, dropping names and malformed entries. */
export function plainEntry(entry: any): { content: string; choice: { id: string; nature: string; point: string; trial: number; trial_end?: true } } | null {
  const c = entry?.choice;
  if (c === null || typeof c !== "object" || Array.isArray(c)) return null;
  const { id, nature, point, trial, trial_end: end } = c;
  if (!(typeof id === "string" && /^[0-9a-f]{32}$/.test(id) && (nature === "raised_hand" || nature === "first_caller")
    && typeof point === "string" && /^[0-9a-f]{16}$/.test(point) && Number.isSafeInteger(trial) && trial >= 0
    && (end === undefined || end === true))) return null;
  return { content: `${PLAIN[nature as keyof typeof PLAIN]} (point ${point})`, choice: { id, nature, point, trial, ...(end ? { trial_end: true as const } : {}) } };
}

/** @internal What to do about a map.aimer that does not match map.json, the same words in the three languages. */
export const STALE = "map.aimer does not match map.json: one changed without the other, after a merge or an edit. Review map.json, then run "
  + "`risen-learning map --save`";
/** @internal What a held call's message says of its caller: nothing when there is none. */
export const forWhom = (who: string | undefined) => (who ? ` for ${who}` : "");
/** What to do about a saved Map that lost `map.json` or its salt, the same words in the three languages. */
const LOST = "missing from the saved Map. Restore from git, from the same commit as the other files. To start a new Map instead, "
  + "first move the whole .risen-learning folder out of the project: it is your backup";
/** What to do about a Map another agent saved since this one was read, a save in progress, a salt of another Map: the
 *  same words in the three languages. */
const MOVED = "map.json or salt changed since this Map was opened: another agent or a merge wrote it, so nothing was saved. "
  + "Run your tests again, then save again";
const BUSY = "another save is in progress. Try again in a moment";
const NO_LOCK = "Warning: this disk does not support file locks. Save the Map from one program at a time.";
const FOREIGN = "salt is not the one map.json was saved with. Restore salt, map.json and map.aimer from git, from the same commit";
