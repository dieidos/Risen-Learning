// `risen-learning map` on a project folder, in Node alone: the same checks as the Python package's `test_project.py` and
// `test_map_merge.py`. No indexer runs here: the index is written by hand. Real git, in throwaway folders; no network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { source } from "../src/code.js";
import { indexer, shown, survey } from "../src/code_roots.js";
import { answer, answered, folderOf, settled } from "../src/door_answers.js";
import { Board, useIdea } from "../src/ideas.js";
import { map } from "../src/map_command.js";
import { run as runMap, type MapOptions } from "../src/project.js";
import { handIndex, shopJs } from "./shop_index.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
const made: string[] = [];
const folder = () => {
  const dir = realpathSync.native(mkdtempSync(join(tmpdir(), "rl-project-")));
  made.push(dir);
  return dir;
};
const write = (root: string, files: string[]) => {
  for (const file of files) mkdirSync(dirname(join(root, file)), { recursive: true }), writeFileSync(join(root, file), "");
};
async function run(root: string, options: MapOptions = {}): Promise<[number, string]> {
  const said: string[] = [];
  const code = await runMap(root, { index: false, ...options }, (line) => said.push(line));
  return [code, said.join("\n")];
}
async function command(...argv: string[]): Promise<[number, string, string]> {
  const out: string[] = [], err: string[] = [];
  const code = await map(argv, { out: (line) => out.push(line), err: (line) => err.push(line) });
  return [code, out.join("\n"), err.join("\n")];
}

function theRoots(): void {
  const root = folder();
  write(root, ["pyproject.toml", "web/package.json", "web/node_modules/left/package.json", ".venv/pyproject.toml",
    "env/pyproject.toml", "env/pyvenv.cfg", "other/Cargo.toml", "other/crates/inner/Cargo.toml", "web/src/inner/package.json"]);
  mkdirSync(join(root, "other", ".git")); // a repository of its own, inside the project
  const found = survey(root).roots.map(([r, language]) => `${shown(root, r)} ${language}`);
  check("the roots are the repositories, and never what is fetched", found.join() === ". python,other rust,web typescript");

  const two = folder();
  write(two, ["pyproject.toml", "package.json", "a.py", "b.py", "e.py", "c.ts", "web/package.json", "web/d.ts", "tools/pyproject.toml"]);
  const { roots, left } = survey(two);
  check("two languages in one folder: the one with more files, the other one said left out",
    JSON.stringify(roots) === JSON.stringify([[two, "python"], [join(two, "web"), "typescript"]])
    && JSON.stringify(left) === JSON.stringify([[two, "typescript"]]));

  const ignored = folder();
  write(ignored, ["package.json", "vendor/Cargo.toml"]);
  writeFileSync(join(ignored, ".gitignore"), "vendor/\n");
  spawnSync("git", ["init", "-q"], { cwd: ignored });
  check("what git ignores is left out", survey(ignored).roots.map(([, l]) => l).join() === "typescript");
  check("the indexer of a root without a tsconfig infers one", indexer([ignored, "typescript"]).join(" ").endsWith("index --infer-tsconfig"));
}

