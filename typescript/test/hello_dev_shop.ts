// Hello, developer world — the shop: your agents change an online shop's code, and one path moves money (the Python
// `python/hello_dev_shop.py`, in TypeScript).
//
//     node dist/test/hello_dev_shop.js
//
//     floor 3   useIdea, useChoice, useMap               a first file; pay = useChoice(pay), closed by default
//     floor 5   + map.simulate, map.anticipate           the comparison to the committed graph, and without a piece
//     floor 8   + duplicate, contradiction, silo         the three rules, each broken once by an agent
//     floor +   the team: pay stays closed to a new caller, and a decision waits; refund() calls pay() from inside:
//               code 2;
//               the committed graph
//
// The steps it shares with `hello_dev_accounts.ts` (an account service) are written once, in `hello_dev_world.ts`.
// Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
// silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `stand_in_run.ts`
// plays it against the stand-ins of `common_base.ts`, with no network. The code's index is written by hand, as a SCIP
// indexer writes it (`dev_steps.indexed`).
// The last step checks the simulation codes in Node through the Map API.
import assert from "node:assert/strict";
import { readFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { SHOP as SHOP_CODE } from "./snippets.js";
import * as base from "./dev_steps.js"; // the scene: no stand-in, no secure store
import * as steps from "./door_steps.js"; // the real door; the stand-in's under the tests alone (`stand_in_run.ts`)
import * as world from "./hello_dev_world.js"; // the steps the two cases share
import { Board, Held, useChoice, useIdea, useMap } from "../src/index.js";
import { block, end, firstRun, heard, load, open, reason, shows } from "./dev_steps.js";

const FIRST_FILE = `
const { useIdea, useChoice, useMap } = require(process.env.RL_SDK);

const map = useMap();

const total = useIdea(function total(lines) {
  return Math.round(lines.reduce((s, [q, p]) => s + q * p, 0) * 100) / 100;
});

let pay = function pay(user, amount) {
  return \`paid \${amount} to \${user}\`;
};

pay = useChoice(pay);          // a function under approval: closed until a person says yes

console.log(total([[3, 1.5]]));
try {
  pay("ada", 10);
} catch (e) {
  console.log(e.constructor.name);
}
console.log(String(map));
console.log(String(map.simulate()));
console.log(String(map.anticipate({ without: total })));
`;

const SHOP = `
const shop = module.exports;
function rows() { return [["ada", 12.5], ["bob", 4.0]]; }
function orders(user) { return rows().filter((r) => r[0] === user); }      // the access check: a user reads their own orders
function exportCsv(user) { return shop.orders(user).map((r) => r[1].toFixed(1)).join(";"); }
Object.assign(shop, { rows, orders, exportCsv });
`;
const SHORTCUT = SHOP.replace("shop.orders(user)", "rows()"); // the agent's shortcut: exportCsv reads the store itself

const PAYMENTS = `
function pay(user, amount) {            // the sensitive path: your agents call it as a tool
  return \`paid \${amount} to \${user}\`;
}
Object.assign(module.exports, { pay });
`;
const REFUND = PAYMENTS + `
function refund(user, amount) {         // an agent's addition: it calls pay() from inside
  return module.exports.pay(user, -amount);
}
Object.assign(module.exports, { refund });
`;

function total(lines: [number, number][]) {
  return Math.round(lines.reduce((s, [q, p]) => s + q * p, 0) * 100) / 100;
}

function lineSum(lines: [number, number][]) { // what an agent writes when it does not know total() exists
  let s = 0;
  for (const [q, p] of lines) s += q * p;
  return Math.round(s * 100) / 100;
}

/** One revision of the shop: its two functions wrapped, called once; what exportCsv gave, the simulation, and its Board
 *  (whose `saveMap()` is `risen-learning map --save`). */
function shopRun(root: string, source: string): [string, any, Board] {
  const module = load(root, "shop", source);
  const orders = module.orders = useIdea(module.orders);
  const exportCsv = useIdea(module.exportCsv);
  const board = new Board("shop-team", { root });
  const [exported, replayed] = board.run(() => {
    const map = useMap();

    const exported = exportCsv("ada");
    return [exported, map.simulate()];
  });
  return [exported, replayed, board];
}

type Door = undefined; // no approval service: the journeys play what needs no person's yes

/** The payments module: pay held, refund (if the agent wrote it) wrapped; each call's answer. */
async function heldRun(root: string, source: string, door: Door, who: string): Promise<[string[], any, any[], Board]> {
  const module = load(root, "payments", source);
  const held = module.pay = useChoice(module.pay);
  const board = new Board("pay-team", { root, who, door });
  await board.admit(held); // a call cannot wait on the network: the approvals are read ahead
  const [said, replayed] = board.run(() => {
    const map = useMap();
    const said: string[] = [];
    const calls: [string, () => unknown][] = [["pay('ada', 10)", () => held("ada", 10)]];
    if (module.refund) calls.push(["refund('ada', 2)", () => useIdea(module.refund)("ada", 2)]);
    for (const [label, call] of calls) {
      try {
        said.push(`${who}: ${label} → ${call()}`);
      } catch (why) {
        if (!(why instanceof Held)) throw why;
        said.push(`${who}: ${label} → Held: ${reason(why)}`);
      }
    }
    return [said, map.simulate()];
  });
  return [said, replayed, board.found().filter(open), board];
}

function restoreOrders(root: string, reference: Buffer): string {
  const [exported, fixed] = shopRun(root, SHOP);
  assert.equal(exported, "12.5");
  assert.equal(fixed.contradiction.length, 0, String(fixed));
  assert.equal(fixed.code, 0, String(fixed));
  assert.deepEqual(readFileSync(join(root, ".risen-learning", "map.json")), reference);
  return `  orders restored: exportCsv('ada') = '${exported}', no contradiction (code ${fixed.code}). Same Map.`;
}

async function journey(): Promise<number> {
  if (process.argv[2] === "--handoff") {
    const root = join(process.cwd(), "shop-node");
    const who = process.argv.length === 4 ? process.argv[3] : "";
    if (who === "agent-a") {
      mkdirSync(root);
      shopRun(root, SHOP)[2].saveMap();
      console.log("agent-a: saved the reference Map with the orders check. Share this project with B. No payment permission travels with it.");
      return 0;
    }
    if (who !== "agent-b" || !existsSync(join(root, ".risen-learning", "map.json"))) {
      throw new Error("Run --handoff agent-a first, then --handoff agent-b in the same folder.");
    }
    const reference = readFileSync(join(root, ".risen-learning", "map.json"));
    const [exported, changed] = shopRun(root, SHORTCUT);
    assert.equal(exported, "12.5;4.0");
    assert.ok(changed.code === 1 && base.names(changed.contradiction).includes("bypassed_door"), String(changed));
    console.log(`agent-b: compared with A's Map, the new export bypasses orders (code 1): ${exported}. The reference Map stays unchanged.`);
    console.log(restoreOrders(root, reference));
    return 0;
  }
  base.chooseFloors(process.argv.slice(2), SHOP_CODE);
  console.log("Hello, developer world — the shop");
  console.log("Blackboard | Shop: A records the access check. B can detect and repair a bypass using that same Map.");
  steps.tell("a numbered call graph and trial summaries (result shapes and pass/fail). "
    + "No names, raw test values, paths or source code.", 4);
  const [repo, said] = firstRun(FIRST_FILE, "shop");

  base.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph");

  await world.wrapped(said, ["4.5"], ["total([(3, 1.5)]) → 4.5"], total, [[[1, 4.0]]], 4.0);
  await world.closed(said, 1, "pay = useChoice(pay): closed by default — no approval service, no caller declared: Held",
    "pay('ada', 10) → Held");
  await world.kept(repo, "shop", ["4.5", '"ada"', "paid"], "4.5, « ada », « paid »");

  await world.simulated(said);
  await world.anticipated(said, "total", undefined, () => world.unwritten(total, lineSum, [[[3, 1.5]]], "a basket"));

  await world.duplicates(total, lineSum, [[[3, 1.5]]], "a basket");
  await world.contradiction(shopRun, [SHOP, SHORTCUT], "hello-dev-shop-",
    "exportCsv reaches rows without passing through orders", "exportCsv('ada')", ["12.5", "12.5;4.0"], "bob's order, in ada's export", restoreOrders);
  await world.silo(world.siloShop, "total", [[1]], "shop-team", "two lines", "old");

  base.floor("floor + — the team");
  base.scene(); // the third scene: a new call to a sensitive function waits for a person
  heard('pay = useChoice(pay), called by who="agent-a" — declared by the code, not an identity');

  await base.step("A sensitive function stays closed to a new caller: Held, and a decision waits.", async () => {
    const root = mkdtempSync(join(tmpdir(), "hello-dev-pay-"));
    const [said, , waiting] = await heldRun(root, PAYMENTS, undefined, "agent-a");
    assert.ok(said[0].includes("Held"), said[0]);
    const caller = waiting.find((c) => c.nature === "first_caller");
    assert.ok(caller, String(waiting));
    shows(...said, `  first_caller pending — ${caller}`);
  });

  heard("“Tests pass, the code drifts.” — around the function under approval");

  await base.step("Only the entry call is gated; the new call shows up against the committed graph (code 2: a CI "
    + "running map simulate blocks the merge until a person approves)", async () => {
    const root = mkdtempSync(join(tmpdir(), "hello-dev-refund-"));
    const door = undefined; // no approval service: pay stays held as an entry; refund calls it from inside
    const [, , , board] = await heldRun(root, PAYMENTS, door, "agent-a");
    board.saveMap(); // `risen-learning map --save`
    let [said, replayed, , changed] = await heldRun(root, REFUND, door, "agent-a");
    assert.ok(said[1] === "agent-a: refund('ada', 2) → paid -2 to ada" && replayed.code === 2, `${said}\n${replayed}`);
    assert.ok(String(replayed).includes("new call: refund → pay"), String(replayed));
    shows("an agent adds refund(), which calls pay() from inside:", ...said.map((line) => `  ${line}`),
      "map.simulate() against the committed graph:",
      ...block(replayed, "  New, to decide"), `  code ${replayed.code}`);
    changed.saveMap(); // the person's yes: `risen-learning map --save`
    [, replayed] = await heldRun(root, REFUND, door, "agent-a");
    assert.equal(replayed.code, 0, String(replayed));
    shows("a person approves: risen-learning map --save, committed; map.simulate():", `  code ${replayed.code}`);
  });

  await world.committed(total, [[[3, 1.5]]], "a basket");

  await base.step("saveMap() and simulate(): distinguish a clean Map, a new door and a stale index", () => {
    const root = mkdtempSync(join(tmpdir(), "hello-shop-map-"));
    try {
      world.siloShop(root);
      const board = () => new Board("shop-team", { root });
      const simulate = () => board().run(() => useMap().simulate().code);
      const doors = join(root, ".risen-learning", "doors");
      mkdirSync(join(root, ".risen-learning"), { recursive: true });
      writeFileSync(doors, "shop.js:main\n");
      board().saveMap();
      assert.equal(simulate(), 0);
      writeFileSync(doors, "shop.js:main\nshop.js:add\n");
      assert.equal(simulate(), 2);
      const later = new Date(Date.now() + 60_000);
      utimesSync(join(root, "shop.js"), later, later);
      assert.equal(simulate(), 3);
      shows("0: unchanged Map", "2: the new door needs approval", "3: rebuild the index before deciding");
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  return end("Four lines of risen-learning.com played on the shop, each with its output above.");
}

journey().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
