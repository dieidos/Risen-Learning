// The scene of the developer Hello Worlds (`hello_dev_world.ts`, `hello_dev_shop.ts`, `hello_dev_accounts.ts`), as in
// Python (`python/dev_steps.py`): how a step, a floor and what you write print, the steps held so far, a project under a
// fresh git root, a code index written by hand. No stand-in here, and no secure store: run by hand, a developer
// Hello World imports this file and the SDK as it ships, and goes through the real door (`door_steps.ts`). Under the
// tests alone, `stand_in_run.ts` puts the stand-ins of `common_base.ts` in place first.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as steps from "./door_steps.js";

/** The steps held so far, in order. */
export const STEPS: string[] = [];

/** What the step running now did not play: the step is then said « not played », with no ✔ (a ✔ only for what is
 *  played). */
export const NOTES: string[] = [];
/** The steps not played, or played in part, in order: said with ⏸, never counted as held. */
export const NOT_PLAYED: string[] = [];

/** The floors shown (`--floor 3`, `5`, `8` or `team`, several with commas): every step still runs and is checked.
 *  With none, the three scenes alone are printed — a duplicate, a contradiction, a new call that waits for a person
 *  (/12); `--floor team` prints the whole journey. */
export const SHOWN = new Set<string>();
export const FLOORS: Record<string, string> = { "3": "3", "5": "5", "8": "8", "+": "team" };
let showing = false;
let floorShowing = false;

export function scenesOnly(): boolean {
  return SHOWN.size === 0;
}
let snippets: Record<string, string> = {};

/** `--floor 5` (or `--floor 3,team`) from the command line, and what you write for each step (by its title). */
export function chooseFloors(argv: string[], code: Record<string, string>): void {
  snippets = code;
  const i = argv.indexOf("--floor");
  if (i < 0 || i + 1 >= argv.length) return;
  for (const f of argv[i + 1].split(",")) {
    if (!Object.values(FLOORS).includes(f)) {
      console.log(`--floor takes ${Object.values(FLOORS).join(", ")}, not ${argv[i + 1]}`);
      process.exit(1);
    }
    SHOWN.add(f);
  }
}

/** Print, unless this floor is not shown. */
export function say(line = ""): void {
  if (showing) console.log(line);
}

/** `floor 3 — …`: a new floor begins; shown or not, by `--floor`. */
export function floor(title: string): void {
  floorShowing = SHOWN.has("team") || SHOWN.has(FLOORS[title.split(" ")[1]]);
  showing = floorShowing;
  say(`\n${title}`);
}

/** One of the three scenes begins: printed by default, whatever its floor; until its step ends. */
export function scene(): void {
  if (scenesOnly()) showing = true;
}

export function sceneOver(): void {
  showing = floorShowing;
}

/** One step of the journey: what you write, what it printed, then ✔; or the journey stops there and says which step
 *  failed, whatever floor is shown. */
export async function step(title: string, fn: () => unknown): Promise<void> {
  const code = Object.entries(snippets).find(([prefix]) => title.startsWith(prefix))?.[1] ?? "";
  for (const line of code ? code.split("\n") : []) say(`    │ ${line}`);
  try {
    await fn();
  } catch (e) {
    console.log(`  ✘ ${title}\n      ${(e as Error)?.name ?? "Error"}: ${(e as Error)?.message ?? String(e)}`);
    process.exit(1);
  }
  if (NOTES.length) { // a part of it is not played: no ✔
    NOT_PLAYED.push(title);
    say(`  ⏸ ${title}`);
    while (NOTES.length) say(`      not played: ${NOTES.shift()}`);
    sceneOver();
    return;
  }
  STEPS.push(title);
  say(`  ✔ ${title}`);
  sceneOver();
}

export function freshRepo(prefix = "hello-dev-"): string {
  const repo = mkdtempSync(join(tmpdir(), prefix));
  execFileSync("git", ["init", "-q", repo]);
  return repo;
}

export function refuses(call: () => unknown, error: Function): any {
  try {
    call();
  } catch (e) {
    if (e instanceof error) return e;
    throw e;
  }
  throw new Error(`not refused: ${error.name}`);
}

/** What your team says, as risen-learning.com says it. */
export function heard(line: string): void {
  say(`\n  ${line}`);
}

/** What the SDK printed, as it printed it. */
export function shows(...lines: unknown[]): void {
  for (const line of lines) for (const part of String(line).split("\n")) say(`      ${part}`);
}

/** The lines of `text` from the one starting with `first`, up to the one starting with `until`. */
export function block(text: unknown, first: string, until?: string): string[] {
  const lines = String(text).split("\n");
  const start = lines.findIndex((line) => line.startsWith(first));
  assert.ok(start >= 0, `no line starts with ${JSON.stringify(first)} in:\n${text}`);
  const end = lines.findIndex((line, i) => until !== undefined && i > start && line.startsWith(until));
  return lines.slice(start, end < 0 ? lines.length : end);
}

