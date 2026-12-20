// The last run a `risen-learning map` reads back, and what its refusals of the Map's files mean.
import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { alone, BUSY, checkComplete, FOREIGN, LAST_RUN, local, LOST, MOVED, STALE } from "./board_parts.js";
import type { Board } from "./team_board.js";
import { unknown, verdicts } from "./trial_verdicts.js";

/** When a file was written, on this machine's clock. */
export function when(file: string): string {
  const at = statSync(file).mtime;
  const two = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}`;
}

/** A run is kept under the Map's salt, and stays here, out of git, when the Map's files go: without that salt, its
 *  fingerprints match nothing a new one would give. */
export function ownRun(dir: string): void {
  checkComplete(dir);
  if (existsSync(join(dir, LAST_RUN)) && !existsSync(join(dir, "salt"))) throw new Error("CONTEXT_MALFORMED");
}

/** The last run, read back: its trials and their verdicts, under one lock. In words, what was read. */
export function lastRun(board: Board): string {
  return alone(board.dir, (safe) => readRun(board, safe), () => { throw new Error(`${BUSY}: ACTS_MOVED`); });
}

/** Reads both files. A missing verdict never counts as success. */
function readRun(board: Board, safe: boolean): string {
  const raw = local(board.dir, "verdicts.json");
  if (raw?.trim() === "null") throw new Error("CONTEXT_MALFORMED");
  const run = local(board.dir, LAST_RUN);
  if (run === undefined) return "  Trials: none kept here; run your tests with useMap() in them to replay them.";
  board.openRun(run);
  const order = [...new Set(board.passages().map((p) => p.trial).filter((t): t is string => typeof t === "string"))];
  let ranks: unknown;
  try { ranks = JSON.parse(raw ?? "null"); } catch { /* touched by hand: no verdict is known */ }
  const whole = safe && Array.isArray(ranks) && ranks.length === order.length
    && ranks.every((row, n) => Array.isArray(row) && row.length === 2 && row[0] === n + 1 && typeof row[1] === "boolean");
  if (whole) verdicts.set(board, new Map(order.map((label, n) => [label, (ranks as [number, boolean][])[n][1]])));
  else unknown.set(board, new Set(order));
  const note = !whole && order.length ? " Verdicts unknown. Run the tests again before asking for advice." : "";
  return `  Trials: the run of ${when(join(board.dir, LAST_RUN))}${note}`;
}

/** What a refusal of the Map's files means, and what to do, by the name the core gives it (never what the file holds). */
const UNREADABLE: Record<string, string> = {
  SALT_MALFORMED: "salt is not a salt. Restore it from git. In a git merge, see 'Merge two Maps' in the developer guide",
  MAP_MALFORMED: "map.json is not a Map. In a git merge, run risen-learning map --save: it joins both sides. Otherwise restore it from git",
  CONTEXT_MALFORMED: "last-run.json is not a run of this Map. Run your tests again to replace the incomplete run",
  FILE_REFUSED: "map.aimer is damaged. Delete it, then run risen-learning map --save to write it again from map.json",
};

/** The name a refusal ends with. */
export const named = (error: unknown) => (error instanceof Error ? error.message : String(error)).split(": ").at(-1)!;

/** One line on why the Map cannot be given: the file, the reason, what to do. Never a word of the file's content. */
export function unavailable(error: unknown): string {
  const said = error instanceof Error ? error.message : "";
  const name = named(error);
  if ([LOST, MOVED, BUSY, FOREIGN].some((words) => said.includes(words))) return `Map unavailable: ${said}.`;
  if (said.includes(STALE)) return `Map unavailable: .risen-learning/${STALE}.`;
  if (Object.hasOwn(UNREADABLE, name)) return `Map unavailable: .risen-learning/${UNREADABLE[name]} (${name}).`;
  if (/^[A-Z][A-Z0-9_]*$/.test(name) && said.endsWith(`map.aimer: ${name}`)) {
    return `Map unavailable: .risen-learning/${UNREADABLE.FILE_REFUSED} (${name}).`;
  }
  const { code, path } = (error ?? {}) as NodeJS.ErrnoException;
  if (code && path) return `Map unavailable: ${path}: ${code}.`;
  const at = /([^\\/(]+:\d+):\d+\)?$/m.exec(error instanceof Error ? error.stack ?? "" : "")?.[1];
  return `Map unavailable: an unexpected ${error instanceof Error ? error.name : typeof error}${at ? ` at ${at}` : ""}. Please report it.`;
}
