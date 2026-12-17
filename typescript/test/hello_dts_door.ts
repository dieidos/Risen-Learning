// The data scientist Hello Worlds go through the real door when run by hand, and the stand-in plays it under the tests
// alone, as `python/test_hello_dts_door.py`.
//
//     node dist/test/hello_dts_door.js
import "./no-real-keychain.js"; // first: no test reaches the real secure store
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const HERE = __dirname, SRC = join(__dirname, "..", "..", "test");
const JOURNEYS = ["hello_dts_iris", "hello_dts_har"];
let passed = 0, failed = 0;
function check(name: string, ok: boolean, detail = "") {
  ok ? passed++ : failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || !detail ? "" : `\n${detail}`}`);
}
const node = (args: string[]) => spawnSync(process.execPath, args, { cwd: HERE, encoding: "utf8", timeout: 600_000 });

// Run by hand, on a machine whose network is cut: the guard of the tests first (no real secure store), then every socket
// refused; the journey itself is the shipped one, with no stand-in installed.
const CUT = `require(${JSON.stringify(join(HERE, "no-real-keychain.js"))});
const net = require("node:net");
net.Socket.prototype.connect = function () { const e = new Error("network cut for this essay"); process.nextTick(() => this.destroy(e)); return this; };
require(process.argv[1]);`;

for (const journey of JOURNEYS) {
  const run = node([join(HERE, "stand_in_run.js"), `${journey}.js`]);
  check(`${journey} holds end to end on the stand-in`, run.status === 0 && run.stdout.includes("steps, all held.")
    && !run.stdout.includes("✘"), run.stdout + run.stderr);

  const cut = node(["-e", CUT, join(HERE, `${journey}.js`)]);
  check(`${journey}, by hand: a failed sign-in stops by name, never falls back`, cut.status !== 0
    && cut.stdout.includes("✘ sign-in") && !cut.stdout.includes("stand-in"), cut.stdout + cut.stderr);
  check(`${journey}, by hand: what is sent is said before the sign-in`,
    cut.stdout.indexOf("Through https://ai.dieidos.io") >= 0
    && cut.stdout.includes("It costs 0 credits; it makes at most")
    && cut.stdout.indexOf("Through https://ai.dieidos.io") < cut.stdout.indexOf("✘ sign-in"), cut.stdout);
}

for (const file of [...JOURNEYS.map((j) => `${j}.ts`), "door_steps.ts"]) {
  const text = readFileSync(join(SRC, file), "utf8");
  check(`${file} reads no environment variable`, !/process\.env/.test(text));
  check(`${file} imports no stand-in`, !/from "\.\/(common_base|no-real-keychain|stand_in_run)\.js"|import "\.\/no-real-keychain\.js"/.test(text));
}

// the HAR journey reads no person's file; its windows are made on this machine, so the eight persons held out of the
// HAR measure (4, 9, 10, 12, 13, 18, 20, 24) are never read, never sent.
const har = readFileSync(join(SRC, "hello_dts_har.ts"), "utf8");
check("hello_dts_har reads no file of the dataset (only the labels it writes itself)",
  !/Inertial Signals|UCI HAR Dataset/.test(har.replace(/^\/\/.*$/gm, ""))
  && (har.match(/readFileSync\(/g) ?? []).length === (har.match(/readFileSync\(join\((folder|out)/g) ?? []).length);

// a journey played through the real door keeps the pinned lesson keys. Importing it, or the
// stand-ins' base without installing it, replaces nothing; only `install()` sets the test key. The network is cut,
// so a journey that runs on import stops at its sign-in; every call to the one replacement point is counted.
const WATCH = (install: boolean) => `require(${JSON.stringify(join(HERE, "no-real-keychain.js"))});
const net = require("node:net");
net.Socket.prototype.connect = function () { const e = new Error("network cut for this essay"); process.nextTick(() => this.destroy(e)); return this; };
const lanes = require(${JSON.stringify(join(HERE, "..", "src", "held_records.js"))}); // the module that holds the one replacement point
const replace = lanes.replaceLessonKeysForTests;
let replaced = false;
lanes.replaceLessonKeysForTests = (keys) => { if (keys !== undefined) replaced = true; return replace(keys); };
process.on("exit", () => console.log(replaced ? "REPLACED" : "PINNED"));
for (const m of process.argv.slice(1)) require(m);
${install ? `require(${JSON.stringify(join(HERE, "common_base.js"))}).install();` : ""}`;
const IMPORTED = ["door_steps", "dev_steps", "common_base", "hello_dev_world", "hello_dev_shop", "hello_dev_accounts",
  ...JOURNEYS];
for (const m of IMPORTED) {
  const watched = node(["-e", WATCH(false), join(HERE, `${m}.js`)]);
  check(`importing ${m} keeps the pinned lesson keys`, watched.stdout.trim().endsWith("PINNED"), watched.stdout + watched.stderr);
}
const installed = node(["-e", WATCH(true), join(HERE, "common_base.js")]);
check("installing the stand-ins alone sets the test key", installed.stdout.trim().endsWith("REPLACED"),
  installed.stdout + installed.stderr);

console.log(`\n${passed}/${passed + failed} checks passed`);
process.exit(failed ? 1 : 0);
