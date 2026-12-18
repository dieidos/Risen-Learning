// in TypeScript: the Map reads the code, its altitude, and its past. No network. The index is written
// by hand, as a SCIP indexer writes it; when `scip-typescript` is installed, the same checks run on its own index too.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, unlinkSync, utimesSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DOOR_CHARS, DOORS_BYTES, DOORS_MAX, doorLines, readDoors } from "../src/code.js";
import { Board, TeamMap, useIdea } from "../src/ideas.js";
import { codeUnread } from "../src/team_map.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

const shopJs = (total: string) => `function main(args) {
  return ${total}([args.length, 2]);
}
function ${total}(prices) {
  return add(prices);
}
function add(prices) {
  return prices.reduce((s, p) => s + p, 0);
}
function old() {
  return older();
}
function older() {
  return 1;
}
if (require.main === module) main(process.argv);
module.exports = { ${total}, add };
`;

const field = (n: number, body: Buffer): Buffer => {
  const size: number[] = [];
  let left = body.length;
  for (; left > 127; left >>= 7) size.push((left & 127) | 128);
  return Buffer.concat([Buffer.from([(n << 3) | 2, ...size, left]), body]);
};

/** `index.scip` of the shop: each definition with its extent, then each call. */
function handIndex(root: string, total: string): void {
  const occurrence = (line: number, name: string, end?: number) => field(2, Buffer.concat([
    field(1, Buffer.from([line, 4, 9])), field(2, Buffer.from(`scip-typescript npm shop 1.0.0 \`shop.js\`/${name}().`)),
    ...(end === undefined ? [] : [Buffer.from([3 << 3, 1]), field(7, Buffer.from([line, 0, end, 1]))])]));
  const defined: [string, number][] = [["main", 0], [total, 3], ["add", 6], ["old", 9], ["older", 12]];
  const called: [string, number][] = [[total, 1], ["add", 4], ["older", 10], ["main", 15]];
  const document = field(2, Buffer.concat([field(1, Buffer.from("shop.js")),
    ...defined.map(([n, l]) => occurrence(l, n, l + 2)), ...called.map(([n, l]) => occurrence(l, n))]));
  writeFileSync(join(root, "index.scip"), Buffer.concat([field(1, field(2, field(1, Buffer.from("scip-typescript")))), document]));
}

function realIndex(root: string): void {
  const run = spawnSync("scip-typescript index --infer-tsconfig", { cwd: root, shell: true, encoding: "utf8" });
  if (run.status !== 0) throw new Error(run.stderr || run.stdout);
}

/** The shop's module, written and indexed under `root`, then loaded from there. */
function shop(root: string, total: string, index: (root: string, total: string) => void): any {
  mkdirSync(root, { recursive: true });
  writeFileSync(join(root, "shop.js"), shopJs(total));
  writeFileSync(join(root, "package.json"), '{"name": "shop", "version": "1.0.0", "private": true}\n');
  index(root, total);
  const require = createRequire(__filename);
  delete require.cache[require.resolve(join(root, "shop.js"))];
  return require(join(root, "shop.js"));
}

const natures = (b: Board) => b.found().map((c) => c.nature);

