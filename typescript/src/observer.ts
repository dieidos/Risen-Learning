// Split from `ideas.ts`: the observation of the calls around the probes.
import { Session as InspectorSession } from "node:inspector";
import { resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

// ---------------------------------------------------------------------------------------------------------------------
// What a door reaches. While a Board runs, the calls of the functions *without* a probe are counted by V8's precise
// coverage (node:inspector), read at every probe's entry and exit: what ran in between is the innermost probe's. Those
// functions are the door's module; a door that reaches a function of another door's module, without passing through
// that door, is a « bypassed check »: a contradiction, code 1. Only the synchronous part of a probed call is observed.
// Only the code under `code` is (by default the repository, `root`); a function is known there by its file, relative
// to that folder, and its name; anonymous functions are not followed.

/** What the observer needs of a Board: where a function is known, and where what it reached goes. */
export interface Observed {
  keyOf(path: string, name: string): string | undefined;
  observe(passage: number, key: string): void;
  /**the functions of the code above a passage that starts, the nearest first. */
  climb(passage: number, keys: string[]): void;
}

/** How far the stack above a probe is read (the Python observer's `CLIMB`). */
const CLIMB = 256;
/** A frame of V8's stack: `at name (path:line:col)`, or `at path:line:col` for an anonymous function. */
const FRAME = /^\s*at (?:(?:async )?(.+?) \()?(.+?):\d+:\d+\)?$/;

interface Frame0 { board: Observed; passage: number; goal: string; reached: Set<string> }

class Observer {
  private inspector: InspectorSession | undefined;
  private readonly boards: Observed[] = [];
  private readonly stack: Frame0[] = [];
  private static readonly OWN = resolve(__dirname) + sep;

  start(board: Observed): boolean {
    this.boards.push(board);
    if (this.inspector) return true;
    try {
      const s = new InspectorSession();
      s.connect();
      s.post("Profiler.enable");
      s.post("Profiler.startPreciseCoverage", { callCount: true, detailed: false });
      this.inspector = s;
      this.take(); // counts start from here
      return true;
    } catch {
      return false; // no inspector in this runtime: the probes work, the Map says the calls were not observed
    }
  }

  stop(board: Observed): void {
    const i = this.boards.lastIndexOf(board);
    if (i >= 0) this.boards.splice(i, 1);
    if (!this.boards.length && this.inspector) {
      try { this.inspector.post("Profiler.stopPreciseCoverage"); this.inspector.disconnect(); } catch { /* gone */ }
      this.inspector = undefined;
      this.stack.length = 0;
    }
  }

  enter(session: object, passage: number, goal: string): void {
    // only a Board that `start`ed is observed: `boards` holds nothing else
    const board = this.boards.find((b) => b === session);
    if (!this.inspector || board === undefined) return;
    this.boundary();
    this.stack.push({ board, passage, goal, reached: new Set() });
  }

  /** the real call stack above a probe that starts: the functions of the code, the nearest first, up
   *  to the entry. The probes' own frames, Node's and the dependencies' are not functions of the code, and are passed.
   *  Only a Board that observes climbs; anonymous functions are not followed, as below a probe. */
  climb(session: object, passage: number): void {
    const board = this.boards.find((b) => b === session);
    if (!this.inspector || board === undefined) return;
    const limit = Error.stackTraceLimit;
    let stack: string | undefined;
    try {
      Error.stackTraceLimit = CLIMB;
      stack = new Error().stack;
    } finally {
      Error.stackTraceLimit = limit;
    }
    const keys: string[] = [];
    for (const line of (stack ?? "").split("\n").slice(1)) {
      const m = FRAME.exec(line);
      if (!m || !m[1]) continue;
      let path = m[2];
      if (path.startsWith("file:")) {
        try { path = fileURLToPath(path); } catch { continue; }
      }
      if (path.startsWith(Observer.OWN) || path.includes(`${sep}node_modules${sep}`) || path.startsWith("node:")) continue;
      // `Object.total`, `Shop.total`, `new Shop`: the function's own name, as coverage names it
      const name = m[1].replace(/^new /, "").split(".").pop()!;
      if (name === "<anonymous>") continue;
      const key = board.keyOf(path, name);
      if (key !== undefined && keys[keys.length - 1] !== key) keys.push(key);
    }
    if (keys.length) board.climb(passage, keys);
  }

  leave(): void {
    if (!this.inspector || !this.stack.length) return;
    this.boundary();
    this.stack.pop();
  }

  /** What ran since the last read is the innermost probe's. */
  private boundary(): void {
    const ran = this.take();
    const top = this.stack[this.stack.length - 1];
    if (!top) return;
    for (const { path, name } of ran) {
      if (name === top.goal) continue; // the probed function itself: its run is its passage
      const key = top.board.keyOf(path, name);
      if (key !== undefined && !top.reached.has(key)) {
        top.reached.add(key);
        top.board.observe(top.passage, key);
      }
    }
  }

  private take(): { path: string; name: string }[] {
    let result: any;
    this.inspector!.post("Profiler.takePreciseCoverage", (error, answer) => { if (!error) result = answer; });
    const out: { path: string; name: string }[] = [];
    for (const script of result?.result ?? []) {
      if (!String(script.url).startsWith("file:")) continue;
      let path: string;
      try { path = fileURLToPath(script.url); } catch { continue; }
      if (path.startsWith(Observer.OWN) || path.includes(`${sep}node_modules${sep}`)) continue;
      for (const f of script.functions) {
        if (f.functionName && f.ranges?.[0]?.count > 0) out.push({ path, name: f.functionName });
      }
    }
    return out;
  }
}

export const observer = new Observer();
