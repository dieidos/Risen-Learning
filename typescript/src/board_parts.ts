// What a Board reads and keeps beside its class (moved out of team_board.ts on, at its 400-line limit): its
// folder's files, its salt, the Language's verdicts, the Map around one Idea, the door's answers.
import { randomBytes } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join, sep } from "node:path";
import { readBounded } from "./code.js";
import { core } from "./ideas.js";
import { PLAIN, TeamMap, type Depth } from "./team_map.js";
import type { Board } from "./team_board.js";

type Door = (req: any) => Promise<any>;

/** The ledger of the last run, kept on this machine for `risen-learning map anticipate`: never committed. */
export const LAST_RUN = "last-run.json";
/** What stays on this machine, never committed: the last run, the outbox, the trials' labels and ranks. */
const LOCAL_ONLY = [LAST_RUN, "outbox.json", "trials.json", "findings.json", "verdicts.json"];

/** `.risen-learning/.gitignore` names what stays on this machine; a line missing from an existing one is added. */
export function ignoreLocal(dir: string): void {
  const ignore = join(dir, ".gitignore");
  const kept = existsSync(ignore) ? readFileSync(ignore, "utf8").split(/\r?\n/).filter((l) => l !== "") : [];
  const missing = LOCAL_ONLY.filter((name) => !kept.includes(name));
  if (missing.length) writeFileSync(ignore, [...kept, ...missing].map((l) => l + "\n").join(""));
}
const SALT_BYTES = 1024; // a salt comes with a clone (it is 65 bytes); 0600 on Unix, the folder's rights on Windows

/** @internal A Board's salt, drawn here once and kept in its folder; a link or a file too long is refused. */
export function boardSalt(dir: string): string {
  const path = join(dir, "salt");
  const away = (p: string) => existsSync(p) && (lstatSync(p).isSymbolicLink() || !realpathSync(p).startsWith(realpathSync(join(dir, "..")) + sep));
  if (away(dir) || away(path)) throw new Error(`${path}: a link, refused (read in the repository only)`);
  const data = existsSync(path) ? readBounded(path, SALT_BYTES) : undefined;
  if (data === null) throw new Error(`${path}: not a file of at most ${SALT_BYTES} bytes, refused`);
  if (data) return data.toString("utf8").trim();
  mkdirSync(dir, { recursive: true });
  const salt = randomBytes(32).toString("hex");
  writeFileSync(path, salt + "\n", { mode: 0o600, flag: "wx" });
  return salt;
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