function suite(kind: string, index: (root: string, total: string) => void): void {
  const dir = mkdtempSync(join(tmpdir(), "rl-code-"));
  const says = (n: string, ok: unknown) => check(`${kind}: ${n}`, ok);
  try {
    const root = join(dir, "shop");
    const first = new Board("shop-team", { root, revision: "r1" });
    const total = useIdea(shop(root, "total", index).total);
    first.run(() => first.trial("two lines", () => total([1, 2])));
    const dead = first.found().filter((c) => c.nature === "never_reached");
    says("a chain nothing reaches opens one Choice, at its head", dead.length === 1 && String(dead[0]).includes("reaches old "));
    says("down to each function", String(first.draw({ level: "function" })).includes("Nothing reaches: old, older"));
    first.saveMap();
    says("no name in the files", !readFileSync(join(root, ".risen-learning", "map.json"), "utf8").includes("old"));
    says("committed: silence", !natures(first).length);

    const second = new Board("shop-team", { root, revision: "r2" });
    const sumUp = useIdea(shop(root, "sumUp", index).sumUp);
    second.run(() => second.trial("two lines", () => sumUp([1, 2])));
    says("a renamed Idea opens one Choice", natures(second).join() === "renamed" && String(second.found()[0]).includes("sumUp now"));
    second.saveMap();
    says("and keeps its history", !natures(second).length);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function main() {
  suite("by hand", handIndex);
  if (spawnSync("scip-typescript --version", { shell: true }).status === 0) suite("scip-typescript", realIndex);

  const dir = mkdtempSync(join(tmpdir(), "rl-code-"));
  try {
    const module = shop(dir, "total", handIndex);
    const total = useIdea(module.total), add = useIdea(module.add);
    const board = new Board("t", { root: dir, who: "alice", observe: false });
    board.run(() => { total([1, 2]); add([1]); });
    check("a flow the code leads to is told apart from an observed one", String(board.draw()).includes("not observed: total → add"));
    const around = board.draw({ focus: add, level: "module" }) as TeamMap;
    check("the Map around one Idea", around.choices.length && around.choices.every((c) => c.subject.includes(board.idea(add.key))));
    board.saveMap();
    const git = (...args: string[]) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
      "-c", `core.hooksPath=${join(dir, "none")}`, ...args], { cwd: dir, stdio: "ignore" });
    git("init", "-q"); git("add", "-A"); git("commit", "-q", "-m", "r1");
    board.run(() => total([3]));
    board.saveMap();
    const count = board.passages().length;
    const past = board.draw({ at: "HEAD" }) as TeamMap;
    check("the past is read back, and nothing runs", past.facts.ideas[board.idea(total.key)] === 1 && board.passages().length === count);
    let refused = false;
    try { board.draw({ at: "v9" }); } catch { refused = true; }
    check("a revision without a Map is said", refused);

    const by = (options: object) => {
      const b = new Board("t", { root: dir, observe: false, ...options });
      b.run(() => total([1]));
      const p = b.passages()[0] as any;
      return `${p.who} ${p.by}`;
    };
    check("a passage says what triggered it", by({ who: "alice" }) === "alice developer"
      && by({ who: "alice", by: "agent" }) === "alice agent" && by({ who: () => "c7" }) === "c7 user" && by({ who: () => undefined }) === "undefined undefined");

    const late = Date.now() / 1000 + 60;
    utimesSync(join(dir, "shop.js"), late, late);
    const old = new Board("t", { root: dir });
    check("an index older than the code says nothing, and the Map says so",
      String(old.draw()).includes("older than the code") && !natures(old).includes("never_reached"));
    // (F.2): with its digests, the index is judged by what the files hold, whatever their dates
    const shopJs = join(dir, "shop.js");
    const coreNative = require("../src/native.js").loadNative();
    const listed = (JSON.parse(coreNative.codeFiles(readFileSync(join(dir, "index.scip")))) as string[])
      .filter((f) => { try { return statSync(join(dir, f)).isFile(); } catch { return false; } });
    writeFileSync(join(dir, "index.scip.sum"),
      listed.map((f) => `${createHash("sha256").update(readFileSync(join(dir, f))).digest("hex")}  ${f}\n`).join(""));
    check("F.2: same content, a later date: the index holds", !String(new Board("t", { root: dir }).draw()).includes("older than the code"));
    const lfJs = readFileSync(shopJs, "utf8");
    writeFileSync(shopJs, lfJs.split(String.fromCharCode(10)).join(String.fromCharCode(13, 10)));
    check("F.2: a clone that writes CRLF holds the same code", !String(new Board("t", { root: dir }).draw()).includes("older than the code"));
    writeFileSync(shopJs, lfJs);
    writeFileSync(shopJs, readFileSync(shopJs, "utf8") + "\n// changed\n");
    check("F.2: changed content: write it again", String(new Board("t", { root: dir }).draw()).includes("older than the code"));
    // verification of (F2): beside the digests, a module come since, or a file the index read that is gone
    const older = () => String(new Board("t", { root: dir }).draw()).includes("older than the code");
    writeFileSync(shopJs, lfJs);
    check("F.2: as written again: the index holds", !older());
    writeFileSync(join(dir, "legacy.js"), "exports.migrate = () => 1;\n");
    check("a module come since: write it again", older());
    unlinkSync(join(dir, "legacy.js"));
    unlinkSync(shopJs);
    check("a file the index read, gone: write it again", older());
    writeFileSync(shopJs, lfJs);
    unlinkSync(join(dir, "index.scip.sum"));
    unlinkSync(join(dir, "index.scip"));
    check("a repository without an index is said", String(new Board("t", { root: dir }).draw()).includes("no index.scip"));

    writeFileSync(join(dir, "index.scip"), Buffer.from([0xff, 0xff]));
    const broken = new Board("t", { root: dir });
    check("an index that is not one is said, never thrown", String(broken.draw()).includes("index.scip is refused"));
    let optionRefused = false;
    try { broken.draw({ at: "--output=x" }); } catch { optionRefused = true; }
    check("a revision is never an option of git", optionRefused);
    unlinkSync(join(dir, "index.scip"));
    for (const name of ["a", "b"]) shop(join(dir, name), "total", handIndex);
    const both = new Board("t", { root: dir, code: [join(dir, "a"), join(dir, "b")] });
    check("two repositories are one Map", natures(both).join() === "never_reached,never_reached");

    const doorsAt = join(dir, "doors");
    shop(doorsAt, "total", handIndex);
    mkdirSync(join(doorsAt, ".risen-learning"), { recursive: true });
    writeFileSync(join(doorsAt, ".risen-learning", "doors"), "# where we read the shop\nshop.js:main\nshop.js:add  # the sum\nshop.js:gone\n");
    const drawn = String(new Board("t", { root: doorsAt }).draw());
    check("doors named from the code: read without running anything",
      drawn.includes("Doors, from the code: add, main") && drawn.includes("Modules, from the code: main ⊃ total")
      && drawn.includes("Flows the code leads to, not observed: main → add"));
    check("a door the code does not know is said", drawn.includes("Doors the code does not know: shop.js:gone"));
    check("nothing ran: nothing to observe", !drawn.includes("not observed here"));

    // the CI's question: a door named or taken away is a Choice, and an old index is never « nothing new »
    const ciAt = join(dir, "ci"), ciDoors = join(ciAt, ".risen-learning", "doors");
    shop(ciAt, "total", handIndex);
    mkdirSync(join(ciAt, ".risen-learning"), { recursive: true });
    writeFileSync(ciDoors, "shop.js:main\n");
    const ci = () => new Board("t", { root: ciAt });
    ci().saveMap();
    check("a committed Map and the same doors: nothing new", !natures(ci()).length && !codeUnread(ci()).length);
    writeFileSync(ciDoors, "shop.js:main\nshop.js:add\n");
    check("a door named by the agent is a Choice", natures(ci()).join() === "door_named"
      && String(ci().draw()).includes("door named: add is a door since the committed Map"));
    writeFileSync(ciDoors, "shop.js:add\n");
    check("a door taken away is a Choice", natures(ci()).includes("door_gone"));
    utimesSync(join(ciAt, "shop.js"), late, late);
    const stale = String(ci().draw());
    check("an old index is never « nothing new »", codeUnread(ci()).length > 0
      && stale.includes("Nothing can be said new") && !stale.includes("Nothing new since"));

    // a doors file comes with the clone: no hidden character printed back, bounded in lines, bytes and links
    const doorsFile = join(doorsAt, ".risen-learning", "doors");
    const wide = "\u{1d465}".repeat(DOOR_CHARS);
    const same = doorLines(`a:b\r\nc:d x\ne:f؜\ng:h⁠\nk:l\rm:n\n  i:j \t# note\n${wide}\n${wide}x\n`);
    check("the doors of a text are the same in the three languages (test_code.py, src/code.rs)",
      JSON.stringify(same) === JSON.stringify(["a:b", "i:j", wide]));
    const long = "x".repeat(DOOR_CHARS + 1);
    const many = Array.from({ length: DOORS_MAX + 10 }, (_, i) => `shop.js:f${i}\n`).join("");
    writeFileSync(doorsFile, `shop.js:main\nshop.js:g\u202eone\nshop.js:\u001b[31mred\n${long}\n${many}`);
    const wary = String(new Board("t", { root: doorsAt }).draw());
    check("a doors file: no hidden character, no overlong line printed back",
      !wary.includes("\u202e") && !wary.includes("\u001b") && !wary.includes(long));
    check("a doors file: at most DOORS_MAX doors",
      wary.includes(`shop.js:f${DOORS_MAX - 2}`) && !wary.includes(`shop.js:f${DOORS_MAX - 1}`));
    writeFileSync(doorsFile, "shop.js:main\n" + "#".repeat(DOORS_BYTES));
    check("a doors file too large is not read", !String(new Board("t", { root: doorsAt }).draw()).includes("Doors, from the code"));
    const secret = join(dir, "elsewhere.txt");
    writeFileSync(secret, "shop.js:main\nTOKEN=not-for-the-screen\n");
    rmSync(doorsFile);
    let linked = true;
    try { symlinkSync(secret, doorsFile); } catch { linked = false; }
    if (linked) {
      const viaLink = String(new Board("t", { root: doorsAt }).draw());
      check("a doors file that is a link is not read", !viaLink.includes("TOKEN") && !viaLink.includes("Doors, from the code"));
    }

    // the salt and the doors' folder come with the clone too: bounded, never through a linked folder (a junction on
    // Windows: no right needed), the salt owner-only on Unix when made
    const big = join(dir, "big");
    mkdirSync(join(big, ".risen-learning"), { recursive: true });
    writeFileSync(join(big, ".risen-learning", "salt"), "ab".repeat(1024));
    let said = "";
    try { new Board("t", { root: big }); } catch (e) { said = String(e); }
    check("a salt too large is refused", said.includes("at most"));
    const fresh = join(dir, "fresh");
    mkdirSync(fresh);
    new Board("t", { root: fresh });
    check("a salt made is owner-only on Unix",
      process.platform === "win32" || (statSync(join(fresh, ".risen-learning", "salt")).mode & 0o777) === 0o600);
    const away = join(dir, "away"), repo = join(dir, "repo");
    mkdirSync(away);
    mkdirSync(repo);
    writeFileSync(join(away, "salt"), "00".repeat(32) + "\n");
    writeFileSync(join(away, "doors"), "shop.js:main\n");
    symlinkSync(away, join(repo, ".risen-learning"), "junction");
    said = "";
    try { new Board("t", { root: repo }); } catch (e) { said = String(e); }
    check("a salt through a linked folder is refused", said.includes("a link"));
    const named: string[] = [];
    const ledger = { door: (d: string) => { named.push(d); return true; } } as unknown as Parameters<typeof readDoors>[0];
    check("doors through a linked folder are not read", readDoors(ledger, join(repo, ".risen-learning")).length === 0
      && named.length === 0);
    readDoors(ledger, away);
    check("the same doors, in their own folder, are read", named.join() === "shop.js:main");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
