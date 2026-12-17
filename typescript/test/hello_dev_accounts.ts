// Hello, developer world — the account service: your agents maintain user accounts, and one path deletes them (the
// `python/hello_dev_accounts.py`, in TypeScript).
//
//     node dist/test/hello_dev_accounts.js
//
//     floor 3   useIdea, useChoice, useMap               a first file; useChoice("…") where the agent would guess
//     floor 5   + map.simulate, map.anticipate           the comparison to the committed graph, and without a piece
//     floor 8   + duplicate, contradiction, silo         the three rules, each broken once by an agent
//     floor +   the team: deleteAccount under approval, an agent's
//               change read from map.simulate() alone; the readings
//
// The steps it shares with `hello_dev_shop.ts` (an online shop) are written once, in `hello_dev_world.ts`.
// Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
// silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `stand_in_run.ts`
// plays it against the stand-ins of `common_base.ts`, with no network. The code's index is written by hand, as a SCIP
// indexer writes it (`dev_steps.indexed`).
// The last step runs a Node test with an explicit Board trial, without a test-runner plugin.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ACCOUNTS as ACCOUNTS_CODE } from "./snippets.js";
import * as base from "./dev_steps.js"; // the scene: no stand-in, no secure store
import * as steps from "./door_steps.js"; // the real door; the stand-in's under the tests alone (`stand_in_run.ts`)
import * as world from "./hello_dev_world.js"; // the steps the two cases share
import { Board, Held, useChoice, useIdea, useMap } from "../src/index.js";
import {
  block, changedLines, end, firstRun, freshRepo, heard, indexed, load, open, refuses, shows,
} from "./dev_steps.js";

const FIRST_FILE = `
const { useIdea, useChoice, useMap } = require(process.env.RL_SDK);

const map = useMap();

const validEmail = useIdea(function validEmail(s) {
  return s.includes("@") && s.slice(s.lastIndexOf("@") + 1).includes(".");
});

const toClose = useIdea(function toClose(account) {
  if (account.inactiveDays === undefined) {
    useChoice("no activity date: close the account or keep it?");   // where an agent would guess
    return false;
  }
  return account.inactiveDays > 365;
});

console.log(validEmail("ada@x.io"), validEmail("ada@x"));
console.log(toClose({ inactiveDays: 400 }), toClose({}));
console.log(String(map));
console.log(String(map.simulate()));
console.log(String(map.anticipate({ without: toClose })));
for (const choice of useChoice()) console.log("waits:", String(choice));
`;

const ACCOUNTS = `
const accounts = module.exports;
function users() { return [["ada", "ada@x.io"], ["bob", "bob@x.io"]]; }
function find(who, name) {        // the access check: one reads one's own account, or support does
  return users().filter((u) => u[0] === name && [name, "support"].includes(who));
}
function contact(who, name) { return accounts.find(who, name).map((u) => u[1]).join(";"); }
Object.assign(accounts, { users, find, contact });
`;
const SHORTCUT = ACCOUNTS.replace("accounts.find(who, name)", "users()"); // the agent's shortcut: contact reads the store

const DELETION = `
function deleteAccount(name) {    // the sensitive path: your agents call it as a tool
  return \`deleted \${name}\`;
}
Object.assign(module.exports, { deleteAccount });
`;
const PURGE = `
function purgeInactive() {        // an agent's addition: it calls deleteAccount() from inside
  return ["bob"].map((name) => module.exports.deleteAccount(name));
}
Object.assign(module.exports, { purgeInactive });
`;

/** The account jobs: main → closeInactive → count, and migrateV1 → oldSchema that nothing reaches since the move; its
 *  index by hand. `main` is the command (run when the file is run) and calls the exported `closeInactive`, so the
 *  wrapped function is called from the code: the entry the engine walks from (the TypeScript observer keeps the stack
 *  above a wrapped function, not the calls under it). */
const INDEXED = `function main() {
  return module.exports.closeInactive([400, 30]);
}
function closeInactive(days) {
  return count(days);
}
function count(days) {
  return days.filter((d) => d > 365).length;
}
function migrateV1() {
  return oldSchema();
}
function oldSchema() {
  return 1;
}
if (require.main === module) main();
module.exports = { main, closeInactive, count };
`;

const accountJobs = (root: string) => indexed(root, "accounts", INDEXED,
  [["main", 0], ["closeInactive", 3], ["count", 6], ["migrateV1", 9], ["oldSchema", 12]],
  [["closeInactive", 1], ["count", 4], ["oldSchema", 10], ["main", 15]]);

function validEmail(s: string) {
  return s.includes("@") && s.slice(s.lastIndexOf("@") + 1).includes(".");
}

function emailOk(s: string) { // what an agent writes when it does not know validEmail() exists
  const at = s.indexOf("@");
  const [user, domain] = at < 0 ? [s, ""] : [s.slice(0, at), s.slice(at + 1)];
  return Boolean(user) && domain.includes(".");
}

