// The programs the SDK starts: git, the indexers and the browser's opener through the core, which chooses each by its full
// path, never from the folder that is read; and npm, for the project's own tests when a person asks to run them.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, realpathSync, statSync } from "node:fs";
import { delimiter, dirname, isAbsolute, join, sep } from "node:path";
import { core } from "./ideas.js";

/** What git answers in a folder; undefined without git, or when it refuses. */
export function git(args: string[], cwd: string): string | undefined {
  return core().git(args, cwd)?.toString("utf8");
}

/** Opens a page in the person's browser: one argument, no shell, not waited for. Nothing without a browser's opener. */
export function open(url: string): void {
  try {
    const [file, ...before] = core().opener() ?? [];
    if (file !== undefined) spawn(file, [...before, url], { stdio: "ignore", detached: true, shell: false }).on("error", () => {}).unref();
  } catch { /* the line said is enough */ }
}

/** Runs the project's own tests, `npm test`, and waits; false when npm is not installed. */
export function npmTest(project: string): boolean {
  const script = join("node_modules", "npm", "bin", "npm-cli.js"), beside = dirname(process.execPath);
  const outside = (dir: string) => {
    if (!isAbsolute(dir) || !existsSync(dir)) return false;
    const at = realpathSync.native(dir);
    return !(at + sep).startsWith(realpathSync.native(project) + sep) && !at.split(sep).includes("node_modules");
  };
  const path = (process.env.PATH ?? "").split(delimiter).filter(outside);
  const npm = [join(beside, script), join(beside, "..", "lib", script), ...path.map((dir) => join(dir, script)),
    ...path.map((dir) => join(dir, "npm"))].find((p) => existsSync(p) && statSync(p).isFile());
  if (npm === undefined) return false;
  spawnSync(process.execPath, [npm, "test"], { cwd: project, stdio: "inherit" });
  return true;
}
