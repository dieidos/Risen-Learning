// `risen-learning map`: the Map of a project folder, in one command (to 178).
//
//   risen-learning map [folder]                 its code, the doors proposed, the Map, the replay, the Choices that wait
//   risen-learning map simulate [folder]        the replay alone: duplicate, contradiction, silo, then what is new
//   risen-learning map anticipate --without X   the last run's trials without X (or --only X): nothing is written
//   risen-learning map --accept [FOLDER/]       the doors proposed become doors: all, or a folder's
//   risen-learning map --refuse DOOR …          never proposed again (FOLDER/ refuses a whole folder)
//   risen-learning map --save                   what is seen now becomes the committed Map: the one way
//
// Every repository the folder holds, whatever its language, and nothing git ignores. Nothing of the code runs: an index
// missing or older than the code is written first, by its indexer. The core computes the Map here; with a sign-in kept,
// the engine is asked as `await map.simulate` asks it. Exit code: 0 everything holds, 1 a rule broken,
// 2 a Choice waits for a person, 3 the code could not be read.
import { existsSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { LAST_RUN } from "./board_parts.js";
import { DOORS, source } from "./code.js";
import { index, indexer, shown, survey, type Root } from "./code_roots.js";
import { answer, answered, folderOf, proposals, settled } from "./door_answers.js";
import { lastRun, named, ownRun, when } from "./last_run.js";
import { inConflict, joinSides } from "./map_merge.js";
import { anticipated, engineReads, Simulation } from "./mapping.js";
import { npmTest } from "./programs.js";
import { Board } from "./team_board.js";
import { codeUnread, type Depth, type TeamMap } from "./team_map.js";
import { unknown } from "./trial_verdicts.js";

type Say = (line: string) => void;

/** The Board `risen-learning map --save` opens: a `map.aimer` that does not match `map.json` does not stop it, since it
 *  writes it again. Every other refusal stands. */
class SavedBoard extends Board {
  protected override checkLines(refused: string | null): void {
    super.checkLines(refused === "MAP_LINES_EDITED" ? null : refused);
  }
}

/** Beyond this many doors proposed, they are said by folder (all of them with --list). */
const SHOWN = 20;
/** Where a person decides the Choices that wait: the AI tool, never the terminal. */
const DECIDE = "Decide them in your AI tool, with the dieidos plugin: https://dieidos.io/install";

const countedAs = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const counted = ([functions, modules]: number[]) => `${countedAs(functions, "function")}, ${countedAs(modules, "module")}`;

/** Functions the code holds, and modules: one a door, or one in all when no door is named. */
function size(drawn: TeamMap, board: Board): [functions: number, modules: number] {
  return [board.functions, Math.max((drawn.facts.code?.doors ?? []).length, board.functions ? 1 : 0)];
}

/** The size of the committed Map, a count for this screen only: unreadable, it is not shown. */
function sizeBefore(file: string): number[] | undefined {
  if (!existsSync(file)) return undefined;
  const two = readFileSync(file, "utf8").trim().split(/\s+/).slice(0, 2);
  return two.length === 2 && two.every((n) => /^\d+$/.test(n)) ? two.map(Number) : undefined;
}

/** What `map --save` says in a git merge: both Maps are joined, and what each side changed in its own way. Nothing of
 *  the code is read and no run is used: this one was made before the merge. */
function joined(apart: number, say: Say): number {
  say("Joined both sides of the merge. Saved to .risen-learning/.");
  if (apart) {
    say(`Both sides changed ${countedAs(apart, "result")}, each in its own way: neither is accepted. Check that the `
      + "merged code gives the one you want.");
  }
  say("Run your tests again, then risen-learning map simulate, before you commit the merge.");
  return apart ? 1 : 0;
}

export interface MapOptions {
  /** Write an index missing or older than the code (default true). */
  index?: boolean;
  /** The doors proposed become doors: all of them when empty, else those of these folders. */
  accept?: string[];
  refuse?: string[];
  save?: boolean;
  list?: boolean;
  level?: Depth;
  /** `map simulate`: the replay alone. */
  replayOnly?: boolean;
}

/** Reads each root, its index written first when it must be; the roots that could not be read. */
function readRoots(project: string, roots: Root[], write: boolean, say: Say): string[] {
  const unread: string[] = [];
  for (const root of roots) {
    const [folder, language] = root;
    let got = source(folder, [folder]);
    if (typeof got === "string" && write) {
      index(root, project, say);
      got = source(folder, [folder]);
    }
    const why = typeof got === "string" ? got.slice(got.indexOf(": ") + 2) : undefined;
    say(`  ${shown(project, folder)} (${language}): ${why ?? "read"}`);
    if (why === undefined) continue;
    unread.push(folder);
    say(`    to index it: ${indexer(root).join(" ")}`);
  }
  return unread;
}

/** The doors proposed, once the person's answers are written; said, unless the replay alone is asked. */
function doors(project: string, roots: string[], { accept, refuse = [], list, replayOnly }: MapOptions, say: Say): void {
  const file = join(project, ".risen-learning", DOORS);
  const known = answered(file);
  let offered = proposals(roots).filter(([key]) => !settled(key, known));
  if (refuse.length) {
    answer(file, [], refuse.filter((key) => !known.has(key)));
    offered = offered.filter(([key]) => !settled(key, new Set(refuse)));
  }
  if (accept) {
    const taken = offered.map(([key]) => key).filter((key) => !accept.length || settled(key, new Set(accept)));
    answer(file, taken, []);
    offered = offered.filter(([key]) => !taken.includes(key));
  }
  if (!offered.length || replayOnly) return;
  const folders = new Map<string, number>();
  for (const [key] of offered) folders.set(folderOf(key), (folders.get(folderOf(key)) ?? 0) + 1);
  say(`Doors proposed from the code: ${offered.length}, in ${countedAs(folders.size, "folder")} `
    + "(accept with --accept [FOLDER/], refuse with --refuse DOOR or FOLDER/)");
  if (list || offered.length <= SHOWN) {
    for (const [key, why] of offered) say(`  ${key}  (${why})`);
    return;
  }
  const ranked = [...folders].sort(([a, n], [b, m]) => m - n || (a < b ? -1 : 1));
  for (const [where, n] of ranked.slice(0, SHOWN)) say(`  ${where}  ${n}`);
  if (ranked.length > SHOWN) say(`  … and ${countedAs(ranked.length - SHOWN, "more folder")}`);
  say("  (each door: --list)");
}

/** What is seen now becomes the committed Map; its exit code. */
function saved(board: Board, drawn: TeamMap, replayed: Simulation, say: Say): number {
  try {
    board.saveMap();
  } catch (refused) {
    if (named(refused) !== "BYPASS_NOT_SAVED") throw refused;
    // a bypass never enters the Map: nothing is written, each bypass is named, exit 1
    say("Not saved: a bypassed check never enters the Map. Fix the code, then save again.");
    for (const choice of replayed.contradiction) if (choice.nature === "bypassed_door") say(`  - ${choice}`);
    return 1;
  }
  writeFileSync(join(board.dir, "size"), `${size(drawn, board).join(" ")}\n`);
  say("Saved to .risen-learning/: commit it with the code.");
  const accepted = [...replayed.duplicate, ...replayed.contradiction, ...replayed.silo];
  if (accepted.length) say(`Accepted in the Map: ${accepted.length}`);
  for (const finding of accepted) say(`  - ${finding}`);
  const wait = replayed.new.length; // the exit stays 2 while a Choice waits: said, so it reads as no failure
  if (wait) say(`Saved. ${countedAs(wait, "Choice")} still wait${wait > 1 ? "" : "s"} in your AI tool: exit 2.`);
  return replayed.code;
}

/** `risen-learning map` (or `map simulate`): its exit code. */
export async function run(folder: string, options: MapOptions, say: Say): Promise<number> {
  const { save = false, level = "module", replayOnly = false } = options;
  const project = realpathSync.native(folder);
  const dir = join(project, ".risen-learning");
  if (save && inConflict(dir)) {
    const apart = joinSides(dir);
    if (apart !== undefined) return joined(apart, say);
  }
  const { roots: found, left } = survey(project);
  if (!found.length && !existsSync(join(dir, LAST_RUN))) {
    say(`No code found in ${project}: no pyproject.toml, setup.py, package.json or Cargo.toml outside what git ignores.`);
    return 3;
  }
  say(`Project ${basename(project)}: ${countedAs(found.length, "code root")}`
    + (found.length ? "" : " (no manifest: the Map holds the trials alone)"));
  for (const [root, language] of left) {
    say(`  ${shown(project, root)} (${language}): left out, another language holds this folder's one index`);
  }
  const unread = readRoots(project, found, options.index ?? true, say);
  const roots = found.map(([root]) => root);
  doors(project, roots, options, say);
  ownRun(dir);
  const board = new (save ? SavedBoard : Board)(basename(project), { root: project, code: roots.length ? roots : project, observe: false });
  say(lastRun(board));
  const drawn = board.draw({ level }) as TeamMap;
  const before = sizeBefore(join(dir, "size"));
  // the code is expected (doors named, a committed Map that read it) and not read; or nothing at all can be read
  if (codeUnread(board).length || (unread.length && !board.passages().length)) {
    say(`Simulation: not given. ${unread.length} code root${unread.length > 1 ? "s" : ""} not read (above), so nothing can be `
      + "said in order.");
    return 3;
  }
  if (unread.length) say("  The code was not read (above): the replay holds on the trials alone.");
  if (!replayOnly) drawn.mapLines().forEach((line) => say(line));
  say("Simulation:");
  const replayed = new Simulation(board, drawn);
  await engineReads(replayed, board); // the engine, with a sign-in kept
  replayed.lines().forEach((line) => say(line));
  say(`  Size: ${counted(size(drawn, board))}${before ? ` (committed Map: ${counted(before)})` : ""}`);
  board.saveOutbox(); // what the AI tool reads: the Choices that wait, without a name
  if (replayed.new.length) say(`Choices that wait: ${replayed.new.length}, in .risen-learning/outbox.json. ${DECIDE}`);
  return save ? saved(board, drawn, replayed, say) : replayed.code;
}

/** `risen-learning map anticipate`: the last run's trials, some of them only, compared without running anything
 *. `rerun` runs the project's tests first (`npm test`). */
export async function anticipate(folder: string, trials: { only: string[]; without: string[]; rerun?: boolean }, say: Say): Promise<number> {
  const project = realpathSync.native(folder);
  const dir = join(project, ".risen-learning");
  if (trials.rerun) {
    if (!existsSync(join(project, "package.json"))) {
      say("--run starts npm test, and this folder has no package.json: run its tests yourself, then anticipate.");
      return 3;
    }
    say("Running the tests first: npm test");
    if (!npmTest(project)) say("npm is not installed: run the tests yourself.");
  }
  const kept = join(dir, LAST_RUN);
  if (!existsSync(kept)) {
    say("No run kept yet: run your tests with useMap() in them, or add --run.");
    return 3;
  }
  ownRun(dir);
  const roots = survey(project).roots.map(([root]) => root);
  const board = new Board(basename(project), { root: project, code: roots.length ? roots : undefined, observe: false });
  const summary = lastRun(board);
  if (unknown.get(board)?.size) say(summary);
  const said = [...trials.only.map((x) => `only ${x}`), ...trials.without.map((x) => `without ${x}`)].join(", ");
  const only = trials.only.length ? trials.only : undefined, without = trials.without.length ? trials.without : undefined;
  const title = `Anticipated before an agent acts, ${said} (the run of ${when(kept)}; nothing is written)`;
  const drawn = board.draw({ only, without, title }) as TeamMap;
  await anticipated(board, drawn, only, without); // the engine, with a sign-in kept (271)
  say(String(drawn));
  return 0;
}