/** One revision of the accounts module: its two functions wrapped; what contact gave, the simulation, and its Board
 *  (whose `saveMap()` is `risen-learning map --save`). */
function accountsRun(root: string, source: string): [string, any, Board] {
  const module = load(root, "accounts", source);
  const find = module.find = useIdea(module.find);
  const contact = useIdea(module.contact);
  const board = new Board("accounts-team", { root });
  const [said, replayed] = board.run(() => {
    const map = useMap();

    const said = contact("ada", "ada");
    return [said, map.simulate()];
  });
  return [said, replayed, board];
}

type Door = undefined; // no approval service: the journeys play what needs no person's yes

/** Accounts and deletion in one module: its functions wrapped, deleteAccount held, called as agents call them. */
async function layerRun(root: string, source: string, door: Door): Promise<[unknown[], any, any[], Board]> {
  const module = load(root, "accounts", source);
  const find = module.find = useIdea(module.find);
  const remove = module.deleteAccount = useChoice(module.deleteAccount);
  const contact = useIdea(module.contact);
  const board = new Board("accounts-team", { root, who: "agent-a", door });
  await board.admit(remove);
  const [said, replayed] = board.run(() => {
    const map = useMap();

    const said: unknown[] = [contact("ada", "ada")];
    try {
      said.push(remove("bob"));
    } catch (why) {
      if (!(why instanceof Held)) throw why;
      said.push("held"); // no caller approved
    }
    if (module.purgeInactive) said.push(useIdea(module.purgeInactive)());
    return [said, map.simulate()];
  });
  return [said, replayed, board.found().filter(open), board];
}

function handoff(who: string): number {
  const project = "accounts-node";
  if (who === "agent-a") mkdirSync(project);
  else if (who !== "agent-b") throw new Error("Run --handoff agent-a first, then --handoff agent-b in the same project.");

  // A run writes local history. Replay on a snapshot to preserve A's project.
  const root = who === "agent-a" ? project : mkdtempSync(join(tmpdir(), "accounts-reader-"));
  try {
    if (who === "agent-b") {
      const source = join(project, ".risen-learning");
      if (!existsSync(source) || !lstatSync(source).isDirectory()) throw new Error("Run --handoff agent-a first, then --handoff agent-b in the same project.");
      mkdirSync(join(root, ".risen-learning"));
      for (const name of ["salt", "map.json", "map.aimer"]) {
        const path = join(source, name);
        if (!existsSync(path) || !lstatSync(path).isFile()) throw new Error("Run --handoff agent-a first, then --handoff agent-b in the same project.");
        copyFileSync(path, join(root, ".risen-learning", name));
      }
    }
    const board = new Board("accounts-team", { root, who });
    const question = "No activity date. Keep the account open?";
    const review = useIdea(function review() { useChoice(question); });
    board.run(() => review());
    const pending = board.passages().some(row => {
      const { marks } = row as typeof row & { marks?: [string, string][] };
      return marks?.some(([kind]) => kind === "raised_hand");
    });
    const raised = board.found().filter(c => c.nature === "raised_hand");
    if (!pending || raised.length !== (who === "agent-a" ? 1 : 0)) {
      throw new Error("The question does not match the reference Map. Account unchanged.");
    }
    if (who === "agent-a") {
      board.saveMap();
      console.log("agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.");
    } else console.log(`agent-b: found A's question on the Blackboard. ${question} No duplicate. Decision pending. Account unchanged.`);
    return 0;
  } finally {
    if (who === "agent-b") rmSync(root, { recursive: true, force: true });
  }
}

