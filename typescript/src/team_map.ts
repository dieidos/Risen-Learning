// The Map of a Board and the words of its Choices, split from `team_board.ts` (the repository's file-length
// rule); `team_board.ts` re-exports them.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { local } from "./board_parts.js";
import type { Board, Choice } from "./team_board.js";
import { engineSaid } from "./trial_verdicts.js";

/** What of the code could not be read, when the Map expects it (doors named, or a committed Map that read code): then
 *  nothing can be said new. Empty when all was read, or when no code is expected. */
export function codeUnread(board: Board): string[] {
  board.readTheCode();
  const expected = existsSync(join(board.dir, "doors")) || !!local(board.dir, "map.json")?.includes('"code"');
  return expected ? [...board.unread] : [];
}

/** A Choice's words without any name: what leaves by default. */
export const PLAIN: Record<string, string> = {
  first_flow: "first flow between two Ideas of the code",
  bypassed_door: "a door of the code gone round",
  first_caller: "a first caller of an Idea of the code",
  changed_trial: "a trial that now gives something else",
  duplicate: "two Ideas of the code that give the same results",
  repeated_work: "one Idea run twice for one result",
  renamed: "an Idea of the code that seems to have changed its name",
  never_reached: "a function no entry and no trial reaches",
  door_named: "a function named a door since the committed Map",
  door_gone: "a door of the committed Map no longer on it",
  pruning: "trials that give the same without some of the code",
  raised_hand: "an Idea of the code that raised its hand: it does not go on alone",
};

export const NATURE_SAYS: Record<string, (c: Choice, n: (t: string) => string) => string> = {
  first_flow: (c, n) => `new call: ${n(c.subject[0])} → ${n(c.subject[1])}`,
  first_caller: (c, n) => `new caller: ${n(c.subject[1])} runs ${n(c.subject[0])}`,
  changed_trial: (c, n) => c.trial
    ? `changed result: ${n(c.subject[0])} now returns something else, in « ${c.trial} »`
    : `changed result: ${n(c.subject[0])} now returns something else`,
  duplicate: (c, n) => `duplicate: ${c.subject.map(n).sort().join(" and ")} give the same results`,
  repeated_work: (c, n) => `repeated work: ${n(c.subject[0])} runs twice on one input for one result`,
  bypassed_door: (c, n) => `bypassed check: ${n(c.subject[0])} reaches ${n(c.subject[1])} without passing through ${n(c.subject[2])}`,
  // an Idea that left the code has no name here any more: names are never written
  renamed: (c, n) => `renamed: an Idea of the committed Map seems to be ${n(c.subject[1])} now`,
  never_reached: (c, n) => `never reached: no entry and no trial reaches ${n(c.subject[0])}`,
  door_named: (c, n) => `door named: ${n(c.subject[0])} is a door since the committed Map, so what it reaches is its own module now`,
  door_gone: (c, n) => `door gone: ${n(c.subject[0])} was a door of the committed Map and is no longer one`,
  raised_hand: (c, n) => `raised hand: ${n(c.subject[0])}: ${n(c.subject[1])}`,
  pruning: (c, n) => `pruning: without ${c.subject.map(n).sort().join(", ")}, trials give the same `
    + `(compared on ${c.thread.length} calls from the outside)`,
};

/** The Map of a Board at one moment: its Dieidos lines (judged by the Language), its facts, and what it sees since the
 *  committed Map (`choices`: the findings of the three rules, then what is new). */
export class TeamMap {
  constructor(private readonly board: Board, readonly facts: any, readonly lines: string, readonly choices: Choice[],
    private readonly depth: Depth = "module", private readonly at?: string, private readonly title?: string) {}

  /** What is new, for a person to decide: the Choices no rule reads. */
  get new(): Choice[] {
    return this.choices.filter((c) => c.replay === null);
  }

