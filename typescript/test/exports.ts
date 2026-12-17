// The package opens only its documented entries (`exports`): `risen-learning` itself, its browser entry and its package.json. A deep path
// into dist/ is refused by Node, by `require` and by `import` alike; without the field, the same path would load.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const root = join(__dirname, "..", "..");
const manifest = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
let failed = 0;
const check = (ok: boolean, what: string) => { console.log(`${ok ? "✔" : "✘"} ${what}`); if (!ok) failed++; };

/** An installed copy of the package (package.json, dist/src, dist/browser), with `exports` or without it. */
function installed(withExports: boolean): string {
  const dir = mkdtempSync(join(tmpdir(), "rl-exports-"));
  const pkg = join(dir, "node_modules", "risen-learning");
  for (const part of ["dist/src", "dist/browser"]) cpSync(join(root, part), join(pkg, part), { recursive: true });
  const m = { ...manifest };
  if (!withExports) delete m.exports;
  writeFileSync(join(pkg, "package.json"), JSON.stringify(m));
  return dir;
}

/** Loads `spec` from `dir` by `require` or by `import()`: "ok", or the error's code. */
function load(dir: string, how: "require" | "import", spec: string): string {
  const code = how === "require"
    ? `try { require(${JSON.stringify(spec)}); console.log("ok") } catch (e) { console.log(e.code) }`
    : `import(${JSON.stringify(spec)}${spec.endsWith(".json") ? ', { with: { type: "json" } }' : ""}).then(() => console.log("ok"), e => console.log(e.code))`;
  return spawnSync(process.execPath, ["-e", code], { cwd: dir, encoding: "utf8" }).stdout.trim();
}

const deep = "risen-learning/dist/src/call_rules.js";
const closed = installed(true), open = installed(false);
try {
  check(JSON.stringify(Object.keys(manifest.exports ?? {})) === JSON.stringify([".", "./dist/browser/browser.js", "./package.json"]), "only the documented entries");
  check(manifest.exports?.["."]?.browser === "./" + manifest.browser, "the browser build stays where `browser` points");
  check(load(closed, "import", "risen-learning/dist/browser/browser.js") === "ok", "documented browser entry loads");
  for (const how of ["require", "import"] as const) {
    check(load(closed, how, "risen-learning") === "ok", `${how}: risen-learning loads`);
    check(load(closed, how, "risen-learning/package.json") === "ok", `${how}: risen-learning/package.json loads`);
    check(load(closed, how, deep) === "ERR_PACKAGE_PATH_NOT_EXPORTED", `${how}: a deep path is refused`);
    check(load(open, how, deep) === "ok", `${how}: without the field, the same deep path loads (counter-proof)`);
  }
} finally {
  rmSync(closed, { recursive: true, force: true });
  rmSync(open, { recursive: true, force: true });
}
if (failed) { console.log(`${failed} failed`); process.exit(1); }