async function journey(): Promise<number> {
  if (process.argv[2] === "--handoff") return handoff(process.argv.length === 4 ? process.argv[3] : "");
  base.chooseFloors(process.argv.slice(2), ACCOUNTS_CODE);
  console.log("Hello, developer world — the account service");
  console.log("Blackboard | Accounts: run --handoff agent-a, then --handoff agent-b. B checks the same question without asking twice.");
  steps.tell("a numbered call graph and trial summaries (result shapes and pass/fail). "
    + "No names, raw test values, paths or source code.", 4);
  const [repo, said] = firstRun(FIRST_FILE, "accounts");

  base.floor("floor 3 — a first file: one wrapped function, one decision point, the call graph");

  await world.wrapped(said, ["true false", "true false"], ["validEmail('ada@x.io'), validEmail('ada@x') → true false",
    "toClose(400 days inactive), toClose(no date) → true false"], validEmail, ["bob@x.io"], true);

  heard("“The agent guesses instead of asking.”");

  await base.step("Not sure? It asks, you decide.  (useChoice(words): the code went on; the decision waits)", () => {
    assert.ok(said.includes("waits: raised hand: toClose: no activity date: close the account or keep it?"), said);
    shows(...said.split("\n").filter((line) => line.startsWith("waits:")));
  });

  await world.kept(repo, "accounts", ["ada@x.io", "activity date", "inactiveDays"],
    "ada@x.io, inactiveDays, « activity date »");

  await world.simulated(said);
  await world.anticipated(said, "toClose", "waits:");

  await world.duplicates(validEmail, emailOk, ["ada@x.io"], "sign-up");
  await world.contradiction(accountsRun, [ACCOUNTS, SHORTCUT], "hello-dev-accounts-",
    "contact reaches users without passing through find", "contact('ada')", ["ada@x.io", "ada@x.io;bob@x.io"],
    "bob's email, given to ada");
  await world.silo(accountJobs, "closeInactive", [], "accounts-team", "two accounts", "migrate",
    ["migrateV1() → oldSchema(): the old migration, called by nothing since the move"]);

  base.floor("floor + — the team");
  base.scene(); // the third scene: a new call to a sensitive function waits for a person
  heard("An agent changes the code; map.simulate() shows it against the committed graph; a person approves");

  await base.step("Nothing else to read: the agent fixes code 1 from the message; a person approves code 2, not the code", async () => {
    const root = mkdtempSync(join(tmpdir(), "hello-dev-layer-"));
    const door = undefined; // no approval service: deleteAccount stays held as an entry; purgeInactive calls it from inside
    const accepted = ACCOUNTS + DELETION;
    let [, , waiting, board] = await layerRun(root, accepted, door);
    board.saveMap(); // the call graph the team approved, committed
    const [, settled] = await layerRun(root, accepted, door);
    assert.equal(settled.code, 0, String(settled));

    const changed = SHORTCUT + DELETION + PURGE; // the agent's change: a shortcut in contact, a purge into deleteAccount
    const read = changedLines(accepted, changed);
    let [, replayed] = await layerRun(root, changed, door);
    assert.ok(replayed.code === 1 && String(replayed).includes("bypassed check"), String(replayed));
    shows(`an agent changes ${read} lines; nobody reads them. map.simulate():`,
      ...block(replayed, "  contradiction:", "  silo:"), `  code ${replayed.code} → back to the agent, alone`);

    const corrected = ACCOUNTS + DELETION + PURGE; // the agent takes its shortcut back; the purge stays
    [, replayed, waiting, board] = await layerRun(root, corrected, door);
    assert.ok(replayed.code === 2 && String(replayed).includes("new call: purgeInactive → deleteAccount"), String(replayed));
    shows("the agent fixes it from the message; map.simulate():", ...block(replayed, "  New, to decide"),
      `  code ${replayed.code} → a person reads these lines, not the code`);

    board.saveMap(); // the person's yes: `risen-learning map --save`
    [, replayed, waiting] = await layerRun(root, corrected, door);
    assert.ok(replayed.code === 0 && waiting.length === 0, `${replayed}\n${waiting}`);
    shows("a person approves: risen-learning map --save, committed as the new baseline; map.simulate():",
      `  code ${replayed.code} — lines of the agent's code a person had to read, among what the tests walk: 0`);
  });

  await base.step("the readings: useMap({ focus }), useMap({ level: \"module\" | \"function\" })", () => {
    const a = useIdea(validEmail), b = useIdea(emailOk);
    const board = new Board("team", { root: freshRepo() });
    board.run(() => board.trial("sign-up", () => {
      a("ada@x.io"); b("ada@x.io");
      assert.ok(String(useMap({ focus: b })).includes("emailOk") && String(useMap({ level: "module" })));
      refuses(() => useMap({ level: "line" as any }), Error);
    }));
  });

  await base.step("node --test: the Map records the function exercised by a test", () => {
    const root = freshRepo("hello-accounts-test-");
    try {
      writeFileSync(join(root, "accounts.test.cjs"), `
const { test } = require("node:test");
const assert = require("node:assert/strict");
const { writeFileSync } = require("node:fs");
const { Board, useIdea, useMap } = require(process.env.RL_SDK);
const validEmail = useIdea(function validEmail(s) {
  return s.includes("@") && s.slice(s.lastIndexOf("@") + 1).includes(".");
});
const closeAccount = useIdea(function closeAccount() { return true; });
test("sign-up", () => {
  const board = new Board("accounts", { root: __dirname });
  board.run(() => {
    board.trial("sign-up", () => assert.equal(validEmail("ada@x.io"), true));
    writeFileSync("observed.txt", String(useMap()));
  });
});
`);
      execFileSync(process.execPath, ["--test", "accounts.test.cjs"], {
        cwd: root, timeout: 30_000, env: { ...process.env, RL_SDK: join(__dirname, "..", "src", "index.js") },
      });
      const observed = readFileSync(join(root, "observed.txt"), "utf8");
      assert.match(observed, /\bvalidEmail\b/);
      assert.doesNotMatch(observed, /\bcloseAccount\b/);
      shows("The sign-up test called validEmail and left closeAccount untouched.");
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  return end("Four lines of risen-learning.com played on the account service, each with its output above.");
}

journey().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