async function theDoors(): Promise<void> {
  const bare = folder();
  write(bare, ["package.json"]);
  let [code, said] = await run(bare);
  check("code not read gives no report, exit 3", code === 3 && said.includes("no index.scip")
    && said.includes("to index it: npx -y @sourcegraph/scip-typescript") && said.includes("Simulation: not given") && !said.includes("silo"));
  const none = folder();
  [code, said] = await run(none);
  check("no code at all: said, exit 3, and nothing written", code === 3 && said.startsWith("No code found") && !readdirSync(none).length);

  const shop = () => {
    const root = folder();
    writeFileSync(join(root, "package.json"), "{}");
    writeFileSync(join(root, "shop.js"), shopJs("total"));
    handIndex(root, "total");
    return root;
  };
  const refusing = shop(), doors = join(refusing, ".risen-learning", "doors");
  [code, said] = await run(refusing);
  check("the doors are proposed from the code, exit 0", code === 0 && said.includes("Doors proposed from the code: 1, in 1 folder")
    && said.includes("shop.js:main  (entry)"));
  await run(refusing, { refuse: ["shop.js:main"] });
  [, said] = await run(refusing);
  check("refused, they are never proposed again", readFileSync(doors, "utf8") === "# not a door: shop.js:main\n" && !said.includes("Doors proposed"));

  const root = shop();
  [code, said] = await run(root, { accept: [] });
  check("accepted, they are doors", readFileSync(join(root, ".risen-learning", "doors"), "utf8") === "shop.js:main\n" && code === 0);
  check("the report says the three rules, then the size", said.includes("duplicate: not checked") && said.includes("contradiction: not checked")
    && said.includes("silo: 1 to look at, not proven") && said.includes("never reached: no entry and no trial reaches old")
    && said.includes("        at shop.js:old") && said.includes("Size: 5 functions, 1 module"));
  check("the simulation alone does not draw the Map", !(await run(root, { replayOnly: true }))[1].includes("Map of"));
  [code, said] = await run(root, { save: true });
  check("--save writes the Map, exit 0", code === 0 && said.includes("Saved to .risen-learning/")
    && ["map.json", "map.aimer", "size"].every((name) => existsSync(join(root, ".risen-learning", name))));
  [code, said] = await run(root);
  check("what the committed Map knows is quiet", code === 0 && said.includes("silo: none") && said.includes("(committed Map: 5 functions, 1 module)"));

  const file = join(folder(), ".risen-learning", "doors");
  answer(file, [], ["app/"]);
  answer(file, ["tools/t.js:go"], []);
  const known = answered(file);
  check("a folder is answered whole", readFileSync(file, "utf8") === "# not a door: app/\ntools/t.js:go\n" && settled("app/f7.js:main", known)
    && settled("tools/t.js:go", known) && !settled("tools/t.js:other", known));
  check("the folder of a door, by file or by Rust path", folderOf("app/a.ts:x") === "app/" && folderOf("a.ts:x") === "./" && folderOf("crate::m::f") === "crate/");

  const inner = join(root, "inner");
  mkdirSync(inner);
  const got = source(root, [root, inner]);
  check("a root never reads what a deeper root holds", typeof got !== "string" && JSON.parse(got.source).held.join() === "inner/");
}

/** A Python file's functions are read from its text: no Python on this computer is asked. */
async function pythonCode(): Promise<void> {
  const root = folder();
  writeFileSync(join(root, "pyproject.toml"), "");
  writeFileSync(join(root, "shop.py"), "def main():\n    return total([1])\n\n\ndef total(prices):\n    return sum(prices)\n\n\ndef old():\n    return 1\n\n\nmain()\n");
  handIndex(root, "total", { file: "shop.py", defined: [["main", 0], ["total", 4], ["old", 8]], called: [["total", 1], ["main", 12]], extents: false });
  const path = process.env.PATH;
  process.env.PATH = "";
  const [code, said] = await run(root, { accept: [] });
  process.env.PATH = path;
  check("a Python project is read in Node alone", code === 0 && said.includes(". (python): read") && said.includes("Size: 3 functions, 1 module"));
}

const one = useIdea(function one(x: number) { return x + 1; }), two = useIdea(function two(x: number) { return x + 2; });
const start = useIdea(function start(x: number) { return x * 2; });
const gives = { now: 4 };
const price = useIdea(function price(_: number) { return gives.now; });

function aRun(root: string, ...fns: ((x: number) => number)[]): void {
  const board = new Board("t", { root, observe: false });
  board.run(() => board.trial("run", () => { for (const fn of fns) fn(3); }));
}