export function linesOf(text: unknown, ...starts: string[]): string[] {
  return String(text).split("\n").map((line) => line.trim()).filter((line) => starts.some((s) => line.startsWith(s)));
}

/** Python's repr of a string, as the draft prints it. */
export const repr = (s: string) => `'${s}'`;

/** The natures of a list of Choices, in order. */
export const names = (choices: { nature: string }[]) => choices.map((c) => c.nature);

/** A Choice still open: not replayed from a precedent. */
export const open = (c: { replay: string | null }) => c.replay === null;

/** Why the call was blocked, as the draft prints it: what follows « held: <fn> does not run for <who>: ». */
export const reason = (why: unknown) => String((why as Error).message).split(": ").slice(2).join(": ");

/** A newcomer's first file, run alone in a sub-folder of a fresh git repository: the repository, and what it printed. */
export function firstRun(source: string, folder: string): [string, string] {
  const repo = freshRepo();
  const deep = join(repo, "src", folder);
  mkdirSync(deep, { recursive: true });
  writeFileSync(join(deep, "app.js"), source);
  const said = execFileSync(process.execPath, ["app.js"], { cwd: deep, encoding: "utf8",
    env: { ...process.env, RL_SDK: join(__dirname, "..", "src", "index.js") } });
  return [repo, said];
}

/** One revision of a module, written under `root` and loaded fresh from there. It is CommonJS wherever it is written,
 *  the folder of an ES module project included. */
export function load(root: string, name: string, source: string): any {
  const file = join(root, `${name}.js`);
  const manifest = join(root, "package.json");
  if (!existsSync(manifest)) writeFileSync(manifest, `{"private": true, "type": "commonjs"}\n`);
  writeFileSync(file, source);
  const require = createRequire(__filename);
  delete require.cache[require.resolve(file)];
  return require(file);
}

/** One SCIP field (length-delimited), as protobuf writes it. */
export const field = (n: number, body: Buffer): Buffer => {
  const size: number[] = [];
  let left = body.length;
  for (; left > 127; left >>= 7) size.push((left & 127) | 128);
  return Buffer.concat([Buffer.from([(n << 3) | 2, ...size, left]), body]);
};

/** A module written and indexed under `root` (`index.scip`, as scip-typescript writes it: each definition with its
 *  extent, then each call), then loaded. `defined`: name and first line; each definition spans three lines. */
export function indexed(root: string, name: string, source: string, defined: [string, number][],
  called: [string, number][]): any {
  const file = `${name}.js`;
  const occurrence = (line: number, fn: string, end?: number) => field(2, Buffer.concat([
    field(1, Buffer.from([line, 4, 9])), field(2, Buffer.from(`scip-typescript npm ${name} 1.0.0 \`${file}\`/${fn}().`)),
    ...(end === undefined ? [] : [Buffer.from([3 << 3, 1]), field(7, Buffer.from([line, 0, end, 1]))])]));
  const document = field(2, Buffer.concat([field(1, Buffer.from(file)),
    ...defined.map(([n, l]) => occurrence(l, n, l + 2)), ...called.map(([n, l]) => occurrence(l, n))]));
  writeFileSync(join(root, "package.json"), `{"name": "${name}", "version": "1.0.0", "private": true}\n`);
  const module = load(root, name, source);
  writeFileSync(join(root, "index.scip"), Buffer.concat([field(1, field(2, field(1, Buffer.from("scip-typescript")))), document]));
  return module;
}

/** The lines an agent changed, removed and added, by the longest common subsequence of the two texts. */
export function changedLines(before: string, after: string): number {
  const a = before.split("\n"), b = after.split("\n");
  const lcs: number[][] = Array.from({ length: a.length + 1 }, () => new Array(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  return a.length + b.length - 2 * lcs[0][0];
}

/** The last lines: the steps held, the calls made through the door (never more than announced), and what this run
 *  does not prove. */
export function end(name: string): number {
  const shown = scenesOnly() ? " (three scenes)" : SHOWN.has("team") ? ""
    : ` (shown: floor ${[...SHOWN].sort().join(", ")}; --floor team for the whole journey)`;
  const waited = NOT_PLAYED.length ? ` ${NOT_PLAYED.length} not played.` : "";
  console.log(`\n${STEPS.length} steps, all held${shown}.${waited} ${name}`);
  if (steps.STAND_IN) {
    console.log("Not proven here: the engine's words (the stand-in's), the code's index (written by hand, as a SCIP "
      + "indexer writes it),\nthe plugin carrying pending decisions to your AI tool, a who= that is declared, not authenticated.");
    return 0;
  }
  steps.withinAnnounced();
  console.log(`${steps.ASKED.length} calls through the door, 0 credits.`);
  console.log("Not proven here: human approval, the code's "
    + "index\n(written by hand, as a SCIP indexer writes it), a who= that is declared, not authenticated.");
  return 0;
}
