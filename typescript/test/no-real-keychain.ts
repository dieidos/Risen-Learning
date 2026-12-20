// Imported first by every suite and essay of this folder, however it is run (`npm test`, or `node dist/test/x.js`):
// none of them reaches the real secure store, `~/.risen-learning` or a real post of this computer. The native
// secure store (`@napi-rs/keyring`) cannot be loaded here: the SDK then sees a machine without one, and the suites hand
// their own stand-ins. The Python SDK keeps the same guard (`no_real_keychain.py`), the Rust one too (`tests/login.rs`).
// `test/no_real_keychain.ts` checks every suite imports this file first. Never shipped: `src/` does not import it.
import Module from "node:module";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

export const REFUSED = "the suites never reach the real keychain (no-real-keychain.ts)";

// and every Node program a suite starts (`dev_steps.firstRun`, the Hello Worlds) loads this guard first,
// by NODE_OPTIONS, which children inherit: none of them reaches the real secure store either. In such a child, the paths
// stay the ones its suite chose for it (a stand-in post, its lanes): they were already set by this guard, in the parent.
const GUARD = `--require ${JSON.stringify(__filename)}`;
const child = (process.env.NODE_OPTIONS ?? "").includes(GUARD);
if (!child) {
  process.env.DIEIDOS_DESKTOP_CONFIG = join(tmpdir(), "risen-learning-tests-no-post", "desktop.json");
  process.env.RISEN_LEARNING_LANES = mkdtempSync(join(tmpdir(), "risen-learning-tests-lanes-"));
  process.env.NODE_OPTIONS = `${process.env.NODE_OPTIONS ?? ""} ${GUARD}`.trim();
}

// (O6) — nor this computer's browser: the system's opener commands are refused here, and recorded
export const SYSTEM_OPENED: string[] = [];
const BROWSER_COMMANDS = new Set(["rundll32", "open", "xdg-open"]);
const childProcess = (Module as unknown as { createRequire: (p: string) => (id: string) => any }).createRequire(join(tmpdir(), "x.js"))("node:child_process");
const spawn0 = childProcess.spawn;
childProcess.spawn = function (cmd: string, args?: readonly string[], ...rest: unknown[]) {
  if (BROWSER_COMMANDS.has(basename(cmd, ".exe"))) {
    SYSTEM_OPENED.push(String(args?.[args.length - 1]));
    throw new Error("the suites never open the browser (no-real-keychain.ts)");
  }
  return spawn0.call(this, cmd, args, ...rest);
};

const loader = Module as unknown as { _load: (request: string, ...rest: unknown[]) => unknown };
const load = loader._load;
loader._load = function (request: string, ...rest: unknown[]) {
  if (request === "@napi-rs/keyring" || request.startsWith("@napi-rs/keyring-")) throw new Error(REFUSED);
  return load.call(this, request, ...rest);
};