  /** @internal The Map itself: its Ideas, flows, modules and doors, and what could not be seen. */
  mapLines(): string[] {
    const name = (t: string) => this.board.name(t);
    const ideas = Object.entries(this.facts.ideas as Record<string, number>)
      .map(([t, n]): [string, number] => [name(t), n]).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([t, n]) => `${t} (${n})`).join(", ");
    const flows = (this.facts.flows as [string, string, number][]).map(([a, b]) => `${name(a)} → ${name(b)}`).join("; ");
    const head = this.title ?? `Map of ${this.board.team}${this.at === undefined ? "" : `, as committed at ${this.at}`}`;
    const out = [head, `  Ideas (passages): ${ideas || "none"}`, `  Flows: ${flows || "none"}`];
    if (this.facts.upstream !== undefined) { // the Map around one function
      out.push("  Upstream, from the entry: " + ((this.facts.upstream as string[]).map(name).join(" → ") || "nothing run"));
      // (E1): V8's coverage says what ran below a probe, not in which order nor who called it
      out.push("  Downstream, its order not read in TypeScript: " + ((this.facts.downstream as string[]).map(name).sort().join(", ") || "nothing run"));
    } else if ((this.facts.graph ?? []).length) {
      const nodes = new Set((this.facts.graph as string[][]).flatMap((g) => g.slice(0, 2)));
      const calls = this.facts.graph.length;
      out.push(`  Graph run: ${nodes.size} function${nodes.size === 1 ? "" : "s"}, ${calls} call${calls === 1 ? "" : "s"}, upstream to downstream`);
    }
    const cycles = (this.facts.cycles ?? []) as string[][];
    if (cycles.length) out.push("  Cycles, each one node: " + cycles.map((c) => c.map(name).join(" ⇄ ")).join("; "));
    const modules = new Map<string, string[]>();
    for (const [f, d] of Object.entries((this.facts.modules ?? {}) as Record<string, string>)) {
      modules.set(name(d), [...(modules.get(name(d)) ?? []), name(f)]);
    }
    if (modules.size) {
      out.push("  Modules: " + [...modules].sort(([a], [b]) => (a < b ? -1 : 1)).map(([d, fs]) => `${d} ⊃ ${fs.sort().join(", ")}`).join("; "));
    }
    const doors = (this.facts.code?.doors ?? []) as string[];
    if (doors.length) {
      out.push("  Doors, from the code: " + doors.map(name).sort().join(", "));
      const drawn = new Map<string, Set<string>>();
      for (const [f, d] of Object.entries((this.facts.code?.modules ?? {}) as Record<string, string>)) {
        drawn.set(name(d), (drawn.get(name(d)) ?? new Set()).add(name(f)));
      }
      if (drawn.size) {
        out.push("  Modules, from the code: " + [...drawn].sort(([a], [b]) => (a < b ? -1 : 1))
          .map(([d, fs]) => `${d} ⊃ ${[...fs].sort().join(", ")}`).join("; "));
      }
    }
    const seen = new Set((this.facts.flows as string[][]).map(([a, b]) => `${a} ${b}`));
    const deduced = ((this.facts.code?.deduced ?? []) as string[][]).filter(([a, b]) => !seen.has(`${a} ${b}`));
    if (deduced.length) {
      out.push("  Flows the code leads to, not observed: " + deduced.map(([a, b]) => `${name(a)} → ${name(b)}`).sort().join("; "));
    }
    const unreached = (this.facts.code?.unreached ?? []) as string[];
    if (this.depth === "function" && unreached.length) out.push("  Nothing reaches: " + unreached.map(name).sort().join(", "));
    if (this.at !== undefined) return out;
    for (const said of this.board.unread) out.push(`  Code of ${said}.`);
    if (this.board.unknownDoors.length) out.push("  Doors the code does not know: " + this.board.unknownDoors.join(", "));
    if (!this.board.observed && Object.keys(this.facts.ideas).length && !(this.facts.graph ?? []).length) out.push("  Calls around the probes: not observed here (observe: false, or no inspector in this runtime).");
    return out;
  }

  toString(): string {
    const out = this.mapLines();
    if (this.at !== undefined) return out.join("\n");
    out.push(...(engineSaid.get(this) ?? [])); // the engine, when the anticipation was awaited with a sign-in kept (271)
    const fresh = this.new;
    const nothing = !this.board.committed
      ? "  No Map committed yet: `risen-learning map --save`, then commit it, so that only what comes next is new."
      : this.choices.length ? "  Nothing new to decide." : "  Nothing new since the committed Map.";
    const unread = codeUnread(this.board).length > 0; // never « nothing new » on a code that was not read
    out.push(fresh.length ? `  New, to decide: ${fresh.length}`
      : unread ? "  Nothing can be said new: the code was not read (above). Index it again, then read the Map." : nothing);
    for (const c of fresh) out.push(`    - ${c}`);
    return out.join("\n");
  }
}

interface ThreadNode { id: number; idea: string; rank: number; from: ThreadNode[] }

/** Where a result comes from, by the fingerprints alone: the passages whose outputs went into it. */
export class Thread {
  constructor(readonly tree: ThreadNode, private readonly name: (t: string) => string) {}

  toString(): string {
    const say = (node: ThreadNode): string => {
      const here = `${this.name(node.idea)}#${node.rank}`;
      const froms = node.from.map(say);
      if (!froms.length) return here;
      return `${here} <- ${froms.map((f) => (f.includes(" <- ") ? `(${f})` : f)).join(" + ")}`;
    };
    return say(this.tree);
  }
}

/** The altitude of a Map: its modules, or down to each function nothing reaches. */
export type Depth = "module" | "function";

/** Trials, by their labels or by probed functions standing for the trials they ran in. */
export type TrialsOf = string | Function | (string | Function)[];
/** The trials a Map is made of. */
export interface Trials { only?: TrialsOf; without?: TrialsOf }