async function theMerge(): Promise<void> {
  const started = (root: string) => {
    const git = (...args: string[]) => spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "core.autocrlf=false",
      "-c", "commit.gpgsign=false", ...args], { cwd: root, encoding: "utf8" });
    git("init", "-q", "-b", "main");
    return git;
  };
  const ideas = (root: string) => Object.keys(JSON.parse(readFileSync(join(root, ".risen-learning", "map.json"), "utf8")).ideas).length;
  for (const [theirs, apart] of [[4, 0], [12, 1]]) {
    const root = folder(), git = started(root);
    gives.now = 4;
    aRun(root, start, price);
    await command(root, "--save");
    git("add", "-A"), git("commit", "-qm", "start");
    for (const [branch, gave, fn] of [["mine", 8, one], ["theirs", theirs, two]] as [string, number, typeof one][]) {
      git("checkout", "-q", "-b", branch, "main");
      gives.now = gave;
      aRun(root, price, fn);
      await command(root, "--save");
      git("add", "-A"), git("commit", "-qm", branch);
    }
    const conflict = git("merge", "mine").stdout.includes("CONFLICT");
    const [refused, , why] = await command("simulate", root);
    check(`${theirs}: a marked Map is refused, and says what joins it`, conflict && refused === 3 && why.includes("joins both sides"));
    const [code, said] = await command(root, "--save");
    check(`${theirs}: --save joins both sides of a git merge, exit ${apart}`, code === apart && said.includes("Joined both sides") && ideas(root) === 4
      && said.includes("Both sides changed 1 result") === Boolean(apart));
    gives.now = 8;
    aRun(root, price);
    check(`${theirs}: then the merged code's result is compared`, (await command("simulate", root))[0] === apart);
  }
}

async function theTrials(): Promise<void> {
  const root = folder();
  aRun(root, start, one);
  let [code, said] = await command(root);
  check("a folder without a manifest holds the trials alone", code === 0 && said.includes("the Map holds the trials alone") && /Trials: the run of \d{4}-/.test(said));
  [code, said] = await command("anticipate", root, "--without", one.key);
  check("anticipate: without a function's trials, exit 0", code === 0 && said.includes("Anticipated before an agent acts, without") && said.includes("Ideas (passages): none"));
  [code, said] = await command("anticipate", "--only", "run", "--", root);
  check("anticipate: an option it does not know is refused, exit 2", code === 2);
  check("anticipate takes --without or --only", (await command("anticipate", root))[0] === 2);
  check("one folder only", (await command(root, root))[0] === 2);
  check("--level takes module or function", (await command(root, "--level=all"))[0] === 2 && (await command(root, "--level=function"))[0] === 0);
  writeFileSync(join(root, ".risen-learning", "verdicts.json"), "[]");
  [, said] = await command(root);
  check("a verdict that is missing is never a success", said.includes("Verdicts unknown"));
  await command(root, "--save");
  const dir = join(root, ".risen-learning"), before = readdirSync(dir).length;
  unlinkSync(join(dir, "salt"));
  const [lost, , why] = await command(root, "--save");
  check("a Map that lost its salt is refused, exit 3, and nothing is written", lost === 3 && why.includes("SALT_MALFORMED") && why.includes("from git")
    && readdirSync(dir).length === before - 1);
  const [gone, , said3] = await command(join(root, "nowhere"));
  check("a folder that is not there is said, exit 3", gone === 3 && said3.includes("nowhere") && !said3.includes("unexpected"));
}

(async () => {
  theRoots();
  await theDoors();
  await pythonCode();
  await theMerge();
  await theTrials();
  for (const dir of made) rmSync(dir, { recursive: true, force: true });
  const width = Math.max(...checks.map(([n]) => n.length));
  for (const [n, ok] of checks) console.log(`${ok ? "ok " : "FAIL"}  ${n.padEnd(width)}`);
  const failed = checks.filter(([, ok]) => !ok).length;
  console.log(`\n${checks.length - failed}/${checks.length} checks passed`);
  process.exitCode = failed ? 1 : 0;
})().catch((e) => { console.error(e); process.exitCode = 1; });
