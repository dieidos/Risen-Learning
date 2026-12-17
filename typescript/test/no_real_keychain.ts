// Import the test guard first so subprocesses cannot load the native credential store.
import "./no-real-keychain.js";
import { readdirSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { join } from "node:path";
import { systemSignInKeychain } from "../src/kept_sign_in.js";
import { NodeHeldLanes } from "../src/held_lanes.js";
import { REFUSED } from "./no-real-keychain.js";

const HERE = join(__dirname, "..", "..", "test");
// The stand-ins and helpers other suites import: not run on their own. The Hello Worlds and their steps go through the
// real door when run by hand; under the tests, `stand_in_run.ts` imports this guard first, then
// plays them (`hello_dts_door.ts`, and the developer journeys in `npm test`).
const HELPERS = new Set(["no-real-keychain.ts", "no-post.ts", "keychain_stand_in.ts", "held_stand_in.ts", "standin-post.ts",
  "door_steps.ts", "hello_dts_iris.ts", "hello_dts_har.ts", "dev_steps.ts", "hello_dev_world.ts", "hello_dev_shop.ts",
  "hello_dev_accounts.ts", "snippets.ts"]);
let passed = 0, failed = 0;
function check(name: string, ok: boolean) { ok ? passed++ : failed++; console.log(`${ok ? "ok  " : "FAIL"} ${name}`); }

const firstImport = (text: string) => /^import\s[^\n]*?["']([^"']+)["']/m.exec(text)?.[1];
const offenders = readdirSync(HERE).filter((f) => f.endsWith(".ts") && !HELPERS.has(f))
  .filter((f) => firstImport(readFileSync(join(HERE, f), "utf8")) !== "./no-real-keychain.js");
check(`every suite and essay imports ./no-real-keychain.js first${offenders.length ? ` — not: ${offenders.join(", ")}` : ""}`, offenders.length === 0);

let refused = "";
try { createRequire(__filename)("@napi-rs/keyring"); } catch (e) { refused = (e as Error).message; }
check("the native keychain cannot be loaded by a suite", refused === REFUSED);
const child = execFileSync(process.execPath, ["-e",
  "try { require('@napi-rs/keyring'); console.log('loaded') } catch (e) { console.log(e.message) }"],
  { cwd: join(__dirname, "..", ".."), encoding: "utf8" }).trim();
check("a program a suite starts cannot load the native keychain either", child === REFUSED);
check("the kept sign-in sees a machine without a keychain", systemSignInKeychain() === null);
check("the held paths are never the real ones", !new NodeHeldLanes().root().startsWith(join(homedir(), ".risen-learning")));

console.log(`\n${passed}/${passed + failed} checks passed`);
process.exit(failed ? 1 : 0);
